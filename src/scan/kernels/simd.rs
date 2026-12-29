//! The SIMD kernels: the class skips, and the whole-text scan of [`mod@whole`].
//!
//! The skip kernels are safe `#[target_feature]` functions that load their bytes with safe `u64` reads of one checked
//! chunk, so they hold no raw pointer, no `transmute` and no unchecked indexing. Every one returns what the table
//! kernel returns. The whole-text scan loads without a bounds check, always inside the text, because each check costs
//! it a branch and it makes many loads at places that it has just computed. `dispatch` alone calls the kernels, which
//! is unsafe for the CPU features they need. The module exists only on little-endian `aarch64` with NEON and on
//! `x86_64` with SSE2.
#![expect(
    clippy::indexing_slicing,
    reason = "each index is below a length checked before it, or is computed at compile time"
)]

#[cfg(target_arch = "aarch64")]
mod aarch64;
mod beyond;
mod dispatch;
#[cfg(target_arch = "x86_64")]
mod level;
mod whole;
#[cfg(target_arch = "x86_64")]
mod x86_64;

#[cfg(any(test, iri_rs_fuzzing))]
pub(crate) use crate::scan::kernels::simd::dispatch::{assert_agree, assert_whole_agrees};
pub(crate) use crate::scan::kernels::simd::dispatch::{onward, runtime, whole};
#[cfg(all(target_arch = "x86_64", feature = "alloc"))]
pub(crate) use crate::scan::kernels::simd::level::Level;
use crate::scan::{class::CLASS, kernels::simd::beyond::run_classes};

/// The nibble tables of a class. A byte is in the class when `low[b & 15] & high[b >> 4] != 0`. Bit `h` of `low[l]` is
/// set when the ASCII byte `h << 4 | l` is in the class, and `high[h]` is `1 << h` from 2 to 7. No class holds a
/// control byte, so the bits of the rows 0 and 1 are free. In a run of an IRI the rows from 8 use them for the bytes
/// beyond ASCII that the run passes. Bit 0 of `low[l]` stands for the low nibbles 0 to D and bit 1 for 3 to F, and the
/// rows 8 to B and D take both, C takes bit 1 and E bit 0, which gives `0x80..=0xBF`, `0xC3..=0xDF` and `0xE0..=0xED`.
pub(crate) struct Nibbles {
    /// For each low nibble, one bit per high nibble from 2 to 7, and the two bits of the rows beyond ASCII.
    pub(crate) low: [u8; 16],
    /// The bits of each high nibble.
    pub(crate) high: [u8; 16],
}

/// The nibble tables of `class` in a run of an IRI (`beyond`) or of a URI. Their evaluation fails where they differ
/// from the class table of the run on any byte.
const fn nibbles(class: u8, beyond: bool) -> Nibbles {
    let mut tables = Nibbles { low: [0; 16], high: [0; 16] };
    let mut byte = 0;
    while byte < 128 {
        if CLASS[byte] & class != 0 {
            assert!(byte >= 0x20, "no class holds a control byte");
            tables.low[byte & 15] |= 1 << (byte >> 4);
        }
        byte += 1;
    }
    let mut high = 2;
    while high < 8 {
        tables.high[high] = 1 << high;
        high += 1;
    }
    let table = if beyond { run_classes::<true>() } else { run_classes::<false>() };
    if table[0x80] & class != 0 {
        let mut low = 0;
        while low < 16 {
            tables.low[low] |= (low <= 0xD) as u8 | ((low >= 3) as u8) << 1;
            low += 1;
        }
        tables.high[0x8] = 3;
        tables.high[0x9] = 3;
        tables.high[0xA] = 3;
        tables.high[0xB] = 3;
        tables.high[0xC] = 2;
        tables.high[0xD] = 3;
        tables.high[0xE] = 1;
    }
    let mut byte = 0;
    while byte < 256 {
        let passes = tables.low[byte & 15] & tables.high[byte >> 4] != 0;
        assert!(passes == (table[byte] & class != 0), "the nibble tables follow the class table");
        byte += 1;
    }
    tables
}

/// The nibble tables of the stop set of `class` in a run of an IRI (`beyond`) or of a URI. A byte stops when
/// `low[b & 15] & high[b >> 4] != 0`, so the NEON kernels find the stops with one `vtstq_u8` and no negation. Each bit
/// stands for the high nibbles that share one set of stopping low nibbles, as the shufti compiler of Hyperscan groups
/// them. Their evaluation fails where more than 8 such sets differ, or where they differ from the class table of the
/// run on any byte.
#[cfg(target_arch = "aarch64")]
const fn stop_nibbles(class: u8, beyond: bool) -> Nibbles {
    let table = if beyond { run_classes::<true>() } else { run_classes::<false>() };
    let mut sets = [0_u16; 16];
    let mut byte = 0;
    while byte < 256 {
        if table[byte] & class == 0 {
            sets[byte >> 4] |= 1 << (byte & 15);
        }
        byte += 1;
    }
    let mut tables = Nibbles { low: [0; 16], high: [0; 16] };
    let mut groups = [0_u16; 8];
    let mut count = 0;
    let mut high = 0;
    while high < 16 {
        let set = sets[high];
        if set != 0 {
            let mut group = 0;
            while group < count && groups[group] != set {
                group += 1;
            }
            if group == count {
                assert!(count < 8, "the stop set takes at most 8 sets of low nibbles");
                groups[count] = set;
                count += 1;
            }
            tables.high[high] |= 1 << group;
            let mut low = 0;
            while low < 16 {
                if set >> low & 1 != 0 {
                    tables.low[low] |= 1 << group;
                }
                low += 1;
            }
        }
        high += 1;
    }
    let mut byte = 0;
    while byte < 256 {
        let stops = tables.low[byte & 15] & tables.high[byte >> 4] != 0;
        assert!(stops == (table[byte] & class == 0), "the stop tables follow the class table");
        byte += 1;
    }
    tables
}

/// The nibble tables of the class `K` in a run of an IRI (`U`) or of a URI, computed once per class.
pub(crate) struct Tables<const K: u8, const U: bool>;

impl<const K: u8, const U: bool> Tables<K, U> {
    /// The nibble tables of `K`.
    pub(crate) const NIBBLES: Nibbles = nibbles(K, U);
    /// The nibble tables of the stop set of `K`.
    #[cfg(target_arch = "aarch64")]
    pub(crate) const STOPS: Nibbles = stop_nibbles(K, U);
}

/// The `N` bytes from `at`, or zeros where they do not all exist. Every caller has checked that they exist. One bounds
/// check covers all `N` bytes, so the words a kernel reads from the chunk compile to one vector load. Words read from
/// the input one by one, each with its own check, compile on `x86_64` to one scalar load per word.
#[inline]
pub(crate) fn chunk<const N: usize>(bytes: &[u8], at: usize) -> [u8; N] {
    bytes.get(at..at + N).and_then(|chunk| chunk.try_into().ok()).unwrap_or([0; N])
}

#[cfg(test)]
mod tests;
