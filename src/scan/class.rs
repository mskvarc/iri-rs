//! The character classes of RFC 3986 section 3 and RFC 3987 section 2.2: one bit per class in one byte table, and the
//! ranges of `ucschar` and `iprivate` beyond ASCII. The classes of the components are the sets of pct.
//!
//! Every class holds ASCII bytes only, so a byte from `0x80` up stops every skip kernel and the scanner decides it.

use pct::rfc3986;

/// `ALPHA / DIGIT / "+" / "-" / "."`, the characters of a scheme after its first (RFC 3986 section 3.1).
pub(crate) const SCHEME: u8 = 1;
/// `unreserved / sub-delims`, the literal characters of a `reg-name` (RFC 3986 section 3.2.2).
pub(crate) const REG_NAME: u8 = 1 << 1;
/// `unreserved / sub-delims / ":"`, the literal characters of a `userinfo` and of an `IPvFuture` address.
pub(crate) const USER_INFO: u8 = 1 << 2;
/// `pchar / "/"`, the literal characters of a path (RFC 3986 section 3.3).
pub(crate) const PATH: u8 = 1 << 3;
/// `pchar / "/" / "?"`, the literal characters of a query and of a fragment (RFC 3986 sections 3.4 and 3.5).
pub(crate) const QUERY: u8 = 1 << 4;
/// `pchar`, the literal characters of one path segment.
pub(crate) const SEGMENT: u8 = 1 << 5;
/// `HEXDIG`.
pub(crate) const HEX: u8 = 1 << 6;
/// `DIGIT`.
pub(crate) const DIGIT: u8 = 1 << 7;

/// The classes that `byte`, an ASCII byte, belongs to.
const fn classes(byte: u8) -> u8 {
    let mut bits = 0;
    if byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'-' | b'.') {
        bits |= SCHEME;
    }
    if rfc3986::REG_NAME.contains(byte) {
        bits |= REG_NAME;
    }
    if rfc3986::USERINFO.contains(byte) {
        bits |= USER_INFO;
    }
    if rfc3986::PATH.contains(byte) {
        bits |= PATH;
    }
    if rfc3986::QUERY.contains(byte) {
        bits |= QUERY;
    }
    if rfc3986::SEGMENT.contains(byte) {
        bits |= SEGMENT;
    }
    if byte.is_ascii_hexdigit() {
        bits |= HEX;
    }
    if byte.is_ascii_digit() {
        bits |= DIGIT;
    }
    bits
}

/// The classes of every byte, one bit per class.
pub(crate) const CLASS: [u8; 256] = {
    let mut table = [0; 256];
    let mut byte: u8 = 0;
    while byte < 128 {
        table[byte as usize] = classes(byte);
        byte += 1;
    }
    table
};

/// Whether `byte` is in `class`.
#[inline]
pub(crate) const fn is(byte: u8, class: u8) -> bool {
    CLASS[byte as usize] & class != 0
}

/// Whether the code point `code` is `ucschar` (RFC 3987 section 2.2): beyond ASCII and outside the C1 controls, the
/// surrogates, the private use areas and the noncharacters.
#[inline]
pub(crate) const fn is_ucschar(code: u32) -> bool {
    match code {
        0xA0..=0xD7FF | 0xF900..=0xFDCF | 0xFDF0..=0xFFEF => true,
        0x1_0000..=0xD_FFFF | 0xE_1000..=0xE_FFFF => code & 0xFFFF <= 0xFFFD,
        _ => false,
    }
}

/// Whether the code point `code` is `iprivate` (RFC 3987 section 2.2), which only a query may hold.
#[inline]
pub(crate) const fn is_iprivate(code: u32) -> bool {
    matches!(code, 0xE000..=0xF8FF | 0xF_0000..=0xF_FFFD | 0x10_0000..=0x10_FFFD)
}

#[cfg(test)]
mod tests;
