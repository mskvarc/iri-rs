//! Why a text is rejected: the [`Reason`], the [`Component`] it concerns, and the [`Production`] that was parsed.

use core::fmt;

/// The part of an identifier that a rejection concerns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Component {
    /// The scheme, before the first `:`.
    Scheme,
    /// The user information, before the `@` of the authority.
    UserInfo,
    /// The host of the authority.
    Host,
    /// The port of the authority, after the `:` that follows the host.
    Port,
    /// The path.
    Path,
    /// The query, after the first `?`.
    Query,
    /// The fragment, after the first `#`.
    Fragment,
}

// By hand, because a derive would bring a proc macro into every build of this crate.
impl fmt::Display for Component {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Component::Scheme => "scheme",
            Component::UserInfo => "user info",
            Component::Host => "host",
            Component::Port => "port",
            Component::Path => "path",
            Component::Query => "query",
            Component::Fragment => "fragment",
        })
    }
}

/// Why a text is not valid for the production or component that was parsed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Reason {
    /// A full identifier has no scheme (RFC 3986 section 3).
    MissingScheme,
    /// The text before the first `:` is empty, so the scheme is empty.
    EmptyScheme,
    /// A relative reference has a scheme (RFC 3986 section 4.2).
    UnexpectedScheme,
    /// The first segment of a relative path holds a `:` that does not end a valid scheme (RFC 3986 section 4.2).
    ColonInFirstSegment,
    /// A character that the component may not hold.
    InvalidCharacter {
        /// The character.
        character: char,
        /// The component it is in.
        component: Component,
    },
    /// A character beyond ASCII, which a URI never holds.
    NotAscii {
        /// The character.
        character: char,
        /// The component it is in.
        component: Component,
    },
    /// A `%` that two hexadecimal digits do not follow (RFC 3986 section 2.1).
    InvalidPercentEncoding {
        /// The component it is in.
        component: Component,
    },
    /// A host that starts with `[` and does not end with `]`.
    UnclosedIpLiteral,
    /// An IP literal that is not an `IPv6address` of RFC 3986 section 3.2.2.
    InvalidIpv6Address,
    /// An IP literal that starts with `v` and is not an `IPvFuture` of RFC 3986 section 3.2.2.
    InvalidIpvFuture,
    /// The text is longer than `u32::MAX` bytes.
    TooLong,
    /// Bytes that are not UTF-8, which only [`parse_bytes`](crate::Identifier::parse_bytes) reads.
    InvalidUtf8,
}

// By hand, because a derive would bring a proc macro into every build of this crate.
impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Reason::MissingScheme => f.write_str("no scheme"),
            Reason::EmptyScheme => f.write_str("empty scheme"),
            Reason::UnexpectedScheme => f.write_str("a relative reference has no scheme"),
            Reason::ColonInFirstSegment => f.write_str("the first segment of a relative path holds a colon"),
            Reason::InvalidCharacter { character, component } => write!(f, "{character:?} is not allowed in the {component}"),
            Reason::NotAscii { character, component } => write!(f, "non-ASCII character {character:?} in the {component}"),
            Reason::InvalidPercentEncoding { component } => write!(f, "malformed percent-encoding in the {component}"),
            Reason::UnclosedIpLiteral => f.write_str("unclosed IP literal in the host"),
            Reason::InvalidIpv6Address => f.write_str("malformed IPv6 address in the host"),
            Reason::InvalidIpvFuture => f.write_str("malformed IPvFuture address in the host"),
            Reason::TooLong => f.write_str("longer than 4 GiB"),
            Reason::InvalidUtf8 => f.write_str("invalid UTF-8"),
        }
    }
}

/// The grammar rule that a text was parsed as: one of the six productions of RFC 3986 and RFC 3987.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Production {
    /// `IRI` of RFC 3987, parsed as [`Iri`](crate::Iri).
    Iri,
    /// `IRI-reference` of RFC 3987, parsed as [`IriRef`](crate::IriRef).
    IriReference,
    /// `irelative-ref` of RFC 3987, parsed as [`RelativeIri`](crate::RelativeIri).
    RelativeIriReference,
    /// `URI` of RFC 3986, parsed as [`Uri`](crate::Uri).
    Uri,
    /// `URI-reference` of RFC 3986, parsed as [`UriRef`](crate::UriRef).
    UriReference,
    /// `relative-ref` of RFC 3986, parsed as [`RelativeUri`](crate::RelativeUri).
    RelativeUriReference,
}

// By hand, because a derive would bring a proc macro into every build of this crate.
impl fmt::Display for Production {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Production::Iri => "IRI",
            Production::IriReference => "IRI reference",
            Production::RelativeIriReference => "relative IRI reference",
            Production::Uri => "URI",
            Production::UriReference => "URI reference",
            Production::RelativeUriReference => "relative URI reference",
        })
    }
}

#[cfg(test)]
mod tests;
