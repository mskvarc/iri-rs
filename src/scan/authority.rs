//! The authority of RFC 3986 section 3.2: `[ userinfo "@" ] host [ ":" port ]`.
//!
//! The user info ends at the first `@`. A host that starts with `[` is an IP literal, and otherwise a reg-name that
//! ends at the first `:`. The port is all digits. [`authority_grammar`] writes the parts that run a class skip once for
//! both instances of the scanner.

use crate::{
    charset::Charset,
    error::{Component, Reason, SyntaxError},
    scan::{
        class::DIGIT,
        ip::{ipv_future, ipv6},
        kernels::scalar::table,
        text::invalid,
    },
};

/// Whether `byte` ends an authority: `/`, `?` or `#`.
#[inline]
pub(crate) const fn ends(byte: u8) -> bool {
    matches!(byte, b'/' | b'?' | b'#')
}

/// Whether `at` is the end of the bytes or a byte that ends an authority.
#[inline]
pub(crate) const fn at_end(bytes: &[u8], at: usize) -> bool {
    at >= bytes.len() || ends(bytes[at])
}

/// Whether an `@` comes at or after `from` and before the end of the authority, so that the bytes before it are user
/// info.
#[inline]
pub(crate) const fn at_sign_follows(bytes: &[u8], from: usize) -> bool {
    let mut at = from;
    while !at_end(bytes, at) {
        if bytes[at] == b'@' {
            return true;
        }
        at += 1;
    }
    false
}

/// The end of the port that starts at `start`: the digits up to the end of the authority.
#[inline]
pub(crate) const fn port<C: Charset>(bytes: &[u8], start: usize) -> Result<usize, SyntaxError> {
    let end = table::<DIGIT>(bytes, start);
    if at_end(bytes, end) {
        Ok(end)
    } else {
        Err(invalid::<C>(bytes, end, Component::Port))
    }
}

/// The end of the IP literal that starts with the `[` at `start`, and of the port after it.
#[inline]
pub(crate) const fn ip_literal<C: Charset>(bytes: &[u8], start: usize) -> Result<usize, SyntaxError> {
    let mut close = start + 1;
    while close < bytes.len() && bytes[close] != b']' && !ends(bytes[close]) {
        close += 1;
    }
    if close >= bytes.len() || bytes[close] != b']' {
        return Err(SyntaxError::new(start, Reason::UnclosedIpLiteral));
    }
    if close > start + 1 && matches!(bytes[start + 1], b'v' | b'V') {
        if !ipv_future(bytes, start + 1, close) {
            return Err(SyntaxError::new(start, Reason::InvalidIpvFuture));
        }
    } else if ipv6(bytes, start + 1, close).is_none() {
        return Err(SyntaxError::new(start, Reason::InvalidIpv6Address));
    }
    let after = close + 1;
    if at_end(bytes, after) {
        Ok(after)
    } else if bytes[after] == b':' {
        port::<C>(bytes, after + 1)
    } else {
        Err(invalid::<C>(bytes, after, Component::Host))
    }
}

/// Writes `authority` and `host` for one instance of the scanner, whose `run` is in scope.
macro_rules! authority_grammar {
    ([$($constness:tt)*]) => {
        /// The end of the authority that starts at `start`, after its `//`.
        ///
        /// A run of `reg-name` characters settles the common authority, a reg-name host with no user info and no port.
        /// Otherwise the byte where the run stopped decides: `@` ends the user info, and `:` starts either the rest of
        /// the user info or the port, which an `@` later in the authority tells apart.
        #[inline]
        pub(crate) $($constness)* fn authority<C: Charset>(bytes: &[u8], start: usize) -> Result<usize, SyntaxError> {
            if start < bytes.len() && bytes[start] == b'[' {
                // An IP literal and its port hold no `@`, so only a failed one can be user info that starts with `[`.
                return match ip_literal::<C>(bytes, start) {
                    Ok(end) => Ok(end),
                    Err(error) => Err(if at_sign_follows(bytes, start) { invalid::<C>(bytes, start, Component::UserInfo) } else { error }),
                };
            }
            let first = match run::<C, REG_NAME>(bytes, start, Component::Host) {
                Ok(end) => end,
                Err(error) => {
                    return Err(if at_sign_follows(bytes, error.offset()) { in_component(error, Component::UserInfo) } else { error });
                }
            };
            if at_end(bytes, first) {
                return Ok(first);
            }
            match bytes[first] {
                b'@' => host::<C>(bytes, first + 1),
                b':' => match run::<C, USER_INFO>(bytes, first + 1, Component::UserInfo) {
                    Ok(second) => {
                        if second < bytes.len() && bytes[second] == b'@' {
                            host::<C>(bytes, second + 1)
                        } else if !at_end(bytes, second) && at_sign_follows(bytes, second) {
                            Err(invalid::<C>(bytes, second, Component::UserInfo))
                        } else {
                            port::<C>(bytes, first + 1)
                        }
                    }
                    Err(error) => {
                        if at_sign_follows(bytes, error.offset()) {
                            Err(error)
                        } else {
                            port::<C>(bytes, first + 1)
                        }
                    }
                },
                _ => Err(invalid::<C>(
                    bytes,
                    first,
                    if at_sign_follows(bytes, first) { Component::UserInfo } else { Component::Host },
                )),
            }
        }

        /// The end of the host that starts at `start`, after the user info, and of the port after it.
        #[inline]
        pub(crate) $($constness)* fn host<C: Charset>(bytes: &[u8], start: usize) -> Result<usize, SyntaxError> {
            if start < bytes.len() && bytes[start] == b'[' {
                return ip_literal::<C>(bytes, start);
            }
            let end = match run::<C, REG_NAME>(bytes, start, Component::Host) {
                Ok(end) => end,
                Err(error) => return Err(error),
            };
            if at_end(bytes, end) {
                Ok(end)
            } else if bytes[end] == b':' {
                port::<C>(bytes, end + 1)
            } else {
                Err(invalid::<C>(bytes, end, Component::Host))
            }
        }
    };
}

pub(crate) use authority_grammar;
