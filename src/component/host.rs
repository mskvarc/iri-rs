//! [`Host`], the host of an authority, classified by [`HostKind`] into an IPv4 or IPv6 address, an [`IpvFuture`]
//! literal or a [`RegName`].

#[cfg(feature = "alloc")]
use alloc::borrow::Cow;
use core::{
    marker::PhantomData,
    net::{Ipv4Addr, Ipv6Addr},
};

#[cfg(feature = "alloc")]
use pct::{Encoder, rfc3986, rfc3987};

use crate::{
    charset::{Ascii, Charset, Marker, Unicode},
    component::{
        Decode,
        encoded::{encoded, whole},
    },
    error::{Component, Reason, SyntaxError},
    scan::{
        authority::ip_literal,
        class::REG_NAME,
        ip::{ipv_future, ipv4, ipv6},
        text::invalid,
    },
};

encoded! {
    /// A registered name: `*( iunreserved / pct-encoded / sub-delims )` (RFC 3987 section 2.2),
    /// `*( unreserved / pct-encoded / sub-delims )` in a URI (RFC 3986 section 3.2.2).
    RegName, class = REG_NAME, component = Host, sets = (REG_NAME, IREG_NAME),
    example = "assert!(iri_rs::component::RegName::<iri_rs::charset::Unicode>::parse(\"example.org\").is_ok());",
    keeps = "It gives no IDNA form of a domain name, which `to_uri_with_idna_host()` does with the feature `idna`."
}

/// The host of an authority, with the brackets of an IP literal: `IP-literal / IPv4address / reg-name` (RFC 3986
/// section 3.2.2).
///
/// ```
/// use iri_rs::{Iri, component::HostKind};
///
/// let iri = Iri::parse("http://[::1]:80/").unwrap();
/// let host = iri.authority().unwrap().host();
/// assert_eq!(host.as_str(), "[::1]");
/// assert_eq!(host.kind(), HostKind::Ipv6(std::net::Ipv6Addr::LOCALHOST));
/// ```
#[derive(Clone, Copy)]
pub struct Host<'a, C: Charset = Unicode> {
    /// The text as written, brackets included.
    text: &'a str,
    /// The charset, which holds no value.
    marker: Marker<C>,
}

/// What a host is, after RFC 3986 section 3.2.2. A host that matches `IPv4address` is an IPv4 address, because the
/// first rule that matches wins, so `1.2.3.04` and `256.1.1.1` are registered names.
///
/// RFC 3986 section 3.2.2 closes this set, so it is exhaustive.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HostKind<'a, C: Charset = Unicode> {
    /// An `IPv4address`.
    Ipv4(Ipv4Addr),
    /// An `IPv6address` in brackets.
    Ipv6(Ipv6Addr),
    /// An `IPvFuture` in brackets.
    IpvFuture(IpvFuture<'a>),
    /// A registered name, usually a domain name.
    RegName(RegName<'a, C>),
}

impl<'a, C: Charset> Host<'a, C> {
    /// The host over `text`, which this crate has checked.
    #[inline]
    pub(crate) const fn new(text: &'a str) -> Host<'a, C> {
        Host { text, marker: PhantomData }
    }

    /// Parses `text` as a host, keeping it as written.
    ///
    /// ```
    /// use iri_rs::{charset::Unicode, component::Host};
    ///
    /// assert!(Host::<Unicode>::parse("[v7.x:y]").is_ok());
    /// assert!(Host::<Unicode>::parse("[::1]:80").is_err());
    /// ```
    ///
    /// # Errors
    ///
    /// The [`SyntaxError`] of the first character that breaks the rule. Its offset counts bytes of `text`.
    pub fn parse(text: &'a str) -> Result<Host<'a, C>, SyntaxError> {
        let bytes = text.as_bytes();
        if !text.starts_with('[') {
            whole::<C, REG_NAME>(text, Component::Host)?;
            return Ok(Host::new(text));
        }
        let end = ip_literal::<C>(bytes, 0)?;
        let after = text.find(']').map_or(end, |close| close + 1);
        if after == bytes.len() {
            Ok(Host::new(text))
        } else {
            Err(invalid::<C>(bytes, after, Component::Host))
        }
    }

    /// The text as written, brackets included.
    #[inline]
    #[must_use]
    pub const fn as_str(&self) -> &'a str {
        self.text
    }

    /// What the host is: an IPv4 address, an IP literal, or a registered name.
    ///
    /// ```
    /// use iri_rs::{
    ///     charset::Unicode,
    ///     component::{Host, HostKind},
    /// };
    ///
    /// assert!(matches!(
    ///     Host::<Unicode>::parse("1.2.3.4").unwrap().kind(),
    ///     HostKind::Ipv4(_)
    /// ));
    /// assert!(matches!(
    ///     Host::<Unicode>::parse("1.2.3.04").unwrap().kind(),
    ///     HostKind::RegName(_)
    /// ));
    /// ```
    #[must_use]
    pub fn kind(&self) -> HostKind<'a, C> {
        let bytes = self.text.as_bytes();
        if let Some(inner) = self.text.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')) {
            if ipv_future(inner.as_bytes(), 0, inner.len()) {
                return HostKind::IpvFuture(IpvFuture::new(inner));
            }
            if let Some(pieces) = ipv6(inner.as_bytes(), 0, inner.len()) {
                return HostKind::Ipv6(Ipv6Addr::from(pieces));
            }
        } else if let Some(octets) = ipv4(bytes, 0, bytes.len()) {
            return HostKind::Ipv4(Ipv4Addr::from(octets));
        }
        HostKind::RegName(RegName::new(self.text))
    }
}

