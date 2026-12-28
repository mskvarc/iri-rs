//! The whole-text scan on AVX2. The functions here are those that [`whole_scan`] asks of a level.
//!
//! The scan itself also runs with BMI1, BMI2, LZCNT and POPCNT, because it works on bitmaps for the most part: `tzcnt`
//! and `blsr` find their bits, and `shlx` and `shrx` shift them without a detour through `cl`. It uses no `pext` and no
//! `pdep`, which some CPUs run in microcode.
#![expect(unsafe_code, reason = "loads inside the text without a bounds check")]

use core::arch::x86_64::{
    __m128i,
    __m256i,
    _mm_adds_epu8,
    _mm_and_si128,
    _mm_cmpeq_epi8,
    _mm_loadu_si128,
    _mm_movemask_epi8,
    _mm_or_si128,
    _mm_set_epi64x,
    _mm_set1_epi8,
    _mm_shuffle_epi8,
    _mm_srli_epi16,
    _mm256_adds_epu8,
    _mm256_and_si256,
    _mm256_broadcastsi128_si256,
    _mm256_castsi128_si256,
    _mm256_cmpeq_epi8,
    _mm256_cmpgt_epi8,
    _mm256_inserti128_si256,
    _mm256_loadu_si256,
    _mm256_max_epu8,
    _mm256_min_epu8,
    _mm256_movemask_epi8,
    _mm256_or_si256,
    _mm256_set1_epi8,
    _mm256_setzero_si256,
    _mm256_shuffle_epi8,
    _mm256_slli_epi16,
    _mm256_srli_epi16,
    _mm256_sub_epi8,
    _mm256_testz_si256,
};

use crate::scan::kernels::simd::{
    Nibbles,
    whole::{AtLeast, FILL, MARKS, PAIRS, short, whole_scan},
};

/// 32 bytes.
type Half = __m256i;

/// A mask of a `Half` holds 1 bit for each byte.
const SHIFT: u32 = 0;

/// A mask of 16 bytes holds 1 bit for each byte.
const SHIFT16: u32 = 0;

/// 0 to 15, and then an index that `pshufb` turns into 0.
pub(super) const INDEX: [u8; 32] = {
    let mut table = [0x80; 32];
    let mut at: u8 = 0;
    while at < 16 {
        table[at as usize] = at;
        at += 1;
    }
    table
};

/// 16 bytes 0, and then [`FILL`].
pub(super) const FILLING: [u8; 32] = {
    let mut table = [0; 32];
    let mut at = 16;
    while at < 32 {
        table[at] = FILL;
        at += 1;
    }
    table
};

/// The 16 bytes of `bytes` from `at`.
///
/// # Safety
///
/// `at + 16` is at most the length of `bytes`.
#[inline]
#[target_feature(enable = "avx2")]
unsafe fn load16(bytes: &[u8], at: usize) -> __m128i {
    debug_assert!(at + 16 <= bytes.len(), "the caller keeps the load inside the text");
    // SAFETY: the caller keeps the offset inside the text.
    let from = unsafe { bytes.as_ptr().add(at) };
    // SAFETY: the caller has 16 bytes from there, and the load needs no alignment.
    unsafe { _mm_loadu_si128(from.cast()) }
}

/// The 32 bytes of `bytes` from `at`.
///
/// # Safety
///
/// `at + 32` is at most the length of `bytes`.
#[inline]
#[target_feature(enable = "avx2")]
unsafe fn load(bytes: &[u8], at: usize) -> Half {
    debug_assert!(at + 32 <= bytes.len(), "the caller keeps the load inside the text");
    // SAFETY: the caller keeps the offset inside the text.
    let from = unsafe { bytes.as_ptr().add(at) };
    // SAFETY: the caller has 32 bytes from there, and the load needs no alignment.
    unsafe { _mm256_loadu_si256(from.cast()) }
}

