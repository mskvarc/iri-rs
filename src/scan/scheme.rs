//! The scheme candidate and the scheme rule `scheme = ALPHA *( ALPHA / DIGIT / "+" / "-" / "." )` (RFC 3986 section
//! 3.1).

use crate::{
    charset::Charset,
    error::{Component, Reason, SyntaxError},
    scan::{class::SCHEME, kernels::scalar::table, text::invalid},
};

/// The text before the first `:`, when no `/`, `?` or `#` comes before that `:`. It holds offsets only, so it fits in
/// two registers, and [`error`] finds the reason of an invalid candidate on the cold path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Candidate {
    /// No `:` comes before the first `/`, `?` or `#`, so the text is a relative reference.
    Absent,
    /// The bytes before `colon` form a valid scheme.
    Valid {
        /// The offset of the `:`.
        colon: usize,
    },
    /// The bytes before `colon` break the scheme rule.
    Invalid {
        /// The offset of the `:`.
        colon: usize,
    },
}

/// The end of the scheme of a text that starts with `https://`, `http://`, `file://` or `urn:`, one past its `:`, or 0,
/// and whether `//` follows the scheme. Compares of the first 8 bytes as one word settle the scheme of most URLs and
/// URNs, where the loop of [`candidate`] costs a branch per byte. A text of fewer than 8 bytes, or with a scheme in
/// uppercase, takes that loop.
#[inline]
pub(crate) const fn known(bytes: &[u8]) -> (usize, bool) {
    let Some(head) = bytes.first_chunk::<8>() else {
        return (0, false);
    };
    let word = u64::from_le_bytes(*head);
    let seven = word & 0x00FF_FFFF_FFFF_FFFF;
    if word == u64::from_le_bytes(*b"https://") {
        (6, true)
    } else if seven == u64::from_le_bytes(*b"http://\0") || seven == u64::from_le_bytes(*b"file://\0") {
        (5, true)
    } else if word & 0xFFFF_FFFF == u64::from_le_bytes(*b"urn:\0\0\0\0") {
        (4, false)
    } else {
        (0, false)
    }
}

/// The scheme candidate of `bytes`.
#[inline]
pub(crate) const fn candidate(bytes: &[u8]) -> Candidate {
    let run = table::<SCHEME>(bytes, 0);
    let mut at = run;
    while at < bytes.len() {
        match bytes[at] {
            b':' => {
                return if at == run && at > 0 && bytes[0].is_ascii_alphabetic() {
                    Candidate::Valid { colon: at }
                } else {
                    Candidate::Invalid { colon: at }
                };
            }
            b'/' | b'?' | b'#' => return Candidate::Absent,
            _ => at += 1,
        }
    }
    Candidate::Absent
}

/// The first reason the bytes before `colon` are no scheme, where they are none.
#[cold]
pub(crate) const fn error<C: Charset>(bytes: &[u8], colon: usize) -> SyntaxError {
    let run = table::<SCHEME>(bytes, 0);
    if colon == 0 {
        SyntaxError::new(0, Reason::EmptyScheme)
    } else if !bytes[0].is_ascii_alphabetic() {
        invalid::<C>(bytes, 0, Component::Scheme)
    } else {
        invalid::<C>(bytes, if run < colon { run } else { colon }, Component::Scheme)
    }
}

/// Checks that all of `bytes` is a scheme.
#[inline]
pub(crate) const fn check<C: Charset>(bytes: &[u8]) -> Result<(), SyntaxError> {
    let len = bytes.len();
    if len > 0 && bytes[0].is_ascii_alphabetic() && table::<SCHEME>(bytes, 0) == len {
        Ok(())
    } else {
        Err(error::<C>(bytes, len))
    }
}
