//! Every error of the crate.
//!
//! A rejected parse gives a [`SyntaxError`], which says where and why. A [`Reason`] says which rule the text breaks, a
//! [`Component`] in which part of the identifier. With `alloc`, `try_from` of a `String` gives a `ParseError`, which
//! adds the [`Production`] that was parsed and gives the text back. A [`PortError`] says why a port is no `u16`, and
//! with `http1` an `HttpUriError` why an identifier is no `http::Uri`.

use core::{error::Error, fmt};

#[cfg(feature = "http1")]
pub use self::http::HttpUriError;
#[cfg(feature = "alloc")]
pub use self::parse::ParseError;
pub use self::{
    port::PortError,
    reason::{Component, Production, Reason},
};

#[cfg(feature = "http1")]
mod http;
#[cfg(feature = "alloc")]
mod parse;
mod port;
mod reason;

/// Where and why a text breaks the grammar: the [`Reason`] and the byte offset of the first offending character.
///
/// ```
/// use iri_rs::{
///     Iri,
///     error::{Component, Reason},
/// };
///
/// let error = Iri::parse("http://a b").unwrap_err();
/// assert_eq!(error.offset(), 8);
/// assert_eq!(
///     error.reason(),
///     Reason::InvalidCharacter {
///         character: ' ',
///         component: Component::Host
///     }
/// );
/// assert_eq!(
///     error.to_string(),
///     "' ' is not allowed in the host at byte 8"
/// );
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SyntaxError {
    /// The byte offset of the first offending character.
    offset: usize,
    /// Why the text is rejected.
    reason: Reason,
}

impl SyntaxError {
    /// The error of `reason` at `offset`.
    #[inline]
    pub(crate) const fn new(offset: usize, reason: Reason) -> SyntaxError {
        SyntaxError { offset, reason }
    }

    /// The byte offset of the first offending character, counted from the start of the parsed text.
    #[must_use]
    pub const fn offset(&self) -> usize {
        self.offset
    }

    /// Why the text is rejected.
    #[must_use]
    pub const fn reason(&self) -> Reason {
        self.reason
    }

    /// Stops constant evaluation with a message that names the reason. The literal macros and the [`Scheme`] constants
    /// call it, so an invalid literal is a compile error. Constant evaluation cannot format numbers, so the message
    /// holds the reason only.
    ///
    /// # Panics
    ///
    /// Always, which is its purpose: in constant evaluation the panic is the compile error.
    ///
    /// [`Scheme`]: crate::component::Scheme
    #[expect(clippy::panic, reason = "a panic in constant evaluation is the compile error for an invalid literal")]
    pub const fn abort(self) -> ! {
        match self.reason {
            Reason::MissingScheme => panic!("invalid literal: no scheme"),
            Reason::EmptyScheme => panic!("invalid literal: empty scheme"),
            Reason::UnexpectedScheme => panic!("invalid literal: a relative reference has no scheme"),
            Reason::ColonInFirstSegment => panic!("invalid literal: the first segment of a relative path holds a colon"),
            Reason::InvalidCharacter { .. } => panic!("invalid literal: a character is not allowed in its component"),
            Reason::NotAscii { .. } => panic!("invalid literal: a URI holds a non-ASCII character"),
            Reason::InvalidPercentEncoding { .. } => panic!("invalid literal: malformed percent-encoding"),
            Reason::UnclosedIpLiteral => panic!("invalid literal: unclosed IP literal in the host"),
            Reason::InvalidIpv6Address => panic!("invalid literal: malformed IPv6 address in the host"),
            Reason::InvalidIpvFuture => panic!("invalid literal: malformed IPvFuture address in the host"),
            Reason::TooLong => panic!("invalid literal: longer than 4 GiB"),
            Reason::InvalidUtf8 => panic!("invalid literal: invalid UTF-8"),
        }
    }
}

// By hand, because a derive would bring a proc macro into every build of this crate.
impl fmt::Display for SyntaxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} at byte {}", self.reason, self.offset)
    }
}

// By hand, because a derive would bring a proc macro into every build of this crate.
impl Error for SyntaxError {}
