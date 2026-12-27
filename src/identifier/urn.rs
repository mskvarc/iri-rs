//! The conversions with [`Urn`] of urn-rs 2: [`urn`](Identifier::urn), which reads an identifier as a URN of RFC 8141,
//! and the conversion of a [`Urn`] into a URI, which needs no scan.
//!
//! They sit behind the feature `urn2`, because they put the types of urn-rs in the API. Normalisation, resolution and
//! relativisation read URNs through urn-rs whether the feature is on or not, with the test of `rfc8141`, so no result
//! depends on it.

#[cfg(feature = "alloc")]
use alloc::borrow::Cow;
use core::ops::Deref;

use urn_rs::{Urn, error::SyntaxError};

#[cfg(feature = "alloc")]
use crate::charset::Unicode;
use crate::{charset::Ascii, component::Scheme, form::Full, identifier::Identifier, layout::Layout};

impl<S: Deref<Target = str>> Identifier<S, Ascii, Full> {
    /// The identifier as a URN: `None` unless the scheme is `urn`, in any case, `Some(Err(_))` when RFC 8141 refuses
    /// it, and `Some(Ok(_))` otherwise. The URN borrows the text, and its `normalized()` and `equivalent()` give the
    /// RFC 8141 normal form and equivalence.
    ///
    /// ```
    /// use iri_rs::Uri;
    ///
    /// let uri = Uri::parse("URN:EXAMPLE:a").unwrap();
    /// let urn = uri.urn().unwrap().unwrap();
    /// assert_eq!(urn.nid().as_str(), "EXAMPLE");
    /// assert!(Uri::parse("urn:a_b:c").unwrap().urn().unwrap().is_err());
    /// assert!(Uri::parse("http://a").unwrap().urn().is_none());
    /// ```
    #[must_use]
    pub fn urn(&self) -> Option<Result<Urn<&str>, SyntaxError>> {
        if self.scheme() != Scheme::URN {
            return None;
        }
        Some(Urn::parse(self.as_str()))
    }
}

#[cfg(feature = "alloc")]
impl<S: Deref<Target = str>> Identifier<S, Unicode, Full> {
    /// The identifier as a URN, through its mapping [`to_uri`](Identifier::to_uri): `None` unless the scheme is `urn`,
    /// in any case, `Some(Err(_))` when RFC 8141 refuses the mapping, and `Some(Ok(_))` otherwise. The URN borrows the
    /// text when the identifier is all ASCII. An error's offset counts bytes of the mapped text.
    ///
    /// ```
    /// use iri_rs::Iri;
    ///
    /// let iri = Iri::parse("URN:EXAMPLE:Par\u{ed}s").unwrap();
    /// let urn = iri.urn().unwrap().unwrap();
    /// assert_eq!(urn.as_str(), "URN:EXAMPLE:Par%C3%ADs");
    /// assert_eq!(urn.normalized().as_str(), "urn:example:Par%C3%ADs");
    /// ```
    #[must_use]
    pub fn urn(&self) -> Option<Result<Urn<Cow<'_, str>>, SyntaxError>> {
        if self.scheme() != Scheme::URN {
            return None;
        }
        Some(Urn::parse(self.to_uri().into_inner()))
    }
}

/// Every URN is a URI with a known layout, so the storage moves, borrowed or owned, without a copy and without a scan.
/// The NID, the `:` and the NSS are the path, the r- and q-components with their `?+` and `?=` are the query, and the
/// f-component is the fragment. The text moves unchanged, so `Uri::from(a) == Uri::from(b)` exactly when `a == b`.
///
/// ```
/// use iri_rs::{Iri, Uri};
/// use urn_rs::Urn;
///
/// let uri = Uri::from(Urn::parse("urn:example:a?+r?=q#f").unwrap());
/// assert_eq!(uri.path().as_str(), "example:a");
/// assert_eq!(uri.query().unwrap().as_str(), "+r?=q");
/// assert_eq!(uri.fragment().unwrap().as_str(), "f");
/// let iri = Iri::from(uri);
/// assert_eq!(iri, "urn:example:a?+r?=q#f");
/// ```
impl<S: Deref<Target = str>> From<Urn<S>> for Identifier<S, Ascii, Full> {
    fn from(urn: Urn<S>) -> Identifier<S, Ascii, Full> {
        let len = urn.as_str().len();
        let path_end = urn.assigned_name().as_str().len();
        let query_end = urn.f_component().map_or(len, |fragment| len - fragment.as_str().len() - 1);
        Identifier::from_raw(urn.into_inner(), Layout::new(4, 4, path_end, query_end))
    }
}

#[cfg(all(test, feature = "alloc"))]
mod tests;
