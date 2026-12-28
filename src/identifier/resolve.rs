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

/// The resolution of `reference` against `base`, whose directory `directory` gives, in the empty buffer that `buffer`
/// gives for a length.
///
/// The result is a prefix of the base and then the reference, which is written as it is while the copy watches for dot
/// segments. Where it saw one, [`without_dots`] removes them from what is written. A reference without a path, as a
/// fragment is, keeps the path of the base as it is.
#[inline]
fn resolve<C: Charset>(
    base: Parsed<'_>,
    reference: Parsed<'_>,
    directory: impl FnOnce() -> Directory,
    buffer: impl FnOnce(usize) -> Writer,
) -> Identifier<String, C, Full> {
    let layout = reference.layout;
    let text = reference.text;
    if layout.path_end() == 0 {
        let kept = if layout.query_end() > 0 {
            base.layout.path_end()
        } else {
            base.layout.query_end()
        };
        let head = base.get(..kept);
        let mut out = buffer(head.len() + text.len());
        out.append::<false>(head);
        out.append::<false>(text);
        return Identifier::written(out.finish(), base.layout.followed_by(layout, head.len()));
    }
    let kept = if layout.has_scheme() {
        0
    } else if layout.has_authority() {
        base.layout.scheme_end()
    } else if text.starts_with('/') {
        base.layout.authority_end()
    } else {
        return merge(base, reference, directory(), buffer);
    };
    let head = base.get(..kept);
    let mut out = buffer(head.len() + text.len());
    out.append::<false>(head);
    let watched = out.append::<true>(text);
    let written = base.layout.followed_by(layout, head.len());
    // A path after a scheme alone can start with a dot segment, which has no `/` before it.
    if watched || text.as_bytes().get(layout.authority_end()) == Some(&b'.') {
        return without_dots(reference, out.finish(), written, reference.path());
    }
    Identifier::written(out.finish(), written)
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
    // What comes before `start` holds the scheme and the authority, whose ends are right where it fits. Where it does not,
    // the authority alone is too long, and no dot segment removes that.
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
fn merge<C: Charset>(base: Parsed<'_>, reference: Parsed<'_>, directory: Directory, buffer: impl FnOnce(usize) -> Writer) -> Identifier<String, C, Full> {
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
    Identifier::written(out, written)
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
        let base = base.parsed();
        resolve(base, self.parsed(), || Directory::of(base), Writer::with_room)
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
        let base = base.parsed();
        resolve(base, self.parsed(), || Directory::of(base), |room| Writer::reusing(buffer, room))
    }
}

#[cfg(test)]
mod tests;
