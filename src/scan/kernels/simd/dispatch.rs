//! The dispatcher of the SIMD kernels, and the one place that calls them.
//!
//! Each call names the `cfg` or the run-time detection that guarantees the kernel's feature.
#![expect(unsafe_code, reason = "calls of target-feature kernels whose feature is checked")]

#[cfg(target_arch = "aarch64")]
use crate::scan::kernels::simd::aarch64;
#[cfg(target_arch = "x86_64")]
use crate::scan::kernels::simd::{level::Level, x86_64};
use crate::scan::{
    class::is,
    kernels::{
        Ends,
        scalar::{LONG_FROM, short},
    },
};
#[cfg(any(test, iri_rs_fuzzing))]
use crate::{
    charset::{Ascii, Unicode},
    scan::kernels::simd::{beyond::assert_onward, whole::assert_ends},
};

/// The class-skip kernel of the run-time scanner. A stop at the first byte costs one table lookup. On `aarch64` the
/// NEON kernel runs from there on any input of 16 bytes or more, with one load of the input's last 16 bytes for a short
/// remainder, and the table runs on shorter input. On `x86_64` the SIMD kernel runs from 16 remaining bytes, and on any
/// input of 32 bytes or more, where a short remainder takes one window that ends at the end of the input. That window
/// removes the branch misses of the table's exit on real lists of URLs, and costs a few nanoseconds on one short text
/// parsed again and again (measured). SWAR runs in constant evaluation only, because on the run-time scanner the table
/// beats it below 16 bytes and the SIMD kernels beat it above. It always inlines: as a call of its own, which LLVM made
/// of it for the larger scanner of the IRI charset, its call and setup cost more than the stop at the first byte it
/// settles.
#[expect(clippy::inline_always, reason = "measured: LLVM leaves it out of line in the scanner of the IRI charset")]
#[inline(always)]
pub(crate) fn runtime<const K: u8>(bytes: &[u8], start: usize) -> usize {
    let rest = bytes.len().saturating_sub(start);
    if rest == 0 || !is(bytes[start], K) {
        return start;
    }
    if rest >= LONG_FROM || bytes.len() >= WINDOW_FROM {
        wide::<K>(bytes, start)
    } else {
        short::<K>(bytes, start)
    }
}

/// The input length from which the SIMD kernel takes a remainder shorter than 16 bytes in one window that ends at the
/// end of the input: 16 bytes on `aarch64`, and 32 on `x86_64`, where the window is one AVX2 load on a CPU with AVX2.
const WINDOW_FROM: usize = if cfg!(target_arch = "aarch64") { 16 } else { 32 };

/// The SIMD kernel on `aarch64`: the NEON nibble lookup.
#[cfg(target_arch = "aarch64")]
#[inline]
fn wide<const K: u8>(bytes: &[u8], start: usize) -> usize {
    // SAFETY: the `cfg` on this module guarantees NEON, which the kernel enables.
    unsafe { aarch64::skip::<K>(bytes, start) }
}

/// The kernel onward from the escape or the character beyond ASCII at `start` on `x86_64`, the AVX2 or the SSSE3 kernel
/// that passes the escapes of each step and in an IRI (`U`) the characters that their lead byte settles. It returns
/// `start` on input shorter than 16 bytes and on a CPU without SSSE3.
#[cfg(target_arch = "x86_64")]
#[inline]
pub(crate) fn onward<const K: u8, const U: bool>(bytes: &[u8], start: usize) -> usize {
    if bytes.len() < 16 {
        return start;
    }
    match Level::current() {
        // SAFETY: `Level::current()` gives a level only where its features are enabled at compile time or detected at
        // run time.
        Level::Avx2 => unsafe { x86_64::avx2_onward::<K, U>(bytes, start) },
        // SAFETY: as above.
        Level::Ssse3 => unsafe { x86_64::ssse3_onward::<K, U>(bytes, start) },
        Level::Sse2 => start,
    }
}

