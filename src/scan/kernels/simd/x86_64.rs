//! The `x86_64` kernels: SSE2 range compares, the SSSE3 nibble lookup, and AVX2 with 32-byte steps, or 16-byte steps on
//! input shorter than 32 bytes. The SSSE3 and AVX2 kernels onward also pass escapes, and in an IRI the bytes beyond
//! ASCII that their lead byte settles.

pub(crate) mod whole;
pub(crate) mod whole_ssse3;

use core::arch::x86_64::{
    __m128i,
    __m256i,
    _mm_add_epi8,
    _mm_and_si128,
    _mm_cmpeq_epi8,
    _mm_cmpgt_epi8,
    _mm_movemask_epi8,
    _mm_set_epi64x,
    _mm_set1_epi8,
    _mm_setzero_si128,
    _mm_shuffle_epi8,
    _mm_srli_epi16,
    _mm256_and_si256,
    _mm256_cmpeq_epi8,
    _mm256_movemask_epi8,
    _mm256_set_epi64x,
    _mm256_set1_epi8,
    _mm256_setzero_si256,
    _mm256_shuffle_epi8,
    _mm256_srli_epi16,
};

use crate::{
    scan::{
        class::HEX,
        kernels::{
            scalar::{StopRanges, stop_ranges, table},
            simd::{
                Tables,
                beyond::{TEXT, table_run},
                chunk,
            },
        },
    },
    word::word,
};

/// The stop ranges of the class `K`, computed once per class.
struct Ranges<const K: u8>;

impl<const K: u8> Ranges<K> {
    /// The ranges of bytes outside `K`.
    const STOPS: StopRanges = stop_ranges(K, u8::MAX);
}

/// The 16 bytes from `at`, from the two safe `u64` words of one checked chunk, which compile to one `movdqu`.
#[inline]
#[target_feature(enable = "sse2")]
fn load16(bytes: &[u8], at: usize) -> __m128i {
    let chunk = chunk::<16>(bytes, at);
    _mm_set_epi64x(word(&chunk, 8).cast_signed(), word(&chunk, 0).cast_signed())
}

/// The 32 bytes from `at`, from the four safe `u64` words of one checked chunk, which compile to one `vmovdqu`.
#[inline]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
fn load32(bytes: &[u8], at: usize) -> __m256i {
    let chunk = chunk::<32>(bytes, at);
    _mm256_set_epi64x(
        word(&chunk, 24).cast_signed(),
        word(&chunk, 16).cast_signed(),
        word(&chunk, 8).cast_signed(),
        word(&chunk, 0).cast_signed(),
    )
}

/// The 16-bit mask of the bytes of `chunk` that stop a skip over `K`, by one add and one signed compare per stop range.
#[inline]
#[target_feature(enable = "sse2")]
fn sse2_stops<const K: u8>(chunk: __m128i) -> u32 {
    let ranges = &Ranges::<K>::STOPS;
    let mut pass = _mm_cmpeq_epi8(chunk, chunk);
    let mut index = 0;
    while index < ranges.count {
        let (low, high) = (ranges.low[index], ranges.high[index]);
        // `x - low` with bit 7 flipped is above `high - low` with bit 7 flipped, as signed bytes, iff x is outside the
        // range.
        let shifted = _mm_add_epi8(chunk, _mm_set1_epi8(0x80u8.wrapping_sub(low).cast_signed()));
        pass = _mm_and_si128(pass, _mm_cmpgt_epi8(shifted, _mm_set1_epi8(((high - low) ^ 0x80).cast_signed())));
        index += 1;
    }
    !_mm_movemask_epi8(pass).cast_unsigned() & 0xFFFF
}

