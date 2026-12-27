//! [`to_uri_with_idna_host`](Identifier::to_uri_with_idna_host), the mapping of RFC 3987 section 3.1 with an
//! international domain name mapped by UTS 46 `ToASCII`, and its inverse,
//! [`to_iri_with_idna_host`](Identifier::to_iri_with_idna_host), which maps the name back by `ToUnicode`.

use alloc::{borrow::Cow, string::String};
use core::ops::{Deref, Range};

use idna::{
    AsciiDenyList,
    uts46::{Hyphens, Uts46},
};
use pct::{Pct, rfc3987};

use crate::{
    charset::{Ascii, Unicode},
    component::{RegName, authority::split},
    form::Form,
    identifier::Identifier,
    layout::{Layout, Parsed, total},
};

/// The length `text` has once every byte beyond ASCII is percent-encoded.
#[inline]
fn mapped_len(text: &str) -> usize {
    total([text.len(), text.bytes().filter(|byte| !byte.is_ascii()).count().saturating_mul(2)])
}

/// The byte range of the host of `parsed`, and the host with its escapes decoded, when it is a reg-name.
///
/// `ToASCII` and `ToUnicode` read characters, so `b%C3%BCcher` and `bücher` are one name.
fn decoded_name(parsed: Parsed<'_>) -> Option<(Range<usize>, Cow<'_, [u8]>)> {
    let start = parsed.layout.authority()?.start;
    let (user_info, host, _) = split(parsed.authority()?);
    if host.starts_with('[') {
        return None;
    }
    let start = start + user_info.map_or(0, |user_info| user_info.len() + 1);
    Some((start..start + host.len(), Pct::new(host).ok()?.decode()))
}

/// The byte range of the host of `parsed`, and the host UTS 46 `ToASCII` maps it to, when the host is a reg-name that
/// holds characters beyond ASCII, written or percent-encoded, and `ToASCII` accepts it.
///
/// Characters that a URL host may not hold, the WHATWG forbidden domain code points, fail `ToASCII`. A name that
/// `ToASCII` writes with a character a reg-name may not hold, such as `{`, or empties, such as one soft hyphen, counts
/// as refused.
fn ascii_host(parsed: Parsed<'_>) -> Option<(Range<usize>, String)> {
    let (host, decoded) = decoded_name(parsed)?;
    if decoded.is_ascii() {
        return None;
    }
    let ascii = idna::domain_to_ascii_cow(&decoded, AsciiDenyList::URL).ok()?.into_owned();
    // An emptied name would leave `https:///a/b`, which names no host and which a browser reads as the host `a`.
    if ascii.is_empty() {
        return None;
    }
    RegName::<Ascii>::parse(&ascii).ok()?;
    Some((host, ascii))
}

/// The byte range of the host of `parsed`, and the host UTS 46 `ToUnicode` maps it to, when the host is a reg-name with
/// an `xn--` label, and `ToUnicode` accepts it. `ToASCII` maps the result back to the same name.
fn unicode_host(parsed: Parsed<'_>) -> Option<(Range<usize>, String)> {
    let (host, decoded) = decoded_name(parsed)?;
    let is_encoded = |label: &[u8]| label.get(..4).is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"xn--"));
    if !decoded.split(|&byte| byte == b'.').any(is_encoded) {
        return None;
    }
    let (unicode, valid) = Uts46::new().to_unicode(&decoded, AsciiDenyList::URL, Hyphens::Allow);
    valid.ok()?;
    // The URL deny list lets through characters that a reg-name may not hold, such as `{`.
    RegName::<Unicode>::parse(&unicode).ok()?;
    Some((host, unicode.into_owned()))
}

/// Appends `text` with every character beyond ASCII percent-encoded, as RFC 3987 section 3.1 maps it.
fn push_mapped(out: &mut String, text: &str) {
    out.push_str(&rfc3987::to_uri(text));
}

