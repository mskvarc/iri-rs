//! Where the components of an identifier are: [`Layout`], four `u32` offsets into its text, and [`Parsed`], the text
//! with its layout, which every operation reads.
//!
//! All slicing of an identifier's text goes through the ranges here. Every boundary is the offset of an ASCII delimiter
//! or of an end of the text. [`Parsed`] tests the bounds of each slice, by `str::get` or by [`part`] and [`start`], so
//! no layout, even a wrong one, can make an accessor panic or read outside the text. [`Fitting`] is the proof that a
//! layout fits its text, and tests nothing more.

use core::ops::Range;
#[cfg(any(feature = "alloc", test))]
use core::slice::SliceIndex;

/// The length of the longest text that a layout describes: what its `u32` offsets reach, or `isize::MAX` bytes, the
/// length of the longest allocation, where that is less, as on a 32-bit target.
const LONGEST: usize = if usize::BITS > u32::BITS { u32::MAX as usize } else { usize::MAX >> 1 };

/// Whether a text of `len` bytes exists and fits the `u32` offsets of a layout.
#[inline]
pub(crate) const fn fits(len: usize) -> bool {
    len <= LONGEST
}

/// The sum of `lengths`, saturated. A saturated sum never [`fits`], so a caller that checks the sum catches the
/// overflow that several long texts give on a 32-bit target.
#[cfg(feature = "alloc")]
#[inline]
pub(crate) fn total<const N: usize>(lengths: [usize; N]) -> usize {
    lengths.into_iter().fold(0, usize::saturating_add)
}

/// Panics unless a text of `len` bytes fits the `u32` offsets of a layout. `parse` rejects a longer text, and every
/// operation that can write a text longer than its input calls this before the result exists or the input changes, so
/// none of them gives an identifier a saturated end.
#[cfg(feature = "alloc")]
#[inline]
pub(crate) const fn check(len: usize) {
    assert!(fits(len), "an identifier longer than 4 GiB has no layout");
}

/// The low 32 bits of `value`, which are `value` where it [`fits`].
#[cfg(not(target_pointer_width = "16"))]
#[inline]
const fn low(value: usize) -> u32 {
    let bytes = value.to_le_bytes();
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

/// `value` as a `u32`, which always fits.
#[cfg(target_pointer_width = "16")]
#[inline]
const fn low(value: usize) -> u32 {
    value as u32
}

/// `value` as a `u32` offset, saturated at `u32::MAX`. The operations that write a longer text call `check` before they
/// return, so only `parse_unchecked` of a text past 4 GiB keeps a saturated end, and what that identifier gives is
/// unspecified.
#[inline]
const fn offset(value: usize) -> u32 {
    if fits(value) { low(value) } else { u32::MAX }
}

/// The index of the end of the scheme in [`Layout`].
const SCHEME: usize = 0;
/// The index of the end of the authority in [`Layout`].
const AUTHORITY: usize = 1;
/// The index of the end of the path in [`Layout`].
const PATH: usize = 2;
/// The index of the end of the query in [`Layout`].
const QUERY: usize = 3;

/// The component boundaries of an identifier's text.
///
/// - `scheme_end` is one past the `:` of the scheme, or 0 without a scheme.
/// - `authority_end` is the end of the authority, or `scheme_end` without an authority. An authority starts with the
///   `//` at `scheme_end`, so it exists exactly when `authority_end > scheme_end`.
/// - `path_end` is the end of the path.
/// - `query_end` is the end of the query, or `path_end` without a query.
/// - A fragment exists when `query_end` is less than the length of the text, and follows the `#` at `query_end`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Layout {
    /// The four ends, at [`SCHEME`], [`AUTHORITY`], [`PATH`] and [`QUERY`]. They sit in an array because four fields
    /// that all end in `_end` break clippy's `struct_field_names`.
    ends: [u32; 4],
}

impl Layout {
    /// The layout of these boundaries, each saturated at `u32::MAX`.
    #[inline]
    pub(crate) const fn new(scheme_end: usize, authority_end: usize, path_end: usize, query_end: usize) -> Layout {
        Layout {
            ends: [offset(scheme_end), offset(authority_end), offset(path_end), offset(query_end)],
        }
    }

