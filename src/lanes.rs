//! [`Lanes`], 16 bytes of a text that one step tests or copies at once, for the passes over a whole text that the
//! operations make.
//!
//! NEON on `aarch64` and SSE2 on `x86_64` hold them on every CPU of these targets, so no step needs a detection of the
//! CPU. Other targets, Miri and `--cfg iri_rs_scalar` hold them in an array, with the same results, and with
//! `--cfg iri_rs_miri_simd` Miri takes the registers. The module `scan::kernels` tells the same builds apart.

use crate::{search::short_word, word::word};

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
        pub(crate) use crate::lanes::aarch64::Lanes;
    } else {
        cfg_if! {
            if #[cfg(all(not(any(all(miri, not(iri_rs_miri_simd)), iri_rs_scalar)), target_arch = "x86_64", target_feature = "sse2"))] {
                mod x86_64;
                pub(crate) use crate::lanes::x86_64::Lanes;
            } else {
                mod portable;
                pub(crate) use crate::lanes::portable::Lanes;
            }
        }
    }
}

/// How many bytes [`Lanes`] hold.
pub(crate) const WIDTH: usize = 16;

/// The place of each of the bytes that [`Lanes`] hold.
const PLACES: [u8; WIDTH] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];

/// The places of the answers that are yes, as a mask of `BITS` bits for each answer, of which the lowest is set.
pub(crate) struct Places<const BITS: u32>(u64);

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

#[cfg(test)]
mod tests;
