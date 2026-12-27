//! Decoding of one UTF-8 character at an offset, in constant evaluation too.
//!
//! The scanner reads the bytes of a `&str`, so every offset it decodes at starts a character and the encoding is valid.
//! The functions stay total on any bytes, so that no input can make them index out of bounds.

/// The byte at `at`, or 0 past the end.
#[inline]
const fn byte(bytes: &[u8], at: usize) -> u32 {
    if at < bytes.len() { bytes[at] as u32 } else { 0 }
}

/// The length of the character whose lead byte is `lead`, 1 for a byte that leads no sequence.
#[inline]
pub(crate) const fn width(lead: u8) -> usize {
    match lead {
        0xC0..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xF7 => 4,
        _ => 1,
    }
}

/// The code point of the character at `at` and its length in bytes.
#[inline]
pub(crate) const fn decode(bytes: &[u8], at: usize) -> (u32, usize) {
    let lead = if at < bytes.len() { bytes[at] } else { 0 };
    let first = lead as u32;
    match width(lead) {
        2 => (((first & 0x1F) << 6) | (byte(bytes, at + 1) & 0x3F), 2),
        3 => (((first & 0x0F) << 12) | ((byte(bytes, at + 1) & 0x3F) << 6) | (byte(bytes, at + 2) & 0x3F), 3),
        4 => (
            ((first & 0x07) << 18) | ((byte(bytes, at + 1) & 0x3F) << 12) | ((byte(bytes, at + 2) & 0x3F) << 6) | (byte(bytes, at + 3) & 0x3F),
            4,
        ),
        _ => (first, 1),
    }
}

/// The character at `at`, or U+FFFD where the bytes encode none.
#[inline]
pub(crate) const fn char_at(bytes: &[u8], at: usize) -> char {
    match char::from_u32(decode(bytes, at).0) {
        Some(character) => character,
        None => char::REPLACEMENT_CHARACTER,
    }
}
