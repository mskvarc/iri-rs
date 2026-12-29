//! Byte searches and comparisons over the short texts of identifiers: eight bytes per step on a `u64`, or 16 per step
//! on `Lanes`. Where `alloc` brings in `memchr`, `find` calls it from 64 bytes up, and `rfind` calls `memrchr` for what
//! lies before the last 32 bytes.
//!
//! The components an operation searches are mostly shorter than 64 bytes. There the call and setup of `memchr`, and the
//! alignment steps of the `memchr` behind `str::find`, cost more than the scan itself. A word test finds every match in
//! eight bytes at once, and the last word overlaps the one before it, so no byte loop runs from 8 bytes up.

#[cfg(feature = "alloc")]
use crate::lanes::{Lanes, WIDTH};
use crate::word::{HIGH, ONES, word};

/// The length from which a search calls `memchr`, whose vector loop wins on longer texts.
#[cfg(feature = "alloc")]
const LONG: usize = 64;

/// `0x7F` in every byte.
const LOW7: u64 = !HIGH;

/// Bit 7 set in each byte of `word` that is `needle`, and no other bit. The test is exact, with no carry between bytes,
/// so the lowest and the highest set bit both name a match.
#[inline]
const fn equal(word: u64, needle: u8) -> u64 {
    let x = word ^ (needle as u64).wrapping_mul(ONES);
    !(((x & LOW7) + LOW7) | x | LOW7)
}

/// The little-endian word of the bytes of `bytes`, fewer than 8, with zeros above them.
#[cfg(any(feature = "alloc", test))]
#[inline]
pub(crate) fn short_word(bytes: &[u8]) -> u64 {
    bytes.iter().enumerate().fold(0, |word, (at, &byte)| word | u64::from(byte) << (8 * at))
}

/// The longest texts that [`same`] compares in steps of 16 bytes, on `aarch64`. The `memcmp` of common `x86_64` systems
/// takes 32 bytes per step and is faster from 33 bytes up, call included (measured).
#[cfg(feature = "alloc")]
const STEPS: usize = 8 * WIDTH;

/// Whether `a` and `b`, two texts or their bytes, are equal. Up to 32 bytes they are compared as overlapping words, or
/// two overlapping halves of one, and up to [`STEPS`] bytes in steps of 16, without the call of `memcmp` that `==` on
/// slices makes.
#[cfg(any(feature = "alloc", test))]
#[inline]
pub(crate) fn same(a: impl AsRef<[u8]>, b: impl AsRef<[u8]>) -> bool {
    let (a, b) = (a.as_ref(), b.as_ref());
    let len = a.len();
    if len != b.len() {
        return false;
    }
    if len > 32 {
        #[cfg(feature = "alloc")]
        if cfg!(target_arch = "aarch64") && len <= STEPS {
            return same_steps(a, b);
        }
        return a == b;
    }
    if len > 16 {
        // The words at 0 and 8 cover the first 16 bytes, and the two that end at the end cover the last 16.
        return word(a, 0) == word(b, 0) && word(a, len - 8) == word(b, len - 8) && word(a, 8) == word(b, 8) && word(a, len - 16) == word(b, len - 16);
    }
    if len >= 8 {
        return word(a, 0) == word(b, 0) && word(a, len - 8) == word(b, len - 8);
    }
    let half = |bytes: &[u8], at: usize| bytes.get(at..at + 4).and_then(|chunk| chunk.try_into().ok()).map_or(0, u32::from_le_bytes);
    if len >= 4 {
        return half(a, 0) == half(b, 0) && half(a, len - 4) == half(b, len - 4);
    }
    short_word(a) == short_word(b)
}

/// Whether `a` and `b`, of one length of 16 bytes or more, are equal, 16 bytes per step. It has no early exit, because
/// most texts of one length that are compared are the same.
#[cfg(feature = "alloc")]
#[inline]
fn same_steps(a: &[u8], b: &[u8]) -> bool {
    let last = a.len().saturating_sub(WIDTH);
    let mut same = Lanes::at(a, last).same(Lanes::at(b, last));
    let mut at = 0;
    while at < last {
        same = same.and(Lanes::at(a, at).same(Lanes::at(b, at)));
        at += WIDTH;
    }
    same.all()
}

/// The length of the longest common prefix of `a` and `b`, 16 bytes per step from 16 bytes up, and eight on shorter
/// texts. The last step overlaps bytes already known to be equal.
#[cfg(feature = "alloc")]
#[inline]
pub(crate) fn common_prefix(a: &[u8], b: &[u8]) -> usize {
    let len = a.len().min(b.len());
    if len >= WIDTH {
        let last = len - WIDTH;
        let mut at = 0;
        loop {
            let from = at.min(last);
            if let Some(place) = Lanes::at(a, from).differing(Lanes::at(b, from)).next() {
                return from + place;
            }
            if at >= last {
                return len;
            }
            at += WIDTH;
        }
    }
    if len < 8 {
        return a.iter().zip(b).take_while(|(x, y)| x == y).count();
    }
    // The lowest differing byte of two words is the lowest set byte of their exclusive or.
    let place = |at: usize| (word(a, at) ^ word(b, at)).trailing_zeros() as usize / 8;
    match place(0) {
        8 => len - 8 + place(len - 8),
        first => first,
    }
}

