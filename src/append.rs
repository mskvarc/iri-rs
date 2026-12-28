//! Appends a text to a `String`, and tells in the same pass whether the text may hold a dot segment.
//!
//! The operations that join texts write mostly pieces shorter than 64 bytes. There the call of `memcpy` costs more than
//! the copy, and a search for the dots is a second pass over the same bytes. [`Writer`] and [`append`] copy such a piece
//! in place, 16 bytes per step, and the last step overlaps the one before it. A [`Writer`] has room for the whole text
//! from the start. The functions that append to a `String` reserve what they write.
#![expect(unsafe_code, reason = "writes into the spare capacity of a `String`, at offsets checked against the length")]

use alloc::{string::String, vec::Vec};
use core::{mem::ManuallyDrop, ptr};

use crate::{
    lanes::{Lanes, WIDTH},
    search,
    word::{HIGH, ONES},
};

/// The length above which a copy that watches for nothing calls `memcpy`, whose wider steps win on longer texts. The
/// `memcpy` of common `x86_64` systems wins on every length (measured).
const LONG: usize = if cfg!(target_arch = "aarch64") { 4 * WIDTH } else { 0 };

/// Appends `text` to `out`.
#[inline]
pub(crate) fn append(out: &mut String, text: &str) {
    // SAFETY: the bytes written after the old end are those of `text`, whole, so the buffer stays UTF-8.
    extend(unsafe { out.as_mut_vec() }, text.as_bytes());
}

/// A text whose length is known before it is written, in a buffer that is allocated once and never grows.
///
/// It is a `String` taken apart, so that its fields stay in registers while it is written. A `String` that is passed on
/// or may grow lives in memory, and each step of its way is a load that waits for a store. Where one is dropped before
/// [`finish`](Writer::finish), as by a panic, the buffer is not freed.
///
/// `start` is the buffer of a `Vec<u8>` with the capacity `room`, of which the first `len` bytes are whole texts.
pub(crate) struct Writer {
    /// The start of the buffer.
    start: *mut u8,
    /// The length of the text so far.
    len: usize,
    /// The capacity of the buffer.
    room: usize,
}

impl Writer {
    /// An empty text in the buffer of `bytes`.
    #[inline]
    fn over(bytes: Vec<u8>) -> Writer {
        let mut bytes = ManuallyDrop::new(bytes);
        Writer {
            start: bytes.as_mut_ptr(),
            len: 0,
            room: bytes.capacity(),
        }
    }

    /// An empty text with room for `room` bytes.
    #[inline]
    pub(crate) fn with_room(room: usize) -> Writer {
        Writer::over(Vec::with_capacity(room))
    }

    /// An empty text in the buffer of `buffer`, with room for `room` bytes. A buffer that is too small gives way to a
    /// new one of twice its capacity at least, so that a buffer used again and again is seldom replaced.
    #[inline]
    pub(crate) fn reusing(buffer: String, room: usize) -> Writer {
        if buffer.capacity() < room {
            let twice = buffer.capacity().saturating_mul(2);
            drop(buffer);
            return Writer::with_room(room.max(twice));
        }
        Writer::over(buffer.into_bytes())
    }

    /// The length of the text so far.
    #[inline]
    pub(crate) const fn len(&self) -> usize {
        self.len
    }

    /// Appends `text`. Where `WATCH` is set, it returns whether `text` holds a `/` followed by a `.`. Every dot segment
    /// but one at the start of a path has that `/` before it, so a path without the pair and without a leading `.` has
    /// no dot segment. A segment such as `.well-known` holds the pair too, so where the answer is yes, the caller looks
    /// for a dot segment.
    #[inline]
    pub(crate) fn append<const WATCH: bool>(&mut self, text: &str) -> bool {
        assert!(text.len() <= self.room - self.len, "the room for a text was counted before it");
        // SAFETY: `len` is at most `room`, the capacity of the buffer.
        let to = unsafe { self.start.add(self.len) };
        // SAFETY: the buffer has room for `text` after `len`, by the assertion. The two do not overlap, because nothing
        // else has the buffer.
        let found = unsafe { copy::<WATCH>(text.as_bytes(), to) };
        self.len += text.len();
        found
    }

