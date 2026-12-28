//! The whole-text scan on NEON. The functions here are those that [`whole_scan`] asks of a level.
#![expect(unsafe_code, reason = "loads inside the text without a bounds check")]

use core::arch::aarch64::{
    uint8x16_t,
    vaddq_u8,
    vandq_u8,
    vbslq_u8,
    vceqq_u8,
    vceqzq_u8,
    vcgtq_u8,
    vcltq_u8,
    vcombine_u8,
    vcreate_u8,
    vdupq_n_u8,
    vdupq_n_u32,
    vdupq_n_u64,
    vget_lane_u64,
    vgetq_lane_u64,
    vld1q_u8,
    vmaxq_u8,
    vmaxvq_u8,
    vminq_u8,
    vminvq_u8,
    vorrq_u8,
    vpaddq_u8,
    vqtbl1q_u8,
    vqtbx1q_u8,
    vreinterpret_u64_u8,
    vreinterpretq_u8_u32,
    vreinterpretq_u8_u64,
    vreinterpretq_u16_u8,
    vreinterpretq_u64_u8,
    vshlq_n_u8,
    vshrn_n_u16,
    vshrq_n_u8,
    vsliq_n_u8,
    vsraq_n_u8,
    vsriq_n_u8,
    vsubq_u8,
    vtstq_u8,
    vuzp1q_u8,
    vuzp2q_u8,
};

use crate::scan::kernels::simd::{
    Nibbles,
    whole::{AtLeast, FILL, MARKS, PAIRS, short, whole_scan},
};

/// 32 bytes, as two registers.
type Half = (uint8x16_t, uint8x16_t);

/// A mask of a `Half` holds 2 bits for each byte.
const SHIFT: u32 = 1;

/// A mask of 16 bytes holds 4 bits for each byte.
const SHIFT16: u32 = 2;

/// 0 to 15.
const INDEX: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];

/// The 16 bytes of `bytes` from `at`.
///
/// # Safety
///
/// `at + 16` is at most the length of `bytes`.
#[inline]
#[target_feature(enable = "neon")]
unsafe fn load16(bytes: &[u8], at: usize) -> uint8x16_t {
    debug_assert!(at + 16 <= bytes.len(), "the caller keeps the load inside the text");
    // SAFETY: the caller keeps the offset inside the text.
    let from = unsafe { bytes.as_ptr().add(at) };
    // SAFETY: the caller has 16 bytes from there, and the load needs no alignment.
    unsafe { vld1q_u8(from) }
}

/// The 32 bytes of `bytes` from `at`.
///
/// # Safety
///
/// `at + 32` is at most the length of `bytes`.
#[inline]
#[target_feature(enable = "neon")]
unsafe fn load(bytes: &[u8], at: usize) -> Half {
    // SAFETY: the caller has 32 bytes from `at`.
    let first = unsafe { load16(bytes, at) };
    // SAFETY: the caller has 32 bytes from `at`.
    (first, unsafe { load16(bytes, at + 16) })
}

/// The 64 bytes of `bytes` from `at`.
///
/// # Safety
///
/// `at + 64` is at most the length of `bytes`.
#[inline]
#[target_feature(enable = "neon")]
unsafe fn load64(bytes: &[u8], at: usize) -> (Half, Half) {
    // SAFETY: the caller has 64 bytes from `at`.
    let first = unsafe { load(bytes, at) };
    // SAFETY: the caller has 64 bytes from `at`.
    (first, unsafe { load(bytes, at + 32) })
}

/// The table `table`.
#[inline]
#[target_feature(enable = "neon")]
fn table(table: &[u8; 16]) -> uint8x16_t {
    // SAFETY: the array holds 16 bytes.
    unsafe { load16(table, 0) }
}

/// 32 bytes [`FILL`].
#[inline]
#[target_feature(enable = "neon")]
fn fill() -> Half {
    (vdupq_n_u8(FILL), vdupq_n_u8(FILL))
}

/// A text of 1 to 16 bytes, filled up with [`FILL`].
#[inline]
#[target_feature(enable = "neon")]
fn single(bytes: &[u8]) -> uint8x16_t {
    let (head, tail) = short(bytes);
    vcombine_u8(vcreate_u8(head), vcreate_u8(tail))
}

