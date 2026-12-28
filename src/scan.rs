//! The grammar of RFC 3987 section 2.2 with RFC 3986 section 3, and the scanner that checks it and finds the
//! components.
//!
//! The scanner body is written once, in `scanner`, and instantiated twice. [`constant`] is made of `const fn`s whose
//! class skips are the table and SWAR kernels; it serves `parse_const` and the literal macros. [`runtime`] sends its
//! class skips to the [`kernels`] of the target; it serves `parse`, `parse_unchecked`, the components' `parse` and
//! every operation that checks a text. A whole text goes to the kernel `whole` first, which finds the components of
//! most texts without the scanner. Both return the same [`Layout`] or the same
//! [`SyntaxError`](crate::error::SyntaxError) on every input.
//!
//! The scanner works in this order, and the first failure decides the error. A text longer than `u32::MAX` bytes is
//! [`Reason::TooLong`](crate::error::Reason::TooLong). The scheme candidate is the text before the first `:`, when no
//! `/`, `?` or `#` comes before that `:`. `//` then starts the authority, which runs to the next `/`, `?`, `#` or the
//! end. The path runs to `?`, `#` or the end, the query to `#` or the end, and the fragment to the end.
#![expect(clippy::indexing_slicing, reason = "`get` is not `const`, and each index is below a length checked before it")]

pub(crate) mod authority;
pub(crate) mod class;
pub(crate) mod ip;
#[deny(clippy::indexing_slicing)]
pub(crate) mod kernels;
pub(crate) mod scheme;
pub(crate) mod text;
pub(crate) mod utf8;

use crate::{
    form::{Form, sealed::SchemeRule},
    layout::Layout,
};

/// How the scanner treats the text: checked against the grammar, or only split at its delimiters.
pub(crate) trait Mode {
    /// Whether every character is checked.
    const CHECKED: bool;
}

/// The mode of `parse`: every character is checked, and the first offending one is the error.
pub(crate) enum Checked {}

/// The mode of `parse_unchecked`: the components are found at the delimiters a valid text would have, and nothing is
/// checked, so any text gives a layout.
pub(crate) enum Unchecked {}

impl Mode for Checked {
    const CHECKED: bool = true;
}

impl Mode for Unchecked {
    const CHECKED: bool = false;
}

/// The offset of the first byte of `bytes` from `start` that `stop` accepts, or the length.
#[inline]
const fn find(bytes: &[u8], start: usize, stop: Stop) -> usize {
    let mut at = start;
    while at < bytes.len() {
        let hit = match stop {
            Stop::Scheme => matches!(bytes[at], b':' | b'/' | b'?' | b'#'),
            Stop::Authority => matches!(bytes[at], b'/' | b'?' | b'#'),
            Stop::Path => matches!(bytes[at], b'?' | b'#'),
            Stop::Query => bytes[at] == b'#',
        };
        if hit {
            return at;
        }
        at += 1;
    }
    at
}

/// The delimiters that end a component.
#[derive(Clone, Copy)]
enum Stop {
    /// `:`, `/`, `?` or `#`, which end a scheme candidate.
    Scheme,
    /// `/`, `?` or `#`, which end an authority.
    Authority,
    /// `?` or `#`, which end a path.
    Path,
    /// `#`, which ends a query.
    Query,
}

/// The layout a valid text would have, found at its delimiters with no check. Every boundary is the offset of an ASCII
/// delimiter or of an end of the text, or saturated in a text past 4 GiB. No accessor trusts it as it is: over a string
/// type of the standard library the identifier tests the layout against the text once, and over any other storage each
/// slice is tested, so none can make an accessor panic.
#[inline]
pub(crate) const fn unchecked<F: Form>(bytes: &[u8]) -> Layout {
    let colon = find(bytes, 0, Stop::Scheme);
    let scheme_end = match F::SCHEME {
        SchemeRule::Required | SchemeRule::Optional if colon < bytes.len() && bytes[colon] == b':' => colon + 1,
        SchemeRule::Required | SchemeRule::Optional | SchemeRule::Forbidden => 0,
    };
    let authority_end = if scheme_end + 1 < bytes.len() && bytes[scheme_end] == b'/' && bytes[scheme_end + 1] == b'/' {
        find(bytes, scheme_end + 2, Stop::Authority)
    } else {
        scheme_end
    };
    let path_end = find(bytes, authority_end, Stop::Path);
    let query_end = if path_end < bytes.len() && bytes[path_end] == b'?' {
        find(bytes, path_end + 1, Stop::Query)
    } else {
        path_end
    };
    Layout::new(scheme_end, authority_end, path_end, query_end)
}