/// The 64 bytes of `bytes` from `at`.
///
/// # Safety
///
/// `at + 64` is at most the length of `bytes`.
#[inline]
#[target_feature(enable = "avx2")]
unsafe fn load64(bytes: &[u8], at: usize) -> (Half, Half) {
    // SAFETY: the caller has 64 bytes from `at`.
    let first = unsafe { load(bytes, at) };
    // SAFETY: the caller has 64 bytes from `at`.
    (first, unsafe { load(bytes, at + 32) })
}

/// The table `table`.
#[inline]
#[target_feature(enable = "avx2")]
fn table(table: &[u8; 16]) -> __m128i {
    // SAFETY: the array holds 16 bytes.
    unsafe { load16(table, 0) }
}

/// 32 bytes [`FILL`].
#[inline]
#[target_feature(enable = "avx2")]
fn fill() -> Half {
    _mm256_set1_epi8(FILL.cast_signed())
}

/// A text of 1 to 16 bytes, filled up with [`FILL`].
#[inline]
#[target_feature(enable = "avx2")]
fn single(bytes: &[u8]) -> __m128i {
    let (head, tail) = short(bytes);
    _mm_set_epi64x(tail.cast_signed(), head.cast_signed())
}

/// A text of 16 to 31 bytes, filled up with [`FILL`].
#[inline]
#[target_feature(enable = "avx2")]
fn partial(bytes: &[u8]) -> Half {
    let len = bytes.len();
    assert!(len >= 16, "a shorter text goes to `single`");
    // `last` starts `back` bytes before offset 16, at most 16.
    let back = 32_usize.saturating_sub(len);
    // SAFETY: the text has 16 bytes.
    let first = unsafe { load16(bytes, 0) };
    // SAFETY: the text has 16 bytes.
    let last = unsafe { load16(bytes, len - 16) };
    // SAFETY: `back` is at most 16, and the table has 32 bytes.
    let index = unsafe { load16(&INDEX, back) };
    // SAFETY: `back` is at most 16, and the table has 32 bytes.
    let filling = unsafe { load16(&FILLING, back) };
    _mm256_inserti128_si256::<1>(_mm256_castsi128_si256(first), _mm_or_si128(_mm_shuffle_epi8(last, index), filling))
}

/// The first 32 bytes, or a shorter text of 16 bytes or more, filled up. No byte stands twice.
#[inline]
#[target_feature(enable = "avx2")]
fn head(text: AtLeast<'_, 17>) -> (Half, usize) {
    let bytes = text.bytes();
    if bytes.len() < 32 {
        return (partial(bytes), 0);
    }
    // SAFETY: the text has 32 bytes.
    (unsafe { load(bytes, 0) }, 0)
}

/// What `head` leaves of a text of up to 64 bytes: its last 32 bytes, or nothing of a shorter text.
#[inline]
#[target_feature(enable = "avx2")]
fn tail(text: AtLeast<'_, 17>) -> Half {
    let bytes = text.bytes();
    let len = bytes.len();
    if len < 32 {
        return fill();
    }
    // SAFETY: the text has 32 bytes.
    unsafe { load(bytes, len - 32) }
}

/// The classes of 32 bytes in `tables`, where `low` holds the low nibble of each byte.
#[inline]
#[target_feature(enable = "avx2")]
fn lookup(text: Half, low: Half, tables: &Nibbles) -> Half {
    let high = _mm256_and_si256(_mm256_srli_epi16::<4>(text), _mm256_set1_epi8(0x0F));
    _mm256_and_si256(
        _mm256_shuffle_epi8(_mm256_broadcastsi128_si256(table(&tables.low)), low),
        _mm256_shuffle_epi8(_mm256_broadcastsi128_si256(table(&tables.high)), high),
    )
}

