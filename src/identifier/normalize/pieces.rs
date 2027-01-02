//! The normal form of an identifier, component by component: each piece borrows the text where it needs no change.
//!
//! [`is_plainly_normal`] tells most texts that are already normal without building pieces, and [`write_plain`] writes
//! the normal form of most others straight into a buffer. [`Pieces::of`] gives the pieces of one rung,
//! [`Pieces::is_unchanged`] says whether they spell the text as written, and [`Pieces::write`] writes them out with
//! their layout. The comparison of `equivalent()` removes dot segments through [`remove_dots`].

use alloc::{borrow::Cow, string::String};

use crate::{
    append::{append, append_lowercase, append_normal_escapes},
    component::{Port, Scheme, authority::split},
    identifier::{
        dot_segments::{Sink, has_dot_segments, remove_for_resolution, remove_keeping_climbs},
        guard::{Context, guard},
        normalize::{
            Steps,
            glance::{Glance, Head, has_normal_escapes},
            host::{has_uppercase, host, is_normal_host},
            percent::{escapes_a_tilde, percent, percent_path},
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
    /// Whether the scheme-based rung changes the port or writes the [`EMPTY`](AuthorityPieces::EMPTY) authority.
    changed: bool,
}

impl AuthorityPieces<'static> {
    /// The empty authority, which the scheme-based rung writes for a local file where the text has another or none.
    const EMPTY: AuthorityPieces<'static> = AuthorityPieces {
        user_info: None,
        host: Cow::Borrowed(""),
        port: None,
        changed: true,
    };
}

/// The components of a normal form.
#[derive(Debug)]
pub(crate) struct Pieces<'a> {
    /// The scheme, in lowercase.
    scheme: Option<Cow<'a, str>>,
    /// The authority.
    authority: Option<AuthorityPieces<'a>>,
    /// What comes before a path that loses no dot segment: a path guard, or the `/` of an empty path under an
    /// authority.
    prefix: &'static str,
    /// The path, percent-normalised, with its dot segments.
    path: Cow<'a, str>,
    /// Whether the path [`loses_dots`], which [`Pieces::write`] removes as it writes the path, and the prefix after it.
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

/// Whether the scheme-based rung writes the [`EMPTY`](AuthorityPieces::EMPTY) authority before `path`, in place of
/// `authority`, where the two and `scheme` are in their normal form. It does for a local file whose authority is absent
/// or is `localhost` alone.
///
/// To the scheme `file`, "no authority, an empty host, and "localhost" all mean the end-user's machine" (RFC 3986
/// section 3.2.2), and a reference to such a default "should be normalized to an empty authority" (section 6.2.3). That
/// section keeps the host beside user info or a port. Without an authority, a text whose path does not start with `/` is
/// no `file` URI (RFC 8089 section 2), and stays as it is.
fn is_local_file(scheme: Option<&str>, authority: Option<&AuthorityPieces<'_>>, path: &str) -> bool {
    scheme == Some("file")
        && match authority {
            Some(AuthorityPieces {
                user_info: None,
                host,
                port: None,
                ..
            }) => host == "localhost",
            Some(_) => false,
            None => path.starts_with('/'),
        }
}

/// The only text of a scheme and an authority in their normal form for which [`is_local_file`] holds.
const LOCAL_FILE: &str = "file://localhost";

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

/// What comes before `path`, a path in its normal form: the `/` of an empty path where `rooted` says so, or the guard
/// of `context`.
fn prefix(context: Context, rooted: bool, path: &str) -> &'static str {
    if rooted && path.is_empty() { "/" } else { guard(context, path) }
}

/// Whether the normal form of `decoded`, a percent-normalised path in `context`, loses dot segments. It does where the
/// path holds one, unless the path follows a scheme and no authority and does not start with `/`.
///
/// RFC 3986 section 6.2.2.3 calls dot segments "intended only for use within relative references", which resolve
/// against a hierarchy. A path without a root after a scheme need not be one. Section 5.2.4 would drop the first
/// segment of `tag:x,2026:a/../b` and give `tag:/b`, which `tag:y,1999:z/../b` would become too. That is a false
/// positive, which section 6.1 rules out.
#[inline]
pub(crate) fn loses_dots(decoded: &str, context: Context) -> bool {
    (context != Context::Scheme || decoded.starts_with('/')) && has_dot_segments(decoded)
}

/// Appends `decoded`, a percent-normalised path that [`loses_dots`] in `context`, to `out` without its dot segments.
/// `out` holds what comes before the path, which is nothing for a relative-path reference.
///
/// Under a scheme or an authority the dot segments go as resolution removes them (RFC 3986 section 5.2.4), so an
/// identifier whose path has a root and no escaped dot is equivalent to what it resolves to. An escaped one is a dot
/// segment here, where `decoded` holds it as `.`, and none in resolution. A relative-path reference keeps the `..`
/// segments that climb its future base, and a path that empties becomes `./`, because `.` names the base's directory
/// while the empty path names the base itself.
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
        changed: written != port_text,
    }
}

