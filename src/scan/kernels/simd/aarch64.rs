//! The NEON nibble-lookup kernel, and the kernel onward, which also passes escapes, and in an IRI the bytes beyond
//! ASCII that their lead byte settles.

pub(crate) mod whole;

use core::arch::aarch64::{
    uint8x16_t,
    vandq_u8,
    vceqq_u8,
    vdupq_n_u8,
    vdupq_n_u64,
    vget_lane_u64,
    vqtbl1q_u8,
    vreinterpret_u64_u8,
    vreinterpretq_u8_u64,
    vreinterpretq_u16_u8,
    vsetq_lane_u64,
    vshrn_n_u16,
    vshrq_n_u8,
    vtstq_u8,
};

use crate::{
    scan::{
        class::HEX,
        kernels::simd::{
            Tables,
            beyond::{TEXT, table_run},
            chunk,
        },
    },
    word::word,
};

/// The 16 bytes from `at`, from the two safe `u64` words of one checked chunk, which compile to one load.
#[inline]
#[target_feature(enable = "neon")]
fn load(bytes: &[u8], at: usize) -> uint8x16_t {
    let chunk = chunk::<16>(bytes, at);
    vreinterpretq_u8_u64(vsetq_lane_u64::<1>(word(&chunk, 8), vdupq_n_u64(word(&chunk, 0))))
}

/// The mask with 4 bits per byte of `bytes`, set where its byte is `0xFF`.
#[inline]
#[target_feature(enable = "neon")]
fn nibble_mask(bytes: uint8x16_t) -> u64 {
    vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(vreinterpretq_u16_u8(bytes))))
}

/// A mask with 4 bits per byte of `chunk`, set where the nibble tables `low` and `high` hold the byte. With the tables
/// of a class that is a member, and with those of its stop set a stop, so a kernel needs no negation.
#[inline]
#[target_feature(enable = "neon")]
fn held(chunk: uint8x16_t, low: uint8x16_t, high: uint8x16_t) -> u64 {
    let low_bits = vqtbl1q_u8(low, vandq_u8(chunk, vdupq_n_u8(0x0F)));
    let high_bits = vqtbl1q_u8(high, vshrq_n_u8::<4>(chunk));
    nibble_mask(vtstq_u8(low_bits, high_bits))
}

/// A mask with 4 bits per byte of `chunk`, set at each `%` that begins an escape whose two hex digits lie in `chunk`.
#[inline]
#[target_feature(enable = "neon")]
fn escapes(chunk: uint8x16_t) -> u64 {
    let tables = &Tables::<HEX, false>::NIBBLES;
    let digits = held(chunk, load(&tables.low, 0), load(&tables.high, 0));
    let percent = nibble_mask(vceqq_u8(chunk, vdupq_n_u8(b'%')));
    percent & digits >> 4 & digits >> 8
}

/// The stop mask `mask` of `chunk`, shifted right by `shift` bits so that it starts at the byte at `base`. In a kernel
/// onward (`O`) over a class of [`TEXT`], where its first stop is a `%`, the `%` of each escape in the chunk is
/// cleared, so the run goes on past them. An escape that the end of the chunk cuts stays a stop.
#[inline]
#[target_feature(enable = "neon")]
fn settle<const K: u8, const O: bool>(bytes: &[u8], chunk: uint8x16_t, mask: u64, shift: usize, base: usize) -> u64 {
    if O && K & TEXT != 0 && mask != 0 && bytes.get(base + (mask.trailing_zeros() / 4) as usize) == Some(&b'%') {
        mask & !(escapes(chunk) >> shift)
    } else {
        mask
    }
}

/// The NEON skip kernel over the class `K`, 16 bytes per step. The last load overlaps the one before it, whose bytes
/// are known to be in the class. Fewer than 16 bytes from `start` take one load of the last 16 bytes of the input, with
/// the bytes before `start` shifted out of the mask, and input shorter than 16 bytes in all runs the table.
#[inline]
#[target_feature(enable = "neon")]
pub(crate) fn skip<const K: u8>(bytes: &[u8], start: usize) -> usize {
    kernel::<K, false, false>(bytes, start)
}

/// The NEON kernel onward over the class `K` in a run of an IRI (`U`) or of a URI: [`skip`] that passes the escapes of
/// each step, and in an IRI the bytes beyond ASCII that their lead byte settles. An escape that the end of a step cuts
/// starts the next step.
#[inline]
#[target_feature(enable = "neon")]
pub(crate) fn onward<const K: u8, const U: bool>(bytes: &[u8], start: usize) -> usize {
    kernel::<K, U, true>(bytes, start)
}

/// [`skip`], and with `O` [`onward`], over the class `K` in a run of an IRI (`U`) or of a URI.
#[inline]
#[target_feature(enable = "neon")]
fn kernel<const K: u8, const U: bool, const O: bool>(bytes: &[u8], start: usize) -> usize {
    let len = bytes.len();
    let tables = &Tables::<K, U>::STOPS;
    let low = load(&tables.low, 0);
    let high = load(&tables.high, 0);
    if len < start + 16 {
        if len < 16 || start >= len {
            return table_run::<K, U>(bytes, start);
        }
        let last = len - 16;
        let chunk = load(bytes, last);
        let shift = 4 * (start - last);
        let mask = settle::<K, O>(bytes, chunk, held(chunk, low, high) >> shift, shift, start);
        return if mask != 0 { start + (mask.trailing_zeros() / 4) as usize } else { len };
    }
    let mut at = start;
    while at + 16 <= len {
        let chunk = load(bytes, at);
        let mask = settle::<K, O>(bytes, chunk, held(chunk, low, high), 0, at);
        if mask != 0 {
            let stop = at + (mask.trailing_zeros() / 4) as usize;
            // A `%` whose digits the end of the step cuts, with more input after the step, starts the next step.
            if O && K & TEXT != 0 && stop + 2 >= at + 16 && at + 16 < len && bytes[stop] == b'%' {
                at = stop;
                continue;
            }
            return stop;
        }
        at += 16;
    }
    if at < len {
        let last = len - 16;
        let chunk = load(bytes, last);
        let mask = settle::<K, O>(bytes, chunk, held(chunk, low, high), 0, last);
        if mask != 0 {
            return last + (mask.trailing_zeros() / 4) as usize;
        }
    }
    len
}