impl<S: Deref<Target = str>, F: Form> Identifier<S, Unicode, F> {
    /// [`to_uri`](Identifier::to_uri), except that a reg-name host with characters beyond ASCII, written or
    /// percent-encoded, is mapped by UTS 46 `ToASCII`, as RFC 3987 section 3.1 allows for a host known to be a DNS
    /// name. The host's escapes are decoded first. A host that `ToASCII` refuses or empties, an IP literal and an ASCII
    /// host are mapped as `to_uri` maps them.
    ///
    /// Whether the host is a DNS name is the caller's to know. It is one under each scheme that has a
    /// [`default_port`](crate::component::Scheme::default_port), and the syntax does not say for any other.
    ///
    /// ```
    /// use iri_rs::Iri;
    ///
    /// let iri = Iri::parse("https://B\u{fc}cher.example/caf\u{e9}").unwrap();
    /// assert_eq!(
    ///     iri.to_uri_with_idna_host(),
    ///     "https://xn--bcher-kva.example/caf%C3%A9"
    /// );
    /// ```
    ///
    /// # Panics
    ///
    /// When the result would be longer than 4 GiB, which `parse` rejects. Each byte beyond ASCII becomes an escape of
    /// three bytes, so an IRI longer than a third of 4 GiB can reach that length.
    #[must_use]
    pub fn to_uri_with_idna_host(&self) -> Identifier<Cow<'_, str>, Ascii, F> {
        let parsed = self.parsed();
        let layout = parsed.layout;
        let Some((host, ascii)) = ascii_host(parsed) else {
            return self.to_uri();
        };
        let before = parsed.get(..host.start);
        let after = parsed.get(host.end..);
        let mut out = String::with_capacity(total([mapped_len(before), ascii.len(), mapped_len(after)]));
        push_mapped(&mut out, before);
        out.push_str(&ascii);
        push_mapped(&mut out, after);
        let shift = |end: usize| -> usize {
            if end <= host.start {
                mapped_len(parsed.get(..end))
            } else {
                mapped_len(before) + ascii.len() + mapped_len(parsed.get(host.end..end))
            }
        };
        let mapped = Layout::new(
            shift(layout.scheme_end()),
            shift(layout.authority_end()),
            shift(layout.path_end()),
            shift(layout.query_end()),
        );
        Identifier::written(Cow::Owned(out), mapped)
    }
}

impl<S: Deref<Target = str>, F: Form> Identifier<S, Ascii, F> {
    /// [`to_iri`](Identifier::to_iri), except that a reg-name host with an `xn--` label is mapped by UTS 46
    /// `ToUnicode`, as RFC 3987 section 3.2.1 allows. It is the inverse of
    /// [`to_uri_with_idna_host`](Identifier::to_uri_with_idna_host), and which hosts are DNS names is the caller's to
    /// know here too.
    ///
    /// The host's escapes are decoded first, and `ToUnicode` writes its ASCII letters in lowercase.
    /// `to_uri_with_idna_host` maps the result back to the same name, letter case aside. A host that `ToUnicode`
    /// refuses, such as `xn--a.example`, and one without an `xn--` label are mapped as `to_iri` maps them.
    ///
    /// Two names can look alike in Unicode where their `xn--` forms do not, so check a host before you show it as the
    /// target of a link.
    ///
    /// ```
    /// use iri_rs::Uri;
    ///
    /// let uri = Uri::parse("https://xn--bcher-kva.example/caf%C3%A9").unwrap();
    /// let iri = uri.to_iri_with_idna_host();
    /// assert_eq!(iri, "https://b\u{fc}cher.example/caf\u{e9}");
    /// assert_eq!(iri.to_uri_with_idna_host(), uri);
    /// ```
    ///
    /// # Panics
    ///
    /// When the result would be longer than 4 GiB, which `parse` rejects. A host can be longer in Unicode than in its
    /// `xn--` form.
    #[must_use]
    pub fn to_iri_with_idna_host(&self) -> Identifier<Cow<'_, str>, Unicode, F> {
        let iri = self.to_iri();
        let parsed = iri.parsed();
        let Some((host, unicode)) = unicode_host(parsed) else {
            return iri;
        };
        let (before, after) = (parsed.get(..host.start), parsed.get(host.end..));
        let mut out = String::with_capacity(total([before.len(), unicode.len(), after.len()]));
        out.push_str(before);
        out.push_str(&unicode);
        out.push_str(after);
        let layout = parsed.layout;
        let shift = |end: usize| end - host.len() + unicode.len();
        let mapped = Layout::new(
            layout.scheme_end(),
            shift(layout.authority_end()),
            shift(layout.path_end()),
            shift(layout.query_end()),
        );
        Identifier::written(Cow::Owned(out), mapped)
    }
}
