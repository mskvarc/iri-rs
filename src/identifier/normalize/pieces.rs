//! The normal form of an identifier, component by component: each piece borrows the text where it needs no change.
//!
//! [`is_plainly_normal`] tells most texts that are already normal without building pieces. [`Pieces::of`] gives the
//! pieces of one rung, [`Pieces::is_unchanged`] says whether they spell the text as written, and [`Pieces::write`]
//! writes them out with their layout. The comparison of `equivalent()` removes dot segments through [`remove_dots`].

use alloc::{borrow::Cow, string::String};

use pct::{Normalizer, Pct};

use crate::{
    component::{Port, Scheme, authority::split},
    identifier::{
        dot_segments::{Sink, has_dot_segments, remove_for_resolution, remove_keeping_climbs},
        guard::{Context, guard},
        normalize::{
            Steps,
            host::{has_uppercase, host, is_normal_host},
            percent::percent,
        },
    },
    layout::{Layout, Parsed},
    search,
};

/// The authority of a normal form.
#[derive(Debug)]
struct AuthorityPieces<'a> {
    /// The user info, percent-normalised.
    user_info: Option<Cow<'a, str>>,
    /// The host, percent-normalised and in lowercase, an IPv6 address in its RFC 5952 form.
    host: Cow<'a, str>,
    /// The port as the rung writes it.
    port: Option<&'a str>,
    /// Whether the port differs from the text.
    port_changed: bool,
}

/// The components of a normal form.
#[derive(Debug)]
pub(crate) struct Pieces<'a> {
    /// The scheme, in lowercase.
    scheme: Option<Cow<'a, str>>,
    /// The authority.
    authority: Option<AuthorityPieces<'a>>,
    /// What comes before a path without dot segments: a path guard, or the `/` of an empty path under an authority.
    prefix: &'static str,
    /// The path, percent-normalised, with its dot segments when `dots` says so.
    path: Cow<'a, str>,
    /// Whether the path has dot segments, which [`Pieces::write`] removes as it writes the path, and the prefix after
    /// it.
    dots: bool,
    /// What comes before the path.
    context: Context,
    /// Whether an empty path is written `/`, as the scheme-based rung writes it under a scheme and an authority.
    rooted: bool,
    /// The query, percent-normalised.
    query: Option<Cow<'a, str>>,
    /// The fragment, percent-normalised.
    fragment: Option<Cow<'a, str>>,
}

/// The default port of `scheme`, which the scheme-based rung drops.
const fn default_port(scheme: &str) -> Option<u16> {
    Scheme::new(scheme).default_port()
}

/// The port as the rung of `steps` writes it after a scheme whose default port is `default`. The syntax-based rung
/// keeps it as written. The scheme-based rung drops an empty port, writes the port without leading zeros (RFC 3986
/// section 3.2.3), and then drops it when it is the default.
fn port(port: Option<&str>, steps: Steps, default: Option<u16>) -> Option<&str> {
    let port = port?;
    match steps {
        Steps::Syntax => Some(port),
        Steps::Scheme => {
            let trimmed = port.trim_start_matches('0');
            let trimmed = if trimmed.is_empty() && !port.is_empty() {
                port.get(port.len() - 1..).unwrap_or(port)
            } else {
                trimmed
            };
            if trimmed.is_empty() || default.is_some_and(|default| u16::try_from(Port::new(trimmed)) == Ok(default)) {
                None
            } else {
                Some(trimmed)
            }
        }
    }
}

/// What comes before `path`, a normal path without dot segments: the `/` of an empty path where `rooted` says so, or
/// the guard of `context`.
fn prefix(context: Context, rooted: bool, path: &str) -> &'static str {
    if rooted && path.is_empty() { "/" } else { guard(context, path) }
}

/// Appends `decoded`, a percent-normalised path, to `out` without its dot segments. `out` holds what comes before the
/// path, which is nothing for a relative-path reference.
///
/// Under a scheme or an authority the dot segments go as resolution removes them (RFC 3986 section 5.2.4), so an
/// identifier without an escaped dot is equivalent to what it resolves to. An escaped one is a dot segment here, where
/// `decoded` holds it as `.`, and none in resolution. A relative-path reference keeps the `..` segments that climb its
/// future base, and a path that empties becomes `./`, because `.` names the base's directory while the empty path names
/// the base itself.
pub(crate) fn remove_dots(decoded: &str, context: Context, out: &mut impl Sink) {
    match context {
        Context::Authority | Context::Scheme => remove_for_resolution(decoded, out),
        Context::Bare => {
            remove_keeping_climbs(decoded, out);
            if out.len() == 0 {
                out.push_str("./");
            }
        }
    }
}

/// The authority pieces of `authority` on the rung of `steps`, after a scheme whose default port is `default`.
fn authority(authority: &str, steps: Steps, default: Option<u16>) -> AuthorityPieces<'_> {
    let (user_info, host_text, port_text) = split(authority);
    let written = port(port_text, steps, default);
    AuthorityPieces {
        user_info: user_info.map(percent),
        host: host(host_text),
        port: written,
        port_changed: written != port_text,
    }
}

