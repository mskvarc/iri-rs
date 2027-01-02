//! [`equivalent`](Identifier::equivalent): the syntax-based normal forms of two identifiers compared component by
//! component as they are read, without writing either form. Two URNs are compared by urn-rs.

use alloc::string::String;
use core::ops::Deref;

use crate::{
    append::{is_unreserved, split_escape},
    charset::Charset,
    component::authority::split,
    form::Form,
    identifier::{
        Identifier,
        dot_segments::Stack,
        guard::Context,
        normalize::{
            host::same_host,
            percent::{percent, same_percent},
            pieces::{loses_dots, remove_dots},
            urn,
        },
    },
    lanes::{Lanes, WIDTH},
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

/// Calls `with` with the normal form of `path` in `context`. Where the path [`loses_dots`], they are removed on the
/// stack, and in a `String` only where the path is longer than the stack.
fn with_normal_path<R>(path: &str, context: Context, with: impl FnOnce(&[u8]) -> R) -> R {
    let decoded = percent(path);
    if !loses_dots(&decoded, context) {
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

/// Whether `a` and `b` have the same syntax-based normal form, which most pairs that have it tell by their texts.
#[inline]
fn equivalent(a: Parsed<'_>, b: Parsed<'_>) -> bool {
    same(a.text, b.text) || equivalent_texts(a, b)
}

/// Whether `a` and `b`, whose texts differ, have the same syntax-based normal form. Two `urn` texts go to
/// [`urn::equivalent`].
///
/// Most pairs are settled without a look at their components. The normal form writes the scheme and the authority
/// first, then the rest with nothing but its escapes changed, unless a dot segment goes. So a pair whose heads agree
/// and whose rests hold the same characters is equivalent, and one whose rests do not is not, unless a dot segment may
/// be in them. Then the paths are compared without theirs, last, because that costs the most. A head that is more than
/// lowercase text goes to [`same_components`].
///
/// `~` and its escape are one character everywhere. A DID is no exception: its normal form writes both as the escape
/// where any other writes both as `~`.
#[inline(never)]
fn equivalent_texts(a: Parsed<'_>, b: Parsed<'_>) -> bool {
    if let Some(answer) = urn::equivalent(a, b) {
        return answer;
    }
    let (a_text, b_text) = (a.text.as_bytes(), b.text.as_bytes());
    let (a_head, b_head) = (a.layout.authority_end(), b.layout.authority_end());
    let shared = search::common_prefix(a_text, b_text);
    let from = if shared >= a_head.max(b_head) {
        (shared, shared)
    } else {
        match same_head(a, b) {
            Some(true) => {
                let rests = (a_text.get(a_head..).unwrap_or_default(), b_text.get(b_head..).unwrap_or_default());
                let shared = search::common_prefix(rests.0, rests.1);
                (a_head + shared, b_head + shared)
            }
            Some(false) => return false,
            None => return same_components(a, b),
        }
    };
    if same_characters(a_text, b_text, from) {
        return true;
    }
    (may_have_dot_segments(a) || may_have_dot_segments(b))
        && same_characters(a_text, b_text, (a.layout.path_end(), b.layout.path_end()))
        && same_path(a.path(), b.path(), Context::of(a.scheme().as_ref(), a.authority().as_ref()))
}

/// Whether the schemes and the authorities have the same normal form, where that is their text in lowercase, and `None`
/// where one of them holds user info, an escape or an IP literal.
fn same_head(a: Parsed<'_>, b: Parsed<'_>) -> Option<bool> {
    let (a, b) = (a.get(..a.layout.authority_end()), b.get(..b.layout.authority_end()));
    if a.len() == b.len()
        && let Some(special) = same_in_lowercase(a.as_bytes(), b.as_bytes())
    {
        return (!special).then_some(true);
    }
    let plain = |head: &str| search::holds(head.as_bytes(), *b"@%[") == [false; 3];
    (plain(a) && plain(b)).then_some(false)
}

/// Where `a` and `b`, which have the same length, are the same text but for the case of ASCII letters, whether they
/// hold an `@`, a `%` or a `[`, and `None` where they are not.
#[inline]
fn same_in_lowercase(a: &[u8], b: &[u8]) -> Option<bool> {
    let step = |a: Lanes, b: Lanes| {
        let special = a.equal(b'@').or(a.equal(b'%')).or(a.equal(b'['));
        (a.lowercase().same(b.lowercase()), special)
    };
    let (mut same, mut special);
    if let Some(last) = a.len().checked_sub(WIDTH) {
        (same, special) = step(Lanes::at(a, last), Lanes::at(b, last));
        let mut at = 0;
        while at < last {
            let (also_same, also_special) = step(Lanes::at(a, at), Lanes::at(b, at));
            (same, special) = (same.and(also_same), special.or(also_special));
            at += WIDTH;
        }
    } else {
        (same, special) = step(Lanes::short(a), Lanes::short(b));
    }
    same.all().then(|| special.any())
}

/// Whether `a` and `b` go on, from the offsets `from`, with the same characters once the escapes are in their normal
/// form. The two bytes before each offset are the same in both, or hold no `%`.
fn same_characters(a: &[u8], b: &[u8], from: (usize, usize)) -> bool {
    let (mut a_at, mut b_at) = from;
    loop {
        // An escape whose digits differ starts one or two bytes before the difference.
        let back = match a.get(..a_at) {
            Some([.., b'%']) => 1,
            Some([.., b'%', _]) => 2,
            Some(_) | None => 0,
        };
        let (a_rest, b_rest) = (a.get(a_at - back..).unwrap_or_default(), b.get(b_at.saturating_sub(back)..).unwrap_or_default());
        if a_rest.is_empty() || b_rest.is_empty() {
            return a_rest.is_empty() && b_rest.is_empty();
        }
        let ((a_character, a_len), (b_character, b_len)) = (character(a_rest), character(b_rest));
        // A `%` that starts no escape, which no valid text holds, makes a character that ends before the difference.
        if a_character != b_character || a_len.min(b_len) <= back {
            return false;
        }
        a_at += a_len - back;
        b_at += b_len - back;
        let shared = search::common_prefix(a.get(a_at..).unwrap_or_default(), b.get(b_at..).unwrap_or_default());
        a_at += shared;
        b_at += shared;
    }
}

/// The first byte or escape of `rest`, which is not empty, in its normal form, and its length. An escape that stays is
/// its byte with a ninth bit.
#[inline]
fn character(rest: &[u8]) -> (u16, usize) {
    let first = rest.first().copied().unwrap_or_default();
    if first == b'%'
        && let (Some(byte), _) = split_escape(rest)
    {
        return (u16::from(byte) | if is_unreserved(byte) { 0 } else { 0x100 }, 3);
    }
    (first.into(), 1)
}

/// Whether the path of `parsed` may hold a dot segment, with its dots written or escaped. A segment such as
/// `.well-known` makes it say yes too.
fn may_have_dot_segments(parsed: Parsed<'_>) -> bool {
    let bytes = parsed.path().as_bytes();
    let escaped = |lanes: Lanes| {
        lanes
            .equal(b'%')
            .and(lanes.equal(b'2').next())
            .and(lanes.equal(b'E').or(lanes.equal(b'e')).next().next())
    };
    let found = |lanes: Lanes| lanes.slash_dot().or(escaped(lanes));
    if bytes.first() == Some(&b'.') {
        return true;
    }
    if bytes.len() < WIDTH {
        return found(Lanes::short(bytes)).any();
    }
    let last = bytes.len() - WIDTH;
    let mut seen = Lanes::none();
    let mut at = 0;
    while at < last {
        seen = seen.or(found(Lanes::at(bytes, at)));
        // A step starts at the last two bytes of the one before it, so every escape lies in one step.
        at += WIDTH - 2;
    }
    seen.or(found(Lanes::at(bytes, last))).any()
}

/// Whether `a` and `b`, which are not two `urn` texts, have the same syntax-based normal form. The components are
/// compared from the cheapest test to the dearest, so the path, which may lose dot segments, comes last.
#[inline(never)]
fn same_components(a: Parsed<'_>, b: Parsed<'_>) -> bool {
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