/// Whether `parsed`, which holds what `seen` says, is already in its normal form on the rung of `steps`, told without
/// building its pieces.
///
/// It holds when every escape is normal, in uppercase hex and of no `unreserved` character, the host has no escape and
/// is in its normal form, the scheme has no uppercase letter, a DID has no `~`, and the path loses no dot segment and
/// needs no guard, and on the scheme-based rung when the port, the empty path and the authority of a local file need no
/// change either. Each of these leaves its piece borrowed, so where it holds, [`Pieces::is_unchanged`] holds too. Where
/// it fails, the pieces decide.
///
/// The [`glance`](crate::identifier::normalize::glance::glance) at the text settles most of it for most texts, and only
/// what it leaves open is looked at again.
#[inline]
pub(crate) fn is_plainly_normal(parsed: Parsed<'_>, steps: Steps, seen: Glance) -> bool {
    let layout = parsed.layout;
    let head = match seen.head {
        Head::Normal => true,
        Head::Uppercase => false,
        Head::Special => has_normal_head(parsed),
    };
    if !head {
        return false;
    }
    if seen.escapes && !has_normal_escapes(parsed.text) {
        return false;
    }
    let path = parsed.path();
    if layout.has_authority() {
        // The path is empty or starts with `/`, so it needs no guard and has no dot segment without a `/` before it.
        if steps == Steps::Scheme
            && ((path.is_empty() && layout.has_scheme()) || !has_normal_port(parsed) || parsed.get(..layout.authority_end()) == LOCAL_FILE)
        {
            return false;
        }
        return !seen.dots || !has_dot_segments(path);
    }
    if steps == Steps::Scheme && parsed.text.starts_with("file:/") {
        // A local file without an authority, which gets the empty one.
        return false;
    }
    let context = if layout.has_scheme() { Context::Scheme } else { Context::Bare };
    guard(context, path).is_empty() && !loses_dots(path, context) && !escapes_a_tilde(parsed)
}

/// Whether the scheme and the host are in their normal form, where the authority is more than a plain host and a port.
/// An escape in the host is left to the pieces, because the case of the letters around it can change.
fn has_normal_head(parsed: Parsed<'_>) -> bool {
    let is_normal = |authority| {
        let (_, host, _) = split(authority);
        !search::contains(host.as_bytes(), b'%') && is_normal_host(host)
    };
    !parsed.scheme().is_some_and(has_uppercase) && parsed.authority().is_none_or(is_normal)
}

/// Whether the scheme-based rung keeps the port, or the lack of one, as it is written.
#[inline]
fn has_normal_port(parsed: Parsed<'_>) -> bool {
    let authority = parsed.authority().unwrap_or_default();
    if !search::contains(authority.as_bytes(), b':') {
        return true;
    }
    let (_, _, port_text) = split(authority);
    port(port_text, Steps::Scheme, parsed.scheme().and_then(default_port)) == port_text
}

/// The normal form of `parsed`, which holds what `seen` says and is not [`is_plainly_normal`], on the rung of `steps`,
/// with its layout. It is `None` where [`Pieces`] have to write it: without an authority, and with one that is more
/// than a plain host and a port.
///
/// The components go into the buffer in their normal form, one after the other. None of them grows, and the path starts
/// with a `/` or is empty, so it needs no guard.
pub(crate) fn write_plain(parsed: Parsed<'_>, steps: Steps, seen: Glance) -> Option<(String, Layout)> {
    let layout = parsed.layout;
    let authority = parsed.authority()?;
    if seen.head == Head::Special {
        return None;
    }
    let path = parsed.path();
    let mut out = String::with_capacity(parsed.text.len() + usize::from(path.is_empty()));
    append_lowercase(&mut out, parsed.get(..layout.authority_end()));
    if steps == Steps::Scheme && !has_normal_port(parsed) {
        let (_, host, port_text) = split(authority);
        out.truncate(layout.scheme_end() + 2 + host.len());
        if let Some(port) = port(port_text, steps, parsed.scheme().and_then(default_port)) {
            out.push(':');
            append(&mut out, port);
        }
    }
    if steps == Steps::Scheme && out == LOCAL_FILE {
        out.truncate(layout.scheme_end() + 2);
    }
    let authority_end = out.len();
    if path.is_empty() && steps == Steps::Scheme && layout.has_scheme() {
        out.push('/');
    }
    if !seen.escapes {
        if seen.dots {
            remove_for_resolution(path, &mut out);
        } else {
            append(&mut out, path);
        }
        let path_end = out.len();
        append(&mut out, parsed.get(layout.path_end()..));
        let query_end = path_end + layout.query_end().saturating_sub(layout.path_end());
        return Some((out, Layout::new(layout.scheme_end(), authority_end, path_end, query_end)));
    }
    append_normal_escapes(&mut out, path);
    // An escaped dot is a dot here, so a dot segment is looked for in what is written.
    let decoded = out.get(authority_end..).filter(|path| has_dot_segments(path)).map(String::from);
    if let Some(decoded) = decoded {
        out.truncate(authority_end);
        remove_for_resolution(&decoded, &mut out);
    }
    let path_end = out.len();
    append_normal_escapes(&mut out, parsed.get(layout.path_end()..layout.query_end()));
    let query_end = out.len();
    append_normal_escapes(&mut out, parsed.get(layout.query_end()..));
    Some((out, Layout::new(layout.scheme_end(), authority_end, path_end, query_end)))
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
        let local = steps == Steps::Scheme && is_local_file(scheme.as_deref(), authority.as_ref(), parsed.path());
        let authority = if local { Some(AuthorityPieces::EMPTY) } else { authority };
        let context = Context::of(scheme_text.as_ref(), authority.as_ref());
        let rooted = steps == Steps::Scheme && authority.is_some() && scheme.is_some();
        let path = percent_path(parsed);
        let dots = loses_dots(&path, context);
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
                .is_none_or(|authority| authority.user_info.as_ref().is_none_or(borrowed) && borrowed(&authority.host) && !authority.changed)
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