    /// The text.
    #[inline]
    pub(crate) fn finish(self) -> String {
        // SAFETY: the three are the buffer and the capacity of the `Vec<u8>` that `over` took apart, and a length up to
        // which `append` has written every byte. The bytes are those of whole texts, so they are UTF-8.
        unsafe { String::from_raw_parts(self.start, self.len, self.room) }
    }
}

/// Appends `text` to `out` with its ASCII letters in lowercase.
#[inline]
pub(crate) fn append_lowercase(out: &mut String, text: &str) {
    // SAFETY: the bytes written after the old end are those of `text`, whole, with ASCII letters in place of ASCII
    // letters, so the buffer stays UTF-8.
    let out = unsafe { out.as_mut_vec() };
    let from = text.as_bytes();
    let Some(last) = from.len().checked_sub(WIDTH) else {
        out.extend(from.iter().map(u8::to_ascii_lowercase));
        return;
    };
    out.reserve(from.len());
    let len = out.len();
    let to = out.spare_capacity_mut().as_mut_ptr().cast::<u8>();
    let mut at = 0;
    loop {
        // The last step ends at the end of the text and overlaps the one before it.
        let step = at.min(last);
        // SAFETY: `reserve` made room for the whole text, and `step` is less than its length.
        let to = unsafe { to.add(step) };
        // SAFETY: `step` is at most the length less 16, so there is room for 16 bytes from there.
        unsafe { Lanes::at(from, step).lowercase().write(to) };
        if at >= last {
            break;
        }
        at += WIDTH;
    }
    // SAFETY: the steps wrote every byte of the text after the old end.
    unsafe { out.set_len(len + from.len()) };
}

/// Appends `text` to `out` with its escapes in their normal form after RFC 3986 section 6.2.2: the escapes of
/// `unreserved` characters decoded, and the hex digits of every other escape in uppercase. A `%` that starts no escape,
/// which no valid text holds, stays as it is.
///
/// A step copies 16 bytes and keeps those before the first `%` among them, so the text between two escapes needs no
/// search of its own.
pub(crate) fn append_normal_escapes(out: &mut String, text: &str) {
    // SAFETY: what is written is `text` with ASCII in place of ASCII, whole when this function returns, so the buffer
    // stays UTF-8. Nothing in between panics, because the room for all of it is reserved first.
    let out = unsafe { out.as_mut_vec() };
    out.reserve(text.len());
    let mut rest = text.as_bytes();
    while !rest.is_empty() {
        let escape = if rest.len() >= WIDTH {
            let lanes = Lanes::at(rest, 0);
            let escape = lanes.equal(b'%').places().next();
            let len = out.len();
            let to = out.spare_capacity_mut().as_mut_ptr().cast::<u8>();
            // SAFETY: `reserve` made room for the whole text, and what is written of it so far is no longer than what
            // is read of it, so there is room for the 16 bytes or more that are left.
            unsafe { lanes.write(to) };
            let kept = escape.unwrap_or(WIDTH);
            // SAFETY: the 16 bytes after the old end are written, and `kept` is at most 16.
            unsafe { out.set_len(len + kept) };
            rest = rest.get(kept..).unwrap_or_default();
            escape
        } else {
            let escape = search::find(rest, b'%');
            let (plain, after) = rest.split_at(escape.unwrap_or(rest.len()));
            extend(out, plain);
            rest = after;
            escape
        };
        if escape.is_some() {
            let (byte, after) = split_escape(rest);
            rest = after;
            match byte {
                Some(byte) if is_unreserved(byte) => out.push(byte),
                Some(byte) => {
                    let digit = |value: u8| if value < 10 { b'0' + value } else { b'A' - 10 + value };
                    extend(out, &[b'%', digit(byte >> 4), digit(byte & 0xF)]);
                }
                None => out.push(b'%'),
            }
        }
    }
}