    /// The layout of these boundaries in a text whose length the caller has checked with [`fits`], so none needs the
    /// saturation of [`new`](Layout::new). The scanner takes it, where the four saturations cost 18 instructions per
    /// `parse` on `x86_64` (measured).
    #[inline]
    pub(crate) const fn fitted(scheme_end: usize, authority_end: usize, path_end: usize, query_end: usize) -> Layout {
        debug_assert!(
            fits(scheme_end) && fits(authority_end) && fits(path_end) && fits(query_end),
            "the caller checks the length of the text"
        );
        Layout {
            ends: [low(scheme_end), low(authority_end), low(path_end), low(query_end)],
        }
    }

    /// The layout of the first `kept` bytes of a text with this layout followed by a reference with the layout `rest`,
    /// where `kept` is 0 or one of the four ends here, and the reference has no component that lies before it.
    ///
    /// A component of the reference ends `kept` bytes later than in the reference. One that the reference lacks ends at
    /// 0 there, and here at its end in the kept part, or at `kept` where that comes first. The sums wrap only where the
    /// text is longer than a layout describes, which [`check`] stops.
    #[cfg(feature = "alloc")]
    #[inline]
    pub(crate) const fn followed_by(&self, rest: Layout, kept: usize) -> Layout {
        const fn moved(own: u32, kept: u32, rest: u32) -> u32 {
            (if own < kept { own } else { kept }).wrapping_add(rest)
        }

        let kept = low(kept);
        let ([scheme, authority, path, query], [rest_scheme, rest_authority, rest_path, rest_query]) = (self.ends, rest.ends);
        Layout {
            ends: [
                moved(scheme, kept, rest_scheme),
                moved(authority, kept, rest_authority),
                moved(path, kept, rest_path),
                moved(query, kept, rest_query),
            ],
        }
    }

    /// The layout of a text that starts with the scheme and the authority of a text with this layout, and has from
    /// `start` on what a reference with the layout `rest` has from `dropped` on. That place lies in the path of the
    /// reference, which has no scheme and no authority.
    ///
    /// The sums wrap as those of [`followed_by`](Layout::followed_by) do, and also where more is dropped than comes
    /// before `start`. There the end that is added wraps them back.
    #[cfg(feature = "alloc")]
    #[inline]
    pub(crate) const fn merged_with(&self, rest: Layout, start: usize, dropped: usize) -> Layout {
        let moved = low(start.wrapping_sub(dropped));
        let ([scheme, authority, ..], [.., path, query]) = (self.ends, rest.ends);
        Layout {
            ends: [scheme, authority, moved.wrapping_add(path), moved.wrapping_add(query)],
        }
    }

    /// Whether the layout fits `text`: its ends are in order and inside the text, no end and no start of a component
    /// but the fragment splits a character, and the delimiters that the ranges leave out are there. The scan of a text
    /// gives such a layout, and so do the operations.
    #[inline]
    pub(crate) fn fits_text(&self, text: &str) -> bool {
        let [scheme_end, authority_end, path_end, query_end] = self.ends.map(|end| end as usize);
        // A character starts after each ASCII byte.
        let is_ascii = |at: usize| text.as_bytes().get(at).is_some_and(u8::is_ascii);
        scheme_end <= authority_end
            && authority_end <= path_end
            && path_end <= query_end
            && is_boundary(text, query_end)
            && (path_end == query_end || is_ascii(path_end))
            && (scheme_end == 0 || is_ascii(scheme_end - 1))
            && (scheme_end == authority_end
                || scheme_end + 2 <= authority_end && is_ascii(scheme_end) && is_ascii(scheme_end + 1) && is_boundary(text, authority_end))
    }

    /// The layout itself where it fits `text`, and otherwise one that does: a path alone, or nothing in a text past 4
    /// GiB, whose length no end reaches. No operation gives a layout that does not fit.
    #[inline]
    pub(crate) fn fitted_to(self, text: &str) -> Layout {
        if self.fits_text(text) {
            return self;
        }
        let end = if fits(text.len()) { text.len() } else { 0 };
        Layout::new(0, 0, end, end)
    }

    /// One past the `:` of the scheme, or 0 without a scheme.
    #[inline]
    pub(crate) const fn scheme_end(&self) -> usize {
        self.ends[SCHEME] as usize
    }

    /// The end of the authority, or [`scheme_end`](Layout::scheme_end) without an authority.
    #[inline]
    pub(crate) const fn authority_end(&self) -> usize {
        self.ends[AUTHORITY] as usize
    }

