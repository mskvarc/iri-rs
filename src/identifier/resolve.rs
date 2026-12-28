//! Resolution of a reference against a full base, after RFC 3986 section 5.2: [`Identifier::resolve_against`],
//! [`Identifier::resolve_against_into`], and [`Base`] for many references against one base.
//!
//! The reference is the receiver of the first two, and the preposition says so, because `resolve` alone reads either
//! way: other crates call it on the base. [`Base::resolve`] has the base as its receiver, and the type says so there.

use alloc::string::String;
use core::ops::Deref;

use crate::{
    append::{Writer, append},
    charset::Charset,
    form::{Form, Full},
    identifier::{
        Identifier,
        dot_segments::{Sink, climb_directory, first_dot_segment, has_dot_segments, remove, remove_from},
        rfc8141::is_urn,
    },
    layout::{Layout, Parsed, check},
    search,
    stable::is_stable,
};

mod base;

pub use crate::identifier::resolve::base::Base;

/// The directory of a base that a merge keeps, after RFC 3986 section 5.2.3: everything up to the last `/` of its path,
/// and nothing of a path without a `/`. A base with an authority and an empty path merges as if its path were `/`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Directory {
    /// The end of the kept directory in the base.
    end: usize,
    /// Whether the directory is the `/` of an empty path, which the base does not hold.
    implied: bool,
}

impl Directory {
    /// The directory of `base`.
    #[inline]
    pub(crate) fn of(base: Parsed<'_>) -> Directory {
        let path = base.path();
        let kept = search::rfind(path.as_bytes(), b'/').map_or(0, |slash| slash + 1);
        Directory {
            end: base.layout.authority_end() + kept,
            implied: base.layout.has_authority() && path.is_empty(),
        }
    }

    /// The text of the directory of `base`, which ends with `/` unless it is empty.
    #[inline]
    fn text(self, base: Parsed<'_>) -> &str {
        if self.implied { "/" } else { base.get(base.layout.authority_end()..self.end) }
    }
}

/// The identifier of `out`, whose layout is `layout`. The storages of the base and the reference, `B` and `R`, say
/// whether the layout is taken as it is, or tested because one of them may give another text on every call.
///
/// # Safety
///
/// Where `B` and `R` are both stable, `layout` fits `out`, as [`Layout::fits_text`] tells.
#[inline]
#[expect(unsafe_code, reason = "a promise of the caller that the accessors rely on")]
unsafe fn joined<B, R, C: Charset>(out: String, layout: Layout) -> Identifier<String, C, Full> {
    if !is_stable::<B>() || !is_stable::<R>() {
        return Identifier::written(out, layout);
    }
    check(out.len());
    debug_assert!(layout.fits_text(&out), "the caller joins a layout that fits");
    // SAFETY: the caller guarantees that the layout fits the text.
    unsafe { Identifier::scanned(out, layout) }
}

/// The resolution of `reference` against `base`, whose directory `directory` gives, in the empty buffer that `buffer`
/// gives for a length.
///
/// A fragment, the most common reference inside of a page, is settled here, and the rest stays out of line, so that a
/// fragment does not pay for the registers and the stack that the rest takes.
#[inline]
#[expect(unsafe_code, reason = "the layout of the base fits the text that starts with its own")]
fn resolve<B: Deref<Target = str>, R: Deref<Target = str>, C: Charset, F: Form>(
    base: &Identifier<B, C, Full>,
    reference: &Identifier<R, C, F>,
    directory: impl FnOnce() -> Directory,
    buffer: impl FnOnce(usize) -> Writer,
) -> Identifier<String, C, Full> {
    if reference.layout.query_end() > 0 {
        return resolve_components(base, reference, directory, buffer);
    }
    let (base, text) = (base.parsed(), reference.as_str());
    let head = base.get(..base.layout.query_end());
    let mut out = buffer(head.len() + text.len());
    out.append::<false>(head);
    out.append::<false>(text);
    // SAFETY: over a stable storage the layout of the base fits its text. The result keeps that text up to the last end
    // of the layout, and a character or nothing follows it.
    unsafe { joined::<B, R, C>(out.finish(), base.layout) }
}

