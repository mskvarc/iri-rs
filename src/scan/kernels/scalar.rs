//! The scalar kernels: the byte table, in its three shapes, and SWAR. All but [`short`] run in constant evaluation too,
//! where they serve the const scanner. Their contract is that of [`kernels`](crate::scan::kernels).
#![expect(clippy::indexing_slicing, reason = "`get` is not `const`, and each index is below a length checked before it")]

use crate::{
    scan::class::{CLASS, is},
    word::{HIGH, ONES, word},
};

/// The remaining length from which the run-time scanner leaves the table for SWAR, or for a SIMD kernel where the
/// target has one. Below it the table is faster, because its first stop ends the scan.
pub(crate) const LONG_FROM: usize = 16;

/// One table lookup per byte.
#[inline]
pub(crate) const fn table<const K: u8>(bytes: &[u8], start: usize) -> usize {
    let mut at = start;
    while at < bytes.len() && CLASS[bytes[at] as usize] & K != 0 {
        at += 1;
    }
    at
}

/// The table kernel, which stops after `limit` bytes: the index of the first byte from `start` that is not in `K`, or
/// `start + limit`, or the length.
#[inline]
pub(crate) const fn table_within<const K: u8>(bytes: &[u8], start: usize, limit: usize) -> usize {
    let end = if bytes.len().saturating_sub(start) < limit {
        bytes.len()
    } else {
        start + limit
    };
    let mut at = start;
    while at < end && is(bytes[at], K) {
        at += 1;
    }
    at
}

/// The kernel onward in constant evaluation, and in the run-time scanner where no SIMD kernel exists: `start`, so that
/// the scanner settles what stands there.
#[inline]
pub(crate) const fn no_onward<const K: u8, const U: bool>(_bytes: &[u8], start: usize) -> usize {
    start
}

/// The most byte ranges outside a class.
const MAX_RANGES: usize = 24;

/// The inclusive ranges of the bytes outside a class.
pub(crate) struct StopRanges {
    /// The first byte of each range.
    pub(crate) low: [u8; MAX_RANGES],
    /// The last byte of each range.
    pub(crate) high: [u8; MAX_RANGES],
    /// How many ranges there are.
    pub(crate) count: usize,
}

/// The ranges of the bytes from 0 to `last` outside `class`.
pub(crate) const fn stop_ranges(class: u8, last: u8) -> StopRanges {
    let mut ranges = StopRanges {
        low: [0; MAX_RANGES],
        high: [0; MAX_RANGES],
        count: 0,
    };
    let mut byte: u8 = 0;
    loop {
        if CLASS[byte as usize] & class == 0 {
            let first = byte;
            while byte < last && CLASS[(byte + 1) as usize] & class == 0 {
                byte += 1;
            }
            ranges.low[ranges.count] = first;
            ranges.high[ranges.count] = byte;
            ranges.count += 1;
        }
        if byte == last {
            return ranges;
        }
        byte += 1;
    }
}

/// The ASCII stop ranges of the class `K`, computed once per class.
struct Stops<const K: u8>;

impl<const K: u8> Stops<K> {
    /// The ranges of ASCII bytes outside `K`.
    const RANGES: StopRanges = stop_ranges(K, 0x7F);
}

/// Bit 7 of each byte of the result is set where that byte of `low7`, which is below `0x80`, is at least `bound`, which
/// is at most `0x80`. No byte can carry into the next.
#[inline]
const fn at_least(low7: u64, bound: u8) -> u64 {
    low7.wrapping_add((0x80 - bound as u64).wrapping_mul(ONES))
}

/// Bit 7 set in each byte of `word` that stops a skip over `K`: a byte from `0x80` up, or one in a stop range.
#[inline]
const fn stop_mask<const K: u8>(word: u64) -> u64 {
    let low7 = word & !HIGH;
    let ranges = &Stops::<K>::RANGES;
    let mut mask = 0;
    let mut index = 0;
    while index < ranges.count {
        let (low, high) = (ranges.low[index], ranges.high[index]);
        mask |= at_least(low7, low) & !at_least(low7, high + 1);
        index += 1;
    }
    (mask | word) & HIGH
}

/// 8 bytes per step on a `u64`, with exact per-byte range tests. The last window overlaps the one before it, and input
/// shorter than 8 bytes runs the table.
#[inline]
pub(crate) const fn swar<const K: u8>(bytes: &[u8], start: usize) -> usize {
    let len = bytes.len();
    if start >= len {
        return len;
    }
    let mut at = start;
    while at + 8 <= len {
        let mask = stop_mask::<K>(word(bytes, at));
        if mask != 0 {
            return at + (mask.trailing_zeros() / 8) as usize;
        }
        at += 8;
    }
    if at == len {
        return len;
    }
    if len < 8 {
        return table::<K>(bytes, at);
    }
    let rest = len - at;
    let mask = stop_mask::<K>(word(bytes, len - 8)) >> (8 * (8 - rest));
    if mask == 0 { len } else { at + (mask.trailing_zeros() / 8) as usize }
}

/// The table kernel of the run-time scanner, for the bytes after `start`, whose byte the caller has found in the class.
/// It runs as an iterator, which compiles to a tighter loop than the `while` of [`table`].
#[inline]
pub(crate) fn short<const K: u8>(bytes: &[u8], start: usize) -> usize {
    let rest = bytes.get(start + 1..).unwrap_or_default();
    rest.iter()
        .position(|&byte| CLASS[byte as usize] & K == 0)
        .map_or(bytes.len(), |offset| start + 1 + offset)
}