/// The host of a URI is the same host of an IRI (RFC 3987 section 2.2).
impl<'a> From<Host<'a, Ascii>> for Host<'a, Unicode> {
    #[inline]
    fn from(host: Host<'a, Ascii>) -> Host<'a, Unicode> {
        Host::new(host.text)
    }
}

/// The kind of a URI host is the same kind of an IRI host.
impl<'a> From<HostKind<'a, Ascii>> for HostKind<'a, Unicode> {
    #[inline]
    fn from(kind: HostKind<'a, Ascii>) -> HostKind<'a, Unicode> {
        match kind {
            HostKind::Ipv4(address) => HostKind::Ipv4(address),
            HostKind::Ipv6(address) => HostKind::Ipv6(address),
            HostKind::IpvFuture(future) => HostKind::IpvFuture(future),
            HostKind::RegName(name) => HostKind::RegName(name.into()),
        }
    }
}

/// An `IPvFuture` literal, without its brackets: `"v" 1*HEXDIG "." 1*( unreserved / sub-delims / ":" )` (RFC 3986
/// section 3.2.2).
///
/// ```
/// use iri_rs::component::IpvFuture;
///
/// let future = IpvFuture::parse("v7.x:y").unwrap();
/// assert_eq!(future.version(), "7");
/// assert_eq!(future.address(), "x:y");
/// ```
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IpvFuture<'a> {
    /// The text as written, without the brackets.
    text: &'a str,
}

impl<'a> IpvFuture<'a> {
    /// The literal over `text`, which this crate has checked.
    #[inline]
    pub(crate) const fn new(text: &'a str) -> IpvFuture<'a> {
        IpvFuture { text }
    }

    /// Parses `text`, without brackets, as an `IPvFuture` literal.
    ///
    /// # Errors
    ///
    /// [`InvalidIpvFuture`](Reason::InvalidIpvFuture) at offset 0 when `text` breaks the rule.
    pub const fn parse(text: &'a str) -> Result<IpvFuture<'a>, SyntaxError> {
        if ipv_future(text.as_bytes(), 0, text.len()) {
            Ok(IpvFuture::new(text))
        } else {
            Err(SyntaxError::new(0, Reason::InvalidIpvFuture))
        }
    }

    /// The text as written, without the brackets.
    #[inline]
    #[must_use]
    pub const fn as_str(&self) -> &'a str {
        self.text
    }

    /// The version, the hex digits between the `v` and the first `.`.
    #[must_use]
    pub fn version(&self) -> &'a str {
        let rest = self.text.get(1..).unwrap_or_default();
        rest.split_once('.').map_or(rest, |(version, _)| version)
    }

    /// The address, after the first `.`.
    #[must_use]
    pub fn address(&self) -> &'a str {
        self.text.split_once('.').map_or("", |(_, address)| address)
    }
}

#[cfg(test)]
mod tests;
