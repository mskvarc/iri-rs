//! Which identifiers RFC 8141 accepts as URNs: the one test that normalisation, resolution and relativisation share.
//!
//! An identifier with the `urn` scheme is an RFC 3986 URI, and it is a URN only when the RFC 8141 grammar accepts it,
//! which urn-rs tells. An IRI is a URN only through its RFC 3987 section 3.1 mapping, so `urn:example:París` is a URN
//! as `urn:example:Par%C3%ADs`. No feature changes the answer: `urn2` only adds the conversions of `urn`.

use pct::rfc3987;
use urn_rs::Urn;

use crate::layout::Parsed;

/// Whether `parsed` has the `urn` scheme, in any case. The length of the scheme tells most texts apart, so the test
/// costs them one comparison.
#[inline]
pub(crate) fn has_urn_scheme(parsed: Parsed<'_>) -> bool {
    parsed.layout.scheme_end() == 4
        && parsed
            .text
            .as_bytes()
            .first_chunk()
            .is_some_and(|scheme: &[u8; 3]| scheme.eq_ignore_ascii_case(b"urn"))
}

/// Whether RFC 8141 accepts `parsed` as a URN, through its RFC 3987 mapping for an IRI.
pub(crate) fn is_urn(parsed: Parsed<'_>) -> bool {
    has_urn_scheme(parsed) && Urn::parse(rfc3987::to_uri(parsed.text)).is_ok()
}

#[cfg(test)]
mod tests;
