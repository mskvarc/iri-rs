//! [`Lanes`], 16 bytes of a text that one step tests or copies at once, for the passes over a whole text that the
//! operations make.
//!
//! NEON on `aarch64` and SSE2 on `x86_64` hold them on every CPU of these targets, so no step needs a detection of the
//! CPU. Other targets, Miri and `--cfg iri_rs_scalar` hold them in an array, with the same results, and with
//! `--cfg iri_rs_miri_simd` Miri takes the registers. The module `scan::kernels` tells the same builds apart.
//!
//! `changes_an_escape` is the one pass that needs more of the CPU than [`Lanes`], a lookup of each byte in a table. It
//! tells whether the normal form changes one of the escapes of a valid text. A CPU without such a lookup, and a text
//! too short for it, get the answer of [`changes_one_by_one`].

use crate::{
    search::{self, short_word},
    word::word,
};

/// Builds the items of the first block under the condition, and those of the second otherwise.
macro_rules! cfg_if {
    (if #[cfg $condition:tt] { $($with:item)* } else { $($without:item)* }) => {
        $(#[cfg $condition] $with)*
        $(#[cfg(not $condition)] $without)*
    };
}

cfg_if! {
    if #[cfg(all(not(any(all(miri, not(iri_rs_miri_simd)), iri_rs_scalar)), target_arch = "aarch64", target_feature = "neon", target_endian = "little"))] {
        mod aarch64;
        pub(crate) use crate::lanes::aarch64::{Lanes, changes_an_escape};
    } else {
        cfg_if! {
            if #[cfg(all(not(any(all(miri, not(iri_rs_miri_simd)), iri_rs_scalar)), target_arch = "x86_64", target_feature = "sse2"))] {
                mod x86_64;
                pub(crate) use crate::lanes::x86_64::{Lanes, changes_an_escape};
            } else {
                mod portable;
                pub(crate) use crate::lanes::{changes_one_by_one as changes_an_escape, portable::Lanes};
            }
        }
    }
}

/// How many bytes [`Lanes`] hold.
pub(crate) const WIDTH: usize = 16;

/// By the value of the high digit of an escape, the bit of the row of ASCII that the escape names, for the rows that
/// hold `unreserved` characters. 0x40 to 0x4F and 0x60 to 0x6F hold them in the same columns and share a bit.
const ROWS: [u8; WIDTH] = [0, 0, 1, 2, 4, 8, 4, 16, 0, 0, 0, 0, 0, 0, 0, 0];

/// By the value of the low digit of an escape, the bits of the rows whose character in that column is `unreserved`: `-`
/// and `.` in 0x20 to 0x2F, the digits, the letters, and `_` and `~` after them.
const COLUMNS: [u8; WIDTH] = [26, 30, 30, 30, 30, 30, 30, 30, 30, 30, 28, 4, 4, 5, 21, 12];

/// The place of each of the bytes that [`Lanes`] hold.
const PLACES: [u8; WIDTH] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];

/// The places of the answers that are yes, as a mask of `BITS` bits for each answer, of which the lowest is set.
pub(crate) struct Places<const BITS: u32>(u64);

impl<const BITS: u32> Places<BITS> {
    /// How many places there are.
    #[inline]
    pub(crate) const fn len(&self) -> usize {
        self.0.count_ones() as usize
    }
}

impl<const BITS: u32> Iterator for Places<BITS> {
    type Item = usize;

    #[inline]
    fn next(&mut self) -> Option<usize> {
        let place = (self.0 != 0).then(|| (self.0.trailing_zeros() / BITS) as usize);
        self.0 &= self.0.wrapping_sub(1);
        place
    }
}

impl Lanes {
    /// The 16 bytes of `bytes` from `at`, or zeros where they do not all exist. Every caller has checked that they
    /// exist.
    #[inline]
    pub(crate) fn at(bytes: &[u8], at: usize) -> Lanes {
        Lanes::new(bytes.get(at..).and_then(|rest| rest.first_chunk()).unwrap_or(&[0; WIDTH]))
    }

    /// The bytes of `bytes`, fewer than 16, with zeros after them.
    #[inline]
    pub(crate) fn short(bytes: &[u8]) -> Lanes {
        let len = bytes.len();
        // The second word ends at the end of the bytes, and the shift puts its bytes behind those of the first.
        let (low, high) = if len >= 8 {
            (word(bytes, 0), (word(bytes, len - 8) >> 1) >> (127_usize.saturating_sub(8 * len)))
        } else {
            (short_word(bytes), 0)
        };
        Lanes::new(&(u128::from(high) << 64 | u128::from(low)).to_le_bytes())
    }

    /// The other answers.
    #[inline]
    pub(crate) fn not(self) -> Lanes {
        self.same(Lanes::none())
    }

    /// The bytes with each ASCII letter in lowercase.
    #[inline]
    pub(crate) fn lowercase(self) -> Lanes {
        // The bit 0x20 tells the cases of a letter apart, and an uppercase letter lacks it.
        self.or(self.uppercase().and(Lanes::new(&[0x20; WIDTH])))
    }

    /// Whether each byte is a `/` and the next one of the 16 a `.`, with which every dot segment but one at the start
    /// of a path begins.
    #[inline]
    pub(crate) fn slash_dot(self) -> Lanes {
        self.equal(b'/').and(self.equal(b'.').next())
    }
}

/// Whether the normal form changes one of the escapes of `bytes`: whether one has a lowercase digit or names an
/// `unreserved` character. The bytes are a valid text, so two hex digits follow every `%`. Each escape is tested alone.
pub(crate) fn changes_one_by_one(bytes: &[u8]) -> bool {
    // The value of a hex digit is its low 4 bits, and 9 more for a letter, which has the bit 0x40.
    let value = |digit: u8| usize::from((digit & 0xF) + 9 * (digit >> 6 & 1)) & 0xF;
    let mut rest = bytes;
    while let Some(at) = search::find(rest, b'%') {
        rest = rest.get(at + 1..).unwrap_or_default();
        if let [high, low, ..] = rest {
            let row = ROWS.get(value(*high)).copied().unwrap_or_default();
            let column = COLUMNS.get(value(*low)).copied().unwrap_or_default();
            if row & column != 0 || *high.max(low) >= b'a' {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests;
