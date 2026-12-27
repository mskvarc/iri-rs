//! [`Path`], the path of an identifier, its [`Segments`], and one [`Segment`].

#[cfg(feature = "alloc")]
use alloc::borrow::Cow;
use core::{fmt, iter::FusedIterator, marker::PhantomData};

#[cfg(feature = "alloc")]
use pct::{Encoder, rfc3986, rfc3987};

use crate::{
    charset::{Ascii, Charset, Marker, Unicode},
    component::{
        Decode,
        encoded::{encoded, whole},
    },
    error::{Component, SyntaxError},
    scan::class::{PATH, SEGMENT},
    search,
};

encoded! {
    /// The path of an identifier: `*( ipchar / "/" )` (RFC 3987 section 2.2), `*( pchar / "/" )` in a URI (RFC 3986
    /// section 3.3). Every identifier has a path, which may be empty.
    ///
    /// A path parsed on its own may start with `//` or hold a `:` in its first segment. Where an identifier would read
    /// such a path as something else, `compose` and the setters write a prefix before it that keeps it a path.
    Path, class = PATH, component = Path, sets = (PATH, IPATH),
    example = "assert_eq!(iri_rs::component::Path::<iri_rs::charset::Unicode>::parse(\"/a/b\").unwrap().segments().count(), 2);",
    keeps = "It keeps `/`. Where a segment may hold a `/` of its own, encode each with [`Segment::encode`] and join them."
}

encoded! {
    /// One segment of a path, without `/`: `*ipchar` (RFC 3987 section 2.2), `*pchar` in a URI (RFC 3986 section 3.3).
    Segment, class = SEGMENT, component = Path, sets = (SEGMENT, ISEGMENT),
    example = "assert!(iri_rs::component::Segment::<iri_rs::charset::Unicode>::parse(\"a/b\").is_err());",
    keeps = "It escapes `/`. It keeps `.` and `..`, which resolution and normalisation read as dot segments. No escape changes that, because `%2E` and `.` are equivalent."
}

impl<'a, C: Charset> Path<'a, C> {
    /// Whether the path is empty.
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.as_str().is_empty()
    }

    /// Whether the path starts with `/`.
    #[inline]
    #[must_use]
    pub fn is_absolute(&self) -> bool {
        self.as_str().starts_with('/')
    }

    /// The segments: the path without one leading `/`, split at every `/`. The empty path has none, and `/` has one
    /// empty segment, so the two differ.
    ///
    /// ```
    /// use iri_rs::Iri;
    ///
    /// let iri = Iri::parse("http://a/b/c/").unwrap();
    /// let segments: Vec<&str> = iri
    ///     .path()
    ///     .segments()
    ///     .map(|segment| segment.as_str())
    ///     .collect();
    /// assert_eq!(segments, ["b", "c", ""]);
    /// assert_eq!(
    ///     Iri::parse("http://a/").unwrap().path().segments().count(),
    ///     1
    /// );
    /// assert_eq!(Iri::parse("http://a").unwrap().path().segments().count(), 0);
    /// ```
    #[inline]
    #[must_use]
    pub fn segments(&self) -> Segments<'a, C> {
        let text = self.as_str();
        Segments {
            rest: text.strip_prefix('/').unwrap_or(text),
            done: text.is_empty(),
            marker: PhantomData,
        }
    }
}

/// The empty path, which every identifier may have.
///
/// ```
/// use iri_rs::component::Path;
///
/// let path: Path = Path::default();
/// assert!(path.is_empty());
/// ```
impl<'a, C: Charset> Default for Path<'a, C> {
    #[inline]
    fn default() -> Path<'a, C> {
        Path::new("")
    }
}

/// The segments of a [`Path`], from [`Path::segments`], from either end.
#[derive(Clone)]
pub struct Segments<'a, C: Charset = Unicode> {
    /// The segments not yet given, joined by `/`.
    rest: &'a str,
    /// Whether every segment has been given.
    done: bool,
    /// The charset, which holds no value.
    marker: Marker<C>,
}

impl<'a, C: Charset> Iterator for Segments<'a, C> {
    type Item = Segment<'a, C>;

    fn next(&mut self) -> Option<Segment<'a, C>> {
        if self.done {
            return None;
        }
        let segment = if let Some(slash) = search::find(self.rest.as_bytes(), b'/') {
            let segment = self.rest.get(..slash).unwrap_or_default();
            self.rest = self.rest.get(slash + 1..).unwrap_or_default();
            segment
        } else {
            self.done = true;
            self.rest
        };
        Some(Segment::new(segment))
    }
}

impl<'a, C: Charset> DoubleEndedIterator for Segments<'a, C> {
    fn next_back(&mut self) -> Option<Segment<'a, C>> {
        if self.done {
            return None;
        }
        let segment = if let Some(slash) = search::rfind(self.rest.as_bytes(), b'/') {
            let segment = self.rest.get(slash + 1..).unwrap_or_default();
            self.rest = self.rest.get(..slash).unwrap_or_default();
            segment
        } else {
            self.done = true;
            self.rest
        };
        Some(Segment::new(segment))
    }
}

impl<C: Charset> FusedIterator for Segments<'_, C> {}

// By hand, because a derive would show the iterator's fields rather than what is left of the path.
impl<C: Charset> fmt::Debug for Segments<'_, C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Segments").field("rest", &self.rest).field("done", &self.done).finish()
    }
}

#[cfg(test)]
mod tests;
