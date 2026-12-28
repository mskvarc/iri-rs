//! The constructors that read a text: [`parse`](Identifier::parse) and its const, byte and unchecked forms, `FromStr`
//! and the `TryFrom` conversions from strings.

#[cfg(feature = "alloc")]
use alloc::string::String;
#[cfg(feature = "alloc")]
use core::str::FromStr;
use core::{ops::Deref, str};

use crate::{
    charset::Charset,
    error::{Reason, SyntaxError},
    form::Form,
    identifier::Identifier,
    layout::Layout,
    scan::{Checked, Unchecked, constant, runtime},
};
#[cfg(feature = "alloc")]
use crate::{error::ParseError, identifier::production};

impl<S: Deref<Target = str>, C: Charset, F: Form> Identifier<S, C, F> {
    /// Parses `text` as the production of `C` and `F`, keeping it as written.
    ///
    /// ```
    /// use iri_rs::{Iri, IriRef, RelativeIri};
    ///
    /// assert!(Iri::parse("http://a/b").is_ok());
    /// assert!(Iri::parse("/b").is_err());
    /// assert!(IriRef::parse("/b").is_ok());
    /// assert!(RelativeIri::parse("http://a/b").is_err());
    ///
    /// fn host(text: &str) -> Result<Option<String>, Box<dyn std::error::Error>> {
    ///     Ok(Iri::parse(text)?
    ///         .authority()
    ///         .map(|authority| authority.host().to_string()))
    /// }
    /// assert_eq!(host("http://a/b").unwrap().as_deref(), Some("a"));
    /// ```
    ///
    /// The storage is the type of `text`, and a `&String` is no storage, so `parse(&string)` does not compile. To
    /// borrow from a `String`, pass `string.as_str()`:
    ///
    /// ```
    /// use iri_rs::Iri;
    ///
    /// let text = String::from("http://a/b");
    /// let borrowed: Iri<&str> = Iri::parse(text.as_str()).unwrap();
    /// assert_eq!(borrowed, "http://a/b");
    /// ```
    ///
    /// The accessors borrow from the identifier, whatever its storage. Over a `&str`,
    /// [`into_parts`](Identifier::into_parts) gives the components borrowed from the text itself, so a function can
    /// return one of a text it was given:
    ///
    /// ```
    /// use iri_rs::{Iri, component::Path, error::SyntaxError};
    ///
    /// fn path_of(text: &str) -> Result<Path<'_>, SyntaxError> {
    ///     Ok(Iri::parse(text)?.into_parts().path)
    /// }
    /// assert_eq!(path_of("http://a/b").unwrap(), "/b");
    /// ```
    ///
    /// It checks the grammar alone. RFC 3987 section 4.1 forbids the bidirectional formatting characters, such as
    /// U+200E, in an IRI, but the grammar of section 2.2 allows them, so an IRI that holds one parses. The `encode`
    /// functions of the components escape them.
    ///
    /// # Errors
    ///
    /// The [`SyntaxError`] at the first character that breaks the grammar. It borrows nothing, so `?` turns it into any
    /// error type, and `text` is dropped. `try_from` of a `String` gives a rejected one back.
    #[inline]
    pub fn parse(text: S) -> Result<Identifier<S, C, F>, SyntaxError> {
        match runtime::parse::<C, F>(text.as_bytes()) {
            // SAFETY: the scan of this text found the layout, and a stable storage gave it the same text.
            #[expect(unsafe_code, reason = "the layout of a scan fits its text")]
            Ok(layout) => Ok(unsafe { Identifier::scanned(text, layout) }),
            Err(error) => Err(error),
        }
    }

    /// Takes `text` as the production of `C` and `F` without checking it, for a text that was checked before, such as
    /// one read back from a store that holds parsed identifiers.
    ///
    /// It finds the components where a valid text has them, so on a text that [`parse`](Identifier::parse) accepts it
    /// gives the same identifier. On any other text the identifier is not valid: its components, and what its
    /// operations give, are unspecified, and `parse` can reject the text that [`compose`](crate::Parts) writes from its
    /// parts. It never panics and never causes undefined behaviour, so it is a safe function.
    ///
    /// ```
    /// let iri = iri_rs::Iri::parse_unchecked("urn:uuid:f47ac10b-58cc-4372-a567-0e02b2c3d479");
    /// assert_eq!(
    ///     iri.path().as_str(),
    ///     "uuid:f47ac10b-58cc-4372-a567-0e02b2c3d479"
    /// );
    /// ```
    #[inline]
    #[must_use]
    pub fn parse_unchecked(text: S) -> Identifier<S, C, F> {
        let layout = match runtime::scan::<C, F, Unchecked>(&text) {
            Ok(layout) => layout,
            Err(_) => Layout::new(0, 0, 0, 0),
        };
        Identifier::from_raw(text, layout)
    }
}