/// The length of the longest common prefix of `a` and `b`, as [`common_prefix`] gives it, and whether that prefix may
/// hold a `/` with a `.` after it. The answer is exact where it is no. A `.` right behind the prefix does not count.
#[cfg(feature = "alloc")]
#[inline]
pub(crate) fn common_prefix_watching(a: &[u8], b: &[u8]) -> (usize, bool) {
    let len = a.len().min(b.len());
    let Some(last) = len.checked_sub(WIDTH) else {
        return (common_prefix(a, b), Lanes::short(a.get(..WIDTH - 1).unwrap_or(a)).slash_dot().any());
    };
    let mut found = Lanes::none();
    let mut at = 0;
    loop {
        // A step starts at the last byte of the one before it, so every pair of neighbours lies in one step.
        let from = at.min(last);
        let lanes = Lanes::at(a, from);
        found = found.or(lanes.slash_dot());
        if let Some(place) = lanes.differing(Lanes::at(b, from)).next() {
            return (from + place, found.any());
        }
        if at >= last {
            return (len, found.any());
        }
        at += WIDTH - 1;
    }
}

/// How many bytes of `bytes` are a `/`, and whether one of them is followed by a `.`.
#[cfg(feature = "alloc")]
#[inline]
pub(crate) fn count_slashes(bytes: &[u8]) -> (usize, bool) {
    let Some(last) = bytes.len().checked_sub(WIDTH) else {
        let lanes = Lanes::short(bytes);
        return (lanes.equal(b'/').places().len(), lanes.slash_dot().any());
    };
    let first = Lanes::at(bytes, 0);
    let (mut count, mut found) = (first.equal(b'/').places().len(), first.slash_dot());
    let mut counted = WIDTH;
    while counted < bytes.len() {
        // A step starts at the last byte that is counted or before it, so every pair of neighbours lies in one step.
        let from = (counted - 1).min(last);
        let lanes = Lanes::at(bytes, from);
        let new = Lanes::leading(u8::try_from(counted - from).unwrap_or(16)).not();
        count += lanes.equal(b'/').and(new).places().len();
        found = found.or(lanes.slash_dot());
        counted = from + WIDTH;
    }
    (count, found.any())
}

/// Whether `bytes` holds `needle` before its first `stop`, or anywhere when it holds no `stop`.
#[cfg(any(feature = "alloc", test))]
#[inline]
pub(crate) fn before(bytes: &[u8], needle: u8, stop: u8) -> bool {
    let len = bytes.len();
    if len < 8 {
        return bytes.iter().take_while(|&&byte| byte != stop).any(|&byte| byte == needle);
    }
    // The answer of one word, where it holds either byte. The last word overlaps bytes that hold neither.
    let decide = |word: u64| {
        let (found, stopped) = (equal(word, needle), equal(word, stop));
        (found | stopped != 0).then(|| found != 0 && (stopped == 0 || found.trailing_zeros() < stopped.trailing_zeros()))
    };
    let mut at = 0;
    while at + 8 <= len {
        if let Some(answer) = decide(word(bytes, at)) {
            return answer;
        }
        at += 8;
    }
    at < len && decide(word(bytes, len - 8)).unwrap_or(false)
}

/// The offset of the first `needle` in `bytes`.
#[inline]
pub(crate) fn find(bytes: &[u8], needle: u8) -> Option<usize> {
    let len = bytes.len();
    if len < 8 {
        return bytes.iter().position(|&byte| byte == needle);
    }
    // The first word comes first, so a match near the start, as the end of a short segment is, costs no call.
    let mask = equal(word(bytes, 0), needle);
    if mask != 0 {
        return Some((mask.trailing_zeros() / 8) as usize);
    }
    #[cfg(feature = "alloc")]
    if len >= LONG {
        return memchr::memchr(needle, bytes.get(8..).unwrap_or_default()).map(|at| at + 8);
    }
    let mut at = 8;
    while at + 8 <= len {
        let mask = equal(word(bytes, at), needle);
        if mask != 0 {
            return Some(at + (mask.trailing_zeros() / 8) as usize);
        }
        at += 8;
    }
    if at == len {
        return None;
    }
    // The last word overlaps bytes already searched, which hold no match.
    let mask = equal(word(bytes, len - 8), needle);
    (mask != 0).then(|| len - 8 + (mask.trailing_zeros() / 8) as usize)
}