/// The 16-bit mask of the bytes of `chunk` that stop a skip over `K` in a run of an IRI (`U`) or of a URI, by nibble
/// lookup.
#[inline]
#[target_feature(enable = "ssse3")]
fn ssse3_stops<const K: u8, const U: bool>(chunk: __m128i) -> u32 {
    let tables = &Tables::<K, U>::NIBBLES;
    let low = load16(&tables.low, 0);
    let high = load16(&tables.high, 0);
    let nibble = _mm_set1_epi8(0x0F);
    // `pshufb` reads bits 0 to 3 of an index and gives 0 where bit 7 is set, which is a stop in a run of a URI, so that
    // run needs no mask of the low nibble.
    let low_index = if U { _mm_and_si128(chunk, nibble) } else { chunk };
    let low_bits = _mm_shuffle_epi8(low, low_index);
    let high_bits = _mm_shuffle_epi8(high, _mm_and_si128(_mm_srli_epi16::<4>(chunk), nibble));
    let stop = _mm_cmpeq_epi8(_mm_and_si128(low_bits, high_bits), _mm_setzero_si128());
    _mm_movemask_epi8(stop).cast_unsigned()
}

/// The 32-bit mask of the bytes of `chunk` that stop a skip over `K` in a run of an IRI (`U`) or of a URI, by nibble
/// lookup.
#[inline]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
fn avx2_stops<const K: u8, const U: bool>(chunk: __m256i) -> u32 {
    let tables = &Tables::<K, U>::NIBBLES;
    let (low_lo, low_hi) = (word(&tables.low, 0), word(&tables.low, 8));
    let (high_lo, high_hi) = (word(&tables.high, 0), word(&tables.high, 8));
    let low = _mm256_set_epi64x(low_hi.cast_signed(), low_lo.cast_signed(), low_hi.cast_signed(), low_lo.cast_signed());
    let high = _mm256_set_epi64x(high_hi.cast_signed(), high_lo.cast_signed(), high_hi.cast_signed(), high_lo.cast_signed());
    let nibble = _mm256_set1_epi8(0x0F);
    // As in `ssse3_stops`, a run of a URI needs no mask of the low nibble.
    let low_index = if U { _mm256_and_si256(chunk, nibble) } else { chunk };
    let low_bits = _mm256_shuffle_epi8(low, low_index);
    let high_bits = _mm256_shuffle_epi8(high, _mm256_and_si256(_mm256_srli_epi16::<4>(chunk), nibble));
    let stop = _mm256_cmpeq_epi8(_mm256_and_si256(low_bits, high_bits), _mm256_setzero_si256());
    _mm256_movemask_epi8(stop).cast_unsigned()
}

/// The 16-bit mask of the `%` bytes of `chunk` that begin an escape whose two hex digits lie in `chunk`.
#[inline]
#[target_feature(enable = "ssse3")]
fn ssse3_escapes(chunk: __m128i) -> u32 {
    let percent = _mm_movemask_epi8(_mm_cmpeq_epi8(chunk, _mm_set1_epi8(b'%'.cast_signed()))).cast_unsigned();
    let hex = !ssse3_stops::<HEX, false>(chunk) & 0xFFFF;
    percent & hex >> 1 & hex >> 2
}

/// The 32 bytes from `at` as two halves of 16, from the four safe `u64` words of one checked chunk, for the 32-byte
/// steps of the SSSE3 kernel onward.
#[inline]
#[target_feature(enable = "ssse3")]
fn load16x2(bytes: &[u8], at: usize) -> (__m128i, __m128i) {
    let chunk = chunk::<32>(bytes, at);
    (
        _mm_set_epi64x(word(&chunk, 8).cast_signed(), word(&chunk, 0).cast_signed()),
        _mm_set_epi64x(word(&chunk, 24).cast_signed(), word(&chunk, 16).cast_signed()),
    )
}

/// The 32-bit mask of the bytes of the two halves `chunk` that stop a skip over `K` in a run of an IRI (`U`) or of a
/// URI.
#[inline]
#[target_feature(enable = "ssse3")]
fn ssse3x2_stops<const K: u8, const U: bool>(chunk: (__m128i, __m128i)) -> u32 {
    ssse3_stops::<K, U>(chunk.0) | ssse3_stops::<K, U>(chunk.1) << 16
}

