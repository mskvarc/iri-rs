//! [`Lanes`] in an SSE register, with SSE2.
#![expect(unsafe_code, reason = "SSE2 intrinsics, which every CPU of the targets that build this module has")]

use core::arch::x86_64::{
    __m128i,
    _mm_and_si128,
    _mm_cmpeq_epi8,
    _mm_cmpgt_epi8,
    _mm_loadu_si128,
    _mm_min_epu8,
    _mm_movemask_epi8,
    _mm_or_si128,
    _mm_set1_epi8,
    _mm_setzero_si128,
    _mm_srli_si128,
    _mm_storeu_si128,
    _mm_sub_epi8,
};

use crate::lanes::{PLACES, Places, WIDTH};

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
