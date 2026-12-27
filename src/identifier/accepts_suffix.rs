//! [`Identifier::accepts_suffix`], the verdict of `concat` without the joined text.

use core::ops::Deref;

use crate::{
    charset::Charset,
    error::Component,
    form::{Form, sealed::SchemeRule},
    identifier::Identifier,
    layout::fits,
    scan::{
        Checked,
        authority::{at_end, at_sign_follows, port},
        class::{PATH, QUERY, REG_NAME, SCHEME, USER_INFO},
        kernels::scalar::table,
        runtime,
        scheme,
    },
};

impl<S: Deref<Target = str>, C: Charset, F: Form> Identifier<S, C, F> {
    /// Whether this identifier followed by `suffix` is an identifier too, as a namespace followed by a local name often
    /// is. It is whether `parse` of the joined text succeeds, found without joining the two, so nothing is allocated.
    ///
    /// Only the suffix is scanned, unless it continues an authority, or gives a scheme to a text that has none. Those
    /// two also look at what is there. On an identifier from `parse_unchecked` of a text that `parse` rejects, the
    /// result is unspecified, as its components are.
    ///
    /// ```
    /// use iri_rs::Iri;
    ///
    /// let schema = Iri::parse("https://schema.org/").unwrap();
    /// assert!(schema.accepts_suffix("name"));
    /// assert!(!schema.accepts_suffix("a b"));
    ///
    /// // A suffix can also change what comes before it. Here it brings the authority.
    /// let scheme = Iri::parse("https:").unwrap();
    /// assert!(scheme.accepts_suffix("//schema.org/name"));
    /// assert!(!scheme.accepts_suffix("//schema.org:name"));
    /// ```
    #[must_use]
    pub fn accepts_suffix(&self, suffix: &str) -> bool {
        let parsed = self.parsed();
        let (text, path, bytes) = (parsed.text, parsed.path(), suffix.as_bytes());
        if !fits(text.len().saturating_add(bytes.len())) {
            false
        } else if text.is_empty() {
            runtime::scan::<C, F, Checked>(suffix).is_ok()
        } else if parsed.fragment().is_some() {
            reaches_the_end::<C>(bytes, 0, Component::Fragment)
        } else if parsed.query().is_some() {
            reaches_the_end::<C>(bytes, 0, Component::Query)
        } else if let Some(authority) = parsed.authority() {
            let end = if path.is_empty() { authority_end::<C>(authority, bytes) } else { Some(0) };
            end.is_some_and(|end| reaches_the_end::<C>(bytes, end, Component::Path))
        } else if parsed.scheme().is_some() || path.contains('/') {
            continues_path::<C>(path, suffix)
        } else {
            match suffix.split_once(':') {
                // The first segment of a relative reference becomes a scheme, as `a` does before `b:c`.
                Some((rest, after)) if !rest.contains(['/', '?', '#']) => {
                    !matches!(F::SCHEME, SchemeRule::Forbidden)
                        && scheme::check::<C>(text.as_bytes()).is_ok()
                        && table::<SCHEME>(rest.as_bytes(), 0) == rest.len()
                        && continues_path::<C>("", after)
                }
                Some(_) | None => reaches_the_end::<C>(bytes, 0, Component::Path),
            }
        }
    }
}

/// Whether `suffix` can follow `path`, the path so far of a text without an authority. The two can form the `//` of an
/// authority between them.
fn continues_path<C: Charset>(path: &str, suffix: &str) -> bool {
    let bytes = suffix.as_bytes();
    let end = match "//".strip_prefix(path) {
        Some(slashes) if suffix.starts_with(slashes) => runtime::authority::<C>(bytes, slashes.len()).ok(),
        Some(_) | None => Some(0),
    };
    end.is_some_and(|end| reaches_the_end::<C>(bytes, end, Component::Path))
}

/// Whether `bytes` from `start` to their end continue `component`, which is a path, a query or a fragment, and hold the
/// components after it.
fn reaches_the_end<C: Charset>(bytes: &[u8], start: usize, component: Component) -> bool {
    let (mut at, mut component) = (start, component);
    loop {
        let run = if component == Component::Path {
            runtime::run::<C, PATH>(bytes, at, component)
        } else {
            runtime::run::<C, QUERY>(bytes, at, component)
        };
        let Ok(end) = run else {
            return false;
        };
        component = match bytes.get(end) {
            None => return true,
            Some(b'?') if component == Component::Path => Component::Query,
            Some(b'#') if component != Component::Fragment => Component::Fragment,
            Some(_) => return false,
        };
        at = end + 1;
    }
}

/// The end in `bytes` of the authority that `written`, an authority on its own, starts, or `None` where the two form
/// none. An `@` in `bytes` makes everything before it user info.
fn authority_end<C: Charset>(written: &str, bytes: &[u8]) -> Option<usize> {
    let host_and_port = match written.split_once('@') {
        Some((_, host_and_port)) => host_and_port,
        None if at_sign_follows(bytes, 0) => {
            let end = runtime::run::<C, USER_INFO>(bytes, 0, Component::UserInfo).ok()?;
            let is_user_info = bytes.get(end) == Some(&b'@') && !written.starts_with('[');
            return if is_user_info { runtime::host::<C>(bytes, end + 1).ok() } else { None };
        }
        None => written,
    };
    if host_and_port.is_empty() {
        return runtime::host::<C>(bytes, 0).ok();
    }
    // The colons inside of an IP literal come before its `]`.
    let after_literal = host_and_port.rsplit_once(']').map(|(_, after)| after);
    if after_literal.unwrap_or(host_and_port).contains(':') {
        return port::<C>(bytes, 0).ok();
    }
    let end = if after_literal.is_some() {
        0
    } else {
        runtime::run::<C, REG_NAME>(bytes, 0, Component::Host).ok()?
    };
    if bytes.get(end) == Some(&b':') {
        port::<C>(bytes, end + 1).ok()
    } else {
        at_end(bytes, end).then_some(end)
    }
}
