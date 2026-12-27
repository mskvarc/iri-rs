//! Percent-normalisation of one component through pct, and the hex case of a URN.

use alloc::borrow::Cow;

use pct::{Normalizer, Pct, rfc8141};

use crate::search;

/// `text` with its escapes in the form of `normalizer`. It borrows when nothing changes.
#[inline]
fn normalized_by<'a>(text: &'a str, normalizer: &Normalizer) -> Cow<'a, str> {
    if !search::contains(text.as_bytes(), b'%') {
        return Cow::Borrowed(text);
    }
    match Pct::new(text) {
        Ok(pct) => Pct::into_cow_str(pct.normalize_with(normalizer)),
        Err(_) => Cow::Borrowed(text),
    }
}

/// `component` percent-normalised after RFC 3986 section 6.2.2.2, with its case kept: escapes of `unreserved`
/// characters decoded and every other escape in uppercase hex. An escape of a character beyond ASCII stays escaped. It
/// borrows when nothing changes.
#[inline]
pub(crate) fn percent(component: &str) -> Cow<'_, str> {
    normalized_by(component, &Normalizer::RFC3986)
}

/// Whether two components other than the host have the same percent-normal form, compared as they are read.
pub(crate) fn same_percent(a: &str, b: &str) -> bool {
    if search::same(a, b) {
        return true;
    }
    if !search::contains(a.as_bytes(), b'%') && !search::contains(b.as_bytes(), b'%') {
        return false;
    }
    match (Pct::new(a), Pct::new(b)) {
        (Ok(a), Ok(b)) => a.eq_normalized_with(b, &Normalizer::RFC3986),
        (Ok(_) | Err(_), Ok(_) | Err(_)) => percent(a) == percent(b),
    }
}

/// `text` with the hex digits of every escape in uppercase and nothing else changed, the hex case of RFC 8141 section
/// 3.1. It borrows when nothing changes.
pub(crate) fn uppercase_escapes(text: &str) -> Cow<'_, str> {
    normalized_by(text, &rfc8141::NORMALIZER)
}
