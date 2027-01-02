//! The intended changes from 4.1.1, as predicates on one input. A property leaves out exactly the cases that one of
//! these predicates names. [`scheme_steps_changed`] and [`ipv6_form_changed`] read the components that 4.1.1 finds, and
//! [`is_urn`] asks `urn()` of 5.0.
//!
//! - [`is_urn`]: 5.0 treats an identifier that RFC 8141 accepts as a URN by RFC 8141, which the unit tests of the crate
//!   check. `normalized()`, `normalized_for_scheme()` and `equivalent()` take its RFC 8141 section 3.1 normal form,
//!   `resolve_against()` gives it back as written, and `relative_to()` writes no relative path for it.
//! - [`scheme_steps_changed`]: `normalized_for_scheme()` drops the default ports of `ws`, `wss` and `ftp`, writes a
//!   port without its leading zeros, gives an empty path under an authority as `/` under every scheme, and gives a local
//!   file the empty authority, so `file:/a` and `file://localhost/a` become `file:///a`.
//! - [`ipv6_form_changed`]: `normalized()`, `normalized_for_scheme()` and `equivalent()` write an IPv6 literal in the
//!   form of RFC 5952 section 4.
//! - [`empty_first_segment_kept`]: `normalized()`, `normalized_for_scheme()` and `equivalent()` keep an empty segment
//!   that comes first in a relative path, as in `.//a`. 4.1.1 dropped it, so `.//a` became `a`, which resolves
//!   elsewhere.
//! - [`rootless_dots_kept`]: `normalized()`, `normalized_for_scheme()` and `equivalent()` keep the dot segments of a
//!   path that follows a scheme and no authority and does not start with `/`. 4.1.1 removed them, so
//!   `tag:x,2026:a/../b` and `tag:y,1999:z/../b` both became `tag:/b`.
//! - [`did_tilde_escaped`]: `normalized()` and `normalized_for_scheme()` write the `~` of a DID as `%7E`, because the
//!   grammar of a DID has no `~`. 4.1.1 wrote `~` for both, so `did:web:example.com:%7Ealice` became
//!   `did:web:example.com:~alice`, which is no DID. `equivalent()` gives what it gave.
//! - [`idna_host_emptied`]: `to_uri_with_idna_host()` keeps a host that UTS 46 `ToASCII` empties, such as one soft
//!   hyphen, percent-encoded. 4.1.1 wrote it empty, so `https://\u{ad}/a/b` became `https:///a/b`.
//! - [`idna_host_broken`]: `to_uri_with_idna_host()` keeps a host that `ToASCII` writes with a character no host may
//!   hold percent-encoded. 4.1.1 wrote the character, so `//\u{a1}%22` became `//xn--"-5ba`, which is no URI reference.
//!
//! Resolution cannot fail in 5.0. [`resolution`](crate::properties::resolution) leaves out what 4.1.1 refuses without a
//! predicate, because 4.1.1's own result says so.

use std::net::Ipv6Addr;

use crate::{Components, Production, v4, v5};

/// The schemes whose default port 5.0 drops besides those of `http` and `https`, with that port.
const NEW_DEFAULT_PORTS: [(&str, &str); 3] = [("ws", "80"), ("wss", "443"), ("ftp", "21")];

/// The schemes that 4.1.1 already gave an empty path of `/` under an authority.
const EMPTY_PATH_SCHEMES: [&str; 2] = ["http", "https"];

/// The host and the port of `authority`, which a parser has accepted. The user info ends at its `@`, an IP literal at
/// its `]`, and a reg-name at its first `:`.
#[must_use]
pub fn host_and_port(authority: &str) -> (&str, Option<&str>) {
    let rest = authority.split_once('@').map_or(authority, |(_, rest)| rest);
    if rest.starts_with('[') {
        return match rest.find(']') {
            Some(end) => {
                let (host, after) = rest.split_at(end + 1);
                (host, after.strip_prefix(':'))
            }
            None => (rest, None),
        };
    }
    match rest.split_once(':') {
        Some((host, port)) => (host, Some(port)),
        None => (rest, None),
    }
}

/// Whether `input` as `production` is a URN that RFC 8141 accepts.
#[must_use]
pub fn is_urn(production: Production, input: &str) -> bool {
    v5::is_urn(production, input)
}

/// Whether `host` is `localhost` in any letter case, where the escape of a letter stands for it.
fn is_localhost(host: &str) -> bool {
    let mut host = host.to_ascii_lowercase();
    for letter in "localhost".chars() {
        for spelling in [letter, letter.to_ascii_uppercase()] {
            host = host.replace(&format!("%{:02x}", u32::from(spelling)), &letter.to_string());
        }
    }
    host == "localhost"
}

/// Whether an identifier with `components` and the scheme `file` names a local file without the empty authority: it has
/// no authority and a path that starts with `/`, or the host `localhost` without user info and without a port. RFC 3986
/// section 6.2.3 writes the default of a scheme as the empty authority.
fn local_file_rewritten(components: &Components) -> bool {
    match &components.authority {
        None => components.path.starts_with('/'),
        Some(authority) => !authority.contains('@') && matches!(host_and_port(authority), (host, None | Some("")) if is_localhost(host)),
    }
}

