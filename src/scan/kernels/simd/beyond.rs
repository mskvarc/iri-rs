//! What the kernels onward pass besides the literal characters of a class: the class tables of a run, with the bytes
//! beyond ASCII that their lead byte settles, and the contract that the tests and the fuzz targets check.

use crate::scan::class::{CLASS, PATH, QUERY, REG_NAME, SEGMENT, USER_INFO};
#[cfg(any(test, iri_rs_fuzzing))]
use crate::scan::class::{HEX, is};

/// The classes of the runs, which hold escapes, and in an IRI characters beyond ASCII. Each holds every hex digit.
pub(crate) const TEXT: u8 = REG_NAME | USER_INFO | PATH | QUERY | SEGMENT;

/// Whether a run of an IRI passes the byte from `0x80` up without decoding it: a continuation byte, or the lead byte of
/// a character from U+00C0 to U+07FF or from U+0800 to U+D7FF. Every such character is a `ucschar` (RFC 3987 section
/// 2.2). The input is a `str` and a kernel starts on a character boundary, so a continuation byte follows a lead byte
/// that the kernel has passed. The scanner decides the other lead bytes.
const fn settled(byte: u8) -> bool {
    matches!(byte, 0x80..=0xBF | 0xC3..=0xED)
}

/// [`CLASS`] with the classes of [`TEXT`] also on the bytes that [`settled`] names, for the runs of an IRI.
const CLASS_BEYOND: [u8; 256] = {
    let mut table = CLASS;
    let mut byte: u8 = 0x80;
    loop {
        if settled(byte) {
            table[byte as usize] |= TEXT;
        }
        if byte == u8::MAX {
            break table;
        }
        byte += 1;
    }
};

/// The class table of a run: [`CLASS_BEYOND`] in an IRI (`U`), and [`CLASS`] in a URI.
#[inline]
pub(crate) const fn run_classes<const U: bool>() -> &'static [u8; 256] {
    if U { &CLASS_BEYOND } else { &CLASS }
}

/// The table kernel of a run of an IRI (`U`) or of a URI, for the kernels onward on input shorter than one step.
#[inline]
pub(crate) const fn table_run<const K: u8, const U: bool>(bytes: &[u8], start: usize) -> usize {
    let classes = run_classes::<U>();
    let mut at = start;
    while at < bytes.len() && classes[bytes[at] as usize] & K != 0 {
        at += 1;
    }
    at
}

/// The latest stop a kernel onward may return: the table of the run, which in a class of [`TEXT`] also passes every
/// escape whose two hex digits exist.
#[cfg(any(test, iri_rs_fuzzing))]
fn latest_stop<const K: u8, const U: bool>(bytes: &[u8], start: usize) -> usize {
    let mut at = start;
    loop {
        at = table_run::<K, U>(bytes, at);
        if K & TEXT != 0 && at + 2 < bytes.len() && bytes[at] == b'%' && is(bytes[at + 1], HEX) && is(bytes[at + 2], HEX) {
            at += 3;
        } else {
            return at;
        }
    }
}

/// Checks the answer `got` of the kernel onward `name` over `K` from `start` in a run of an IRI (`U`) or of a URI. It
/// is `start`, or it lies up to [`latest_stop`] and holds a `%` or a byte from `0x80` up where it comes before it.
#[cfg(any(test, iri_rs_fuzzing))]
#[track_caller]
pub(crate) fn assert_onward<const K: u8, const U: bool>(bytes: &[u8], start: usize, got: usize, name: &str) {
    if got == start {
        return;
    }
    let latest = latest_stop::<K, U>(bytes, start);
    assert!(
        start < got && got <= latest,
        "{name} over {K:#x} (IRI: {U}) from {start} gave {got}, not within {start}..={latest}, on {bytes:?}"
    );
    assert!(
        got == latest || bytes[got] == b'%' || bytes[got] >= 0x80,
        "{name} over {K:#x} (IRI: {U}) from {start} stopped at {got} before {latest} on a byte that passes, on {bytes:?}"
    );
}
