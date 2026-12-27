//! The class-skip kernels, all of them, behind one interface for every target.
//!
//! - `runtime` takes the bytes, a start and a class of [`class`](crate::scan::class). It returns the index of the
//!   first byte at or after the start that is not in the class, or the length when there is none. Every class holds
//!   ASCII bytes only, so it also stops at every byte from `0x80` up.
//! - `onward` takes a run on from an escape or a character beyond ASCII, with a second parameter, `U`, for a run of an
//!   IRI. It passes each escape whose `%` and digits lie in one of its steps, and in an IRI each byte beyond ASCII that
//!   its lead byte settles. It returns its start where it cannot run. Otherwise it returns an index where the scanner
//!   goes on: a byte that ends the run, or a `%` or a byte from `0x80` up, which the scanner settles.
//! - `assert_agree` checks every kernel that the CPU has against the table, for the tests and the fuzz targets.
//!
//! [`scalar`] holds the byte table and SWAR, which every target has and constant evaluation runs. On little-endian
//! `aarch64` with NEON and on `x86_64` with SSE2 the run-time scanner takes the SIMD kernels of `simd`. On other
//! targets, under Miri and with `--cfg iri_rs_scalar` it takes the dispatcher of `portable` over the scalar ones. No
//! other module tells these builds apart.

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
        not(any(miri, iri_rs_scalar)),
        any(
            all(target_arch = "aarch64", target_feature = "neon", target_endian = "little"),
            all(target_arch = "x86_64", target_feature = "sse2")
        )
    ))] {
        mod simd;
        use crate::scan::kernels::simd as target;
    } else {
        mod portable;
        use crate::scan::kernels::portable as target;
    }
}

#[cfg(any(test, iri_rs_fuzzing))]
pub(crate) use target::assert_agree;
pub(crate) use target::{onward, runtime};

#[cfg(test)]
mod tests;
