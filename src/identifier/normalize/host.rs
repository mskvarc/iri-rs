//! The normal form of a host: its case, its escapes, and the RFC 5952 form of an IPv6 address.

use alloc::{borrow::Cow, string::String};
use core::{ops::Range, str};

use pct::{AsciiCase, Normalizer, Pct};

use crate::{scan::ip::ipv6, search};

/// The percent-normalisation of a host: escapes of `unreserved` decoded, other escapes in uppercase hex, and ASCII
/// letters in lowercase outside the escapes that stay (RFC 3986 section 6.2.2.1).
const HOST: Normalizer = Normalizer::RFC3986.with_ascii_case(AsciiCase::Lower);

/// `host` percent-normalised and in lowercase outside its escapes, IP literals included, with an IPv6 address in the
/// form of RFC 5952 section 4, and the mixed notation of section 5 for an IPv4-mapped address. It borrows when nothing
/// changes.
pub(crate) fn host(host: &str) -> Cow<'_, str> {
    if let Some(pieces) = ipv6_pieces(host) {
        let literal = Literal::of(pieces);
        return if literal.as_bytes() == host.as_bytes() {
            Cow::Borrowed(host)
        } else {
            str::from_utf8(literal.as_bytes()).map_or(Cow::Borrowed(host), |text| Cow::Owned(String::from(text)))
        };
    }
    if !search::contains(host.as_bytes(), b'%') {
        return if has_uppercase(host) {
            Cow::Owned(host.to_ascii_lowercase())
        } else {
            Cow::Borrowed(host)
        };
    }
    match Pct::new(host) {
        Ok(pct) => Pct::into_cow_str(pct.normalize_with(&HOST)),
        Err(_) => Cow::Borrowed(host),
    }
}

/// Whether `text` holds an ASCII uppercase letter. It reads every byte without an early exit, which compiles to a
/// vector loop: schemes and hosts are short, and most have none.
#[inline]
pub(crate) fn has_uppercase(text: &str) -> bool {
    text.bytes().fold(false, |found, byte| found | byte.is_ascii_uppercase())
}

/// An IPv6 literal in its normal form, brackets included: the text form of RFC 5952 section 4, with the mixed notation
/// of section 5 for an IPv4-mapped address. It is what `[{}]` of an `Ipv6Addr` gives, in a fraction of the time.
struct Literal {
    /// The text, all ASCII. Eight pieces of four digits, seven colons and two brackets are the longest.
    bytes: [u8; 41],
    /// The length of the text.
    len: usize,
}

impl Literal {
    /// The literal of the address of `pieces`.
    fn of(pieces: [u16; 8]) -> Literal {
        let mut literal = Literal { bytes: [0; 41], len: 0 };
        let zeros = longest_zeros(pieces);
        let mapped = matches!(pieces, [0, 0, 0, 0, 0, 0xFFFF, _, _]);
        literal.push(b'[');
        for (at, piece) in pieces.into_iter().enumerate() {
            if zeros.contains(&at) {
                if at == zeros.start {
                    literal.push(b':');
                    literal.push(b':');
                }
                continue;
            }
            if at > 0 && at != zeros.end {
                literal.push(if mapped && at == 7 { b'.' } else { b':' });
            }
            if mapped && at >= 6 {
                let [high, low] = piece.to_be_bytes();
                literal.push_decimal(high);
                literal.push(b'.');
                literal.push_decimal(low);
            } else {
                literal.push_hex(piece);
            }
        }
        literal.push(b']');
        literal
    }

    /// The text.
    fn as_bytes(&self) -> &[u8] {
        self.bytes.get(..self.len).unwrap_or_default()
    }

    /// Appends `byte`.
    #[inline]
    fn push(&mut self, byte: u8) {
        if let Some(slot) = self.bytes.get_mut(self.len) {
            *slot = byte;
            self.len += 1;
        }
    }

    /// Appends `piece` in lowercase hex without leading zeros.
    #[inline]
    fn push_hex(&mut self, piece: u16) {
        for shift in [12, 8, 4, 0] {
            if shift == 0 || piece >> shift != 0 {
                let [_, digit] = (piece >> shift & 0xF).to_be_bytes();
                self.push(if digit < 10 { b'0' + digit } else { b'a' - 10 + digit });
            }
        }
    }

    /// Appends `octet` in decimal.
    fn push_decimal(&mut self, octet: u8) {
        for unit in [100, 10, 1] {
            if unit == 1 || octet >= unit {
                self.push(b'0' + octet / unit % 10);
            }
        }
    }
}

/// The longest run of two or more zero pieces, the first of equal runs, which `::` stands for, or an empty range past
/// the end.
fn longest_zeros(pieces: [u16; 8]) -> Range<usize> {
    let mut longest = 8..8;
    let mut start = 0;
    for (at, piece) in pieces.into_iter().enumerate() {
        if piece != 0 {
            start = at + 1;
        } else if at + 1 - start > longest.len().max(1) {
            longest = start..at + 1;
        }
    }
    longest
}

/// The pieces of `host` when it is an IPv6 literal, brackets included.
#[inline]
fn ipv6_pieces(host: &str) -> Option<[u16; 8]> {
    let inner = host.strip_prefix('[')?.strip_suffix(']')?;
    if inner.starts_with(['v', 'V']) {
        return None;
    }
    ipv6(inner.as_bytes(), 0, inner.len())
}

/// Whether `host` is in its normal form, as [`host`] writes it, when it holds no escape: an IP literal in brackets, an
/// IPv6 address in RFC 5952 form, or any other host in lowercase.
pub(crate) fn is_normal_host(host: &str) -> bool {
    match ipv6_pieces(host) {
        Some(pieces) => Literal::of(pieces).as_bytes() == host.as_bytes(),
        None => !has_uppercase(host),
    }
}

/// Whether two hosts have the same normal form, compared as they are read.
pub(crate) fn same_host(a: &str, b: &str) -> bool {
    if a.eq_ignore_ascii_case(b) {
        return true;
    }
    if let (Some(a), Some(b)) = (ipv6_pieces(a), ipv6_pieces(b)) {
        // The RFC 5952 form is one text per address, so the forms are equal exactly when the addresses are.
        return a == b;
    }
    // A host is short, so a word search finds a `%` sooner than the `memchr` behind `str::contains`.
    let escaped = |host: &str| search::contains(host.as_bytes(), b'%');
    if !escaped(a) && !escaped(b) {
        return false;
    }
    match (Pct::new(a), Pct::new(b)) {
        (Ok(a), Ok(b)) => a.eq_normalized_with(b, &HOST),
        (Ok(_) | Err(_), Ok(_) | Err(_)) => host(a) == host(b),
    }
}