/// The resolution of a `reference` that has more than a fragment, as [`resolve`] gives it.
///
/// The result is a prefix of the base and then the reference, which is written as it is while the copy watches for dot
/// segments. Where it saw one, [`without_dots`] removes them from what is written.
#[inline(never)]
#[expect(unsafe_code, reason = "a layout made of the ends of two that fit their texts")]
fn resolve_components<B: Deref<Target = str>, R: Deref<Target = str>, C: Charset, F: Form>(
    base: &Identifier<B, C, Full>,
    reference: &Identifier<R, C, F>,
    directory: impl FnOnce() -> Directory,
    buffer: impl FnOnce(usize) -> Writer,
) -> Identifier<String, C, Full> {
    let (from, to) = (base.parsed(), reference.parsed());
    let Parsed { text, layout } = to;
    if layout.path_end() == 0 {
        let head = from.get(..from.layout.path_end());
        let mut out = buffer(head.len() + text.len());
        out.append::<false>(head);
        out.append::<false>(text);
        // SAFETY: over stable storages both layouts fit their texts. The text is the base up to an end of its layout
        // and then the reference. Each end is one of the base before that place, or one of the reference moved behind
        // it, so it keeps its order and the characters around it.
        return unsafe { joined::<B, R, C>(out.finish(), from.layout.followed_by(layout, head.len())) };
    }
    let kept = if layout.has_scheme() {
        0
    } else if layout.has_authority() {
        from.layout.scheme_end()
    } else if text.starts_with('/') {
        from.layout.authority_end()
    } else {
        return merge(base, reference, directory(), buffer);
    };
    let head = from.get(..kept);
    let mut out = buffer(head.len() + text.len());
    out.append::<false>(head);
    let watched = out.append::<true>(text);
    let written = from.layout.followed_by(layout, head.len());
    // A path after a scheme alone can start with a dot segment, which has no `/` before it.
    if watched || text.as_bytes().get(layout.authority_end()) == Some(&b'.') {
        return without_dots(to, out.finish(), written, to.path());
    }
    // SAFETY: as above, with the base up to the end of its scheme or its authority, or with none of it.
    unsafe { joined::<B, R, C>(out.finish(), written) }
}

/// The identifier of `out`, whose layout is `written`, once the dot segments of `path` are gone. `path` is the end of
/// its path that comes from `reference`, and what comes before it in `out` has none.
///
/// Only the result has to fit a layout. `out` may be longer than 4 GiB, and then the ends in `written` are not its own,
/// so the places are counted from its end.
///
/// It stays out of line, because few references hold a dot segment past their start.
#[inline(never)]
fn without_dots<C: Charset>(reference: Parsed<'_>, mut out: String, written: Layout, path: &str) -> Identifier<String, C, Full> {
    let Some(first) = first_dot_segment(path.as_bytes()).filter(|_| !(reference.layout.has_scheme() && is_urn(reference))) else {
        return guarded(out, written);
    };
    let tail = reference.get(reference.layout.path_end()..);
    let start = out.len().saturating_sub(tail.len() + path.len());
    // What comes before `start` holds the scheme and the authority, whose ends are right where it fits. Where it does
    // not, the authority alone is too long, and no dot segment removes that.
    check(start);
    Sink::truncate(&mut out, start + first);
    remove_from(path.get(first..).unwrap_or_default(), &mut out, written.authority_end());
    let path_end = out.len();
    append(&mut out, tail);
    let query_end = path_end + reference.layout.query_end().saturating_sub(reference.layout.path_end());
    guarded(out, Layout::new(written.scheme_end(), written.authority_end(), path_end, query_end))
}

/// The identifier of `out`, whose layout is `written`, with the guard that its path needs.
///
/// Without an authority, a path that starts with `//` would read as one (RFC 3986 section 3.3). `/.` before it denotes
/// the same path and is a fixed point of later resolution.
#[inline]
fn guarded<C: Charset>(mut out: String, written: Layout) -> Identifier<String, C, Full> {
    let start = written.authority_end();
    if written.has_authority() || !out.as_bytes().get(start..).is_some_and(|path| path.starts_with(b"//")) {
        return Identifier::written(out, written);
    }
    Sink::insert_str(&mut out, start, "/.");
    Identifier::written(out, Layout::new(written.scheme_end(), start, written.path_end() + 2, written.query_end() + 2))
}