/// The byte of the escape that `bytes`, which start with a `%`, start with, and what follows it. Where they start with
/// no escape, what follows the `%`.
#[inline]
pub(crate) fn split_escape(bytes: &[u8]) -> (Option<u8>, &[u8]) {
    if let [_, high, low, after @ ..] = bytes {
        let (high, low) = (digit(*high), digit(*low));
        if high | low < 16 {
            return (Some(high << 4 | low), after);
        }
    }
    (None, bytes.get(1..).unwrap_or_default())
}

/// The value of `byte` as a hex digit of either case, or 16 and more for another byte.
#[inline]
const fn digit(byte: u8) -> u8 {
    let decimal = byte.wrapping_sub(b'0');
    // The bit 0x20 tells the cases of a letter apart.
    let letter = (byte | 0x20).wrapping_sub(b'a');
    if decimal < 10 {
        decimal
    } else if letter < 6 {
        letter + 10
    } else {
        0xFF
    }
}

/// Whether `byte` is an `unreserved` character of RFC 3986 section 2.3, told by a bit for each byte below 0x80.
#[inline]
pub(crate) const fn is_unreserved(byte: u8) -> bool {
    /// The bits of the 64 bytes from `first` on.
    const fn bits(first: u8) -> u64 {
        let (mut bits, mut offset) = (0, 0);
        while offset < 64 {
            let byte = first + offset;
            if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
                bits |= 1 << offset;
            }
            offset += 1;
        }
        bits
    }
    const LOW: u64 = bits(0);
    const HIGH: u64 = bits(64);

    let word = match byte >> 6 {
        0 => LOW,
        1 => HIGH,
        _ => 0,
    };
    word >> (byte & 63) & 1 != 0
}

/// Appends `from` to `out`.
#[inline]
fn extend(out: &mut Vec<u8>, from: &[u8]) {
    out.reserve(from.len());
    let len = out.len();
    let to = out.spare_capacity_mut().as_mut_ptr().cast::<u8>();
    // SAFETY: `reserve` made the spare capacity at least as long as `from`. The two do not overlap, because `out` is
    // borrowed for writing.
    unsafe { copy::<false>(from, to) };
    // SAFETY: the capacity holds `from` after the old end, and `copy` wrote every byte of it.
    unsafe { out.set_len(len + from.len()) };
}