/// The classes of 32 bytes in `tables`. A byte beyond ASCII has the class 0, because `pshufb` gives 0 where bit 7 of
/// the index is set, so the text itself serves as the index of the low nibbles.
#[inline]
#[target_feature(enable = "avx2")]
fn classify(text: Half, tables: &Nibbles) -> Half {
    lookup(text, text, tables)
}

/// The classes of 16 bytes in `tables`, as [`classify`] gives them.
#[inline]
#[target_feature(enable = "avx2")]
fn classify16(text: __m128i, tables: &Nibbles) -> __m128i {
    let high = _mm_and_si128(_mm_srli_epi16::<4>(text), _mm_set1_epi8(0x0F));
    _mm_and_si128(_mm_shuffle_epi8(table(&tables.low), text), _mm_shuffle_epi8(table(&tables.high), high))
}

/// The smaller class of each pair of bytes.
#[inline]
#[target_feature(enable = "avx2")]
fn least(first: Half, second: Half) -> Half {
    _mm256_min_epu8(first, second)
}

/// Whether no class is 0.
#[inline]
#[target_feature(enable = "avx2")]
fn all(classes: Half) -> bool {
    zeros(classes) == 0
}

/// Bit 7 of each byte.
#[inline]
#[target_feature(enable = "avx2")]
fn top_bits(bytes: Half) -> u64 {
    u64::from(_mm256_movemask_epi8(bytes).cast_unsigned())
}

/// The mask of the bytes equal to `byte`.
#[inline]
#[target_feature(enable = "avx2")]
fn equal16(text: __m128i, byte: u8) -> u64 {
    u64::from(_mm_movemask_epi8(_mm_cmpeq_epi8(text, _mm_set1_epi8(byte.cast_signed()))).cast_unsigned())
}

/// The mask of the classes 0.
#[inline]
#[target_feature(enable = "avx2")]
fn zeros16(classes: __m128i) -> u64 {
    equal16(classes, 0)
}

/// The mask of the marks of [`PLAIN`] in 16 classes, as [`marks`] finds them.
#[inline]
#[target_feature(enable = "avx2")]
fn marks16(classes: __m128i) -> u64 {
    u64::from(_mm_movemask_epi8(_mm_adds_epu8(classes, _mm_set1_epi8(0x60))).cast_unsigned())
}

/// The mask of the marks of [`PLAIN`], which are the classes from `0x20` up, with bit 32 set. A saturating sum with
/// `0x60` reaches bit 7 from there.
#[inline]
#[target_feature(enable = "avx2")]
fn marks(classes: Half) -> u64 {
    top_bits(_mm256_adds_epu8(classes, _mm256_set1_epi8(0x60))) | 1 << 32
}

/// The mask of the classes 0.
#[inline]
#[target_feature(enable = "avx2")]
fn zeros(classes: Half) -> u64 {
    top_bits(_mm256_cmpeq_epi8(classes, _mm256_setzero_si256()))
}

/// The mask of the bytes equal to `byte`.
#[inline]
#[target_feature(enable = "avx2")]
fn same(text: Half, byte: u8) -> u64 {
    top_bits(_mm256_cmpeq_epi8(text, _mm256_set1_epi8(byte.cast_signed())))
}

/// `0xFF` for each digit `0` to `9`, and 0 for any other byte.
#[inline]
#[target_feature(enable = "avx2")]
fn digit_bytes(text: Half) -> Half {
    let value = _mm256_sub_epi8(text, _mm256_set1_epi8(b'0'.cast_signed()));
    _mm256_cmpeq_epi8(_mm256_min_epu8(value, _mm256_set1_epi8(9)), value)
}

/// The mask of the digits `0` to `9`.
#[inline]
#[target_feature(enable = "avx2")]
fn digits(text: Half) -> u64 {
    top_bits(digit_bytes(text))
}