/// The offset of the last `needle` in `bytes`.
#[inline]
pub(crate) fn rfind(bytes: &[u8], needle: u8) -> Option<usize> {
    let len = bytes.len();
    if len < 8 {
        return bytes.iter().rposition(|&byte| byte == needle);
    }
    #[cfg(feature = "alloc")]
    if len >= WIDTH {
        return rfind_long(bytes, needle);
    }
    // The last word comes first, so a match near the end, as the start of a last segment is, costs no call.
    let mask = equal(word(bytes, len - 8), needle);
    if mask != 0 {
        return Some(len - 8 + 7 - (mask.leading_zeros() / 8) as usize);
    }
    let mut end = len - 8;
    while end >= 8 {
        let mask = equal(word(bytes, end - 8), needle);
        if mask != 0 {
            return Some(end - 8 + 7 - (mask.leading_zeros() / 8) as usize);
        }
        end -= 8;
    }
    if end == 0 {
        return None;
    }
    // The first word overlaps bytes already searched, which hold no match.
    let mask = equal(word(bytes, 0), needle);
    (mask != 0).then(|| 7 - (mask.leading_zeros() / 8) as usize)
}

/// The offset of the last `needle` in `bytes`, 16 at least. Its last 32 bytes come first, 16 per step, and `memrchr`
/// searches what comes before them.
#[cfg(feature = "alloc")]
#[inline]
fn rfind_long(bytes: &[u8], needle: u8) -> Option<usize> {
    let mut from = bytes.len() - WIDTH;
    if let Some(at) = Lanes::at(bytes, from).equal(needle).last() {
        return Some(from + at);
    }
    // Two steps, of which the second may overlap the first, whose bytes hold no match.
    from = from.saturating_sub(WIDTH);
    if let Some(at) = Lanes::at(bytes, from).equal(needle).last() {
        return Some(from + at);
    }
    memchr::memrchr(needle, bytes.get(..from).unwrap_or_default())
}

/// How many bytes of `bytes` are beyond ASCII, eight per step. A multiply adds up the one bit of each such byte.
#[cfg(feature = "alloc")]
#[inline]
pub(crate) fn count_beyond_ascii(bytes: &[u8]) -> usize {
    let in_word = |word: u64| (((word & HIGH) >> 7).wrapping_mul(ONES) >> 56) as usize;
    let (words, rest) = bytes.as_chunks();
    words
        .iter()
        .fold(in_word(short_word(rest)), |total, &word| total + in_word(u64::from_le_bytes(word)))
}

/// Whether `text` is all ASCII, 16 bytes per step.
#[cfg(feature = "alloc")]
#[inline]
pub(crate) fn is_ascii(text: &str) -> bool {
    let bytes = text.as_bytes();
    let Some(last) = bytes.len().checked_sub(WIDTH) else {
        return !Lanes::short(bytes).any_beyond_ascii();
    };
    // Four steps that overlap cover 64 bytes without a test of the length. Of a longer text they are its last 64 bytes.
    let from = last.saturating_sub(3 * WIDTH);
    let first = Lanes::at(bytes, from).or(Lanes::at(bytes, last.min(from + WIDTH)));
    let second = Lanes::at(bytes, last.min(from + 2 * WIDTH)).or(Lanes::at(bytes, last));
    let mut seen = first.or(second);
    for block in bytes.as_chunks::<{ 4 * WIDTH }>().0 {
        for quarter in block.as_chunks().0 {
            seen = seen.or(Lanes::new(quarter));
        }
    }
    !seen.any_beyond_ascii()
}

/// Whether `bytes` holds `needle`.
#[cfg(any(feature = "alloc", test))]
#[inline]
pub(crate) fn contains(bytes: &[u8], needle: u8) -> bool {
    find(bytes, needle).is_some()
}

/// Whether `bytes` holds each of `needles`, in one pass that tests a word for all of them at once.
#[cfg(any(feature = "alloc", test))]
#[inline]
pub(crate) fn holds<const N: usize>(bytes: &[u8], needles: [u8; N]) -> [bool; N] {
    let mut masks = [0u64; N];
    let mut mark = |word: u64, keep: u64| {
        for (mask, &needle) in masks.iter_mut().zip(&needles) {
            *mask |= equal(word, needle) & keep;
        }
    };
    let len = bytes.len();
    if len < 8 {
        // The mask keeps the bytes of the text and drops the zeros above them.
        if len > 0 {
            mark(short_word(bytes), u64::MAX >> (8 * (8 - len)));
        }
    } else {
        let mut at = 0;
        while at + 8 <= len {
            mark(word(bytes, at), u64::MAX);
            at += 8;
        }
        if at < len {
            // The last word overlaps bytes already tested, which test the same again.
            mark(word(bytes, len - 8), u64::MAX);
        }
    }
    masks.map(|mask| mask != 0)
}

#[cfg(test)]
mod tests;