/// The 32-bit mask of the `%` bytes of the two halves `chunk` that begin an escape whose two hex digits lie in them.
#[inline]
#[target_feature(enable = "ssse3")]
fn ssse3x2_escapes(chunk: (__m128i, __m128i)) -> u32 {
    let percent_sign = _mm_set1_epi8(b'%'.cast_signed());
    let percent = _mm_movemask_epi8(_mm_cmpeq_epi8(chunk.0, percent_sign)).cast_unsigned()
        | _mm_movemask_epi8(_mm_cmpeq_epi8(chunk.1, percent_sign)).cast_unsigned() << 16;
    let hex = !ssse3x2_stops::<HEX, false>(chunk);
    percent & hex >> 1 & hex >> 2
}

/// The 32-bit mask of the `%` bytes of `chunk` that begin an escape whose two hex digits lie in `chunk`.
#[inline]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
fn avx2_escapes(chunk: __m256i) -> u32 {
    let percent = _mm256_movemask_epi8(_mm256_cmpeq_epi8(chunk, _mm256_set1_epi8(b'%'.cast_signed()))).cast_unsigned();
    let hex = !avx2_stops::<HEX, false>(chunk);
    percent & hex >> 1 & hex >> 2
}

/// The stop mask `$mask` of the chunk `$chunk`, shifted right by `$shift` so that bit 0 stands for the byte at `$base`.
/// In a kernel onward (`$onward`) over a class of [`TEXT`], which holds every hex digit, where the first stop is a `%`,
/// the `%` of each escape that `$escapes` finds in the chunk is cleared, so the run goes on past them. An escape that
/// the end of the chunk cuts stays a stop.
macro_rules! settle {
    ($bytes:ident, $chunk:ident, $mask:expr, $shift:expr, $base:expr, $escapes:expr, $onward:literal) => {{
        let mask: u64 = $mask;
        if $onward && K & TEXT != 0 && mask != 0 && $bytes.get($base + mask.trailing_zeros() as usize) == Some(&b'%') {
            mask & !(u64::from($escapes($chunk)) >> $shift)
        } else {
            mask
        }
    }};
}

/// Whether the stop `$stop` of a kernel onward (`$onward`) over a class of [`TEXT`] is a `%` whose digits the end of
/// the step of `$width` bytes from `$step` cuts, with more input after the step. Such a `%` starts the next step.
macro_rules! cut {
    ($bytes:ident, $stop:expr, $step:expr, $width:literal, $onward:literal) => {
        $onward && K & TEXT != 0 && $stop + 2 >= $step + $width && $step + $width < $bytes.len() && $bytes[$stop] == b'%'
    };
}

/// Writes the loop of a kernel: `$width`-byte steps from `$start` with the stop mask `$stops` of the chunk `$load`
/// reads, and one overlapping step at the end. With `$window`, the first step is a window that ends no later than the
/// input, so a run shorter than one step takes one load and no branch on its length, and only input shorter than one
/// step runs `$table`. Without it, input shorter than one step from `$start` runs `$table`. A kernel onward (`$onward`)
/// passes the escapes that `$escapes` finds, and goes on from an escape that the end of a step cuts.
macro_rules! steps {
    (
        $bytes:ident, $start:ident, $width:literal, $load:ident, $stops:expr, $escapes:expr, $window:literal,
        $onward:literal, $table:expr
    ) => {{
        let len = $bytes.len();
        if len < $width || (!$window && len < $start + $width) {
            return $table($bytes, $start);
        }
        let mut at = $start;
        if $window {
            let window = if $start < len - $width { $start } else { len - $width };
            let chunk = $load($bytes, window);
            // The shift reaches the width of the step where `$start` is the end of the input, so it runs on 64 bits.
            let shift = $start - window;
            let mask = settle!($bytes, chunk, u64::from($stops(chunk)) >> shift, shift, $start, $escapes, $onward);
            at = window + $width;
            if mask != 0 {
                let stop = $start + mask.trailing_zeros() as usize;
                if !cut!($bytes, stop, window, $width, $onward) {
                    return stop;
                }
                at = stop;
            }
        }
        while at + $width <= len {
            let chunk = $load($bytes, at);
            let mask = settle!($bytes, chunk, u64::from($stops(chunk)), 0, at, $escapes, $onward);
            if mask != 0 {
                let stop = at + mask.trailing_zeros() as usize;
                if !cut!($bytes, stop, at, $width, $onward) {
                    return stop;
                }
                at = stop;
                continue;
            }
            at += $width;
        }
        if at < len {
            let last = len - $width;
            let chunk = $load($bytes, last);
            let mask = settle!($bytes, chunk, u64::from($stops(chunk)), 0, last, $escapes, $onward);
            if mask != 0 {
                return last + mask.trailing_zeros() as usize;
            }
        }
        len
    }};
}