/// A text of 16 to 31 bytes, filled up with [`FILL`].
#[inline]
#[target_feature(enable = "neon")]
fn partial(bytes: &[u8]) -> Half {
    let len = bytes.len();
    assert!(len >= 16, "a shorter text goes to `single`");
    // SAFETY: the text has 16 bytes.
    let first = unsafe { load16(bytes, 0) };
    // SAFETY: the text has 16 bytes.
    let last = unsafe { load16(bytes, len - 16) };
    // `last` starts `32 - len` bytes before offset 16, and `tbx` keeps the filling where the index is past its end.
    let back = 32_u8.saturating_sub(u8::try_from(len).unwrap_or(32));
    (first, vqtbx1q_u8(vdupq_n_u8(FILL), last, vaddq_u8(table(&INDEX), vdupq_n_u8(back))))
}

/// The first 32 bytes, or in a shorter text its first and its last 16, and how many bytes the two share.
#[inline]
#[target_feature(enable = "neon")]
fn head(text: AtLeast<'_, 17>) -> (Half, usize) {
    let bytes = text.bytes();
    let second = (bytes.len() - 16).min(16);
    // SAFETY: the text has more than 16 bytes.
    let first = unsafe { load16(bytes, 0) };
    // SAFETY: `second + 16` is at most the length of the text.
    ((first, unsafe { load16(bytes, second) }), 16 - second)
}

/// What `head` leaves of a text of up to 64 bytes: the last 16 bytes and the 16 from offset 32, or the last twice.
#[inline]
#[target_feature(enable = "neon")]
fn tail(text: AtLeast<'_, 17>) -> Half {
    let bytes = text.bytes();
    let last = bytes.len() - 16;
    // SAFETY: the text has more than 16 bytes, and the load starts at its last 16 at the latest.
    let first = unsafe { load16(bytes, last.min(32)) };
    // SAFETY: the text has more than 16 bytes.
    (first, unsafe { load16(bytes, last) })
}

/// The classes of 16 bytes in `low` and `high`.
#[inline]
#[target_feature(enable = "neon")]
fn lookup(chunk: uint8x16_t, low: uint8x16_t, high: uint8x16_t) -> uint8x16_t {
    vandq_u8(vqtbl1q_u8(low, vandq_u8(chunk, vdupq_n_u8(0x0F))), vqtbl1q_u8(high, vshrq_n_u8::<4>(chunk)))
}

/// The classes of 16 bytes in `tables`.
#[inline]
#[target_feature(enable = "neon")]
fn classify16(text: uint8x16_t, tables: &Nibbles) -> uint8x16_t {
    lookup(text, table(&tables.low), table(&tables.high))
}

/// The classes of 32 bytes in `tables`.
#[inline]
#[target_feature(enable = "neon")]
fn classify(text: Half, tables: &Nibbles) -> Half {
    let (low, high) = (table(&tables.low), table(&tables.high));
    (lookup(text.0, low, high), lookup(text.1, low, high))
}

/// The smaller class of each pair of bytes.
#[inline]
#[target_feature(enable = "neon")]
fn least(first: Half, second: Half) -> Half {
    (vminq_u8(first.0, second.0), vminq_u8(first.1, second.1))
}

/// Whether no class is 0.
#[inline]
#[target_feature(enable = "neon")]
fn all(classes: Half) -> bool {
    vminvq_u8(vminq_u8(classes.0, classes.1)) != 0
}

/// The mask with 4 bits for each byte of `bytes` that is `0xFF`, where the others are 0.
#[inline]
#[target_feature(enable = "neon")]
fn mask16(bytes: uint8x16_t) -> u64 {
    vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(vreinterpretq_u16_u8(bytes))))
}

/// The mask with 2 bits for each byte of `bytes` that is `0xFF`, where the others are 0.
#[inline]
#[target_feature(enable = "neon")]
fn mask(bytes: Half) -> u64 {
    let bits = vreinterpretq_u8_u32(vdupq_n_u32(0xC030_0C03));
    let nibbles = vpaddq_u8(vandq_u8(bytes.0, bits), vandq_u8(bytes.1, bits));
    vgetq_lane_u64::<0>(vreinterpretq_u64_u8(vpaddq_u8(nibbles, nibbles)))
}

/// The mask of the bytes equal to `byte`.
#[inline]
#[target_feature(enable = "neon")]
fn equal16(text: uint8x16_t, byte: u8) -> u64 {
    mask16(vceqq_u8(text, vdupq_n_u8(byte)))
}

