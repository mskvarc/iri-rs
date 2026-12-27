//! The conversions that widen an identifier, none of which can fail: a URI into an IRI, and a full identifier or a
//! relative reference into a reference. Each keeps the text and the layout.

use crate::{
    charset::{Ascii, Charset, Unicode},
    form::{Form, Full, Reference, Relative},
    identifier::Identifier,
};

/// A URI is an IRI with the same text and components (RFC 3987 section 2.2), so it widens without a check.
///
/// ```
/// use iri_rs::{Iri, Uri};
///
/// let uri = Uri::parse("http://a/b?c").unwrap();
/// let iri = Iri::from(uri);
/// assert_eq!(iri.query().unwrap().as_str(), "c");
/// ```
impl<S, F: Form> From<Identifier<S, Ascii, F>> for Identifier<S, Unicode, F> {
    #[inline]
    fn from(identifier: Identifier<S, Ascii, F>) -> Identifier<S, Unicode, F> {
        let (text, layout) = identifier.into_raw();
        Identifier::from_raw(text, layout)
    }
}

/// A full identifier is a reference with a scheme (RFC 3986 section 4.1), so it widens without a check.
impl<S, C: Charset> From<Identifier<S, C, Full>> for Identifier<S, C, Reference> {
    #[inline]
    fn from(identifier: Identifier<S, C, Full>) -> Identifier<S, C, Reference> {
        let (text, layout) = identifier.into_raw();
        Identifier::from_raw(text, layout)
    }
}

/// A relative reference is a reference without a scheme (RFC 3986 section 4.1), so it widens without a check.
impl<S, C: Charset> From<Identifier<S, C, Relative>> for Identifier<S, C, Reference> {
    #[inline]
    fn from(identifier: Identifier<S, C, Relative>) -> Identifier<S, C, Reference> {
        let (text, layout) = identifier.into_raw();
        Identifier::from_raw(text, layout)
    }
}
