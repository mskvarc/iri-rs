//! [`Lanes`] in an SSE register, with SSE2, and the one pass that asks for SSSE3 or AVX2.
#![expect(
    unsafe_code,
    reason = "SSE2 intrinsics, which every CPU of the targets that build this module has, and others where detected"
)]

use core::arch::x86_64::{
    __m128i,
    __m256i,
    _mm_add_epi8,
    _mm_and_si128,
    _mm_andnot_si128,
    _mm_cmpeq_epi8,
    _mm_cmpgt_epi8,
    _mm_loadu_si128,
    _mm_max_epu8,
    _mm_min_epu8,
    _mm_movemask_epi8,
    _mm_or_si128,
    _mm_set1_epi8,
    _mm_setzero_si128,
    _mm_shuffle_epi8,
    _mm_srli_si128,
    _mm_storeu_si128,
    _mm_sub_epi8,
    _mm256_add_epi8,
    _mm256_and_si256,
    _mm256_andnot_si256,
    _mm256_broadcastsi128_si256,
    _mm256_cmpeq_epi8,
    _mm256_cmpgt_epi8,
    _mm256_loadu_si256,
    _mm256_max_epi8,
    _mm256_movemask_epi8,
    _mm256_or_si256,
    _mm256_set1_epi8,
    _mm256_setzero_si256,
    _mm256_shuffle_epi8,
};

use crate::{
    lanes::{COLUMNS, PLACES, Places, ROWS, WIDTH, changes_one_by_one},
    scan::kernels::Level,
};

/// 16 bytes, or 16 answers, each `0xFF` for yes and `0` for no.
#[derive(Clone, Copy)]
pub(crate) struct Lanes(__m128i);

impl Lanes {
    /// These 16 bytes.
    #[inline]
    pub(crate) fn new(bytes: &[u8; WIDTH]) -> Lanes {
        // SAFETY: the `cfg` on this module guarantees SSE2, and the array has the 16 bytes that are read. The load
        // needs no alignment.
        Lanes(unsafe { _mm_loadu_si128(bytes.as_ptr().cast()) })
    }

    /// 16 times no.
    #[inline]
    pub(crate) fn none() -> Lanes {
        // SAFETY: the `cfg` on this module guarantees SSE2.
        Lanes(unsafe { _mm_setzero_si128() })
    }

    /// Writes the 16 bytes to `to`.
    ///
    /// # Safety
    ///
    /// `to` is writable for 16 bytes. It needs no alignment.
    #[inline]
    pub(crate) unsafe fn write(self, to: *mut u8) {
        // SAFETY: the `cfg` on this module guarantees SSE2, and the caller that the 16 bytes are writable. The store
        // needs no alignment.
        unsafe { _mm_storeu_si128(to.cast(), self.0) }
    }

    /// Whether each byte is `byte`.
    #[inline]
    pub(crate) fn equal(self, byte: u8) -> Lanes {
        // SAFETY: the `cfg` on this module guarantees SSE2.
        let byte = unsafe { _mm_set1_epi8(byte.cast_signed()) };
        // SAFETY: the `cfg` on this module guarantees SSE2.
        Lanes(unsafe { _mm_cmpeq_epi8(self.0, byte) })
    }

    /// Whether each byte is an ASCII uppercase letter. SSE2 compares only signed bytes, so an unsigned minimum tells
    /// which offsets from `A` are below 26.
    #[inline]
    pub(crate) fn uppercase(self) -> Lanes {
        // SAFETY: the `cfg` on this module guarantees SSE2.
        let first = unsafe { _mm_set1_epi8(b'A'.cast_signed()) };
        // SAFETY: the `cfg` on this module guarantees SSE2.
        let offset = unsafe { _mm_sub_epi8(self.0, first) };
        // SAFETY: the `cfg` on this module guarantees SSE2.
        let most = unsafe { _mm_set1_epi8(25) };
        // SAFETY: the `cfg` on this module guarantees SSE2.
        let least = unsafe { _mm_min_epu8(offset, most) };
        // SAFETY: the `cfg` on this module guarantees SSE2.
        Lanes(unsafe { _mm_cmpeq_epi8(least, offset) })
    }

    /// Whether each byte is one of the first `count`, which is at most 16.
    #[inline]
    pub(crate) fn leading(count: u8) -> Lanes {
        let places = Lanes::new(&PLACES);
        // SAFETY: the `cfg` on this module guarantees SSE2.
        let count = unsafe { _mm_set1_epi8(count.cast_signed()) };
        // SAFETY: the `cfg` on this module guarantees SSE2.
        Lanes(unsafe { _mm_cmpgt_epi8(count, places.0) })
    }