impl<'a, C: Charset, F: Form> Identifier<&'a str, C, F> {
    /// Parses `text` in constant evaluation, as the literal macros do. It accepts and rejects exactly what
    /// [`parse`](Identifier::parse) does and finds the same components.
    ///
    /// ```
    /// use iri_rs::Iri;
    ///
    /// const HOME: Iri<&str> = match Iri::parse_const("https://www.rust-lang.org/") {
    ///     Ok(iri) => iri,
    ///     Err(error) => error.abort(),
    /// };
    /// assert_eq!(HOME.path().as_str(), "/");
    /// ```
    ///
    /// # Errors
    ///
    /// As [`parse`](Identifier::parse).
    #[inline]
    pub const fn parse_const(text: &'a str) -> Result<Identifier<&'a str, C, F>, SyntaxError> {
        match constant::scan::<C, F, Checked>(text) {
            // SAFETY: the scan of this text found the layout, and a stable storage gave it the same text.
            #[expect(unsafe_code, reason = "the layout of a scan fits its text")]
            Ok(layout) => Ok(unsafe { Identifier::scanned(text, layout) }),
            Err(error) => Err(error),
        }
    }

    /// Parses `bytes` as UTF-8 and as the production of `C` and `F` at once, accepting what [`str::from_utf8`] and then
    /// [`parse`](Identifier::parse) accept. Bytes that are all ASCII take no UTF-8 check, and in most texts the scan
    /// that finds the components also finds them to be ASCII. Other bytes are checked as UTF-8 and then parsed, after
    /// that scan, so where most texts hold characters beyond ASCII the two calls are faster.
    ///
    /// ```
    /// use iri_rs::{Iri, error::Reason};
    ///
    /// let iri = Iri::parse_bytes(b"https://example.org/a").unwrap();
    /// assert_eq!(iri.path().as_str(), "/a");
    /// let error = Iri::parse_bytes(b"https://example.org/\xFF").unwrap_err();
    /// assert_eq!(error.reason(), Reason::InvalidUtf8);
    /// assert_eq!(error.offset(), 20);
    /// ```
    ///
    /// # Errors
    ///
    /// Where the bytes are not UTF-8, [`Reason::InvalidUtf8`] at the first byte that `str::from_utf8` rejects.
    /// Otherwise the error that `parse` of the text gives.
    #[inline]
    pub fn parse_bytes(bytes: &'a [u8]) -> Result<Identifier<&'a str, C, F>, SyntaxError> {
        let layout = runtime::settled_uri::<F>(bytes);
        if layout.is_none() && !bytes.is_ascii() {
            return match str::from_utf8(bytes) {
                Ok(text) => Identifier::parse(text),
                Err(error) => Err(SyntaxError::new(error.valid_up_to(), Reason::InvalidUtf8)),
            };
        }
        debug_assert!(bytes.is_ascii(), "the scan of a URI settled a byte from 0x80 up");
        // SAFETY: the scan of a URI settles no text with a byte from `0x80` up, and where it settled nothing the bytes
        // were tested just now, so they are ASCII, which is UTF-8.
        #[expect(unsafe_code, reason = "bytes that the scan of a URI settles, or that a test found to be ASCII")]
        let text = unsafe { str::from_utf8_unchecked(bytes) };
        match layout {
            // SAFETY: the scan of this text found the layout.
            #[expect(unsafe_code, reason = "the layout of a scan fits its text")]
            Some(layout) => Ok(unsafe { Identifier::scanned(text, layout) }),
            None => Identifier::parse(text),
        }
    }
}

/// Parses an identifier and copies its text into a `String`. Text that is rejected is not copied.
#[cfg(feature = "alloc")]
impl<C: Charset, F: Form> FromStr for Identifier<String, C, F> {
    type Err = SyntaxError;

    #[inline]
    fn from_str(text: &str) -> Result<Identifier<String, C, F>, SyntaxError> {
        Identifier::<&str, C, F>::parse(text).map(Identifier::into_owned)
    }
}

/// Parses an identifier that borrows `text`, as [`parse`](Identifier::parse) does.
///
/// ```
/// use iri_rs::Iri;
///
/// let iri: Iri<&str> = "http://a/b".try_into().unwrap();
/// assert_eq!(iri.path(), "/b");
/// ```
impl<'a, C: Charset, F: Form> TryFrom<&'a str> for Identifier<&'a str, C, F> {
    type Error = SyntaxError;

    #[inline]
    fn try_from(text: &'a str) -> Result<Identifier<&'a str, C, F>, SyntaxError> {
        Identifier::parse(text)
    }
}

/// Parses an identifier that keeps `text`, as [`parse`](Identifier::parse) does. The error gives `text` back, so a
/// rejected `String` is not lost.
#[cfg(feature = "alloc")]
impl<C: Charset, F: Form> TryFrom<String> for Identifier<String, C, F> {
    type Error = ParseError<String>;

    #[inline]
    fn try_from(text: String) -> Result<Identifier<String, C, F>, ParseError<String>> {
        match runtime::parse::<C, F>(text.as_bytes()) {
            // SAFETY: the scan of this text found the layout, and a stable storage gave it the same text.
            #[expect(unsafe_code, reason = "the layout of a scan fits its text")]
            Ok(layout) => Ok(unsafe { Identifier::scanned(text, layout) }),
            Err(error) => Err(ParseError::new(text, production::<C, F>(), error)),
        }
    }
}
