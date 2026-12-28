//! [`Lanes`] in a NEON register.
#![expect(unsafe_code, reason = "NEON intrinsics, which every CPU of the targets that build this module has")]

use core::arch::aarch64::{
    uint8x16_t,
    vandq_u8,
    vceqq_u8,
    vcltq_u8,
    vdupq_n_u8,
    vextq_u8,
    vget_lane_u64,
    vld1q_u8,
    vmaxvq_u8,
    vminvq_u8,
    vorrq_u8,
    vreinterpret_u64_u8,
    vreinterpretq_u16_u8,
    vshrn_n_u16,
    vst1q_u8,
    vsubq_u8,
};

use crate::lanes::{PLACES, Places, WIDTH};

/// 16 bytes, or 16 answers, each `0xFF` for yes and `0` for no.
#[derive(Clone, Copy)]
pub(crate) struct Lanes(uint8x16_t);

impl Lanes {
    /// These 16 bytes.
    #[inline]
    pub(crate) fn new(bytes: &[u8; WIDTH]) -> Lanes {
        // SAFETY: the `cfg` on this module guarantees NEON, and the array has the 16 bytes that are read.
        Lanes(unsafe { vld1q_u8(bytes.as_ptr()) })
    }

    /// 16 times no.
    #[inline]
    pub(crate) fn none() -> Lanes {
        // SAFETY: the `cfg` on this module guarantees NEON.
        Lanes(unsafe { vdupq_n_u8(0) })
    }

    /// Writes the 16 bytes to `to`.
    ///
    /// # Safety
    ///
    /// `to` is writable for 16 bytes. It needs no alignment.
    #[inline]
    pub(crate) unsafe fn write(self, to: *mut u8) {
        // SAFETY: the `cfg` on this module guarantees NEON, and the caller that the 16 bytes are writable.
        unsafe { vst1q_u8(to, self.0) }
    }

    /// Whether each byte is `byte`.
    #[inline]
    pub(crate) fn equal(self, byte: u8) -> Lanes {
        // SAFETY: the `cfg` on this module guarantees NEON.
        let byte = unsafe { vdupq_n_u8(byte) };
        // SAFETY: the `cfg` on this module guarantees NEON.
        Lanes(unsafe { vceqq_u8(self.0, byte) })
    }

    /// Whether each byte is an ASCII uppercase letter.
    #[inline]
    pub(crate) fn uppercase(self) -> Lanes {
        // SAFETY: the `cfg` on this module guarantees NEON.
        let first = unsafe { vdupq_n_u8(b'A') };
        // SAFETY: the `cfg` on this module guarantees NEON.
        let offset = unsafe { vsubq_u8(self.0, first) };
        // SAFETY: the `cfg` on this module guarantees NEON.
        let count = unsafe { vdupq_n_u8(26) };
        // SAFETY: the `cfg` on this module guarantees NEON.
        Lanes(unsafe { vcltq_u8(offset, count) })
    }

    /// Whether each byte is one of the first `count`.
    #[inline]
    pub(crate) fn leading(count: u8) -> Lanes {
        let places = Lanes::new(&PLACES);
        // SAFETY: the `cfg` on this module guarantees NEON.
        let count = unsafe { vdupq_n_u8(count) };
        // SAFETY: the `cfg` on this module guarantees NEON.
        Lanes(unsafe { vcltq_u8(places.0, count) })
    }

    /// The next byte in place of each, and 0 in place of the last.
    #[inline]
    pub(crate) fn next(self) -> Lanes {
        // SAFETY: the `cfg` on this module guarantees NEON.
        Lanes(unsafe { vextq_u8::<1>(self.0, Lanes::none().0) })
    }

    /// Whether both answers are yes.
    #[inline]
    pub(crate) fn and(self, other: Lanes) -> Lanes {
        // SAFETY: the `cfg` on this module guarantees NEON.
        Lanes(unsafe { vandq_u8(self.0, other.0) })
    }

    /// Whether either answer is yes.
    #[inline]
    pub(crate) fn or(self, other: Lanes) -> Lanes {
        // SAFETY: the `cfg` on this module guarantees NEON.
        Lanes(unsafe { vorrq_u8(self.0, other.0) })
    }

    /// Whether one of the answers is yes.
    #[inline]
    pub(crate) fn any(self) -> bool {
        // SAFETY: the `cfg` on this module guarantees NEON.
        unsafe { vmaxvq_u8(self.0) != 0 }
    }

    /// The answers as a mask of 4 bits each, the first in the lowest.
    #[inline]
    fn mask(self) -> u64 {
        // SAFETY: the `cfg` on this module guarantees NEON.
        let pairs = unsafe { vreinterpretq_u16_u8(self.0) };
        // SAFETY: the `cfg` on this module guarantees NEON.
        let nibbles = unsafe { vshrn_n_u16::<4>(pairs) };
        // SAFETY: the `cfg` on this module guarantees NEON.
        let mask = unsafe { vreinterpret_u64_u8(nibbles) };
        // SAFETY: the `cfg` on this module guarantees NEON.
        unsafe { vget_lane_u64::<0>(mask) }
    }

    /// The places where the bytes are not those of `other`, in order.
    #[inline]
    pub(crate) fn differing(self, other: Lanes) -> Places<4> {
        Places(!self.same(other).mask() & 0x1111_1111_1111_1111)
    }

    /// The places of every yes, in order.
    #[inline]
    pub(crate) fn places(self) -> Places<4> {
        Places(self.mask() & 0x1111_1111_1111_1111)
    }

    /// Whether each byte is that of `other`.
    #[inline]
    pub(crate) fn same(self, other: Lanes) -> Lanes {
        // SAFETY: the `cfg` on this module guarantees NEON.
        Lanes(unsafe { vceqq_u8(self.0, other.0) })
    }

    /// Whether all of the answers are yes.
    #[inline]
    pub(crate) fn all(self) -> bool {
        // SAFETY: the `cfg` on this module guarantees NEON.
        unsafe { vminvq_u8(self.0) != 0 }
    }

    /// Whether one of the bytes is `0x80` or higher.
    #[inline]
    pub(crate) fn any_beyond_ascii(self) -> bool {
        // SAFETY: the `cfg` on this module guarantees NEON.
        unsafe { vmaxvq_u8(self.0) >= 0x80 }
    }

    /// The place of the last yes.
    #[inline]
    pub(crate) fn last(self) -> Option<usize> {
        let mask = self.mask();
        (mask != 0).then(|| 15 - (mask.leading_zeros() / 4) as usize)
    }
}