/// Copies `from` to `to`. Where `WATCH` is set, it returns whether `from` holds a `/` followed by a `.`.
///
/// # Safety
///
/// `to` is writable for as many bytes as `from` has, and the two do not overlap.
#[inline]
unsafe fn copy<const WATCH: bool>(from: &[u8], to: *mut u8) -> bool {
    let len = from.len();
    if !WATCH && len > LONG {
        // SAFETY: the caller guarantees that `to` is writable for the length and does not overlap `from`.
        unsafe { ptr::copy_nonoverlapping(from.as_ptr(), to, len) };
        return false;
    }
    if len >= WIDTH {
        let last = len - WIDTH;
        if WATCH {
            // A step starts at the last byte of the one before it, so every pair of neighbours lies in one step.
            let mut found = Lanes::none();
            let mut at = 0;
            while at < last {
                // SAFETY: `at` is less than `last`, so 16 bytes from there lie in the range the caller guarantees.
                found = found.or(unsafe { step(from, to, at) }.slash_dot());
                at += WIDTH - 1;
            }
            // SAFETY: the 16 bytes from `last` are the last of the range the caller guarantees.
            return found.or(unsafe { step(from, to, last) }.slash_dot()).any();
        }
        // One or two steps from both ends. LLVM would make a call of `memcpy` of a loop.
        if len > 2 * WIDTH {
            // SAFETY: the length is more than 32, so the 16 bytes from 16 lie in the range.
            unsafe { step(from, to, WIDTH) };
            // SAFETY: the length is more than 32, so the 16 bytes from `last - 16` lie in the range.
            unsafe { step(from, to, last - WIDTH) };
        }
        // SAFETY: the length is at least 16, so the 16 bytes from 0 lie in the range.
        unsafe { step(from, to, 0) };
        // SAFETY: the 16 bytes from `last` are the last of the range.
        unsafe { step(from, to, last) };
        return false;
    }
    // Two words that overlap by a byte or more, so every pair of neighbours lies in one of them.
    if let (Some(first), Some(last)) = (from.first_chunk::<8>(), from.last_chunk::<8>()) {
        // SAFETY: the 8 bytes from 0 lie in the range the caller guarantees. The write needs no alignment.
        unsafe { to.cast::<[u8; 8]>().write_unaligned(*first) };
        // SAFETY: the last 8 bytes lie in the range the caller guarantees.
        let end = unsafe { to.add(len - 8) };
        // SAFETY: the 8 bytes from there are the last of the range. The write needs no alignment.
        unsafe { end.cast::<[u8; 8]>().write_unaligned(*last) };
        return WATCH && holds_slash_dot(u64::from_le_bytes(*first)) | holds_slash_dot(u64::from_le_bytes(*last));
    }
    if let (Some(first), Some(last)) = (from.first_chunk::<4>(), from.last_chunk::<4>()) {
        // SAFETY: the 4 bytes from 0 lie in the range the caller guarantees. The write needs no alignment.
        unsafe { to.cast::<[u8; 4]>().write_unaligned(*first) };
        // SAFETY: the last 4 bytes lie in the range the caller guarantees.
        let end = unsafe { to.add(len - 4) };
        // SAFETY: the 4 bytes from there are the last of the range. The write needs no alignment.
        unsafe { end.cast::<[u8; 4]>().write_unaligned(*last) };
        return WATCH && holds_slash_dot(u32::from_le_bytes(*first).into()) | holds_slash_dot(u32::from_le_bytes(*last).into());
    }
    // One to three bytes are the first, the middle and the last, some of them the same.
    let (Some(&first), Some(&middle), Some(&last)) = (from.first(), from.get(len / 2), from.last()) else {
        return false;
    };
    // SAFETY: the length is at least 1, and the caller guarantees the range.
    unsafe { to.write(first) };
    // SAFETY: half the length is less than the length.
    let half = unsafe { to.add(len / 2) };
    // SAFETY: the byte there lies in the range the caller guarantees.
    unsafe { half.write(middle) };
    // SAFETY: the last byte lies in the range the caller guarantees.
    let end = unsafe { to.add(len - 1) };
    // SAFETY: the byte there is the last of the range.
    unsafe { end.write(last) };
    WATCH && ((first == b'/' && middle == b'.') || (middle == b'/' && last == b'.'))
}

/// Copies the 16 bytes from `at` and returns them.
///
/// # Safety
///
/// `to` is writable for `at + 16` bytes.
#[inline]
unsafe fn step(from: &[u8], to: *mut u8, at: usize) -> Lanes {
    let lanes = Lanes::at(from, at);
    // SAFETY: the caller guarantees that `at` lies in the range.
    let to = unsafe { to.add(at) };
    // SAFETY: the caller guarantees that the 16 bytes from there are writable.
    unsafe { lanes.write(to) };
    lanes
}

/// Whether `word`, the little-endian word of 8 bytes, holds a `/` and a `.` after it.
#[inline]
const fn holds_slash_dot(word: u64) -> bool {
    // A `/` is 0 in the first, and a `.` after it is 0 at the same place in the second.
    let either = (word ^ (0x2F * ONES)) | ((word >> 8) ^ (0x2E * ONES));
    either.wrapping_sub(ONES) & !either & HIGH != 0
}

#[cfg(test)]
mod tests;
