//! Percent-normalisation of one component through pct, with the one character that a DID escapes, and the hex case of a
//! URN.

use alloc::borrow::Cow;

use pct::{Normalizer, Pct, rfc3986, rfc8141};

use crate::{layout::Parsed, search};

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

/// The percent-normalisation of a DID, which leaves the escape of `~`.
const DID: Normalizer = Normalizer::RFC3986.with_decode_set(rfc3986::UNRESERVED.remove(b'~'));

/// The path of `parsed` in two parts, the DID and what follows it, where the scheme is `did`, in any case, and there is
/// no authority. The DID ends at the first `/`, where the path of a DID URL starts (DID Core section 3.2).
fn split_did(parsed: Parsed<'_>) -> Option<(&str, &str)> {
    if parsed.layout.has_authority() || !parsed.scheme()?.eq_ignore_ascii_case("did") {
        return None;
    }
    let path = parsed.path();
    path.split_at_checked(search::find(path.as_bytes(), b'/').unwrap_or(path.len()))
}

/// Whether `parsed` has a DID with a `~` in it, which its normal form escapes.
pub(crate) fn escapes_a_tilde(parsed: Parsed<'_>) -> bool {
    split_did(parsed).is_some_and(|(did, _)| search::contains(did.as_bytes(), b'~'))
}

/// The path of `parsed`, [`percent`]-normalised, but with every `~` of a DID as `%7E`. The `idchar` of DID Core section
/// 3.1 is `unreserved` without `~`, so the escape is the one spelling of that character that a DID can hold. It borrows
/// when nothing changes.
pub(crate) fn percent_path(parsed: Parsed<'_>) -> Cow<'_, str> {
    let path = parsed.path();
    let Some((did, rest)) = split_did(parsed) else {
        return percent(path);
    };
    let mut did = normalized_by(did, &DID);
    if search::contains(did.as_bytes(), b'~') {
        did = Cow::Owned(did.replace('~', "%7E"));
    }
    match (did, percent(rest)) {
        (Cow::Borrowed(_), Cow::Borrowed(_)) => Cow::Borrowed(path),
        (did, rest) => Cow::Owned([did, rest].concat()),
    }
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
