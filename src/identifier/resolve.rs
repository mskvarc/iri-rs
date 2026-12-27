//! Resolution of a reference against a full base, after RFC 3986 section 5.2: [`Identifier::resolve_against`],
//! [`Identifier::resolve_against_into`], and [`Base`] for many references against one base.
//!
//! The reference is the receiver of the first two, and the preposition says so, because `resolve` alone reads either
//! way: other crates call it on the base. [`Base::resolve`] has the base as its receiver, and the type says so there.

use alloc::string::String;
use core::ops::Deref;

use crate::{
    charset::Charset,
    form::{Form, Full},
    identifier::{
        Identifier,
        dot_segments::{Sink, climb_directory, has_dot_segments, remove, remove_for_resolution, remove_merged},
        rfc8141::is_urn,
    },
    layout::{Layout, Parsed},
    search::{self, same},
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
    /// Whether it has dot segments.
    dots: bool,
}

impl Directory {
    /// The directory of `base`.
    #[inline]
    pub(crate) fn of(base: Parsed<'_>) -> Directory {
        let path = base.path();
        let kept = search::rfind(path.as_bytes(), b'/').map_or(0, |slash| slash + 1);
        let directory = Directory {
            end: base.layout.authority_end() + kept,
            implied: base.layout.has_authority() && path.is_empty(),
            dots: false,
        };
        Directory {
            dots: has_dot_segments(directory.text(base)),
            ..directory
        }
    }

    /// The text of the directory of `base`, which ends with `/` unless it is empty.
    #[inline]
    fn text(self, base: Parsed<'_>) -> &str {
        if self.implied { "/" } else { base.get(base.layout.authority_end()..self.end) }
    }
}

/// A resolution that needs no dot segment removed: `head`, a prefix of the base, then `/` where `slash` says so, then
/// `tail`, a suffix of the reference.
#[derive(Clone, Copy)]
pub(crate) struct Joined<'a> {
    /// The prefix of the base.
    head: &'a str,
    /// Whether a `/` joins the two.
    slash: bool,
    /// The suffix of the reference.
    tail: &'a str,
    /// The layout of the result.
    layout: Layout,
}

impl Joined<'_> {
    /// The length of the result.
    #[inline]
    fn len(&self) -> usize {
        self.head.len() + usize::from(self.slash) + self.tail.len()
    }

    /// Whether the result is `text`, told without writing it.
    #[inline]
    pub(crate) fn spells(&self, text: &str) -> bool {
        let bytes = text.as_bytes();
        let joint = self.head.len() + usize::from(self.slash);
        bytes.len() == self.len()
            && bytes.get(..self.head.len()).is_some_and(|head| same(head, self.head))
            && (!self.slash || bytes.get(self.head.len()) == Some(&b'/'))
            && bytes.get(joint..).is_some_and(|tail| same(tail, self.tail))
    }
}

/// Where a resolution that [`join`] does not cover starts its path, as `join` found it, so that [`write_removing_dots`]
/// does not find it again.
#[derive(Clone, Copy)]
pub(crate) enum Start<'a> {
    /// The path of the reference alone: one with a scheme or an authority, or an absolute path.
    Own,
    /// A relative path after `directory` of the base, which is empty or has dot segments.
    Merged {
        /// The directory of the base.
        directory: &'a str,
    },
    /// A relative path whose leading dot segments are applied: the base up to `head_end`, then `/`, then `rest`, the
    /// reference's path past them, which has dot segments of its own or would need a guard.
    Climbed {
        /// The end of the kept part of the base.
        head_end: usize,
        /// The rest of the reference's path.
        rest: &'a str,
    },
}

