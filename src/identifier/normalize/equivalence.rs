//! [`equivalent`](Identifier::equivalent): the syntax-based normal forms of two identifiers compared component by
//! component as they are read, without writing either form. Two URNs are compared by urn-rs.

use alloc::string::String;
use core::ops::Deref;

use crate::{
    charset::Charset,
    component::authority::split,
    form::Form,
    identifier::{
        Identifier,
        dot_segments::{Stack, has_dot_segments},
        guard::Context,
        normalize::{
            host::same_host,
            percent::{percent, same_percent},
            pieces::remove_dots,
            urn,
        },
    },
    layout::Parsed,
    search::{self, same},
};

/// Whether two optional components are both absent, or both present and `same`.
#[inline]
fn both<T>(a: Option<T>, b: Option<T>, same: impl FnOnce(T, T) -> bool) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => same(a, b),
        (None, None) => true,
        (Some(_), None) | (None, Some(_)) => false,
    }
}

/// The port of `authority`, without its `:`. It is the run of digits after the last `:`, which no host ends with, so it
/// needs no split.
#[inline]
fn port(authority: &str) -> Option<&str> {
    let start = authority.len() - authority.bytes().rev().take_while(u8::is_ascii_digit).count();
    let (rest, digits) = authority.split_at_checked(start)?;
    rest.ends_with(':').then_some(digits)
}

/// Whether two authorities have the same normal form: the same port as written, and hosts and user infos with the same
/// normal forms. The cheap tests come first and the user info, which pct compares, last.
fn same_authority(a: &str, b: &str) -> bool {
    if same(a, b) {
        return true;
    }
    if port(a) != port(b) {
        return false;
    }
    let [a_user_info, a_escape, a_literal] = search::holds(a.as_bytes(), *b"@%[");
    let [b_user_info, b_escape, b_literal] = search::holds(b.as_bytes(), *b"@%[");
    if !(a_escape || a_literal || b_escape || b_literal) {
        // Without an escape or an IP literal, the normal form of each part differs from its text in ASCII case alone,
        // which keeps the length. Without user info either, the normal form is the whole text in lowercase, the port's
        // digits included.
        if a.len() != b.len() {
            return false;
        }
        if !a_user_info && !b_user_info {
            return a.eq_ignore_ascii_case(b);
        }
    }
    let (a_user_info, a_host, a_port) = split(a);
    let (b_user_info, b_host, b_port) = split(b);
    a_port == b_port && same_host(a_host, b_host) && both(a_user_info, b_user_info, same_percent)
}

/// Calls `with` with the normal form of `path` in `context`. A path with dot segments loses them on the stack, and in a
/// `String` only where it is longer than the stack.
fn with_normal_path<R>(path: &str, context: Context, with: impl FnOnce(&[u8]) -> R) -> R {
    let decoded = percent(path);
    if !has_dot_segments(&decoded) {
        return with(decoded.as_bytes());
    }
    let mut stack = Stack::new();
    remove_dots(&decoded, context, &mut stack);
    if let Some(written) = stack.written() {
        return with(written);
    }
    let mut out = String::with_capacity(decoded.len());
    remove_dots(&decoded, context, &mut out);
    with(out.as_bytes())
}

/// Whether two paths have the same normal form in `context`.
fn same_path(a: &str, b: &str, context: Context) -> bool {
    same(a, b) || with_normal_path(a, context, |a| with_normal_path(b, context, |b| same(a, b)))
}

/// Whether `a` and `b` have the same syntax-based normal form. Two `urn` texts go to [`urn::equivalent`]. The
/// components of any other pair are compared from the cheapest test to the dearest, so the path, which may lose dot
/// segments, comes last.
fn equivalent(a: Parsed<'_>, b: Parsed<'_>) -> bool {
    // Whole texts are mostly longer than the 16 bytes that `same` compares as words.
    if a.text == b.text {
        return true;
    }
    if let Some(same) = urn::equivalent(a, b) {
        return same;
    }
    // The paths are compared only once the schemes and the authorities match, so one context serves both.
    let context = Context::of(a.scheme().as_ref(), a.authority().as_ref());
    both(a.scheme(), b.scheme(), str::eq_ignore_ascii_case)
        && both(a.authority(), b.authority(), same_authority)
        && both(a.query(), b.query(), same_percent)
        && both(a.fragment(), b.fragment(), same_percent)
        && same_path(a.path(), b.path(), context)
}

impl<S: Deref<Target = str>, C: Charset, F: Form> Identifier<S, C, F> {
    /// Whether this identifier and `other` are equivalent under the syntax-based normalisation of RFC 3986 section
    /// 6.2.2: whether their [`normalized`](Identifier::normalized) forms are equal. It takes any storage, charset and
    /// form, so a full identifier compares with a reference and a URI with an IRI. Characters beyond ASCII compare as
    /// written, without the Unicode normalisation of RFC 3987 section 5.3.2.2.
    ///
    /// It is not `==`, which is the simple string comparison of RFC 3987 section 5.3.1. Neither normal form is written:
    /// the components are compared as they are read, the cheapest first, and dot segments are removed on the stack.
    /// Only a path whose escapes normalisation rewrites, or a path with dot segments longer than 256 bytes, allocates.
    ///
    /// Only escapes of `unreserved` ASCII decode, so `http://a/%C3%A9` is not equivalent to the IRI `http://a/é`. RFC
    /// 3987 section 5.3.2.3 aligns the two by comparing the URIs the IRIs map to, which [`to_uri`](Identifier::to_uri)
    /// gives.
    ///
    /// Two URNs are compared by urn-rs, after RFC 8141 section 3.1: `urn` and the NID without regard to case, the hex
    /// digits of escapes without regard to case, and everything else byte for byte, with no escape decoded and no dot
    /// segment removed. The r-, q- and f-components count, as they do in the normal form. The URN-equivalence of RFC
    /// 8141, which ignores them, is the `equivalent()` of urn-rs. `urn()` of the feature `urn2` gives access to it. Two
    /// URNs allocate only where their components differ in hex case, or where one holds a character beyond ASCII.
    ///
    /// ```
    /// use iri_rs::{Iri, IriRef, Uri};
    ///
    /// assert!(
    ///     Iri::parse("HTTP://A/b")
    ///         .unwrap()
    ///         .equivalent(&IriRef::parse("http://a/b").unwrap())
    /// );
    /// assert!(
    ///     Uri::parse("http://a/%7e")
    ///         .unwrap()
    ///         .equivalent(&Iri::parse("http://a/~").unwrap())
    /// );
    /// assert!(
    ///     !Iri::parse("http://a:80/")
    ///         .unwrap()
    ///         .equivalent(&Iri::parse("http://a/").unwrap())
    /// );
    /// let urn = Iri::parse("urn:example:a~b").unwrap();
    /// assert!(urn.equivalent(&Iri::parse("URN:EXAMPLE:a~b").unwrap()));
    /// assert!(!urn.equivalent(&Iri::parse("urn:example:a%7Eb").unwrap()));
    /// ```
    #[must_use]
    pub fn equivalent<S2: Deref<Target = str>, C2: Charset, F2: Form>(&self, other: &Identifier<S2, C2, F2>) -> bool {
        equivalent(self.parsed(), other.parsed())
    }
}
