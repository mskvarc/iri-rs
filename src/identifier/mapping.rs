//! The mappings between IRIs and URIs of RFC 3987: [`to_uri`](Identifier::to_uri) after section 3.1, and
//! [`to_iri`](Identifier::to_iri), its inverse, after section 3.2 restricted to characters beyond ASCII. Both take
//! their percent-encoding from the `rfc3987` module of pct.

#[cfg(feature = "idna")]
mod idna;

use alloc::{borrow::Cow, string::String};
use core::ops::Deref;

use pct::{Pct, rfc3987};

use crate::{
    charset::{Ascii, Unicode},
    form::Form,
    identifier::Identifier,
    layout::{Layout, Parsed},
    search,
};

/// The layout of the mapping of `parsed` that percent-encodes every byte beyond ASCII. Every boundary is an ASCII
/// delimiter, so it moves by twice the number of such bytes before it. The bytes between two boundaries are counted
/// once, so the text is read once.
#[inline]
fn mapped_layout(parsed: Parsed<'_>) -> Layout {
    let Parsed { text, layout } = parsed;
    let mut moved = 0;
    let mut from = 0;
    let mut at = |end: usize| {
        moved += 2 * text
            .as_bytes()
            .get(from..end)
            .unwrap_or_default()
            .iter()
            .filter(|byte| !byte.is_ascii())
            .count();
        from = from.max(end);
        end + moved
    };
    Layout::new(
        at(layout.scheme_end()),
        at(layout.authority_end()),
        at(layout.path_end()),
        at(layout.query_end()),
    )
}

impl<S: Deref<Target = str>, F: Form> Identifier<S, Unicode, F> {
    /// The URI this IRI maps to, after RFC 3987 section 3.1: every character beyond ASCII becomes the percent-encoded
    /// octets of its UTF-8 form, with uppercase hex digits. Everything else is kept, escapes included. It borrows the
    /// text when it is all ASCII.
    ///
    /// Comparing the URIs aligns an escape with the character it encodes, as RFC 3987 section 5.3.2.3 describes, which
    /// `equivalent()` on the IRIs does not.
    ///
    /// ```
    /// use iri_rs::Iri;
    ///
    /// let spelled = Iri::parse("https://example.org/Par\u{ed}s").unwrap();
    /// let escaped = Iri::parse("https://example.org/Par%c3%ads").unwrap();
    /// assert_eq!(spelled.to_uri(), "https://example.org/Par%C3%ADs");
    /// assert!(!spelled.equivalent(&escaped));
    /// assert!(spelled.to_uri().equivalent(&escaped.to_uri()));
    /// ```
    ///
    /// # Panics
    ///
    /// When the result would be longer than 4 GiB, which `parse` rejects. Each byte beyond ASCII becomes an escape of
    /// three bytes, so an IRI longer than a third of 4 GiB can reach that length.
    #[must_use]
    pub fn to_uri(&self) -> Identifier<Cow<'_, str>, Ascii, F> {
        let text = self.as_str();
        if search::is_ascii(text) {
            return Identifier::carried::<S>(Cow::Borrowed(text), self.layout);
        }
        Identifier::written(Cow::Owned(rfc3987::to_uri(text).into_owned()), mapped_layout(self.parsed()))
    }
}

/// The IRI form of one URI component, `text`, through `map` of pct: runs of escapes that form a character beyond ASCII
/// that the component may hold are decoded, and every other escape is kept.
#[inline]
fn component_to_iri<'a>(text: &'a str, map: fn(&'a Pct) -> Cow<'a, Pct>) -> Cow<'a, str> {
    if !search::contains(text.as_bytes(), b'%') {
        return Cow::Borrowed(text);
    }
    match Pct::new(text) {
        Ok(pct) => Pct::into_cow_str(map(pct)),
        Err(_) => Cow::Borrowed(text),
    }
}

impl<S: Deref<Target = str>, F: Form> Identifier<S, Ascii, F> {
    /// The IRI this URI maps back to, the inverse of [`to_uri`](Identifier::to_uri): RFC 3987 section 3.2 restricted to
    /// characters beyond ASCII.
    ///
    /// A run of `%XX` escapes is decoded when its octets are strictly legal UTF-8 of one character beyond ASCII that
    /// the component may hold unescaped, a `ucschar` and in the query an `iprivate` too, and that is not a
    /// bidirectional formatting character (RFC 3987 section 4.1). Every escape of an ASCII octet stays, and so does
    /// every other sequence, so a URN keeps the escapes RFC 8141 section 3.1 forbids decoding. It borrows the text when
    /// nothing is decoded.
    ///
    /// ```
    /// use iri_rs::Uri;
    ///
    /// let uri = Uri::parse("urn:example:Par%C3%ADs%7E%2F").unwrap();
    /// assert_eq!(uri.to_iri(), "urn:example:Par\u{ed}s%7E%2F");
    /// ```
    #[must_use]
    pub fn to_iri(&self) -> Identifier<Cow<'_, str>, Unicode, F> {
        let parsed = self.parsed();
        let Parsed { text, layout } = parsed;
        if !search::contains(text.as_bytes(), b'%') {
            return Identifier::carried::<S>(Cow::Borrowed(text), layout);
        }
        let authority = component_to_iri(parsed.authority_part(), rfc3987::to_iri_beyond_ascii);
        let path = component_to_iri(parsed.path(), rfc3987::to_iri_beyond_ascii);
        // The query alone may hold `iprivate` characters.
        let query = parsed.query().map(|query| component_to_iri(query, rfc3987::to_iri_query_beyond_ascii));
        let fragment = parsed.fragment().map(|fragment| component_to_iri(fragment, rfc3987::to_iri_beyond_ascii));
        let unchanged = matches!(authority, Cow::Borrowed(_))
            && matches!(path, Cow::Borrowed(_))
            && query.as_ref().is_none_or(|query| matches!(query, Cow::Borrowed(_)))
            && fragment.as_ref().is_none_or(|fragment| matches!(fragment, Cow::Borrowed(_)));
        if unchanged {
            return Identifier::carried::<S>(Cow::Borrowed(text), layout);
        }
        let mut out = String::with_capacity(text.len());
        out.push_str(parsed.scheme_part());
        out.push_str(&authority);
        let authority_end = out.len();
        out.push_str(&path);
        let path_end = out.len();
        if let Some(query) = &query {
            out.push('?');
            out.push_str(query);
        }
        let query_end = out.len();
        if let Some(fragment) = &fragment {
            out.push('#');
            out.push_str(fragment);
        }
        Identifier::from_raw(Cow::Owned(out), Layout::new(layout.scheme_end(), authority_end, path_end, query_end))
    }
}

#[cfg(test)]
mod tests;