/// The SSE2 skip kernel over the class `K`: range compares, 16 bytes per step. It takes no window, because its range
/// compares cost more than the table on a short run (measured).
#[inline]
#[target_feature(enable = "sse2")]
pub(crate) fn sse2<const K: u8>(bytes: &[u8], start: usize) -> usize {
    steps!(bytes, start, 16, load16, sse2_stops::<K>, |_| 0_u32, false, false, table::<K>)
}

/// The SSSE3 skip kernel over the class `K`: nibble lookup, 16 bytes per step.
#[inline]
#[target_feature(enable = "ssse3")]
pub(crate) fn ssse3<const K: u8>(bytes: &[u8], start: usize) -> usize {
    steps!(bytes, start, 16, load16, ssse3_stops::<K, false>, ssse3_escapes, true, false, table::<K>)
}

/// The SSSE3 kernel onward over the class `K` in a run of an IRI (`U`) or of a URI. Its steps take 32 bytes, as two
/// halves of 16, so that a run of escapes ends a step as seldom as in the AVX2 kernel, or 16 bytes where the input is
/// shorter than 32 bytes. With 16-byte steps, a run of escapes took two chunks for each of the AVX2 kernel, and
/// `pct_utf8` ran 10% to 17% slower than without the kernel onward (measured).
#[inline]
#[target_feature(enable = "ssse3")]
pub(crate) fn ssse3_onward<const K: u8, const U: bool>(bytes: &[u8], start: usize) -> usize {
    if bytes.len() < 32 {
        steps!(bytes, start, 16, load16, ssse3_stops::<K, U>, ssse3_escapes, true, true, table_run::<K, U>)
    } else {
        steps!(
            bytes,
            start,
            32,
            load16x2,
            ssse3x2_stops::<K, U>,
            ssse3x2_escapes,
            true,
            true,
            table_run::<K, U>
        )
    }
}

/// The AVX2 skip kernel over the class `K`: nibble lookup in 32-byte steps, or in 16-byte steps where the input is
/// shorter than 32 bytes. The choice follows the length of the input and not of the run, which varies more.
#[inline]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub(crate) fn avx2<const K: u8>(bytes: &[u8], start: usize) -> usize {
    if bytes.len() < 32 {
        steps!(bytes, start, 16, load16, ssse3_stops::<K, false>, ssse3_escapes, true, false, table::<K>)
    } else {
        steps!(bytes, start, 32, load32, avx2_stops::<K, false>, avx2_escapes, true, false, table::<K>)
    }
}

/// The AVX2 kernel onward over the class `K` in a run of an IRI (`U`) or of a URI, in 32-byte steps, or in 16-byte
/// steps where the input is shorter than 32 bytes.
#[inline]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub(crate) fn avx2_onward<const K: u8, const U: bool>(bytes: &[u8], start: usize) -> usize {
    if bytes.len() < 32 {
        steps!(bytes, start, 16, load16, ssse3_stops::<K, U>, ssse3_escapes, true, true, table_run::<K, U>)
    } else {
        steps!(bytes, start, 32, load32, avx2_stops::<K, U>, avx2_escapes, true, true, table_run::<K, U>)
    }
}
