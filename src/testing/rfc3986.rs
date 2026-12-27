//! Resolution written from the text of RFC 3986 on strings, with nothing of this crate: the split of appendix B, the
//! transformation of section 5.2.2, the merge of 5.2.3, the dot-segment removal of 5.2.4 and the recomposition of 5.3.
//! The tests compare the crate with it.

use std::string::String;

/// The components of a reference, as the regular expression of RFC 3986 appendix B captures them.
struct Reference<'a> {
    /// `$2`.
    scheme: Option<&'a str>,
    /// `$4`.
    authority: Option<&'a str>,
    /// `$5`.
    path: &'a str,
    /// `$7`.
    query: Option<&'a str>,
    /// `$9`.
    fragment: Option<&'a str>,
}

/// `^(([^:/?#]+):)?(//([^/?#]*))?([^?#]*)(\?([^#]*))?(#(.*))?` over `text`.
fn split(text: &str) -> Reference<'_> {
    let until = |text: &str, stops: &[char]| text.find(stops).unwrap_or(text.len());
    let (head, tail) = text.split_at(until(text, &[':', '/', '?', '#']));
    let (scheme, rest) = match tail.strip_prefix(':') {
        Some(rest) if !head.is_empty() => (Some(head), rest),
        _ => (None, text),
    };
    let (authority, rest) = match rest.strip_prefix("//") {
        Some(rest) => {
            let (authority, rest) = rest.split_at(until(rest, &['/', '?', '#']));
            (Some(authority), rest)
        }
        None => (None, rest),
    };
    let (path, rest) = rest.split_at(until(rest, &['?', '#']));
    let (query, rest) = match rest.strip_prefix('?') {
        Some(rest) => {
            let (query, rest) = rest.split_at(until(rest, &['#']));
            (Some(query), rest)
        }
        None => (None, rest),
    };
    Reference {
        scheme,
        authority,
        path,
        query,
        fragment: rest.strip_prefix('#'),
    }
}

/// Section 5.2.4: the input buffer is consumed from the front and the output buffer is cut back at its last `/`.
pub(crate) fn remove_dot_segments(path: &str) -> String {
    let mut input = String::from(path);
    let mut output = String::new();
    while !input.is_empty() {
        if let Some(rest) = input.strip_prefix("../").or_else(|| input.strip_prefix("./")) {
            input = String::from(rest);
        } else if let Some(rest) = input.strip_prefix("/./").or_else(|| (input == "/.").then_some("")) {
            input = std::format!("/{rest}");
        } else if let Some(rest) = input.strip_prefix("/../").or_else(|| (input == "/..").then_some("")) {
            input = std::format!("/{rest}");
            output.truncate(output.rfind('/').unwrap_or(0));
        } else if input == "." || input == ".." {
            input.clear();
        } else {
            let from = usize::from(input.starts_with('/'));
            let end = input.split_at(from).1.find('/').map_or(input.len(), |slash| from + slash);
            let (segment, rest) = input.split_at(end);
            output.push_str(segment);
            input = String::from(rest);
        }
    }
    output
}

/// Section 5.2.3.
fn merge(base: &Reference<'_>, path: &str) -> String {
    if base.authority.is_some() && base.path.is_empty() {
        return std::format!("/{path}");
    }
    let kept = base.path.rfind('/').map_or(0, |slash| slash + 1);
    std::format!("{}{path}", base.path.split_at(kept).0)
}

/// Sections 5.2.2 and 5.3: `reference` resolved against `base`, which has a scheme. RFC 3986 section 3.3 allows no path
/// that starts with `//` without an authority, and the crate writes `/.` before one, so the recomposition does too.
pub(crate) fn resolve(base: &str, reference: &str) -> String {
    let (base, r) = (split(base), split(reference));
    let (scheme, authority, path, query);
    if r.scheme.is_some() {
        (scheme, authority, path, query) = (r.scheme, r.authority, remove_dot_segments(r.path), r.query);
    } else {
        if r.authority.is_some() {
            (authority, path, query) = (r.authority, remove_dot_segments(r.path), r.query);
        } else {
            if r.path.is_empty() {
                path = String::from(base.path);
                query = r.query.or(base.query);
            } else {
                path = if r.path.starts_with('/') {
                    remove_dot_segments(r.path)
                } else {
                    remove_dot_segments(&merge(&base, r.path))
                };
                query = r.query;
            }
            authority = base.authority;
        }
        scheme = base.scheme;
    }
    let mut result = String::new();
    if let Some(scheme) = scheme {
        result.push_str(scheme);
        result.push(':');
    }
    if let Some(authority) = authority {
        result.push_str("//");
        result.push_str(authority);
    } else if path.starts_with("//") {
        result.push_str("/.");
    }
    result.push_str(&path);
    if let Some(query) = query {
        result.push('?');
        result.push_str(query);
    }
    if let Some(fragment) = r.fragment {
        result.push('#');
        result.push_str(fragment);
    }
    result
}
