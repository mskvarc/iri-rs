//! The dispatcher of the targets without a SIMD kernel: the byte table on a short remainder, and SWAR.

pub(crate) use crate::scan::kernels::scalar::no_onward as onward;
use crate::scan::{
    class::is,
    kernels::{
        Ends,
        scalar::{LONG_FROM, short, swar},
    },
};

/// The class-skip kernel. A stop at the first byte costs one table lookup, the table runs below [`LONG_FROM`] remaining
/// bytes, and SWAR from there.
#[inline]
pub(crate) fn runtime<const K: u8>(bytes: &[u8], start: usize) -> usize {
    match bytes.get(start) {
        Some(&first) if is(first, K) => {}
        Some(_) | None => return start,
    }
    if bytes.len() - start < LONG_FROM {
        short::<K>(bytes, start)
    } else {
        swar::<K>(bytes, start)
    }
}

/// The whole-text scan, which leaves every text to the scanner.
#[inline]
pub(crate) const fn whole<const U: bool>(_bytes: &[u8]) -> Ends {
    Ends::UNSETTLED
}

/// Checks the kernel onward over the class `K` from `start`: it leaves every escape and character beyond ASCII to the
/// scanner. The callers check `runtime` themselves.
#[cfg(any(test, iri_rs_fuzzing))]
#[track_caller]
pub(crate) fn assert_agree<const K: u8>(bytes: &[u8], start: usize) {
    assert_eq!(onward::<K, false>(bytes, start), start, "the kernel onward of a URI");
    assert_eq!(onward::<K, true>(bytes, start), start, "the kernel onward of an IRI");
}

/// Checks that the whole-text scan leaves `text` to the scanner.
#[cfg(any(test, iri_rs_fuzzing))]
#[track_caller]
pub(crate) fn assert_whole_agrees(text: &str) {
    assert_eq!(whole::<false>(text.as_bytes()), Ends::UNSETTLED);
    assert_eq!(whole::<true>(text.as_bytes()), Ends::UNSETTLED);
}