/// The resolution of `reference` against `base` when no dot segment needs removing, which most references are: it is
/// then a prefix of the base joined to a suffix of the reference, and its layout follows from the two layouts. Where
/// dot segments go, or the joined path would need a guard, it gives where the path starts instead.
///
/// A reference with a scheme is the whole result, and a URN is that whatever segments its name has. A reference with an
/// authority follows the base's scheme, one with only a query or a fragment follows the base up to its path or query,
/// and one with an absolute path follows the base's authority. A relative path follows the base's `directory`, after
/// [`climb_directory`] has applied its leading `.` and `..` segments to that directory.
#[inline]
pub(crate) fn join<'a>(base: Parsed<'a>, reference: Parsed<'a>, directory: impl FnOnce() -> Directory) -> Result<Joined<'a>, Start<'a>> {
    let layout = reference.layout;
    let reference_path = reference.path();
    if layout.has_scheme() || layout.has_authority() {
        if has_dot_segments(reference_path) && !is_urn(reference) {
            return Err(Start::Own);
        }
        // A reference with a scheme keeps it, and one with an authority takes the base's scheme. Its path cannot start
        // with `//` without an authority, so it needs no guard.
        let head = if layout.has_scheme() { "" } else { base.scheme_part() };
        return Ok(Joined {
            head,
            slash: false,
            tail: reference.text,
            layout: layout.shifted(head.len()),
        });
    }
    if reference_path.is_empty() {
        // The reference is its query and fragment. Without a query it keeps the base's query, and either way the base's
        // fragment goes.
        let (kept, query_start) = if layout.query().is_some() {
            (base.layout.path_end(), base.layout.path_end())
        } else {
            (base.layout.before_fragment(base.text.len()), base.layout.query_end())
        };
        return Ok(Joined {
            head: base.get(..kept),
            slash: false,
            tail: reference.text,
            layout: Layout::new(
                base.layout.scheme_end(),
                base.layout.authority_end(),
                base.layout.path_end(),
                query_start + layout.query_end(),
            ),
        });
    }
    let authority_end = base.layout.authority_end();
    let (head_end, slash, rest) = if reference_path.starts_with('/') {
        (authority_end, false, reference.text)
    } else {
        let directory = directory();
        let text = directory.text(base);
        if text.is_empty() || directory.dots {
            return Err(Start::Merged { directory: text });
        }
        let (kept, rest) = climb_directory(text, reference_path);
        (authority_end + kept, true, reference.get(reference_path.len() - rest.len()..))
    };
    // The layouts of this crate never decrease, so the subtractions saturate only on a layout none of them gives.
    let path_end = layout.path_end().saturating_sub(reference.text.len() - rest.len());
    let rest_path = rest.get(..path_end).unwrap_or_default();
    let unjoined = if slash { Start::Climbed { head_end, rest: rest_path } } else { Start::Own };
    if has_dot_segments(rest_path) {
        return Err(unjoined);
    }
    // Without an authority, a path that starts with `//` would read as one, and needs a guard.
    let path_head = base.get(authority_end..head_end);
    let mut path = path_head.bytes().chain(slash.then_some(b'/')).chain(rest_path.bytes());
    if !base.layout.has_authority() && path.next() == Some(b'/') && path.next() == Some(b'/') {
        return Err(unjoined);
    }
    let path_start = head_end + usize::from(slash);
    let query_len = layout.query_end().saturating_sub(layout.path_end());
    Ok(Joined {
        head: base.get(..head_end),
        slash,
        tail: rest,
        layout: Layout::new(
            base.layout.scheme_end(),
            authority_end,
            path_start + path_end,
            path_start + path_end + query_len,
        ),
    })
}

/// Writes into `out`, which is empty, the resolution of `reference` against `base` that [`join`] does not cover, from
/// the `start` it gave, and returns its layout. The dot segments go as RFC 3986 section 5.2.4 removes them.
pub(crate) fn write_removing_dots(base: Parsed<'_>, reference: Parsed<'_>, start: Start<'_>, out: &mut impl Sink) -> Layout {
    let layout = reference.layout;
    let (scheme_end, authority_end) = if layout.has_scheme() || layout.has_authority() {
        let scheme = if layout.has_scheme() { "" } else { base.scheme_part() };
        out.push_str(scheme);
        out.push_str(reference.get(..layout.authority_end()));
        let authority_end = out.len();
        remove_for_resolution(reference.path(), out);
        (layout.scheme_end() + scheme.len(), authority_end)
    } else {
        let authority_end = base.layout.authority_end();
        match start {
            Start::Own => {
                out.push_str(base.get(..authority_end));
                remove_for_resolution(reference.path(), out);
            }
            Start::Merged { directory } => {
                out.push_str(base.get(..authority_end));
                remove_merged(directory, reference.path(), out);
            }
            Start::Climbed { head_end, rest } => {
                // The kept part of the base directory and the `/` after it are written at once, and the removal never
                // cuts back past the end of the authority.
                out.push_str(base.get(..head_end));
                out.push_str("/");
                remove(rest, out, authority_end);
            }
        }
        (base.layout.scheme_end(), authority_end)
    };
    // Without an authority, a path that starts with `//` would read as one (RFC 3986 section 3.3). `/.` before it
    // denotes the same path and is a fixed point of later resolution.
    if authority_end == scheme_end && out.as_bytes().get(authority_end..).is_some_and(|path| path.starts_with(b"//")) {
        out.insert_str(authority_end, "/.");
    }
    let path_end = out.len();
    out.push_str(reference.get(layout.path_end()..));
    let query_end = path_end + layout.query().map_or(0, |query| query.len() + 1);
    Layout::new(scheme_end, authority_end, path_end, query_end)
}

/// The resolution of `reference` against `base`, whose directory `directory` gives, in the empty buffer that `buffer`
/// gives for a length. The references that [`join`] covers, most of them, take two copies, and [`write_removing_dots`]
/// writes the others.
#[inline]
fn resolve<C: Charset>(
    base: Parsed<'_>,
    reference: Parsed<'_>,
    directory: impl FnOnce() -> Directory,
    buffer: impl FnOnce(usize) -> String,
) -> Identifier<String, C, Full> {
    match join(base, reference, directory) {
        Ok(joined) => {
            let mut out = buffer(joined.len());
            out.push_str(joined.head);
            if joined.slash {
                out.push('/');
            }
            out.push_str(joined.tail);
            Identifier::written(out, joined.layout)
        }
        Err(start) => {
            let mut out = buffer(base.text.len() + reference.text.len());
            let layout = write_removing_dots(base, reference, start, &mut out);
            Identifier::written(out, layout)
        }
    }
}

/// The buffer of a `resolve_against_into`: `buffer`, cleared, with room for the length asked for.
fn reuse(buffer: String) -> impl FnOnce(usize) -> String {
    move |len| {
        let mut out = buffer;
        out.clear();
        out.reserve(len);
        out
    }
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
        resolve(base, self.parsed(), || Directory::of(base), String::with_capacity)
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
        resolve(base, self.parsed(), || Directory::of(base), reuse(buffer))
    }
}

#[cfg(test)]
mod tests;