/// Whether `parsed` is already in its normal form on the rung of `steps`, told without building its pieces.
///
/// It holds when every escape is normal, in uppercase hex and of no `unreserved` character, the host has no escape and
/// is in its normal form, the scheme has no uppercase letter, and the path has no dot segment and needs no guard, and
/// on the scheme-based rung when the port and the empty path need no change either. Each of these leaves its piece
/// borrowed, so where it holds, [`Pieces::is_unchanged`] holds too. Where it fails, the pieces decide.
pub(crate) fn is_plainly_normal(parsed: Parsed<'_>, steps: Steps) -> bool {
    let escaped = search::contains(parsed.text.as_bytes(), b'%');
    // An escape is normal by itself, in uppercase hex and of no `unreserved` character, so one pct pass tells it for
    // several components at once.
    let normal_escapes = |part: &str| Pct::new(part).is_ok_and(|pct| pct.is_normalized_with(&Normalizer::RFC3986));
    let scheme = parsed.scheme();
    if scheme.is_some_and(has_uppercase) {
        return false;
    }
    let authority = parsed.authority();
    if let Some(authority) = authority {
        let (user_info, host, port_text) = split(authority);
        if escaped && (search::contains(host.as_bytes(), b'%') || user_info.is_some_and(|user_info| !normal_escapes(user_info))) {
            return false;
        }
        if !is_normal_host(host) {
            return false;
        }
        if steps == Steps::Scheme && port(port_text, steps, scheme.and_then(default_port)) != port_text {
            return false;
        }
    }
    let path = parsed.path();
    if steps == Steps::Scheme && path.is_empty() && authority.is_some() && scheme.is_some() {
        return false;
    }
    guard(Context::of(scheme.as_ref(), authority.as_ref()), path).is_empty()
        && !has_dot_segments(path)
        && (!escaped || normal_escapes(parsed.get(parsed.layout.authority_end()..)))
}

impl<'a> Pieces<'a> {
    /// The pieces of the normal form of `parsed` on the rung of `steps`.
    pub(crate) fn of(parsed: Parsed<'a>, steps: Steps) -> Pieces<'a> {
        let scheme_text = parsed.scheme();
        let scheme = scheme_text.map(|scheme| {
            if has_uppercase(scheme) {
                Cow::Owned(scheme.to_ascii_lowercase())
            } else {
                Cow::Borrowed(scheme)
            }
        });
        let default = match steps {
            Steps::Syntax => None,
            Steps::Scheme => scheme_text.and_then(default_port),
        };
        let authority = parsed.authority().map(|text| authority(text, steps, default));
        let context = Context::of(scheme_text.as_ref(), authority.as_ref());
        let rooted = steps == Steps::Scheme && authority.is_some() && scheme.is_some();
        let path = percent(parsed.path());
        let dots = has_dot_segments(&path);
        Pieces {
            scheme,
            authority,
            prefix: if dots { "" } else { prefix(context, rooted, &path) },
            path,
            dots,
            context,
            rooted,
            query: parsed.query().map(percent),
            fragment: parsed.fragment().map(percent),
        }
    }

    /// Whether the pieces spell the text they come from, so that the normal form can borrow it.
    pub(crate) fn is_unchanged(&self) -> bool {
        let borrowed = |piece: &Cow<'_, str>| matches!(piece, Cow::Borrowed(_));
        self.scheme.as_ref().is_none_or(borrowed)
            && self
                .authority
                .as_ref()
                .is_none_or(|authority| authority.user_info.as_ref().is_none_or(borrowed) && borrowed(&authority.host) && !authority.port_changed)
            && self.prefix.is_empty()
            && !self.dots
            && borrowed(&self.path)
            && self.query.as_ref().is_none_or(borrowed)
            && self.fragment.as_ref().is_none_or(borrowed)
    }

    /// Writes the normal form into `out`, which is empty, and returns its layout.
    pub(crate) fn write(&self, out: &mut String) -> Layout {
        if let Some(scheme) = &self.scheme {
            out.push_str(scheme);
            out.push(':');
        }
        let scheme_end = out.len();
        if let Some(authority) = &self.authority {
            out.push_str("//");
            if let Some(user_info) = &authority.user_info {
                out.push_str(user_info);
                out.push('@');
            }
            out.push_str(&authority.host);
            if let Some(port) = authority.port {
                out.push(':');
                out.push_str(port);
            }
        }
        let authority_end = out.len();
        if self.dots {
            // The prefix depends on the path without its dot segments, so it goes in once that is written.
            remove_dots(&self.path, self.context, out);
            let prefix = prefix(self.context, self.rooted, out.get(authority_end..).unwrap_or_default());
            if !prefix.is_empty() {
                out.insert_str(authority_end, prefix);
            }
        } else {
            out.push_str(self.prefix);
            out.push_str(&self.path);
        }
        let path_end = out.len();
        if let Some(query) = &self.query {
            out.push('?');
            out.push_str(query);
        }
        let query_end = out.len();
        if let Some(fragment) = &self.fragment {
            out.push('#');
            out.push_str(fragment);
        }
        Layout::new(scheme_end, authority_end, path_end, query_end)
    }
}
