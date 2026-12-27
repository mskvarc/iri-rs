//! Runs of a character class with percent-encodings and characters beyond ASCII: the path, the query, the fragment, the
//! user info and the reg-name.
//!
//! [`text_grammar`] writes the run once for both instances of the scanner, and the helpers here serve both as they are.

use crate::{
    charset::Charset,
    error::{Component, Reason, SyntaxError},
    scan::{
        class::{is_iprivate, is_ucschar},
        utf8::{char_at, decode},
    },
};

/// The rejection of the character at `at` in `component`: [`Reason::NotAscii`] for a character beyond ASCII in a URI,
/// [`Reason::InvalidCharacter`] otherwise.
#[inline]
pub(crate) const fn invalid<C: Charset>(bytes: &[u8], at: usize, component: Component) -> SyntaxError {
    let character = char_at(bytes, at);
    if !C::UNICODE && at < bytes.len() && bytes[at] >= 0x80 {
        SyntaxError::new(at, Reason::NotAscii { character, component })
    } else {
        SyntaxError::new(at, Reason::InvalidCharacter { character, component })
    }
}

/// The length of the character beyond ASCII at `at`, when `component` may hold it: a `ucschar` (RFC 3987 section 2.2),
/// or an `iprivate` in the query. The lead byte settles most characters, and the others are decoded and range-checked.
#[inline]
pub(crate) const fn beyond_ascii<C: Charset>(bytes: &[u8], at: usize, component: Component) -> Result<usize, SyntaxError> {
    if !C::UNICODE {
        return Err(invalid::<C>(bytes, at, component));
    }
    let allowed = match bytes[at] {
        0xC3..=0xDF => Some(2),
        0xE0..=0xED => Some(3),
        0xC2 => {
            if at + 1 < bytes.len() && bytes[at + 1] >= 0xA0 {
                Some(2)
            } else {
                None
            }
        }
        _ => {
            let (code, width) = decode(bytes, at);
            if is_ucschar(code) || (matches!(component, Component::Query) && is_iprivate(code)) {
                Some(width)
            } else {
                None
            }
        }
    };
    match allowed {
        Some(width) => Ok(width),
        None => Err(invalid::<C>(bytes, at, component)),
    }
}

/// How many bytes after an escape or a character beyond ASCII a run checks with the table before it calls a kernel.
pub(crate) const NEAR: usize = 8;

/// The same error with `component` in place of the one it names.
#[inline]
pub(crate) const fn in_component(error: SyntaxError, component: Component) -> SyntaxError {
    let reason = match error.reason() {
        Reason::InvalidCharacter { character, .. } => Reason::InvalidCharacter { character, component },
        Reason::NotAscii { character, .. } => Reason::NotAscii { character, component },
        Reason::InvalidPercentEncoding { .. } => Reason::InvalidPercentEncoding { component },
        other @ (Reason::MissingScheme
        | Reason::EmptyScheme
        | Reason::UnexpectedScheme
        | Reason::ColonInFirstSegment
        | Reason::UnclosedIpLiteral
        | Reason::InvalidIpv6Address
        | Reason::InvalidIpvFuture
        | Reason::TooLong
        | Reason::InvalidUtf8) => other,
    };
    SyntaxError::new(error.offset(), reason)
}

/// Writes `run` for one instance of the scanner, whose class-skip kernel is `$skip`. The brackets hold `const` for the
/// instance of constant evaluation and nothing for the run-time one.
macro_rules! text_grammar {
    ([$($constness:tt)*] $skip:ident, $onward:ident) => {
        /// Skips a run of the class `K` from `start`: its literal characters, escapes, and characters beyond ASCII that
        /// `component` may hold. It stops at the first other byte, and fails at a malformed escape or at a character
        /// beyond ASCII that `component` may not hold.
        ///
        /// The common run, which ends at a delimiter or at the end, takes the kernel and one byte test inline. An
        /// escape or a character beyond ASCII continues in [`run_on`], outside the caller, with the kernel onward.
        #[inline]
        pub(crate) $($constness)* fn run<C: Charset, const K: u8>(
            bytes: &[u8],
            start: usize,
            component: Component,
        ) -> Result<usize, SyntaxError> {
            let at = $skip::<K>(bytes, start);
            if at >= bytes.len() || (bytes[at] != b'%' && bytes[at] < 0x80) {
                return Ok(at);
            }
            run_on::<C, K>(bytes, at, component)
        }

        /// [`run`] from `at`, where an escape or a character beyond ASCII stands.
        #[inline(never)]
        $($constness)* fn run_on<C: Charset, const K: u8>(
            bytes: &[u8],
            start: usize,
            component: Component,
        ) -> Result<usize, SyntaxError> {
            let mut at = start;
            loop {
                if at >= bytes.len() {
                    return Ok(at);
                }
                let byte = bytes[at];
                if byte == b'%' || (C::UNICODE && byte >= 0x80) {
                    // The kernel onward passes the escapes, and in an IRI the characters that their lead byte settles,
                    // up to the next stop, where it can start here.
                    let next = onward_run::<C, K>(bytes, at);
                    if next > at {
                        at = next;
                        continue;
                    }
                }
                if byte == b'%' {
                    // Escapes come in runs too, as the UTF-8 octets of one character do.
                    loop {
                        if at + 2 < bytes.len() && is(bytes[at + 1], HEX) && is(bytes[at + 2], HEX) {
                            at += 3;
                        } else {
                            return Err(SyntaxError::new(at, Reason::InvalidPercentEncoding { component }));
                        }
                        if at >= bytes.len() || bytes[at] != b'%' {
                            break;
                        }
                    }
                } else if byte >= 0x80 {
                    // Characters beyond ASCII come in runs, which the lead bytes alone settle one after the other.
                    loop {
                        match beyond_ascii::<C>(bytes, at, component) {
                            Ok(width) => at += width,
                            Err(error) => return Err(error),
                        }
                        if at >= bytes.len() || bytes[at] < 0x80 {
                            break;
                        }
                    }
                } else {
                    return Ok(at);
                }
                // Escapes and characters beyond ASCII come in runs, so the next stop is often close. A short table scan
                // finds it without the setup of a kernel, which runs only once the scan meets a longer run.
                let near = table_within::<K>(bytes, at, NEAR);
                at = if near < at + NEAR { near } else { $skip::<K>(bytes, near) };
            }
        }

        /// The kernel onward of a run of `C` from the escape or the character beyond ASCII at `start`.
        #[inline]
        $($constness)* fn onward_run<C: Charset, const K: u8>(bytes: &[u8], start: usize) -> usize {
            if C::UNICODE { $onward::<K, true>(bytes, start) } else { $onward::<K, false>(bytes, start) }
        }
    };
}

pub(crate) use text_grammar;