    /// The end of the path.
    #[inline]
    pub(crate) const fn path_end(&self) -> usize {
        self.ends[PATH] as usize
    }

    /// The end of the query, or [`path_end`](Layout::path_end) without a query.
    #[inline]
    pub(crate) const fn query_end(&self) -> usize {
        self.ends[QUERY] as usize
    }

    /// Whether there is a scheme.
    #[inline]
    pub(crate) const fn has_scheme(&self) -> bool {
        self.ends[SCHEME] > 0
    }

    /// Whether there is an authority.
    #[inline]
    pub(crate) const fn has_authority(&self) -> bool {
        self.ends[AUTHORITY] > self.ends[SCHEME]
    }

    /// The scheme, without its `:`.
    #[inline]
    pub(crate) const fn scheme(&self) -> Option<Range<usize>> {
        if self.has_scheme() { Some(0..self.scheme_end() - 1) } else { None }
    }

    /// The authority, without its `//`.
    #[inline]
    pub(crate) const fn authority(&self) -> Option<Range<usize>> {
        if self.has_authority() {
            // The saturated ends of an unchecked text past 4 GiB may be out of order, which `part` takes as empty.
            Some(self.scheme_end() + 2..self.authority_end())
        } else {
            None
        }
    }

    /// The path.
    #[inline]
    pub(crate) const fn path(&self) -> Range<usize> {
        self.authority_end()..self.path_end()
    }

    /// The query, without its `?`.
    #[inline]
    pub(crate) const fn query(&self) -> Option<Range<usize>> {
        if self.ends[QUERY] > self.ends[PATH] {
            Some(self.path_end() + 1..self.query_end())
        } else {
            None
        }
    }
}

/// Whether a character of `text` starts at `at`, or the text ends there. `str::is_char_boundary` tests for 0 first,
/// which costs two instructions for each end of each component and which no component but the first needs.
#[inline]
fn is_boundary(text: &str, at: usize) -> bool {
    match text.as_bytes().get(at) {
        // The continuation bytes are `0x80` to `0xBF`.
        Some(byte) => byte.cast_signed() >= -0x40,
        None => at == text.len(),
    }
}

/// The part of `text` at `range`, or the empty string where the range does not fit, as `str::get` tells.
#[inline]
pub(crate) fn part(text: &str, range: Range<usize>) -> &str {
    if range.start > range.end || !is_boundary(text, range.end) || !is_boundary(text, range.start) {
        return "";
    }
    // SAFETY: the start is at most the end, and both lie on boundaries of characters, the end at most at the end of the
    // text.
    #[expect(unsafe_code, reason = "the bounds were tested just now, and `str::get` tests them with more instructions")]
    unsafe {
        text.get_unchecked(range)
    }
}

/// The first `end` bytes of `text`, or the empty string where a character crosses that end or the text is shorter.
#[inline]
pub(crate) fn start(text: &str, end: usize) -> &str {
    if !is_boundary(text, end) {
        return "";
    }
    // SAFETY: the end lies on a boundary of a character, at most at the end of the text.
    #[expect(unsafe_code, reason = "the bound was tested just now, and `str::get` tests it with more instructions")]
    unsafe {
        text.get_unchecked(..end)
    }
}

/// The text of an identifier with its layout, apart from its storage, charset and form: what the operations read.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Parsed<'a> {
    /// The text as written.
    pub(crate) text: &'a str,
    /// Where its components end.
    pub(crate) layout: Layout,
}