/// The kernel onward from the escape or the character beyond ASCII at `start` on `aarch64`, the NEON kernel that passes
/// the escapes of each step and in an IRI (`U`) the characters that their lead byte settles. It returns `start` on
/// input shorter than 16 bytes.
#[cfg(target_arch = "aarch64")]
#[inline]
pub(crate) fn onward<const K: u8, const U: bool>(bytes: &[u8], start: usize) -> usize {
    if bytes.len() < 16 {
        start
    } else {
        // SAFETY: the `cfg` on this module guarantees NEON, which the kernel enables.
        unsafe { aarch64::onward::<K, U>(bytes, start) }
    }
}

/// The SIMD kernel on `x86_64`: the AVX2 kernel where the CPU has AVX2, the SSSE3 nibble lookup where it has SSSE3, and
/// SSE2 range compares otherwise.
#[cfg(target_arch = "x86_64")]
#[inline]
fn wide<const K: u8>(bytes: &[u8], start: usize) -> usize {
    match Level::current() {
        // SAFETY: `Level::current()` gives a level only where its features are enabled at compile time or detected at
        // run time.
        Level::Avx2 => unsafe { x86_64::avx2::<K>(bytes, start) },
        // SAFETY: as above.
        Level::Ssse3 => unsafe { x86_64::ssse3::<K>(bytes, start) },
        // SAFETY: the `cfg` on this module guarantees SSE2, which the kernel enables.
        Level::Sse2 => unsafe { x86_64::sse2::<K>(bytes, start) },
    }
}

/// The whole-text scan of a text of 1 to [`Ends::LONGEST`] bytes, on `aarch64` with NEON. With `U` it takes
/// characters beyond ASCII, and the bytes must be UTF-8.
#[cfg(target_arch = "aarch64")]
#[inline]
pub(crate) fn whole<const U: bool>(bytes: &[u8]) -> Ends {
    // SAFETY: the `cfg` on this module guarantees NEON, which the scan enables.
    unsafe { aarch64::whole::whole::<U>(bytes) }
}

/// The whole-text scan of a text of 1 to [`Ends::LONGEST`] bytes, on `x86_64` with AVX2 or SSSE3. A CPU without
/// them leaves every text to the scanner. With `U` it takes characters beyond ASCII, and the bytes must be UTF-8. AVX2
/// is one compare away, because every parse asks here, and most take a few nanoseconds.
#[cfg(target_arch = "x86_64")]
#[inline]
pub(crate) fn whole<const U: bool>(bytes: &[u8]) -> Ends {
    if Level::is_known_highest() {
        // SAFETY: the level is known only where its features are enabled at compile time or were detected.
        unsafe { x86_64::whole::whole::<U>(bytes) }
    } else {
        whole_below::<U>(bytes)
    }
}

/// [`whole`] where the CPU has a lower level, or on the first call, which finds the level. Without `std` the level is
/// a constant, and the call folds away.
#[cfg(target_arch = "x86_64")]
#[cfg_attr(feature = "std", inline(never))]
#[cfg_attr(not(feature = "std"), inline)]
fn whole_below<const U: bool>(bytes: &[u8]) -> Ends {
    match Level::current() {
        // SAFETY: `Level::current()` gives a level only where its features are enabled at compile time or detected at
        // run time.
        Level::Avx2 => unsafe { x86_64::whole::whole::<U>(bytes) },
        // SAFETY: as above.
        Level::Ssse3 => unsafe { x86_64::whole_ssse3::whole::<U>(bytes) },
        Level::Sse2 => Ends::UNSETTLED,
    }
}

/// Checks every SIMD kernel the CPU has over the class `K` from `start` against the table, and every kernel onward
/// against its contract, in a run of a URI and of an IRI. The dispatcher calls a SIMD kernel only on a long input, and
/// on a short one every kernel runs the table, so any length serves.
#[cfg(any(test, iri_rs_fuzzing))]
#[track_caller]
pub(crate) fn assert_agree<const K: u8>(bytes: &[u8], start: usize) {
    use crate::scan::kernels::scalar::table;

    let expected = table::<K>(bytes, start);
    assert_eq!(
        wide::<K>(bytes, start),
        expected,
        "the dispatched SIMD kernel on {bytes:?} from {start} over {K:#x}"
    );
    assert_onward::<K, false>(bytes, start, onward::<K, false>(bytes, start), "the kernel onward");
    assert_onward::<K, true>(bytes, start, onward::<K, true>(bytes, start), "the kernel onward");
    #[cfg(target_arch = "x86_64")]
    assert_x86_64_agree::<K>(bytes, start, expected);
}

