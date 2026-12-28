//! The whole-text scan on SSSE3, for CPUs without AVX2. The functions here are those that [`whole_scan`] asks of a
//! level.
//!
//! A half is two registers, and the windows of a short text overlap as they do on NEON. The bitmaps have one bit for
//! each byte, as on AVX2.
#![expect(unsafe_code, reason = "loads inside the text without a bounds check")]

use core::arch::x86_64::{
    __m128i,
    _mm_adds_epu8,
    _mm_and_si128,
    _mm_cmpeq_epi8,
    _mm_cmpgt_epi8,
    _mm_loadu_si128,
    _mm_max_epu8,
    _mm_min_epu8,
    _mm_movemask_epi8,
    _mm_or_si128,
    _mm_set_epi64x,
    _mm_set1_epi8,
    _mm_setzero_si128,
    _mm_shuffle_epi8,
    _mm_slli_epi16,
    _mm_srli_epi16,
    _mm_sub_epi8,
};

use crate::scan::kernels::simd::{
    Nibbles,
    whole::{AtLeast, FILL, MARKS, PAIRS, short, whole_scan},
    x86_64::whole::{FILLING, INDEX},
};

/// 32 bytes.
type Half = (__m128i, __m128i);

/// A mask of a `Half` holds 1 bit for each byte.
const SHIFT: u32 = 0;

/// A mask of 16 bytes holds 1 bit for each byte.
const SHIFT16: u32 = 0;

/// The 16 bytes of `bytes` from `at`.
///
/// # Safety
///
/// `at + 16` is at most the length of `bytes`.
#[inline]
#[target_feature(enable = "ssse3")]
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
#[target_feature(enable = "ssse3")]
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
#[target_feature(enable = "ssse3")]
unsafe fn load64(bytes: &[u8], at: usize) -> (Half, Half) {
    // SAFETY: the caller has 64 bytes from `at`.
    let first = unsafe { load(bytes, at) };
    // SAFETY: the caller has 64 bytes from `at`.
    (first, unsafe { load(bytes, at + 32) })
}

/// The table `table`.
#[inline]
#[target_feature(enable = "ssse3")]
fn table(table: &[u8; 16]) -> __m128i {
    // SAFETY: the array holds 16 bytes.
    unsafe { load16(table, 0) }
}

/// 32 bytes [`FILL`].
#[inline]
#[target_feature(enable = "ssse3")]
fn fill() -> Half {
    (_mm_set1_epi8(FILL.cast_signed()), _mm_set1_epi8(FILL.cast_signed()))
}

/// A text of 1 to 16 bytes, filled up with [`FILL`].
#[inline]
#[target_feature(enable = "ssse3")]
fn single(bytes: &[u8]) -> __m128i {
    let (head, tail) = short(bytes);
    _mm_set_epi64x(tail.cast_signed(), head.cast_signed())
}

/// A text of 16 to 31 bytes, filled up with [`FILL`].
#[inline]
#[target_feature(enable = "ssse3")]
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
    (first, _mm_or_si128(_mm_shuffle_epi8(last, index), filling))
}

/// The first 16 bytes and the 16 after them, or in a text shorter than 32 bytes its last 16, and how many bytes of the
/// first those repeat.
#[inline]
#[target_feature(enable = "ssse3")]
fn head(text: AtLeast<'_, 17>) -> (Half, usize) {
    let bytes = text.bytes();
    let second = (bytes.len() - 16).min(16);
    // SAFETY: the text has more than 16 bytes.
    let first = unsafe { load16(bytes, 0) };
    // SAFETY: `second + 16` is at most the length of the text.
    ((first, unsafe { load16(bytes, second) }), 16 - second)
}

/// What `head` leaves of a text of up to 64 bytes, with bytes that stand twice where it is shorter.
#[inline]
#[target_feature(enable = "ssse3")]
fn tail(text: AtLeast<'_, 17>) -> Half {
    let bytes = text.bytes();
    let last = bytes.len() - 16;
    // SAFETY: the text has more than 16 bytes, and the load starts at its last 16 at the latest.
    let first = unsafe { load16(bytes, last.min(32)) };
    // SAFETY: the text has more than 16 bytes.
    (first, unsafe { load16(bytes, last) })
}

/// The classes of 16 bytes in `tables`, where `low` holds the low nibble of each byte.
#[inline]
#[target_feature(enable = "ssse3")]
fn lookup(text: __m128i, low: __m128i, tables: &Nibbles) -> __m128i {
    let high = _mm_and_si128(_mm_srli_epi16::<4>(text), _mm_set1_epi8(0x0F));
    _mm_and_si128(_mm_shuffle_epi8(table(&tables.low), low), _mm_shuffle_epi8(table(&tables.high), high))
}