/// Whether the crate changes `normalized_for_scheme()` of an identifier with `components` since 4.1.1. It does when the
/// port has a leading zero, when the scheme is `ws`, `wss` or `ftp` and the port is its default, when the path under an
/// authority is empty and the scheme is any other than `http` and `https`, and when [`local_file_rewritten`] holds under
/// the scheme `file`.
#[must_use]
pub fn scheme_steps_changed(components: &Components) -> bool {
    let scheme = components.scheme.as_deref().map(str::to_ascii_lowercase);
    if scheme.as_deref() == Some("file") && local_file_rewritten(components) {
        return true;
    }
    let Some(authority) = &components.authority else {
        return false;
    };
    if let (_, Some(port)) = host_and_port(authority) {
        if port.len() > 1 && port.starts_with('0') {
            return true;
        }
        if scheme.as_deref().is_some_and(|scheme| NEW_DEFAULT_PORTS.contains(&(scheme, port))) {
            return true;
        }
    }
    components.path.is_empty() && scheme.is_some_and(|scheme| !EMPTY_PATH_SCHEMES.contains(&scheme.as_str()))
}

/// Whether 5.0 changes the normal forms and `equivalent()` of an identifier with `components`. It does when the host is
/// an IPv6 literal whose text in lowercase differs from its RFC 5952 form. The standard library's `Display` of
/// `Ipv6Addr` gives that form, with the mixed notation of RFC 5952 section 5 for an IPv4-mapped address, as its
/// documentation says.
#[must_use]
pub fn ipv6_form_changed(components: &Components) -> bool {
    let Some(authority) = &components.authority else {
        return false;
    };
    let (host, _) = host_and_port(authority);
    let Some(literal) = host.strip_prefix('[').and_then(|host| host.strip_suffix(']')) else {
        return false;
    };
    literal
        .parse::<Ipv6Addr>()
        .is_ok_and(|address| address.to_string() != literal.to_ascii_lowercase())
}

/// Whether 5.0 changes the normal forms and `equivalent()` of a relative-path reference with `components`. It does when
/// the removal of its dot segments, where `%2E` is a dot, meets an empty segment with no other before it. An empty
/// segment that ends the path is the `/` at its end, which both versions keep.
#[must_use]
pub fn empty_first_segment_kept(components: &Components) -> bool {
    if components.scheme.is_some() || components.authority.is_some() || components.path.starts_with('/') {
        return false;
    }
    let path = components.path.replace("%2E", ".").replace("%2e", ".");
    let segments: Vec<&str> = path.split('/').collect();
    let mut kept: Vec<&str> = Vec::new();
    for (at, &segment) in segments.iter().enumerate() {
        match segment {
            "." => {}
            ".." if kept.last().is_some_and(|&last| last != "..") => {
                kept.pop();
            }
            "" if kept.is_empty() && at + 1 < segments.len() => return true,
            segment => kept.push(segment),
        }
    }
    false
}

/// Whether the normal forms and `equivalent()` of an identifier with `components` keep dot segments that 4.1.1 removed.
/// They do when a path without a root follows a scheme and no authority and holds a dot segment, where `%2E` is a dot.
/// RFC 3986 section 6.1 rules out the false positives that their removal gave.
#[must_use]
pub fn rootless_dots_kept(components: &Components) -> bool {
    components.scheme.is_some()
        && components.authority.is_none()
        && !components.path.starts_with('/')
        && components
            .path
            .replace("%2E", ".")
            .replace("%2e", ".")
            .split('/')
            .any(|segment| matches!(segment, "." | ".."))
}

/// Whether the normal forms of an identifier with `components` have `%7E` where 4.1.1 wrote `~`. They do when the
/// scheme is `did`, there is no authority, and the path holds a `~` or its escape before its first `/`.
#[must_use]
pub fn did_tilde_escaped(components: &Components) -> bool {
    components.scheme.as_deref().is_some_and(|scheme| scheme.eq_ignore_ascii_case("did"))
        && components.authority.is_none()
        && components
            .path
            .split('/')
            .next()
            .is_some_and(|did| ["~", "%7E", "%7e"].iter().any(|tilde| did.contains(tilde)))
}

/// Whether [`ipv6_form_changed`], [`empty_first_segment_kept`] or [`rootless_dots_kept`] holds. Each changes both
/// normal forms and `equivalent()`.
#[must_use]
pub fn normal_form_changed(components: &Components) -> bool {
    ipv6_form_changed(components) || empty_first_segment_kept(components) || rootless_dots_kept(components)
}

/// Whether 4.1.1's `to_uri_with_idna_host()` gave `mapped`, a text that 4.1.1 itself does not accept as a URI
/// reference.
#[must_use]
pub fn idna_host_broken(mapped: &str) -> bool {
    !v4::accepts(Production::UriRef, mapped)
}

/// Whether 4.1.1's `to_uri_with_idna_host()` emptied the host: an identifier with `components` has one, and its
/// mapping, with the components `mapped`, has an empty one.
#[must_use]
pub fn idna_host_emptied(components: &Components, mapped: &Components) -> bool {
    let has_host = |components: &Components| components.authority.as_deref().is_some_and(|authority| !host_and_port(authority).0.is_empty());
    has_host(components) && !has_host(mapped)
}
