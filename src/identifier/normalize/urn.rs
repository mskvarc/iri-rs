//! The normal form of a URN on both rungs, and its equivalence, after RFC 8141 section 3.1. urn-rs gives them, but for
//! the characters beyond ASCII that an IRI keeps, which no URN holds.
//!
//! `urn` and the NID are in lowercase, the hex digits of every `%XX` are in uppercase, and nothing else changes. No
//! escape is decoded, because "percent-encoded characters MUST NOT be decoded", and no dot segment is removed, because
//! RFC 8141 section 4.3 calls the path algorithm "problematic for URNs". The r-, q- and f-components keep their case.
//!
//! They also stay in the normal form, so two URNs that differ in one of them are not equivalent here: RFC 3986 section
//! 6.2.3 keeps two URIs that differ in the fragment apart "regardless of the scheme". The URN-equivalence of RFC 8141,
//! which ignores the three, is the `equivalent()` of urn-rs, which `urn()` of the feature `urn2` gives access to.
//!
//! The scheme-based rung adds the rules of the URN's namespace, which section 3.1 lets a namespace define. urn-rs holds
//! them too: `normalized_for_namespace()` writes the UUID of a `urn:uuid:` URN in lowercase.

use alloc::{borrow::Cow, string::String};
use core::ops::Deref;

use pct::rfc3987;
use urn_rs::Urn;

use crate::{
    identifier::{
        normalize::{Steps, normal, percent::uppercase_escapes},
        rfc8141::has_urn_scheme,
    },
    layout::Parsed,
};

/// The normal form of `parsed` on the rung of `steps`, when RFC 8141 accepts it as a URN, through its RFC 3987 mapping
/// for an IRI. It has the same length and the same layout, and borrows the text when nothing changes.
///
/// On an ASCII text it is the form that urn-rs gives. A text with characters beyond ASCII is no URN itself, and keeps
/// them as written, in the form that its other characters have.
#[inline]
pub(crate) fn form(parsed: Parsed<'_>, steps: Steps) -> Option<Cow<'_, str>> {
    if has_urn_scheme(parsed) { form_of_urn(parsed.text, steps) } else { None }
}

/// The normal form that urn-rs gives `urn` on the rung of `steps`.
fn form_by_urn_rs<S: Deref<Target = str>>(urn: &Urn<S>, steps: Steps) -> Cow<'_, str> {
    match steps {
        Steps::Syntax => urn.normalized(),
        Steps::Scheme => urn.normalized_for_namespace(),
    }
    .into_inner()
}

/// What [`form`] gives for `text`, which has the `urn` scheme.
fn form_of_urn(text: &str, steps: Steps) -> Option<Cow<'_, str>> {
    if let Ok(urn) = Urn::parse(text) {
        return Some(match form_by_urn_rs(&urn, steps) {
            Cow::Borrowed(_) => Cow::Borrowed(text),
            Cow::Owned(owned) => Cow::Owned(owned),
        });
    }
    if text.is_ascii() { None } else { form_beyond_ascii(text, steps) }
}

/// What [`form`] gives for `text`, which has the `urn` scheme and characters beyond ASCII. The mapping percent-encodes
/// those alone, so `text` starts with the assigned name of the mapped text when that name is ASCII in `text` too, and
/// urn-rs then gives the form of the name. Otherwise the name keeps its characters beyond ASCII, and `urn:` and the
/// NID, which holds none, are put in lowercase. What follows only has its hex digits in uppercase.
fn form_beyond_ascii(text: &str, steps: Steps) -> Option<Cow<'_, str>> {
    let urn = Urn::parse(rfc3987::to_uri(text)).ok()?;
    let name = urn.assigned_name();
    let (head, rest) = if let Some(rest) = text.strip_prefix(name.as_str()) {
        (form_by_urn_rs(&name, steps), rest)
    } else {
        let (head, rest) = text.split_at_checked(4 + urn.nid().as_str().len())?;
        (Cow::Owned(head.to_ascii_lowercase()), rest)
    };
    let rest = uppercase_escapes(rest);
    if text.starts_with(&*head) && matches!(rest, Cow::Borrowed(_)) {
        return Some(Cow::Borrowed(text));
    }
    let mut out = String::with_capacity(text.len());
    out.push_str(&head);
    out.push_str(&rest);
    Some(Cow::Owned(out))
}

/// What follows the assigned name of `urn`: its r-, q- and f-components with their delimiters.
fn components<'a>(urn: &'a Urn<&str>) -> &'a str {
    urn.as_str().get(urn.assigned_name().as_str().len()..).unwrap_or_default()
}

/// Whether `a` and `b` have the same syntax-based normal form, when both have the `urn` scheme, and `None` otherwise.
#[inline]
pub(crate) fn equivalent(a: Parsed<'_>, b: Parsed<'_>) -> Option<bool> {
    (has_urn_scheme(a) && has_urn_scheme(b)).then(|| same_form(a, b))
}

/// Whether `a` and `b`, which have the `urn` scheme, have the same syntax-based normal form.
///
/// Two URNs go to urn-rs, whose `equivalent()` compares their assigned names after RFC 8141 section 3.1. The normal
/// form keeps the r-, q- and f-components, so where these are not the same text, the two normal forms of urn-rs decide.
/// Any other pair is rare, an IRI with a character beyond ASCII or a text that RFC 8141 refuses, and its two normal
/// forms are written.
///
/// It stays out of line, so that [`equivalent`] costs the other schemes its test of the scheme alone.
#[inline(never)]
fn same_form(a: Parsed<'_>, b: Parsed<'_>) -> bool {
    if let (Ok(a), Ok(b)) = (Urn::parse(a.text), Urn::parse(b.text)) {
        return a.equivalent(&b) && (components(&a) == components(&b) || a.normalized() == b.normalized());
    }
    let form = |parsed: Parsed<'_>| normal(parsed, Steps::Syntax).map(|(text, _)| text);
    form(a).as_deref().unwrap_or(a.text) == form(b).as_deref().unwrap_or(b.text)
}

#[cfg(test)]
mod tests;