impl<'a> Parsed<'a> {
    /// The part of the text at `range`, or the empty string where the range does not fit, which no layout of this crate
    /// gives.
    #[cfg(any(feature = "alloc", test))]
    #[inline]
    pub(crate) fn get(self, range: impl SliceIndex<str, Output = str>) -> &'a str {
        self.text.get(range).unwrap_or_default()
    }

    /// The scheme, without its `:`.
    #[inline]
    pub(crate) fn scheme(self) -> Option<&'a str> {
        self.layout.scheme().map(|range| start(self.text, range.end))
    }

    /// The authority, without its `//`.
    #[inline]
    pub(crate) fn authority(self) -> Option<&'a str> {
        self.layout.authority().map(|range| part(self.text, range))
    }

    /// The path.
    #[inline]
    pub(crate) fn path(self) -> &'a str {
        part(self.text, self.layout.path())
    }

    /// The query, without its `?`.
    #[inline]
    pub(crate) fn query(self) -> Option<&'a str> {
        self.layout.query().map(|range| part(self.text, range))
    }

    /// The fragment, without its `#`. It runs to the end, so its slice needs one boundary test, not two.
    #[inline]
    pub(crate) fn fragment(self) -> Option<&'a str> {
        let hash = self.layout.query_end();
        (hash < self.text.len()).then(|| part(self.text, hash + 1..self.text.len()))
    }

    /// The scheme with its `:`, or the empty text.
    #[cfg(feature = "alloc")]
    #[inline]
    pub(crate) fn scheme_part(self) -> &'a str {
        self.get(..self.layout.scheme_end())
    }

    /// The authority with its `//`, or the empty text.
    #[cfg(feature = "alloc")]
    #[inline]
    pub(crate) fn authority_part(self) -> &'a str {
        self.get(self.layout.scheme_end()..self.layout.authority_end())
    }
}

/// A text and a layout that [`fits`](Layout::fits_text) it, from which the components are taken without a test. Only
/// [`new`](Fitting::new) makes one.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Fitting<'a> {
    /// The text as written.
    text: &'a str,
    /// Where its components end.
    layout: Layout,
}

impl<'a> Fitting<'a> {
    /// `text` with its layout.
    ///
    /// # Safety
    ///
    /// `layout` fits `text`, as [`Layout::fits_text`] tells.
    #[inline]
    #[expect(unsafe_code, reason = "a promise of the caller that the slices rely on")]
    pub(crate) unsafe fn new(text: &'a str, layout: Layout) -> Fitting<'a> {
        debug_assert!(layout.fits_text(text), "the caller gives a layout that fits the text");
        Fitting { text, layout }
    }

    /// The part of the text at `range`.
    ///
    /// # Safety
    ///
    /// `range` is that of the scheme, the authority, the path or the query of the layout.
    #[inline]
    #[expect(unsafe_code, reason = "a slice at the ends of a layout that fits the text")]
    unsafe fn slice(self, range: Range<usize>) -> &'a str {
        // SAFETY: the layout fits the text, so the ends of these components are in order, inside the text and between
        // characters.
        unsafe { self.text.get_unchecked(range) }
    }

    /// The scheme, without its `:`.
    #[inline]
    #[expect(unsafe_code, reason = "a slice at the ends of a layout that fits the text")]
    pub(crate) fn scheme(self) -> Option<&'a str> {
        // SAFETY: this is the range of the scheme.
        self.layout.scheme().map(|range| unsafe { self.slice(range) })
    }

    /// The scheme, without its `:`, or the empty text where there is none.
    #[inline]
    #[expect(unsafe_code, reason = "a slice at the ends of a layout that fits the text")]
    pub(crate) fn scheme_or_empty(self) -> &'a str {
        // SAFETY: this is the range of the scheme, or an empty one at the start of the text.
        unsafe { self.slice(0..self.layout.scheme_end().saturating_sub(1)) }
    }

    /// The authority, without its `//`.
    #[inline]
    #[expect(unsafe_code, reason = "a slice at the ends of a layout that fits the text")]
    pub(crate) fn authority(self) -> Option<&'a str> {
        // SAFETY: this is the range of the authority.
        self.layout.authority().map(|range| unsafe { self.slice(range) })
    }

    /// The path.
    #[inline]
    #[expect(unsafe_code, reason = "a slice at the ends of a layout that fits the text")]
    pub(crate) fn path(self) -> &'a str {
        // SAFETY: this is the range of the path.
        unsafe { self.slice(self.layout.path()) }
    }

    /// The query, without its `?`.
    #[inline]
    #[expect(unsafe_code, reason = "a slice at the ends of a layout that fits the text")]
    pub(crate) fn query(self) -> Option<&'a str> {
        // SAFETY: this is the range of the query.
        self.layout.query().map(|range| unsafe { self.slice(range) })
    }

    /// The fragment, without its `#`. Its start is tested, because the layout of an unchecked text past 4 GiB cannot
    /// name it.
    #[inline]
    pub(crate) fn fragment(self) -> Option<&'a str> {
        let hash = self.layout.query_end();
        (hash < self.text.len()).then(|| self.text.get(hash + 1..).unwrap_or_default())
    }
}

#[cfg(test)]
mod tests;