/// The mask of the classes 0.
#[inline]
#[target_feature(enable = "neon")]
fn zeros16(classes: uint8x16_t) -> u64 {
    mask16(vceqzq_u8(classes))
}

/// The mask of the marks of [`PLAIN`] in 16 classes.
#[inline]
#[target_feature(enable = "neon")]
fn marks16(classes: uint8x16_t) -> u64 {
    mask16(vcgtq_u8(classes, vdupq_n_u8(0x1F)))
}

/// The mask of the marks of [`PLAIN`], which are the classes from `0x20` up.
#[inline]
#[target_feature(enable = "neon")]
fn marks(classes: Half) -> u64 {
    let unmarked = vdupq_n_u8(0x1F);
    mask((vcgtq_u8(classes.0, unmarked), vcgtq_u8(classes.1, unmarked)))
}

/// The mask of the classes 0.
#[inline]
#[target_feature(enable = "neon")]
fn zeros(classes: Half) -> u64 {
    mask((vceqzq_u8(classes.0), vceqzq_u8(classes.1)))
}

/// The mask of the bytes equal to `byte`.
#[inline]
#[target_feature(enable = "neon")]
fn same(text: Half, byte: u8) -> u64 {
    let byte = vdupq_n_u8(byte);
    mask((vceqq_u8(text.0, byte), vceqq_u8(text.1, byte)))
}

/// `0xFF` for each digit `0` to `9`, and 0 for any other byte.
#[inline]
#[target_feature(enable = "neon")]
fn digit_bytes(text: Half) -> Half {
    let (zero, ten) = (vdupq_n_u8(b'0'), vdupq_n_u8(10));
    (vcltq_u8(vsubq_u8(text.0, zero), ten), vcltq_u8(vsubq_u8(text.1, zero), ten))
}

/// The mask of the digits `0` to `9`.
#[inline]
#[target_feature(enable = "neon")]
fn digits(text: Half) -> u64 {
    mask(digit_bytes(text))
}

/// The bitmap of a text from that of two halves, the second of which starts at `second` and may repeat bytes of the
/// first.
#[inline]
const fn joined(bits: u64, second: usize) -> u64 {
    if second == 32 { bits } else { bits & 0xFFFF_FFFF | bits >> 32 << second }
}

/// The bitmaps of the marks of [`TEXT`]: `?` in bit 7, `#` in bit 5 and `%` in bit 3.
///
/// A bitmap for each mark by itself takes a compare, a mask and three additions of neighbours, 11 instructions for 64
/// bytes. Here the bytes go into four registers with every fourth byte, two steps gather the same bit of four
/// neighbours in one nibble, and the last one joins two nibbles, which takes 20 instructions for all three.
#[inline]
#[target_feature(enable = "neon")]
fn delimiters(first: Half, last: Half, second: usize) -> (u64, u64, u64) {
    let (first_even, first_odd) = (vuzp1q_u8(first.0, first.1), vuzp2q_u8(first.0, first.1));
    let (last_even, last_odd) = (vuzp1q_u8(last.0, last.1), vuzp2q_u8(last.0, last.1));
    let (byte_0, byte_2) = (vuzp1q_u8(first_even, last_even), vuzp2q_u8(first_even, last_even));
    let (byte_1, byte_3) = (vuzp1q_u8(first_odd, last_odd), vuzp2q_u8(first_odd, last_odd));
    // The odd bits of two bytes, side by side.
    let odd_bits = vdupq_n_u8(0xAA);
    let low_pair = vbslq_u8(odd_bits, byte_1, vshrq_n_u8::<1>(byte_0));
    let high_pair = vbslq_u8(odd_bits, byte_3, vshrq_n_u8::<1>(byte_2));
    // The bits 7 and 3 of four bytes, and their bits 5 and 1, each as a nibble.
    let upper_bits = vdupq_n_u8(0xCC);
    let bits_7_and_3 = vbslq_u8(upper_bits, high_pair, vshrq_n_u8::<2>(low_pair));
    let bits_5_and_1 = vbslq_u8(upper_bits, vshlq_n_u8::<2>(high_pair), low_pair);
    let (even, odd) = (vuzp1q_u8(bits_7_and_3, bits_5_and_1), vuzp2q_u8(bits_7_and_3, bits_5_and_1));
    let high_nibbles = vreinterpretq_u64_u8(vsriq_n_u8::<4>(odd, even));
    let low_nibbles = vreinterpretq_u64_u8(vsliq_n_u8::<4>(even, odd));
    (
        joined(vgetq_lane_u64::<0>(high_nibbles), second),
        joined(vgetq_lane_u64::<1>(high_nibbles), second),
        joined(vgetq_lane_u64::<0>(low_nibbles), second),
    )
}