    /// The next byte in place of each, and 0 in place of the last.
    #[inline]
    pub(crate) fn next(self) -> Lanes {
        // SAFETY: the `cfg` on this module guarantees SSE2.
        Lanes(unsafe { _mm_srli_si128::<1>(self.0) })
    }

    /// Whether both answers are yes.
    #[inline]
    pub(crate) fn and(self, other: Lanes) -> Lanes {
        // SAFETY: the `cfg` on this module guarantees SSE2.
        Lanes(unsafe { _mm_and_si128(self.0, other.0) })
    }

    /// Whether either answer is yes.
    #[inline]
    pub(crate) fn or(self, other: Lanes) -> Lanes {
        // SAFETY: the `cfg` on this module guarantees SSE2.
        Lanes(unsafe { _mm_or_si128(self.0, other.0) })
    }

    /// The answers as a mask of one bit each, the first in the lowest.
    #[inline]
    fn mask(self) -> u32 {
        // SAFETY: the `cfg` on this module guarantees SSE2.
        unsafe { _mm_movemask_epi8(self.0) }.cast_unsigned()
    }

    /// Whether one of the answers is yes.
    #[inline]
    pub(crate) fn any(self) -> bool {
        self.mask() != 0
    }

    /// The places where the bytes are not those of `other`, in order.
    #[inline]
    pub(crate) fn differing(self, other: Lanes) -> Places<1> {
        Places((!self.same(other).mask() & 0xFFFF).into())
    }

    /// The places of every yes, in order.
    #[inline]
    pub(crate) fn places(self) -> Places<1> {
        Places(self.mask().into())
    }

    /// Whether each byte is that of `other`.
    #[inline]
    pub(crate) fn same(self, other: Lanes) -> Lanes {
        // SAFETY: the `cfg` on this module guarantees SSE2.
        Lanes(unsafe { _mm_cmpeq_epi8(self.0, other.0) })
    }

    /// Whether all of the answers are yes.
    #[inline]
    pub(crate) fn all(self) -> bool {
        self.mask() == 0xFFFF
    }

    /// Whether one of the bytes is `0x80` or higher.
    #[inline]
    pub(crate) fn any_beyond_ascii(self) -> bool {
        // The mask is made of the top bit of each byte.
        self.mask() != 0
    }

    /// The place of the last yes.
    #[inline]
    pub(crate) fn last(self) -> Option<usize> {
        let mask = self.mask();
        (mask != 0).then(|| 31 - mask.leading_zeros() as usize)
    }
}

/// How many bytes a step of [`changes_an_escape_ssse3`] reads: 16 that may be a `%`, and two more for the digits of the
/// last.
const STEP: usize = WIDTH + 2;

/// How many bytes a step of [`changes_an_escape_avx2`] reads, 32 and two more.
const WIDE_STEP: usize = 2 * WIDTH + 2;

/// Whether the normal form changes one of the escapes of `bytes`, as [`changes_one_by_one`] tells it.
#[inline]
pub(crate) fn changes_an_escape(bytes: &[u8]) -> bool {
    match bytes.len().checked_sub(WIDE_STEP) {
        // SAFETY: the CPU is of this level only where AVX2 is enabled at compile time or detected at run time.
        Some(last) if Level::current() == Level::Avx2 => unsafe { changes_an_escape_avx2(bytes, last) },
        Some(_) | None => changes_an_escape_narrow(bytes),
    }
}

/// [`changes_an_escape`] for a text of fewer than [`WIDE_STEP`] bytes, or on a CPU without AVX2. It stays out of line,
/// so that the longer texts do not pay for its registers.
#[inline(never)]
fn changes_an_escape_narrow(bytes: &[u8]) -> bool {
    match bytes.len().checked_sub(STEP) {
        // SAFETY: the CPU is of this level or a higher one only where SSSE3 is enabled at compile time or detected at
        // run time.
        Some(last) if Level::current() >= Level::Ssse3 => unsafe { changes_an_escape_ssse3(bytes, last) },
        Some(_) | None => changes_one_by_one(bytes),
    }
}

