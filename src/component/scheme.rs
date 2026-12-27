//! [`Scheme`], the scheme of an identifier, and the constants of common schemes.

use core::{
    cmp::Ordering,
    hash::{Hash, Hasher},
};

use crate::{charset::Unicode, error::SyntaxError, scan::scheme::check};

/// The scheme of an identifier, without its `:`: `ALPHA *( ALPHA / DIGIT / "+" / "-" / "." )` (RFC 3986 section 3.1).
///
/// It keeps the text as written, and compares, orders and hashes without regard to ASCII case, because RFC 3986 section
/// 3.1 makes schemes case-insensitive. `==` with a string ignores case too, and `==` on identifiers still compares
/// their text.
///
/// ```
/// use iri_rs::{Iri, component::Scheme};
///
/// let iri = Iri::parse("HTTP://a").unwrap();
/// assert_eq!(iri.scheme(), Scheme::HTTP);
/// assert_eq!(iri.scheme().as_str(), "HTTP");
/// ```
#[derive(Clone, Copy)]
pub struct Scheme<'a> {
    /// The text as written.
    text: &'a str,
}

/// The scheme of `text`, or the abort of constant evaluation.
const fn constant(text: &'static str) -> Scheme<'static> {
    match Scheme::parse(text) {
        Ok(scheme) => scheme,
        Err(error) => error.abort(),
    }
}

impl Scheme<'static> {
    /// `http`, of RFC 9110 section 4.2.1.
    pub const HTTP: Scheme<'static> = constant("http");

    /// `https`, of RFC 9110 section 4.2.2.
    pub const HTTPS: Scheme<'static> = constant("https");
    /// `ws`, of RFC 6455 section 3.
    pub const WS: Scheme<'static> = constant("ws");
    /// `wss`, of RFC 6455 section 3.
    pub const WSS: Scheme<'static> = constant("wss");
    /// `ftp`, of RFC 1738 section 3.2.
    pub const FTP: Scheme<'static> = constant("ftp");

    /// `urn`, of RFC 8141.
    pub const URN: Scheme<'static> = constant("urn");

    /// `file`, of RFC 8089.
    pub const FILE: Scheme<'static> = constant("file");

    /// The empty text, which only the components of an unchecked identifier can give.
    pub(crate) const EMPTY: Scheme<'static> = Scheme { text: "" };
}

impl<'a> Scheme<'a> {
    /// The scheme over `text`, which this crate has checked.
    #[inline]
    pub(crate) const fn new(text: &'a str) -> Scheme<'a> {
        Scheme { text }
    }

    /// Parses `text` as a scheme, keeping it as written.
    ///
    /// ```
    /// use iri_rs::component::Scheme;
    ///
    /// assert_eq!(Scheme::parse("a+b-c.d").unwrap().as_str(), "a+b-c.d");
    /// assert!(Scheme::parse("1x").is_err());
    /// ```
    ///
    /// # Errors
    ///
    /// [`EmptyScheme`](crate::error::Reason::EmptyScheme) for the empty text, and
    /// [`InvalidCharacter`](crate::error::Reason::InvalidCharacter) at the first character the rule does not allow.
    #[inline]
    pub const fn parse(text: &'a str) -> Result<Scheme<'a>, SyntaxError> {
        match check::<Unicode>(text.as_bytes()) {
            Ok(()) => Ok(Scheme { text }),
            Err(error) => Err(error),
        }
    }

    /// The text as written.
    #[inline]
    #[must_use]
    pub const fn as_str(&self) -> &'a str {
        self.text
    }

    /// The default port of the scheme: 80 for `http` and `ws`, 443 for `https` and `wss`, and 21 for `ftp`, whatever
    /// the case of the scheme, and `None` for every other scheme.
    ///
    /// `normalized_for_scheme()` of an identifier drops this port. Other schemes have default ports too, as `ssh` does,
    /// and it keeps those.
    ///
    /// ```
    /// use iri_rs::{Iri, component::Scheme};
    ///
    /// let iri = Iri::parse("HTTPS://example.org/").unwrap();
    /// assert_eq!(iri.scheme().default_port(), Some(443));
    /// assert_eq!(Scheme::URN.default_port(), None);
    /// ```
    #[must_use]
    pub const fn default_port(&self) -> Option<u16> {
        // RFC 9110 section 4.2, RFC 6455 section 3 and RFC 1738 section 3.2.
        if self.text.eq_ignore_ascii_case("https") || self.text.eq_ignore_ascii_case("wss") {
            Some(443)
        } else if self.text.eq_ignore_ascii_case("http") || self.text.eq_ignore_ascii_case("ws") {
            Some(80)
        } else if self.text.eq_ignore_ascii_case("ftp") {
            Some(21)
        } else {
            None
        }
    }
}

// By hand, because RFC 3986 section 3.1 makes schemes case-insensitive, which a derive would not.
impl PartialEq for Scheme<'_> {
    #[inline]
    fn eq(&self, other: &Scheme<'_>) -> bool {
        self.text.eq_ignore_ascii_case(other.text)
    }
}

// By hand, because `PartialEq` above is by hand.
impl Eq for Scheme<'_> {}

// By hand, because `Ord` below is by hand.
impl PartialOrd for Scheme<'_> {
    #[inline]
    fn partial_cmp(&self, other: &Scheme<'_>) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

// By hand, so that the order agrees with the case-insensitive `==`. It is the byte order of the texts in lowercase.
impl Ord for Scheme<'_> {
    fn cmp(&self, other: &Scheme<'_>) -> Ordering {
        self.text
            .bytes()
            .map(|byte| byte.to_ascii_lowercase())
            .cmp(other.text.bytes().map(|byte| byte.to_ascii_lowercase()))
    }
}

// By hand, so that the hash agrees with the case-insensitive `==`.
impl Hash for Scheme<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        for byte in self.text.bytes() {
            state.write_u8(byte.to_ascii_lowercase());
        }
        state.write_u8(0xFF);
    }
}

#[cfg(test)]
mod tests;
