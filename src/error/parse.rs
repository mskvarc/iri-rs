//! [`ParseError`], the rejection of an owned text.

use core::{error::Error, fmt};

use crate::error::{Production, SyntaxError};

/// A rejected text that the caller or an operation owned, given back with the production it was parsed as and the
/// [`SyntaxError`]. `Iri::try_from` of a `String` returns a `ParseError<String>`, so the allocation is not lost.
/// [`Identifier::parse`](crate::Identifier::parse) returns the [`SyntaxError`] alone.
///
/// ```
/// use iri_rs::Iri;
///
/// let error = Iri::try_from(String::from("/rel")).unwrap_err();
/// assert_eq!(error.to_string(), "invalid IRI: no scheme at byte 0");
/// assert_eq!(error.into_input(), "/rel");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParseError<T> {
    /// The text that was parsed.
    input: T,
    /// The production it was parsed as.
    production: Production,
    /// Where and why it breaks the grammar.
    error: SyntaxError,
}

impl<T> ParseError<T> {
    /// The rejection of `input` as `production`.
    #[inline]
    pub(crate) const fn new(input: T, production: Production, error: SyntaxError) -> ParseError<T> {
        ParseError { input, production, error }
    }

    /// The text that was parsed.
    #[must_use]
    pub const fn input(&self) -> &T {
        &self.input
    }

    /// The text that was parsed, given back.
    #[must_use]
    pub fn into_input(self) -> T {
        self.input
    }

    /// The production the text was parsed as.
    #[must_use]
    pub const fn production(&self) -> Production {
        self.production
    }

    /// Where and why the text breaks the grammar.
    #[must_use]
    pub const fn syntax_error(&self) -> SyntaxError {
        self.error
    }
}

// By hand, because a derive would bring a proc macro into every build of this crate.
impl<T> fmt::Display for ParseError<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid {}: {}", self.production, self.error)
    }
}

// By hand, because a derive would bring a proc macro into every build of this crate. The message already holds the
// syntax error, so there is no source.
impl<T: fmt::Debug> Error for ParseError<T> {}

/// The syntax error alone, so that `?` works in a function that returns a [`SyntaxError`].
///
/// ```
/// use iri_rs::{Iri, error::SyntaxError};
///
/// fn term(name: &str) -> Result<Iri, SyntaxError> {
///     Ok(Iri::parse("https://schema.org/")?.concat(name)?)
/// }
/// assert_eq!(term("name").unwrap(), "https://schema.org/name");
/// assert_eq!(term("a b").unwrap_err().offset(), 20);
/// ```
impl<T> From<ParseError<T>> for SyntaxError {
    fn from(error: ParseError<T>) -> SyntaxError {
        error.error
    }
}