/// The bitmaps of the marks of [`TEXT`]: `?` in bit 7, `#` in bit 5 and `%` in bit 3.
#[inline]
#[target_feature(enable = "avx2")]
fn delimiters(first: Half, last: Half, second: usize) -> (u64, u64, u64) {
    (
        top_bits(first) | top_bits(last) << second,
        top_bits(_mm256_slli_epi16::<2>(first)) | top_bits(_mm256_slli_epi16::<2>(last)) << second,
        top_bits(_mm256_slli_epi16::<4>(first)) | top_bits(_mm256_slli_epi16::<4>(last)) << second,
    )
}

/// The bitmap of the classes that are not 0.
#[inline]
#[target_feature(enable = "avx2")]
fn members(first: Half, last: Half, second: usize) -> u64 {
    (zeros(first) ^ 0xFFFF_FFFF) | (zeros(last) ^ 0xFFFF_FFFF) << second
}

/// The bitmap of the bytes equal to `byte`.
#[inline]
#[target_feature(enable = "avx2")]
fn equal(first: Half, last: Half, second: usize, byte: u8) -> u64 {
    let byte = _mm256_set1_epi8(byte.cast_signed());
    top_bits(_mm256_cmpeq_epi8(first, byte)) | top_bits(_mm256_cmpeq_epi8(last, byte)) << second
}

/// The classes of [`PLAIN`] or [`TEXT`] with 1 added for each byte beyond ASCII, whose class is 0. The bit of no mark
/// changes.
#[inline]
#[target_feature(enable = "avx2")]
fn settled(classes: Half, text: Half) -> Half {
    _mm256_sub_epi8(classes, _mm256_cmpgt_epi8(_mm256_setzero_si256(), text))
}

/// Whether two halves hold a byte beyond ASCII.
#[inline]
#[target_feature(enable = "avx2")]
fn beyond_ascii(first: Half, last: Half) -> bool {
    top_bits(_mm256_or_si256(first, last)) != 0
}

/// Whether two halves of classes hold a mark of [`TEXT`].
#[inline]
#[target_feature(enable = "avx2")]
fn marked(first: Half, last: Half) -> bool {
    _mm256_testz_si256(_mm256_or_si256(first, last), _mm256_set1_epi8(MARKS.cast_signed())) == 0
}

/// Not 0 for each class of [`TEXT`] that is 0 or has a mark.
#[inline]
#[target_feature(enable = "avx2")]
fn odd(classes: Half) -> Half {
    let marked = _mm256_and_si256(classes, _mm256_set1_epi8(MARKS.cast_signed()));
    _mm256_or_si256(_mm256_cmpeq_epi8(classes, _mm256_setzero_si256()), marked)
}

/// Whether two halves hold a lead byte that does not settle its character: `0xC2`, or one from `0xEE` up.
#[inline]
#[target_feature(enable = "avx2")]
fn doubtful(first: Half, last: Half) -> bool {
    let most = _mm256_max_epu8(first, last);
    let from_ee = _mm256_cmpeq_epi8(_mm256_max_epu8(most, _mm256_set1_epi8(0xEE_u8.cast_signed())), most);
    let c2 = _mm256_set1_epi8(0xC2_u8.cast_signed());
    let two = _mm256_or_si256(_mm256_cmpeq_epi8(first, c2), _mm256_cmpeq_epi8(last, c2));
    top_bits(_mm256_or_si256(two, from_ee)) != 0
}

/// Whether a byte of `first` and the byte at the same place of `second` are a pair of [`PAIRS`].
#[inline]
#[target_feature(enable = "avx2")]
fn suspect(first: Half, second: Half) -> bool {
    // The pairs lie beyond ASCII, so the index of the low nibbles has to lose bit 7.
    let nibble = _mm256_set1_epi8(0x0F);
    let first = lookup(first, _mm256_and_si256(first, nibble), &PAIRS.first);
    let second = lookup(second, _mm256_and_si256(second, nibble), &PAIRS.second);
    _mm256_testz_si256(first, second) == 0
}

whole_scan! { #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")] }
