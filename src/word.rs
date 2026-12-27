//! Eight bytes of a text as one `u64`, for the word-at-a-time searches and kernels.

/// `0x01` in every byte.
pub(crate) const ONES: u64 = 0x0101_0101_0101_0101;

/// `0x80` in every byte.
pub(crate) const HIGH: u64 = 0x8080_8080_8080_8080;

/// The little-endian word of the 8 bytes from `at`, or 0 where they do not all exist. Every caller has checked that
/// they exist.
#[inline]
pub(crate) const fn word(bytes: &[u8], at: usize) -> u64 {
    let Some((_, rest)) = bytes.split_at_checked(at) else {
        return 0;
    };
    match rest.first_chunk() {
        Some(chunk) => u64::from_le_bytes(*chunk),
        None => 0,
    }
}