/// The bitmap of the classes that are not 0.
#[inline]
#[target_feature(enable = "neon")]
fn members(first: Half, last: Half, second: usize) -> u64 {
    let bits = vreinterpretq_u8_u64(vdupq_n_u64(0x8040_2010_0804_0201));
    let first = vpaddq_u8(vandq_u8(vtstq_u8(first.0, first.0), bits), vandq_u8(vtstq_u8(first.1, first.1), bits));
    let last = vpaddq_u8(vandq_u8(vtstq_u8(last.0, last.0), bits), vandq_u8(vtstq_u8(last.1, last.1), bits));
    let nibbles = vpaddq_u8(first, last);
    joined(vgetq_lane_u64::<0>(vreinterpretq_u64_u8(vpaddq_u8(nibbles, nibbles))), second)
}

/// The bitmap of the bytes equal to `byte`.
#[inline]
#[target_feature(enable = "neon")]
fn equal(first: Half, last: Half, second: usize, byte: u8) -> u64 {
    let byte = vdupq_n_u8(byte);
    members(
        (vceqq_u8(first.0, byte), vceqq_u8(first.1, byte)),
        (vceqq_u8(last.0, byte), vceqq_u8(last.1, byte)),
        second,
    )
}

/// The classes of [`PLAIN`] or [`TEXT`] with 1 added for each byte beyond ASCII, whose class is 0. The bit of no mark
/// changes.
#[inline]
#[target_feature(enable = "neon")]
fn settled(classes: Half, text: Half) -> Half {
    (vsraq_n_u8::<7>(classes.0, text.0), vsraq_n_u8::<7>(classes.1, text.1))
}

/// Whether two halves hold a byte beyond ASCII.
#[inline]
#[target_feature(enable = "neon")]
fn beyond_ascii(first: Half, last: Half) -> bool {
    vmaxvq_u8(vmaxq_u8(vmaxq_u8(first.0, first.1), vmaxq_u8(last.0, last.1))) >= 0x80
}

/// Whether two halves of classes hold a mark of [`TEXT`].
#[inline]
#[target_feature(enable = "neon")]
fn marked(first: Half, last: Half) -> bool {
    let any = vorrq_u8(vorrq_u8(first.0, first.1), vorrq_u8(last.0, last.1));
    vmaxvq_u8(vandq_u8(any, vdupq_n_u8(MARKS))) != 0
}

/// Not 0 for each class of [`TEXT`] that is 0 or has a mark.
#[inline]
#[target_feature(enable = "neon")]
fn odd(classes: Half) -> Half {
    let marks = vdupq_n_u8(MARKS);
    (
        vorrq_u8(vceqzq_u8(classes.0), vandq_u8(classes.0, marks)),
        vorrq_u8(vceqzq_u8(classes.1), vandq_u8(classes.1, marks)),
    )
}

/// Whether two halves hold a lead byte that does not settle its character: `0xC2`, or one from `0xEE` up.
#[inline]
#[target_feature(enable = "neon")]
fn doubtful(first: Half, last: Half) -> bool {
    let most = vmaxq_u8(vmaxq_u8(first.0, first.1), vmaxq_u8(last.0, last.1));
    let c2 = vdupq_n_u8(0xC2);
    let two = vorrq_u8(
        vorrq_u8(vceqq_u8(first.0, c2), vceqq_u8(first.1, c2)),
        vorrq_u8(vceqq_u8(last.0, c2), vceqq_u8(last.1, c2)),
    );
    vmaxvq_u8(vorrq_u8(two, vcgtq_u8(most, vdupq_n_u8(0xED)))) != 0
}

/// Whether a byte of `first` and the byte at the same place of `second` are a pair of [`PAIRS`].
#[inline]
#[target_feature(enable = "neon")]
fn suspect(first: Half, second: Half) -> bool {
    let (first, second) = (classify(first, &PAIRS.first), classify(second, &PAIRS.second));
    vmaxvq_u8(vorrq_u8(vandq_u8(first.0, second.0), vandq_u8(first.1, second.1))) != 0
}

whole_scan! { #[target_feature(enable = "neon")] }
