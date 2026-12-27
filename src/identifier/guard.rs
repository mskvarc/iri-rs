//! The path guards: the prefix written before a path so that it reads back as a path where an identifier is put
//! together from its components.

use crate::search;

/// What comes before a path in an identifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Context {
    /// An authority, with or without a scheme.
    Authority,
    /// A scheme and no authority.
    Scheme,
    /// Neither a scheme nor an authority: a relative-path reference.
    Bare,
}

impl Context {
    /// The context of a path after `scheme` and `authority`, where `None` stands for an absent component.
    #[inline]
    pub(crate) const fn of<T, U>(scheme: Option<&T>, authority: Option<&U>) -> Context {
        if authority.is_some() {
            Context::Authority
        } else if scheme.is_some() {
            Context::Scheme
        } else {
            Context::Bare
        }
    }
}

/// Whether the first segment of `path`, up to its first `/`, holds a `:`.
#[inline]
fn first_segment_has_colon(path: &str) -> bool {
    path.bytes().take_while(|&byte| byte != b'/').any(|byte| byte == b':')
}

/// The prefix written before `path` in `context`.
///
/// - Under an authority it is `/` when the path is neither empty nor starts with `/`, so that the path is the one
///   RFC 3986 section 5.2.3 merges to, rather than part of the host.
/// - Without an authority it is `/.` when the path starts with `//`, which would read as an authority (RFC 3986
///   section 3.3). `/.` denotes the same path, and it is a fixed point of later resolution.
/// - Without a scheme and an authority it is `./` when the first segment holds a `:`, which would read as a scheme
///   (RFC 3986 section 4.2).
/// - Otherwise it is nothing.
#[inline]
pub(crate) fn guard(context: Context, path: &str) -> &'static str {
    match context {
        Context::Authority if !path.is_empty() && !path.starts_with('/') => "/",
        Context::Scheme | Context::Bare if path.starts_with("//") => "/.",
        Context::Bare if first_segment_has_colon(path) => "./",
        Context::Authority | Context::Scheme | Context::Bare => "",
    }
}

/// Whether `path` needs no guard without a scheme and an authority: whether [`guard`] in [`Context::Bare`] is empty. It
/// searches the first segment a word at a time, for callers that test many paths. [`guard`] keeps the byte loop, which
/// keeps it small enough to inline into normalisation.
#[inline]
pub(crate) fn bare_is_plain(path: &str) -> bool {
    !path.starts_with("//") && !search::before(path.as_bytes(), b':', b'/')
}

#[cfg(test)]
mod tests;
