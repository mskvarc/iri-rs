//! [`Lanes`] in an array, for targets without a vector form of their own.
#![expect(unsafe_code, reason = "a write of 16 bytes through a pointer, as the vector forms have it")]

use crate::lanes::{PLACES, Places, WIDTH};

/// 16 bytes, or 16 answers, each `0xFF` for yes and `0` for no.
#[derive(Clone, Copy)]
pub(crate) struct Lanes([u8; WIDTH]);

/// `0xFF` for yes and `0` for no.
const fn answer(yes: bool) -> u8 {
    if yes { 0xFF } else { 0 }
}

impl Lanes {
    /// These 16 bytes.
    #[inline]
    pub(crate) const fn new(bytes: &[u8; WIDTH]) -> Lanes {
        Lanes(*bytes)
    }

    /// 16 times no.
    #[inline]
    pub(crate) const fn none() -> Lanes {
        Lanes([0; WIDTH])
    }

    /// Writes the 16 bytes to `to`.
    ///
    /// # Safety
    ///
    /// `to` is writable for 16 bytes. It needs no alignment.
    #[inline]
    pub(crate) const unsafe fn write(self, to: *mut u8) {
        // SAFETY: the caller guarantees that the 16 bytes are writable. The write needs no alignment.
        unsafe { to.cast::<[u8; WIDTH]>().write_unaligned(self.0) }
    }

    /// Whether each byte is `byte`.
    #[inline]
    pub(crate) fn equal(self, byte: u8) -> Lanes {
        Lanes(self.0.map(|lane| answer(lane == byte)))
    }

    /// Whether each byte is an ASCII uppercase letter.
    #[inline]
    pub(crate) fn uppercase(self) -> Lanes {
        Lanes(self.0.map(|lane| answer(lane.is_ascii_uppercase())))
    }

    /// Whether each byte is one of the first `count`.
    #[inline]
    pub(crate) fn leading(count: u8) -> Lanes {
        Lanes(PLACES.map(|place| answer(place < count)))
    }

    /// The next byte in place of each, and 0 in place of the last.
    #[inline]
    pub(crate) fn next(self) -> Lanes {
        let mut next = [0; WIDTH];
        for (lane, &byte) in next.iter_mut().zip(self.0.iter().skip(1)) {
            *lane = byte;
        }
        Lanes(next)
    }

    /// Whether both answers are yes.
    #[inline]
    pub(crate) fn and(mut self, other: Lanes) -> Lanes {
        for (lane, other) in self.0.iter_mut().zip(other.0) {
            *lane &= other;
        }
        self
    }

    /// Whether either answer is yes.
    #[inline]
    pub(crate) fn or(mut self, other: Lanes) -> Lanes {
        for (lane, other) in self.0.iter_mut().zip(other.0) {
            *lane |= other;
        }
        self
    }

    /// Whether one of the answers is yes.
    #[inline]
    pub(crate) fn any(self) -> bool {
        self.0.iter().any(|&lane| lane != 0)
    }

    /// The places where the bytes are not those of `other`, in order.
    #[inline]
    pub(crate) fn differing(mut self, other: Lanes) -> Places<1> {
        for (lane, other) in self.0.iter_mut().zip(other.0) {
            *lane = answer(*lane != other);
        }
        self.places()
    }

    /// The places of every yes, in order.
    #[inline]
    pub(crate) fn places(self) -> Places<1> {
        Places(self.0.iter().rev().fold(0, |mask, &lane| mask << 1 | u64::from(lane & 1)))
    }

    /// Whether each byte is that of `other`.
    #[inline]
    pub(crate) fn same(mut self, other: Lanes) -> Lanes {
        for (lane, other) in self.0.iter_mut().zip(other.0) {
            *lane = answer(*lane == other);
        }
        self
    }

    /// Whether all of the answers are yes.
    #[inline]
    pub(crate) fn all(self) -> bool {
        self.0.iter().all(|&lane| lane != 0)
    }

    /// Whether one of the bytes is `0x80` or higher.
    #[inline]
    pub(crate) fn any_beyond_ascii(self) -> bool {
        self.0.iter().any(|lane| !lane.is_ascii())
    }

    /// The place of the last yes.
    #[inline]
    pub(crate) fn last(self) -> Option<usize> {
        self.0.iter().rposition(|&lane| lane != 0)
    }
}