/// Writes the scanner for one instance, whose class-skip kernel is `$skip`. The brackets hold `const` for the instance
/// of constant evaluation and nothing for the run-time one.
macro_rules! scanner {
    ([$($constness:tt)*] $skip:ident, $onward:ident) => {
        text_grammar!([$($constness)*] $skip, $onward);
        authority_grammar!([$($constness)*]);

        /// Checks `text` as the production of `C` and `F` and finds its components, or only finds them in the unchecked
        /// mode.
        #[inline]
        pub(crate) $($constness)* fn scan<C: Charset, F: Form, M: Mode>(text: &str) -> Result<Layout, SyntaxError> {
            scan_bytes::<C, F, M>(text.as_bytes())
        }

        /// [`scan`] over bytes, which must be UTF-8 where `C` takes bytes beyond ASCII. With `Ascii` any byte from
        /// `0x80` up is an error, so any bytes serve.
        #[inline]
        pub(crate) $($constness)* fn scan_bytes<C: Charset, F: Form, M: Mode>(bytes: &[u8]) -> Result<Layout, SyntaxError> {
            if !M::CHECKED {
                return Ok(unchecked::<F>(bytes));
            }
            if bytes.is_empty() {
                return match F::SCHEME {
                    SchemeRule::Required => Err(SyntaxError::new(0, Reason::MissingScheme)),
                    SchemeRule::Optional | SchemeRule::Forbidden => Ok(Layout::new(0, 0, 0, 0)),
                };
            }
            if !fits(bytes.len()) {
                return Err(SyntaxError::new(0, Reason::TooLong));
            }
            // `https://`, `http://`, `file://` and `urn:` skip the loop of the scheme candidate.
            let (known, slashes) =
                if matches!(F::SCHEME, SchemeRule::Forbidden) { (0, false) } else { scheme::known(bytes) };
            let scheme_end = if known != 0 {
                known
            } else {
                match candidate(bytes) {
                    Candidate::Absent => match F::SCHEME {
                        SchemeRule::Required => return Err(SyntaxError::new(0, Reason::MissingScheme)),
                        SchemeRule::Optional | SchemeRule::Forbidden => 0,
                    },
                    Candidate::Valid { colon } => match F::SCHEME {
                        SchemeRule::Forbidden => return Err(SyntaxError::new(0, Reason::UnexpectedScheme)),
                        SchemeRule::Required | SchemeRule::Optional => colon + 1,
                    },
                    Candidate::Invalid { colon } => match F::SCHEME {
                        SchemeRule::Forbidden => return Err(SyntaxError::new(colon, Reason::ColonInFirstSegment)),
                        SchemeRule::Required | SchemeRule::Optional => return Err(scheme::error::<C>(bytes, colon)),
                    },
                }
            };
            let authority_end =
                if slashes || (scheme_end + 1 < bytes.len() && bytes[scheme_end] == b'/' && bytes[scheme_end + 1] == b'/') {
                    match authority::<C>(bytes, scheme_end + 2) {
                        Ok(end) => end,
                        Err(error) => return Err(error),
                    }
                } else {
                    scheme_end
                };
            let path_end = match run::<C, PATH>(bytes, authority_end, Component::Path) {
                Ok(end) => end,
                Err(error) => return Err(error),
            };
            let mut at = path_end;
            if at < bytes.len() && bytes[at] == b'?' {
                at = match run::<C, QUERY>(bytes, at + 1, Component::Query) {
                    Ok(end) => end,
                    Err(error) => return Err(error),
                };
            }
            let query_end = at;
            if at < bytes.len() && bytes[at] == b'#' {
                at = match run::<C, QUERY>(bytes, at + 1, Component::Fragment) {
                    Ok(end) => end,
                    Err(error) => return Err(error),
                };
            }
            if at < bytes.len() {
                let component = if at == path_end {
                    Component::Path
                } else if at == query_end {
                    Component::Query
                } else {
                    Component::Fragment
                };
                return Err(invalid::<C>(bytes, at, component));
            }
            Ok(Layout::fitted(scheme_end, authority_end, path_end, query_end))
        }
    };
}

/// The scanner of constant evaluation, whose class skips are the table and SWAR kernels.
pub(crate) mod constant {
    use crate::{
        charset::Charset,
        error::{Component, Reason, SyntaxError},
        form::{Form, sealed::SchemeRule},
        layout::{Layout, fits},
        scan::{
            Mode,
            authority::{at_end, at_sign_follows, authority_grammar, ip_literal, port},
            class::{HEX, PATH, QUERY, REG_NAME, USER_INFO, is},
            kernels::scalar::{no_onward, swar, table_within},
            scheme::{self, Candidate, candidate},
            text::{NEAR, beyond_ascii, in_component, invalid, text_grammar},
            unchecked,
        },
    };

    scanner!([const] swar, no_onward);
}

/// The run-time scanner, whose class skips run the SIMD kernels where the target has them.
pub(crate) mod runtime {
    use crate::{
        charset::Charset,
        error::{Component, Reason, SyntaxError},
        form::{Form, sealed::SchemeRule},
        layout::{Layout, fits},
        scan::{
            Checked,
            Mode,
            authority::{at_end, at_sign_follows, authority_grammar, ip_literal, port},
            class::{HEX, PATH, QUERY, REG_NAME, USER_INFO, is},
            kernels::{Ends, onward, runtime, scalar::table_within, whole},
            scheme::{self, Candidate, candidate},
            text::{NEAR, beyond_ascii, in_component, invalid, text_grammar},
            unchecked,
        },
    };