/// Checks what the whole-text scan of every level that the CPU has gives for `text`, as an IRI and as a URI, against
/// the scanner. `unsafe` code relies on the layouts of the scan, so a new level belongs in here before anything calls
/// it.
#[cfg(any(test, iri_rs_fuzzing))]
#[track_caller]
pub(crate) fn assert_whole_agrees(text: &str) {
    if !(1..=Ends::LONGEST).contains(&text.len()) {
        return;
    }
    let bytes = text.as_bytes();
    assert_ends::<Unicode>(text, whole::<true>(bytes), "the dispatched scan");
    assert_ends::<Ascii>(text, whole::<false>(bytes), "the dispatched scan");
    #[cfg(target_arch = "x86_64")]
    assert_x86_64_whole_agrees(text);
}

/// Checks the whole-text scan of each `x86_64` level that the CPU has, whichever the dispatcher picks.
#[cfg(all(target_arch = "x86_64", any(test, iri_rs_fuzzing)))]
#[track_caller]
fn assert_x86_64_whole_agrees(text: &str) {
    let bytes = text.as_bytes();
    if Level::detect() >= Level::Ssse3 {
        // SAFETY: SSSE3 was detected just now.
        assert_ends::<Unicode>(text, unsafe { x86_64::whole_ssse3::whole::<true>(bytes) }, "the SSSE3 scan");
        // SAFETY: SSSE3 was detected just now.
        assert_ends::<Ascii>(text, unsafe { x86_64::whole_ssse3::whole::<false>(bytes) }, "the SSSE3 scan");
    }
    if Level::detect() >= Level::Avx2 {
        // SAFETY: every feature of the scan was detected just now.
        assert_ends::<Unicode>(text, unsafe { x86_64::whole::whole::<true>(bytes) }, "the AVX2 scan");
        // SAFETY: every feature of the scan was detected just now.
        assert_ends::<Ascii>(text, unsafe { x86_64::whole::whole::<false>(bytes) }, "the AVX2 scan");
    }
}

/// Checks each `x86_64` kernel the CPU has, whichever the dispatcher picks, against the table's answer `expected`.
#[cfg(all(target_arch = "x86_64", any(test, iri_rs_fuzzing)))]
#[track_caller]
fn assert_x86_64_agree<const K: u8>(bytes: &[u8], start: usize, expected: usize) {
    // SAFETY: the `cfg` on this module guarantees SSE2, which the kernel enables.
    assert_eq!(unsafe { x86_64::sse2::<K>(bytes, start) }, expected, "SSE2");
    if Level::detect() >= Level::Ssse3 {
        // SAFETY: SSSE3 was detected just now.
        assert_eq!(unsafe { x86_64::ssse3::<K>(bytes, start) }, expected, "SSSE3");
        // SAFETY: SSSE3 was detected just now.
        assert_onward::<K, false>(bytes, start, unsafe { x86_64::ssse3_onward::<K, false>(bytes, start) }, "SSSE3 onward");
        // SAFETY: SSSE3 was detected just now.
        assert_onward::<K, true>(bytes, start, unsafe { x86_64::ssse3_onward::<K, true>(bytes, start) }, "SSSE3 onward");
    }
    if Level::detect() >= Level::Avx2 {
        // SAFETY: AVX2 was detected just now.
        assert_eq!(unsafe { x86_64::avx2::<K>(bytes, start) }, expected, "AVX2");
        // SAFETY: AVX2 was detected just now.
        assert_onward::<K, false>(bytes, start, unsafe { x86_64::avx2_onward::<K, false>(bytes, start) }, "AVX2 onward");
        // SAFETY: AVX2 was detected just now.
        assert_onward::<K, true>(bytes, start, unsafe { x86_64::avx2_onward::<K, true>(bytes, start) }, "AVX2 onward");
    }
}
