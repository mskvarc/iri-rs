//! The class-skip kernels, all of them, behind one interface for every target.
//!
//! - `runtime` takes the bytes, a start and a class of [`class`](crate::scan::class). It returns the index of the
//!   first byte at or after the start that is not in the class, or the length when there is none. Every class holds
//!   ASCII bytes only, so it also stops at every byte from `0x80` up.
//! - `onward` takes a run on from an escape or a character beyond ASCII, with a second parameter, `U`, for a run of an
//!   IRI. It passes each escape whose `%` and digits lie in one of its steps, and in an IRI each byte beyond ASCII that
//!   its lead byte settles. It returns its start where it cannot run. Otherwise it returns an index where the scanner
//!   goes on: a byte that ends the run, or a `%` or a byte from `0x80` up, which the scanner settles.
//! - `whole` takes a whole text, with a parameter, `U`, for an IRI. It returns the [`Ends`] of the components or the
//!   first fault, both as the scanner finds them, or leaves the text to the scanner.
//! - `assert_agree` checks every kernel that the CPU has against the table, for the tests and the fuzz targets, and
//!   `assert_whole_agrees` checks `whole` against the scanner.
//!
//! [`scalar`] holds the byte table and SWAR, which every target has and constant evaluation runs. On little-endian
//! `aarch64` with NEON and on `x86_64` with SSE2 the run-time scanner takes the SIMD kernels of `simd`. On other
//! targets, under Miri and with `--cfg iri_rs_scalar` it takes the dispatcher of `portable` over the scalar ones. With
//! `--cfg iri_rs_miri_simd` Miri takes the SIMD kernels of the level that the target features name. The module `lanes` of
//! the operations tells the same builds apart.

use crate::{error::Component, layout::Layout};

/// Builds the items of the first block under the condition, and those of the second otherwise.
macro_rules! cfg_if {
    (if #[cfg $condition:tt] { $($with:item)* } else { $($without:item)* }) => {
        $(#[cfg $condition] $with)*
        $(#[cfg(not $condition)] $without)*
    };
}

pub(crate) mod scalar;

// The modules of `simd` rely on this condition and test only the architecture.
cfg_if! {
    if #[cfg(all(
        not(any(all(miri, not(iri_rs_miri_simd)), iri_rs_scalar)),
        any(
            all(target_arch = "aarch64", target_feature = "neon", target_endian = "little"),
            all(target_arch = "x86_64", target_feature = "sse2")
        )
    ))] {
        mod simd;
        use crate::scan::kernels::simd as target;
        #[cfg(all(target_arch = "x86_64", feature = "alloc"))]
        pub(crate) use crate::scan::kernels::simd::Level;
    } else {
        mod portable;
        use crate::scan::kernels::portable as target;
    }
}

#[cfg(any(test, iri_rs_fuzzing))]
pub(crate) use target::{assert_agree, assert_whole_agrees};
pub(crate) use target::{onward, runtime, whole};

/// What the kernel `whole` found in a text: the ends of its components, a fault, or nothing. It is two words, which a
/// function returns in registers, where a [`Layout`] in an `Option` goes through memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ends {
    /// The ends of the scheme, in the low half, and of the authority. With [`OPEN`](Ends::OPEN) the text has no layout
    /// here, and the low half of a fault holds the end of the scheme.
    front: u64,
    /// The ends of the path, in the low half, and of the query. For a fault the offset and the number of the component.
    back: u64,
}

impl Ends {
    /// The bit of `front` that no end reaches in a text of up to [`LONGEST`](Ends::LONGEST) bytes.
    pub(crate) const OPEN: u64 = 1 << 63;

    /// The length of the longest text that the kernel `whole` takes, 2 GiB less 1 byte.
    pub(crate) const LONGEST: usize = usize::MAX >> usize::BITS.saturating_sub(31);

    /// A text that the scanner has to take.
    pub(crate) const UNSETTLED: Ends = Ends { front: u64::MAX, back: 0 };

    /// The layout of the text, where it has one.
    #[inline]
    pub(crate) const fn layout(self) -> Option<Layout> {
        if self.front & Ends::OPEN != 0 {
            return None;
        }
        let ([scheme_end, authority_end], [path_end, query_end]) = (halves(self.front), halves(self.back));
        Some(Layout::fitted(scheme_end, authority_end, path_end, query_end))
    }

    /// The end of the scheme, the offset and the component of the fault of the text, where it is known.
    #[inline]
    pub(crate) const fn fault(self) -> Option<(usize, usize, Component)> {
        if self.front & Ends::OPEN == 0 || self.front == Ends::UNSETTLED.front {
            return None;
        }
        let ([scheme_end, _], [offset, component]) = (halves(self.front), halves(self.back));
        let component = match component {
            0 => Component::Path,
            1 => Component::Query,
            2 => Component::Fragment,
            3 => Component::Host,
            _ => Component::UserInfo,
        };
        Some((scheme_end, offset, component))
    }
}

/// The low and the high 32 bits of `word`.
#[inline]
const fn halves(word: u64) -> [usize; 2] {
    let bytes = word.to_le_bytes();
    [
        u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize,
        u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize,
    ]
}

#[cfg(test)]
mod tests;