    scanner!([] runtime, onward);

    /// [`scan_bytes`] in the checked mode, for a whole text. The kernel [`whole`] settles most texts at once, and the
    /// scanner takes those that it leaves.
    #[inline]
    pub(crate) fn parse<C: Charset, F: Form>(bytes: &[u8]) -> Result<Layout, SyntaxError> {
        let ends = if !matches!(bytes.len(), 1..=Ends::LONGEST) {
            Ends::UNSETTLED
        } else if C::UNICODE {
            whole::<true>(bytes)
        } else {
            whole::<false>(bytes)
        };
        match ends.layout() {
            Some(layout) if follows::<F>(layout.scheme_end()) => Ok(layout),
            _ => left::<C, F>(bytes, ends),
        }
    }

    /// The layout of `bytes` as a URI, where the kernel [`whole`] finds one, and then every byte is ASCII. Any bytes
    /// serve. `None` says nothing about them.
    #[inline]
    pub(crate) fn settled_uri<F: Form>(bytes: &[u8]) -> Option<Layout> {
        let ends = if matches!(bytes.len(), 1..=Ends::LONGEST) {
            whole::<false>(bytes)
        } else {
            Ends::UNSETTLED
        };
        ends.layout().filter(|layout| follows::<F>(layout.scheme_end()))
    }

    /// Whether a text whose scheme ends at `scheme_end` has a scheme where the form `F` asks for one, and none where it
    /// forbids one.
    #[inline]
    const fn follows<F: Form>(scheme_end: usize) -> bool {
        match F::SCHEME {
            SchemeRule::Required => scheme_end != 0,
            SchemeRule::Optional => true,
            SchemeRule::Forbidden => scheme_end == 0,
        }
    }

    /// [`parse`] of a text for which the kernel `whole` gave `ends` and no layout that `F` takes: the error of a known
    /// fault, or what the scanner finds. The scanner has a call of its own, because its many registers would be saved
    /// for every fault.
    #[inline(never)]
    fn left<C: Charset, F: Form>(bytes: &[u8], ends: Ends) -> Result<Layout, SyntaxError> {
        let Some((_, at, component)) = ends.fault().filter(|fault| follows::<F>(fault.0)) else {
            return scan_left::<C, F>(bytes);
        };
        let byte = bytes[at];
        Err(if byte == b'%' {
            SyntaxError::new(at, Reason::InvalidPercentEncoding { component })
        } else if byte.is_ascii() {
            let character = char::from(byte);
            SyntaxError::new(at, Reason::InvalidCharacter { character, component })
        } else {
            invalid::<C>(bytes, at, component)
        })
    }

    /// What the scanner finds in a text that the kernel `whole` leaves.
    #[inline(never)]
    fn scan_left<C: Charset, F: Form>(bytes: &[u8]) -> Result<Layout, SyntaxError> {
        scan_bytes::<C, F, Checked>(bytes)
    }

    /// The layout of `bytes`, whose first `from` bytes are a checked text of layout `layout` that ends in its path,
    /// query or fragment, found by scanning from `from` alone. The caller makes sure that the bytes from `from` on
    /// cannot change the components before the last one, which a path of 2 bytes or more after a scheme, an authority
    /// or a `/` assures, and that the length [`fits`].
    #[inline]
    #[cfg(feature = "alloc")]
    pub(crate) fn resume<C: Charset>(bytes: &[u8], layout: Layout, from: usize) -> Result<Layout, SyntaxError> {
        let len = bytes.len();
        let in_fragment = layout.query_end() < from;
        let in_query = !in_fragment && layout.path_end() < from;
        let mut at = from;
        let path_end = if in_fragment || in_query {
            layout.path_end()
        } else {
            at = run::<C, PATH>(bytes, from, Component::Path)?;
            at
        };
        if in_query || (!in_fragment && at < len && bytes[at] == b'?') {
            let start = if in_query { from } else { at + 1 };
            at = run::<C, QUERY>(bytes, start, Component::Query)?;
        }
        let query_end = if in_fragment { layout.query_end() } else { at };
        if in_fragment || (at < len && bytes[at] == b'#') {
            let start = if in_fragment { from } else { at + 1 };
            at = run::<C, QUERY>(bytes, start, Component::Fragment)?;
        }
        if at < len {
            let component = if at == path_end {
                Component::Path
            } else if at == query_end {
                Component::Query
            } else {
                Component::Fragment
            };
            return Err(invalid::<C>(bytes, at, component));
        }
        Ok(Layout::fitted(layout.scheme_end(), layout.authority_end(), path_end, query_end))
    }
}

#[cfg(test)]
mod tests;
