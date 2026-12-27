//! `TryFrom` conversions with `url::Url` of url 2.
//!
//! url follows the WHATWG URL Standard, which writes some URLs that RFC 3986 refuses, such as `http://a/b|c`,
//! `http://a/%zz` and `data:text/plain,a b|c`, so a conversion from a `Url` can fail.

use alloc::string::String;
use core::ops::Deref;

use url::Url;

use crate::{
    charset::{Ascii, Charset},
    error::{ParseError, SyntaxError},
    form::Full,
    identifier::Identifier,
};

/// Parses the serialisation of the `Url` and borrows it.
///
/// ```
/// let url = url::Url::parse("http://a/b c").unwrap();
/// let uri = iri_rs::Uri::<&str>::try_from(&url).unwrap();
/// assert_eq!(uri, "http://a/b%20c");
/// ```
impl<'a> TryFrom<&'a Url> for Identifier<&'a str, Ascii, Full> {
    type Error = SyntaxError;

    fn try_from(url: &'a Url) -> Result<Identifier<&'a str, Ascii, Full>, SyntaxError> {
        Identifier::parse(url.as_str())
    }
}

/// Takes the serialisation of the `Url`, moving its buffer, and parses it. On failure the error holds that `String`.
impl TryFrom<Url> for Identifier<String, Ascii, Full> {
    type Error = ParseError<String>;

    fn try_from(url: Url) -> Result<Identifier<String, Ascii, Full>, ParseError<String>> {
        Identifier::try_from(String::from(url))
    }
}

/// Parses the text with `Url::parse`. The WHATWG parser rewrites the text: it lowercases the host of a special scheme,
/// drops its default port, applies IDNA `ToASCII`, removes dot segments and percent-encodes some characters. Converting
/// back need not give an equal identifier.
///
/// ```
/// let uri = iri_rs::Uri::parse("HTTP://A:80/./b").unwrap();
/// assert_eq!(url::Url::try_from(&uri).unwrap().as_str(), "http://a/b");
/// ```
impl<S: Deref<Target = str>, C: Charset> TryFrom<&Identifier<S, C, Full>> for Url {
    type Error = url::ParseError;

    fn try_from(identifier: &Identifier<S, C, Full>) -> Result<Url, url::ParseError> {
        Url::parse(identifier.as_str())
    }
}