/// [`changes_an_escape`] in steps of 16 bytes, of which the last starts at `last`, the length less [`STEP`].
#[target_feature(enable = "ssse3")]
fn changes_an_escape_ssse3(bytes: &[u8], last: usize) -> bool {
    let mut found = changing(bytes, last);
    let mut at = 0;
    while at < last {
        found = found.or(changing(bytes, at));
        at += WIDTH;
    }
    found.any()
}

/// Whether each of the 16 bytes from `at` starts an escape that the normal form changes. Both digits are looked up at
/// once, each in the bytes that follow the 16 by its offset.
#[inline]
#[target_feature(enable = "ssse3")]
fn changing(bytes: &[u8], at: usize) -> Lanes {
    // Zeros, which hold no escape, where the bytes do not all exist. Every caller has checked that they exist.
    let step: &[u8; STEP] = bytes.get(at..).and_then(|rest| rest.first_chunk()).unwrap_or(&[0; STEP]);
    let (first, high, low) = (Lanes::at(step, 0), Lanes::at(step, 1).0, Lanes::at(step, 2).0);
    let byte = |byte: u8| _mm_set1_epi8(byte.cast_signed());
    // The lookup reads the low 4 bits of a byte below 0x80. They are the value of a decimal digit, and 9 less than that
    // of a letter. Other bytes only stand where no escape is.
    let value = |digit: __m128i| _mm_add_epi8(digit, _mm_and_si128(_mm_cmpgt_epi8(digit, byte(b'9')), byte(9)));
    let rows = _mm_shuffle_epi8(Lanes::new(&ROWS).0, value(high));
    let columns = _mm_shuffle_epi8(Lanes::new(&COLUMNS).0, value(low));
    let kept = _mm_cmpeq_epi8(_mm_and_si128(rows, columns), _mm_setzero_si128());
    let uppercase = _mm_cmpgt_epi8(byte(b'a'), _mm_max_epu8(high, low));
    Lanes(_mm_andnot_si128(_mm_and_si128(kept, uppercase), first.equal(b'%').0))
}

/// [`changes_an_escape`] in steps of 32 bytes, of which the last starts at `last`, the length less
/// [`WIDE_STEP`].
#[target_feature(enable = "avx2")]
fn changes_an_escape_avx2(bytes: &[u8], last: usize) -> bool {
    let mut found = wide_changing(bytes, last);
    let mut at = 0;
    while at < last {
        found = _mm256_or_si256(found, wide_changing(bytes, at));
        at += 32;
    }
    _mm256_movemask_epi8(found) != 0
}

/// [`changing`] for the 32 bytes from `at`.
#[inline]
#[target_feature(enable = "avx2")]
fn wide_changing(bytes: &[u8], at: usize) -> __m256i {
    // Zeros, which hold no escape, where the bytes do not all exist. Every caller has checked that they exist.
    let step: &[u8; WIDE_STEP] = bytes.get(at..).and_then(|rest| rest.first_chunk()).unwrap_or(&[0; WIDE_STEP]);
    let (first, high, low) = (load(step, 0), load(step, 1), load(step, 2));
    let byte = |byte: u8| _mm256_set1_epi8(byte.cast_signed());
    let value = |digit: __m256i| _mm256_add_epi8(digit, _mm256_and_si256(_mm256_cmpgt_epi8(digit, byte(b'9')), byte(9)));
    let rows = _mm256_shuffle_epi8(_mm256_broadcastsi128_si256(Lanes::new(&ROWS).0), value(high));
    let columns = _mm256_shuffle_epi8(_mm256_broadcastsi128_si256(Lanes::new(&COLUMNS).0), value(low));
    let kept = _mm256_cmpeq_epi8(_mm256_and_si256(rows, columns), _mm256_setzero_si256());
    let uppercase = _mm256_cmpgt_epi8(byte(b'a'), _mm256_max_epi8(high, low));
    let escapes = _mm256_cmpeq_epi8(first, byte(b'%'));
    _mm256_andnot_si256(_mm256_and_si256(kept, uppercase), escapes)
}

/// The 32 bytes of `step` from `at`, which is at most 2.
#[inline]
#[target_feature(enable = "avx2")]
fn load(step: &[u8; WIDE_STEP], at: usize) -> __m256i {
    let chunk: &[u8; 32] = step.get(at..).and_then(|rest| rest.first_chunk()).unwrap_or(&[0; 32]);
    // SAFETY: the array has the 32 bytes that are read. The load needs no alignment.
    unsafe { _mm256_loadu_si256(chunk.as_ptr().cast()) }
}

#[cfg(test)]
mod tests;