/// The resolution of a reference with a relative path, which is merged with the `directory` of `base`.
///
/// RFC 3986 removes the leading `.` and `..` segments of the reference from the merged path. Here [`climb_directory`]
/// applies them to the directory first, so what they drop is never written. Where the directory has dot segments of its
/// own, which have to go before, the merged path is written whole.
///
/// It stays out of line, so that the other references, which need less, do not save the registers it takes.
#[inline(never)]
#[expect(unsafe_code, reason = "a layout made of the ends of two that fit their texts")]
fn merge<B: Deref<Target = str>, R: Deref<Target = str>, C: Charset, F: Form>(
    base: &Identifier<B, C, Full>,
    reference: &Identifier<R, C, F>,
    directory: Directory,
    buffer: impl FnOnce(usize) -> Writer,
) -> Identifier<String, C, Full> {
    let (base, reference) = (base.parsed(), reference.parsed());
    let authority_end = base.layout.authority_end();
    let mut head = base.get(..directory.end);
    let mut slash = directory.implied;
    let mut tail = reference.text;
    if tail.starts_with('.') {
        let climb = climb_directory(directory.text(base), reference.path());
        if !climb.dots {
            head = base.get(..authority_end + climb.kept);
            slash = true;
            tail = reference.get(reference.layout.path_end() - climb.rest.len()..);
        }
    }
    let mut out = buffer(head.len() + usize::from(slash) + tail.len());
    let dots = out.append::<true>(head) || !base.layout.has_authority();
    if slash {
        out.append::<false>("/");
    }
    let start = out.len();
    let watched = out.append::<true>(tail);
    // The layouts of this crate never decrease, so the subtractions saturate only on a layout none of them gives.
    let end = |end: usize| (start + end).saturating_sub(reference.text.len() - tail.len());
    let written = Layout::new(
        base.layout.scheme_end(),
        authority_end,
        end(reference.layout.path_end()),
        end(reference.layout.query_end()),
    );
    let mut out = out.finish();
    if dots && has_dot_segments(directory.text(base)) {
        // Nothing of the merged path stands. Its two halves go through the removal one after the other.
        Sink::truncate(&mut out, authority_end);
        remove(directory.text(base), &mut out, authority_end);
        let start = out.len();
        append(&mut out, reference.text);
        let layout = reference.layout;
        let written = Layout::new(base.layout.scheme_end(), authority_end, start + layout.path_end(), start + layout.query_end());
        return without_dots(reference, out, written, reference.path());
    }
    if watched || dots {
        let path = reference.path();
        return without_dots(reference, out, written, path.get(reference.text.len() - tail.len()..).unwrap_or_default());
    }
    if head.len() < authority_end {
        // A directory that is not the one of this base, which no caller gives.
        return Identifier::written(out, written);
    }
    // SAFETY: over stable storages both layouts fit their texts. The text is a prefix of the base that holds its scheme
    // and its authority, a `/` or nothing, and a suffix of the reference that starts in its path. The first two ends
    // are those of the base, and the last two those of the reference moved with its suffix, so each keeps the
    // characters around it.
    unsafe { joined::<B, R, C>(out, written) }
}

impl<S: Deref<Target = str>, C: Charset, F: Form> Identifier<S, C, F> {
    /// Resolves the identifier as a reference against `base`, after RFC 3986 section 5.2.2, with the merge of section
    /// 5.2.3 and the dot-segment removal of section 5.2.4. Resolution against a full base gives a full identifier, and
    /// fails only past 4 GiB. A full identifier is its own resolution but for its dot segments, which go here too.
    ///
    /// A reference that RFC 8141 accepts as a URN is its own resolution, as written. RFC 3986 section 5.2.2 would
    /// remove the dot segments of its path, but a URN has no path segments (RFC 8141 section 4.3), so
    /// `urn:example:a/../b` would become `urn:/b`, which names something else and is no URN.
    ///
    /// The fragment of the base never survives. A result without an authority whose path would start with `//` gets
    /// `/.` before its path, which denotes the same path and is a fixed point of later resolution.
    ///
    /// ```
    /// use iri_rs::{Iri, IriRef};
    ///
    /// let base = Iri::parse("http://a/b/c/d;p?q").unwrap();
    /// assert_eq!(
    ///     IriRef::parse("../g").unwrap().resolve_against(&base),
    ///     "http://a/b/g"
    /// );
    /// assert_eq!(
    ///     IriRef::parse("//g").unwrap().resolve_against(&base),
    ///     "http://g"
    /// );
    /// assert_eq!(
    ///     IriRef::parse("#s").unwrap().resolve_against(&base),
    ///     "http://a/b/c/d;p?q#s"
    /// );
    /// let urn = IriRef::parse("urn:example:a/../b").unwrap();
    /// assert_eq!(urn.resolve_against(&base), "urn:example:a/../b");
    /// ```
    ///
    /// # Panics
    ///
    /// When the result would be longer than 4 GiB, which `parse` rejects.
    #[must_use]
    pub fn resolve_against<B: Deref<Target = str>>(&self, base: &Identifier<B, C, Full>) -> Identifier<String, C, Full> {
        resolve(base, self, || Directory::of(base.parsed()), Writer::with_room)
    }

    /// [`resolve_against`](Identifier::resolve_against) into `buffer`, which is cleared and reused.
    ///
    /// ```
    /// use iri_rs::{Iri, IriRef};
    ///
    /// let base = Iri::parse("http://a/b/c/d;p?q").unwrap();
    /// let buffer = String::with_capacity(256);
    /// let resolved = IriRef::parse("g")
    ///     .unwrap()
    ///     .resolve_against_into(&base, buffer);
    /// assert_eq!(resolved, "http://a/b/c/g");
    /// assert!(resolved.into_inner().capacity() >= 256);
    /// ```
    ///
    /// # Panics
    ///
    /// When the result would be longer than 4 GiB, which `parse` rejects.
    #[must_use]
    pub fn resolve_against_into<B: Deref<Target = str>>(&self, base: &Identifier<B, C, Full>, buffer: String) -> Identifier<String, C, Full> {
        resolve(base, self, || Directory::of(base.parsed()), |room| Writer::reusing(buffer, room))
    }
}

#[cfg(test)]
mod tests;