/// The classes of 16 bytes in `tables`. A byte beyond ASCII has the class 0, because `pshufb` gives 0 where bit 7 of the
/// index is set, so the text itself serves as the index of the low nibbles.
#[inline]
#[target_feature(enable = "ssse3")]
fn classify16(text: __m128i, tables: &Nibbles) -> __m128i {
    lookup(text, text, tables)
}

/// The classes of 32 bytes in `tables`, as [`classify16`] gives them.
#[inline]
#[target_feature(enable = "ssse3")]
fn classify(text: Half, tables: &Nibbles) -> Half {
    (classify16(text.0, tables), classify16(text.1, tables))
}

/// The smaller class of each pair of bytes.
#[inline]
#[target_feature(enable = "ssse3")]
fn least(first: Half, second: Half) -> Half {
    (_mm_min_epu8(first.0, second.0), _mm_min_epu8(first.1, second.1))
}

/// Whether no class is 0.
#[inline]
#[target_feature(enable = "ssse3")]
fn all(classes: Half) -> bool {
    zeros16(_mm_min_epu8(classes.0, classes.1)) == 0
}

/// Bit 7 of each of 16 bytes.
#[inline]
#[target_feature(enable = "ssse3")]
fn top_bits16(bytes: __m128i) -> u64 {
    u64::from(_mm_movemask_epi8(bytes).cast_unsigned())
}

/// Bit 7 of each byte.
#[inline]
#[target_feature(enable = "ssse3")]
fn top_bits(bytes: Half) -> u64 {
    top_bits16(bytes.0) | top_bits16(bytes.1) << 16
}

/// The mask of the bytes equal to `byte`.
#[inline]
#[target_feature(enable = "ssse3")]
fn equal16(text: __m128i, byte: u8) -> u64 {
    top_bits16(_mm_cmpeq_epi8(text, _mm_set1_epi8(byte.cast_signed())))
}

/// The mask of the classes 0.
#[inline]
#[target_feature(enable = "ssse3")]
fn zeros16(classes: __m128i) -> u64 {
    equal16(classes, 0)
}

/// The mask of the marks of [`PLAIN`] in 16 classes, which are those from `0x20` up. A saturating sum with `0x60`
/// reaches bit 7 from there.
#[inline]
#[target_feature(enable = "ssse3")]
fn marks16(classes: __m128i) -> u64 {
    top_bits16(_mm_adds_epu8(classes, _mm_set1_epi8(0x60)))
}

/// The mask of the marks of [`PLAIN`], as [`marks16`] finds them, with bit 32 set.
#[inline]
#[target_feature(enable = "ssse3")]
fn marks(classes: Half) -> u64 {
    marks16(classes.0) | marks16(classes.1) << 16 | 1 << 32
}

/// The mask of the classes 0.
#[inline]
#[target_feature(enable = "ssse3")]
fn zeros(classes: Half) -> u64 {
    zeros16(classes.0) | zeros16(classes.1) << 16
}

/// The mask of the bytes equal to `byte`.
#[inline]
#[target_feature(enable = "ssse3")]
fn same(text: Half, byte: u8) -> u64 {
    equal16(text.0, byte) | equal16(text.1, byte) << 16
}

/// `0xFF` for each digit `0` to `9`, and 0 for any other byte.
#[inline]
#[target_feature(enable = "ssse3")]
fn digit_bytes(text: Half) -> Half {
    let of = |text| {
        let value = _mm_sub_epi8(text, _mm_set1_epi8(b'0'.cast_signed()));
        _mm_cmpeq_epi8(_mm_min_epu8(value, _mm_set1_epi8(9)), value)
    };
    (of(text.0), of(text.1))
}

/// The mask of the digits `0` to `9`.
#[inline]
#[target_feature(enable = "ssse3")]
fn digits(text: Half) -> u64 {
    top_bits(digit_bytes(text))
}

/// The bitmaps of the marks of [`TEXT`]: `?` in bit 7, `#` in bit 5 and `%` in bit 3.
#[inline]
#[target_feature(enable = "ssse3")]
fn delimiters(first: Half, last: Half, second: usize) -> (u64, u64, u64) {
    /// Each byte `BY` bits up, with bits of its neighbour below them.
    #[inline]
    #[target_feature(enable = "ssse3")]
    fn up<const BY: i32>(half: Half) -> Half {
        (_mm_slli_epi16::<BY>(half.0), _mm_slli_epi16::<BY>(half.1))
    }
    (
        top_bits(first) | top_bits(last) << second,
        top_bits(up::<2>(first)) | top_bits(up::<2>(last)) << second,
        top_bits(up::<4>(first)) | top_bits(up::<4>(last)) << second,
    )
}

