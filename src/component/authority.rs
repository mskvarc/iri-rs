//! [`Authority`], the authority of an identifier, and [`UserInfo`], the user information before its `@`.

#[cfg(feature = "alloc")]
use alloc::borrow::Cow;
use core::marker::PhantomData;

#[cfg(feature = "alloc")]
use pct::{Encoder, rfc3986, rfc3987};

use crate::{
    charset::{Ascii, Charset, Marker, Unicode},
    component::{
        Decode,
        Host,
        Port,
        encoded::{encoded, whole},
    },
    error::{Component, SyntaxError},
    scan::{class::USER_INFO, runtime, text::invalid},
    search,
};

encoded! {
    /// The user information of an authority, before its `@`: `*( iunreserved / pct-encoded / sub-delims / ":" )` (RFC
    /// 3987 section 2.2), `*( unreserved / pct-encoded / sub-delims / ":" )` in a URI (RFC 3986 section 3.2.1).
    UserInfo, class = USER_INFO, component = UserInfo, sets = (USERINFO, IUSERINFO),
    example = "assert!(iri_rs::component::UserInfo::<iri_rs::charset::Unicode>::parse(\"user:pw\").is_ok());",
    keeps = "It keeps `:`, which many schemes read as the end of a user name."
}

/// The authority of an identifier, without its `//`: `[ userinfo "@" ] host [ ":" port ]` (RFC 3986 section 3.2).
///
/// The user info ends at the first `@`. The host is an IP literal in brackets, or a reg-name that ends at the first
/// `:`, and the port follows that `:`.
///
/// ```
/// use iri_rs::Iri;
///
/// let iri = Iri::parse("http://user:pw@Example.COM:8042/").unwrap();
/// let authority = iri.authority().unwrap();
/// assert_eq!(authority.user_info().unwrap().as_str(), "user:pw");
/// assert_eq!(authority.host().as_str(), "Example.COM");
/// assert_eq!(u16::try_from(authority.port().unwrap()), Ok(8042));
/// ```
#[derive(Clone, Copy)]
pub struct Authority<'a, C: Charset = Unicode> {
    /// The text as written.
    text: &'a str,
    /// The charset, which holds no value.
    marker: Marker<C>,
}

/// The user info, the host and the port of an authority's text.
#[inline]
pub(crate) fn split(text: &str) -> (Option<&str>, &str, Option<&str>) {
    // An authority is short, so a word search finds each delimiter sooner than the `memchr` behind `str::find`, whose
    // setup costs more than the scan.
    let position = |text: &str, delimiter: u8| search::find(text.as_bytes(), delimiter);
    let (user_info, rest) = match position(text, b'@') {
        Some(at) => (text.get(..at), text.get(at + 1..).unwrap_or_default()),
        None => (None, text),
    };
    let host_end = if rest.starts_with('[') {
        position(rest, b']').map_or(rest.len(), |close| close + 1)
    } else {
        position(rest, b':').unwrap_or(rest.len())
    };
    let (host, after) = rest.split_at_checked(host_end).unwrap_or((rest, ""));
    (user_info, host, after.strip_prefix(':'))
}

impl<'a, C: Charset> Authority<'a, C> {
    /// The authority over `text`, which this crate has checked.
    #[inline]
    pub(crate) const fn new(text: &'a str) -> Authority<'a, C> {
        Authority { text, marker: PhantomData }
    }

    /// Parses `text` as an authority, without its `//`, keeping it as written.
    ///
    /// ```
    /// use iri_rs::component::Authority;
    ///
    /// let authority = Authority::<iri_rs::charset::Unicode>::parse("h:80").unwrap();
    /// assert_eq!(authority.port().unwrap().as_str(), "80");
    /// assert!(Authority::<iri_rs::charset::Unicode>::parse("h:x").is_err());
    /// ```
    ///
    /// # Errors
    ///
    /// The [`SyntaxError`] of the first character that breaks the rule, in the part of the authority it is in. Its
    /// offset counts bytes of `text`.
    pub fn parse(text: &'a str) -> Result<Authority<'a, C>, SyntaxError> {
        let bytes = text.as_bytes();
        let end = runtime::authority::<C>(bytes, 0)?;
        if end == bytes.len() {
            return Ok(Authority::new(text));
        }
        let component = if bytes.get(end..).unwrap_or_default().contains(&b'@') {
            Component::UserInfo
        } else if split(text.get(..end).unwrap_or_default()).2.is_some() {
            Component::Port
        } else {
            Component::Host
        };
        Err(invalid::<C>(bytes, end, component))
    }

    /// The text as written.
    #[inline]
    #[must_use]
    pub const fn as_str(&self) -> &'a str {
        self.text
    }

    /// The user information, before the first `@`, if there is an `@`.
    #[inline]
    #[must_use]
    pub fn user_info(&self) -> Option<UserInfo<'a, C>> {
        split(self.text).0.map(UserInfo::new)
    }

    /// The host, with the brackets of an IP literal.
    #[inline]
    #[must_use]
    pub fn host(&self) -> Host<'a, C> {
        Host::new(split(self.text).1)
    }

    /// The port, after the `:` that follows the host, if there is that `:`. It may be empty.
    #[inline]
    #[must_use]
    pub fn port(&self) -> Option<Port<'a>> {
        split(self.text).2.map(Port::new)
    }
}

/// The authority of a URI is the same authority of an IRI (RFC 3987 section 2.2).
impl<'a> From<Authority<'a, Ascii>> for Authority<'a, Unicode> {
    #[inline]
    fn from(authority: Authority<'a, Ascii>) -> Authority<'a, Unicode> {
        Authority::new(authority.text)
    }
}

#[cfg(test)]
mod tests;
