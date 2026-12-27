//! `TryFrom` conversions with `http::Uri` of http 1.
//!
//! Both directions hand the components over one by one and never read a joined text again. http splits a text by the
//! forms of an HTTP request target (RFC 9112 section 3.2) and not as RFC 3986 does, so a joined text can come back with
//! other components: http reads `//a/b` as a path, and `tel:+1` as the host `tel` with a port.

use alloc::string::String;
use core::ops::Deref;

use http::uri::{self, PathAndQuery, Uri};

use crate::{
    charset::Ascii,
    component::{Authority, Path, Query, Scheme},
    error::{HttpUriError, SyntaxError},
    form::{Form, Reference},
    identifier::Identifier,
    parts::Parts,
};

/// Composes the components of the `http::Uri`, each checked by its own `parse`.
///
/// http accepts a path and a query that RFC 3986 refuses, such as one with `|`, `{`, `^`, `\`, `%zz` or a character
/// beyond ASCII, and a port that is no number, so the conversion can fail. The error names the component, and its
/// offset counts bytes of that component.
///
/// - The authority form that a `CONNECT` request sends (RFC 9112 section 3.2.3) becomes a reference with only an
///   authority.
/// - A path that starts with `//` stays a path, and `compose` writes `/.` before it, so that it does not read as an
///   authority.
///
/// ```
/// use iri_rs::UriRef;
///
/// let uri: http::Uri = "/p?q".parse().unwrap();
/// assert_eq!(UriRef::try_from(&uri).unwrap(), "/p?q");
/// let uri: http::Uri = "example.com:443".parse().unwrap();
/// assert_eq!(UriRef::try_from(&uri).unwrap(), "//example.com:443");
/// let uri: http::Uri = "//example.com/p".parse().unwrap();
/// assert_eq!((uri.authority(), uri.path()), (None, "//example.com/p"));
/// assert_eq!(UriRef::try_from(&uri).unwrap(), "/.//example.com/p");
/// ```
impl TryFrom<&Uri> for Identifier<String, Ascii, Reference> {
    type Error = SyntaxError;

    fn try_from(uri: &Uri) -> Result<Identifier<String, Ascii, Reference>, SyntaxError> {
        Ok(Identifier::compose(Parts {
            scheme: uri.scheme_str().map(Scheme::parse).transpose()?,
            authority: uri.authority().map(|authority| Authority::parse(authority.as_str())).transpose()?,
            path: Path::parse(uri.path())?,
            query: uri.query().map(Query::parse).transpose()?,
            fragment: None,
        }))
    }
}

/// Gives http the components one by one, so a `Uri` that comes back has the same scheme, authority, path and query, but
/// for what HTTP itself changes:
///
/// - It has no fragment, so `http://a/b#f` becomes `http://a/b`.
/// - An empty path under a scheme and an authority reads as `/`, so `http://a` becomes `http://a/`.
/// - The scheme is written in lowercase, so that it equals the constants of `http::uri::Scheme`.
///
/// A reference that is only an authority, such as `//a:443`, gives the authority form, and `*` the asterisk form.
///
/// http has no form for the others, and the conversion refuses them: a scheme without an authority, such as `tel:+1`,
/// `localhost:8080` or a URN, an authority beside a path or a query without a scheme, such as `//a/b`, a relative path
/// such as `a` or `../a`, and a reference that is only a query or a fragment, or empty.
///
/// ```
/// use iri_rs::UriRef;
///
/// let convert = |text| http::Uri::try_from(&UriRef::parse(text).unwrap());
/// assert_eq!(convert("http://a/b#f").unwrap(), "http://a/b");
/// assert_eq!(convert("//a:443").unwrap().authority().unwrap(), "a:443");
/// assert!(convert("../a").is_err());
/// assert!(convert("localhost:8080").is_err());
/// ```
impl<S: Deref<Target = str>, F: Form> TryFrom<&Identifier<S, Ascii, F>> for Uri {
    type Error = HttpUriError;

    fn try_from(identifier: &Identifier<S, Ascii, F>) -> Result<Uri, HttpUriError> {
        let parsed = identifier.parsed();
        let mut parts = uri::Parts::default();
        if let Some(scheme) = parsed.scheme() {
            // http takes `HTTP` for another scheme than its own `http`.
            let scheme = uri::Scheme::try_from(scheme.to_ascii_lowercase().as_str()).map_err(HttpUriError::refused)?;
            parts.scheme = Some(scheme);
        }
        if let Some(authority) = parsed.authority() {
            parts.authority = Some(uri::Authority::try_from(authority).map_err(HttpUriError::refused)?);
        }
        let target = parsed.get(parsed.layout.authority_end()..parsed.layout.query_end());
        if !target.is_empty() {
            // http reads an empty path as `/`, which it is under an authority and is not without one.
            if parsed.path().is_empty() && parts.authority.is_none() {
                return Err(HttpUriError::EMPTY_PATH);
            }
            parts.path_and_query = Some(PathAndQuery::try_from(target).map_err(HttpUriError::refused)?);
        } else if parts.scheme.is_some() {
            parts.path_and_query = Some(PathAndQuery::from_static("/"));
        } else if parts.authority.is_none() {
            return Err(HttpUriError::EMPTY_PATH);
        }
        Uri::from_parts(parts).map_err(HttpUriError::refused)
    }
}