/// The bitmap of the classes that are not 0.
#[inline]
#[target_feature(enable = "ssse3")]
fn members(first: Half, last: Half, second: usize) -> u64 {
    (zeros(first) ^ 0xFFFF_FFFF) | (zeros(last) ^ 0xFFFF_FFFF) << second
}

/// The bitmap of the bytes equal to `byte`.
#[inline]
#[target_feature(enable = "ssse3")]
fn equal(first: Half, last: Half, second: usize, byte: u8) -> u64 {
    same(first, byte) | same(last, byte) << second
}

/// The classes of [`PLAIN`] or [`TEXT`] with 1 added for each byte beyond ASCII, whose class is 0. The bit of no mark
/// changes.
#[inline]
#[target_feature(enable = "ssse3")]
fn settled(classes: Half, text: Half) -> Half {
    let zero = _mm_setzero_si128();
    (
        _mm_sub_epi8(classes.0, _mm_cmpgt_epi8(zero, text.0)),
        _mm_sub_epi8(classes.1, _mm_cmpgt_epi8(zero, text.1)),
    )
}

/// The bits that any of the four parts of two halves has at each place.
#[inline]
#[target_feature(enable = "ssse3")]
fn joined(first: Half, last: Half) -> __m128i {
    _mm_or_si128(_mm_or_si128(first.0, first.1), _mm_or_si128(last.0, last.1))
}

/// Whether two halves hold a byte beyond ASCII.
#[inline]
#[target_feature(enable = "ssse3")]
fn beyond_ascii(first: Half, last: Half) -> bool {
    top_bits16(joined(first, last)) != 0
}

/// The marks of [`TEXT`] in 16 classes.
#[inline]
#[target_feature(enable = "ssse3")]
fn marks_of(classes: __m128i) -> __m128i {
    _mm_and_si128(classes, _mm_set1_epi8(MARKS.cast_signed()))
}

/// Whether two halves of classes hold a mark of [`TEXT`].
#[inline]
#[target_feature(enable = "ssse3")]
fn marked(first: Half, last: Half) -> bool {
    zeros16(marks_of(joined(first, last))) != 0xFFFF
}

/// Not 0 for each class of [`TEXT`] that is 0 or has a mark.
#[inline]
#[target_feature(enable = "ssse3")]
fn odd(classes: Half) -> Half {
    let of = |classes| _mm_or_si128(_mm_cmpeq_epi8(classes, _mm_setzero_si128()), marks_of(classes));
    (of(classes.0), of(classes.1))
}

/// Whether two halves hold a lead byte that does not settle its character: `0xC2`, or one from `0xEE` up.
#[inline]
#[target_feature(enable = "ssse3")]
fn doubtful(first: Half, last: Half) -> bool {
    let most = _mm_max_epu8(_mm_max_epu8(first.0, first.1), _mm_max_epu8(last.0, last.1));
    let from_ee = _mm_cmpeq_epi8(_mm_max_epu8(most, _mm_set1_epi8(0xEE_u8.cast_signed())), most);
    let c2 = _mm_set1_epi8(0xC2_u8.cast_signed());
    let two = _mm_or_si128(
        _mm_or_si128(_mm_cmpeq_epi8(first.0, c2), _mm_cmpeq_epi8(first.1, c2)),
        _mm_or_si128(_mm_cmpeq_epi8(last.0, c2), _mm_cmpeq_epi8(last.1, c2)),
    );
    top_bits16(_mm_or_si128(two, from_ee)) != 0
}

/// Whether a byte of `first` and the byte at the same place of `second` are a pair of [`PAIRS`].
#[inline]
#[target_feature(enable = "ssse3")]
fn suspect(first: Half, second: Half) -> bool {
    // The pairs lie beyond ASCII, so the index of the low nibbles has to lose bit 7.
    let nibble = _mm_set1_epi8(0x0F);
    let pairs = |first: __m128i, second: __m128i| {
        _mm_and_si128(
            lookup(first, _mm_and_si128(first, nibble), &PAIRS.first),
            lookup(second, _mm_and_si128(second, nibble), &PAIRS.second),
        )
    };
    zeros16(_mm_or_si128(pairs(first.0, second.0), pairs(first.1, second.1))) != 0xFFFF
}

whole_scan! { #[target_feature(enable = "ssse3")] }
