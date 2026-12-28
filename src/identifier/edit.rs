//! The setters of an owned identifier. Each takes a typed component, which its own `parse` has checked, so none can
//! fail short of a text past 4 GiB, where each panics before it changes the identifier. On every identifier that
//! `parse` accepts, each gives what [`parts`](Identifier::parts) with one field replaced, then
//! [`compose`](Identifier::compose), gives, path guard included. On one from `parse_unchecked` the result is
//! unspecified, as its components are. The path, the query and the fragment are written in place in the identifier's
//! own buffer, and the scheme and the authority, which can change the path's guard, through `compose`.

use alloc::string::String;
use core::ops::Range;

use crate::{
    charset::Charset,
    component::{Authority, Fragment, Path, Query, Scheme},
    form::{Form, Full, Reference},
    identifier::{
        Identifier,
        guard::{Context, guard},
    },
    layout::{Layout, check},
    parts::Parts,
};

/// Replaces the bytes of `text` in `range` with `first` and then `second`, in place. The buffer grows by no more than
/// the result needs. Returns `false`, with `text` unchanged, when `range` does not fall on character boundaries of
/// `text`, which no layout of this crate gives. Panics, through [`check`], before it writes when the result would be
/// longer than 4 GiB. Before it writes, it makes `layout` that of no component, which fits every text, so that not even a
/// panic in between could leave one that does not. The caller writes the new one.
fn splice(text: &mut String, layout: &mut Layout, range: Range<usize>, first: &str, second: &str) -> bool {
    let Range { start, end } = range;
    if start > end || !text.is_char_boundary(start) || !text.is_char_boundary(end) {
        return false;
    }
    check((text.len() - (end - start)).saturating_add(first.len()).saturating_add(second.len()));
    let grown = (first.len() + second.len()).saturating_sub(end - start);
    text.reserve_exact(grown);
    *layout = Layout::new(0, 0, 0, 0);
    if end == text.len() {
        // Nothing follows, as for the last component, so the new text is appended.
        text.truncate(start);
        text.push_str(first);
        text.push_str(second);
    } else {
        // `first` is a delimiter or a guard of one or two bytes, which `replace_range` copies byte by byte, and
        // `insert_str` copies `second` as a block. What follows moves once for each.
        text.replace_range(start..end, first);
        text.insert_str(start + first.len(), second);
    }
    true
}

impl<C: Charset> Identifier<String, C, Full> {
    /// Replaces the scheme. A full identifier always has one.
    ///
    /// ```
    /// use iri_rs::{Iri, component::Scheme};
    ///
    /// let mut iri = Iri::parse(String::from("http://a/b")).unwrap();
    /// iri.set_scheme(Scheme::HTTPS);
    /// assert_eq!(iri, "https://a/b");
    /// ```
    ///
    /// # Panics
    ///
    /// When the identifier would grow past 4 GiB, which `parse` rejects. The identifier is then unchanged.
    pub fn set_scheme(&mut self, scheme: Scheme<'_>) {
        let composed = Identifier::compose(Parts { scheme, ..self.parts() });
        *self = composed;
    }
}

impl<C: Charset> Identifier<String, C, Reference> {
    /// Replaces or removes the scheme. Without a scheme, a first path segment that holds a `:` gets `./` before it.
    ///
    /// ```
    /// use iri_rs::IriRef;
    ///
    /// let mut reference = IriRef::parse(String::from("scheme:a:b/c")).unwrap();
    /// reference.set_scheme(None);
    /// assert_eq!(reference, "./a:b/c");
    /// ```
    ///
    /// # Panics
    ///
    /// When the identifier would grow past 4 GiB, which `parse` rejects. The identifier is then unchanged.
    pub fn set_scheme(&mut self, scheme: Option<Scheme<'_>>) {
        let composed = Identifier::compose(Parts { scheme, ..self.parts() });
        *self = composed;
    }
}

impl<C: Charset, F: Form> Identifier<String, C, F> {
    /// Replaces or removes the authority. Under an authority a path that does not start with `/` gets one, and without
    /// one a path that starts with `//` gets `/.` before it.
    ///
    /// ```
    /// use iri_rs::{IriRef, component::Authority};
    ///
    /// let mut reference = IriRef::parse(String::from("//host//path")).unwrap();
    /// reference.set_authority(None);
    /// assert_eq!(reference, "/.//path");
    /// reference.set_authority(Some(Authority::parse("h").unwrap()));
    /// assert_eq!(reference, "//h/.//path");
    /// ```
    ///
    /// # Panics
    ///
    /// When the identifier would grow past 4 GiB, which `parse` rejects. The identifier is then unchanged.
    pub fn set_authority(&mut self, authority: Option<Authority<'_, C>>) {
        let composed = Identifier::compose(Parts { authority, ..self.parts() });
        *self = composed;
    }

    /// Replaces the path, with the guard that keeps it a path.
    ///
    /// ```
    /// use iri_rs::{Iri, component::Path};
    ///
    /// let mut iri = Iri::parse(String::from("http://a")).unwrap();
    /// iri.set_path(Path::parse("b").unwrap());
    /// assert_eq!(iri, "http://a/b");
    /// ```
    ///
    /// # Panics
    ///
    /// When the identifier would grow past 4 GiB, which `parse` rejects. The identifier is then unchanged.
    pub fn set_path(&mut self, path: Path<'_, C>) {
        let Identifier { text, layout, .. } = self;
        let old = *layout;
        let context = Context::of(old.scheme().as_ref(), old.authority().as_ref());
        let guard = guard(context, path.as_str());
        let start = old.authority_end();
        if splice(text, layout, start..old.path_end(), guard, path.as_str()) {
            let path_end = start + guard.len() + path.as_str().len();
            let query_end = path_end + old.query_end().saturating_sub(old.path_end());
            // The old layout fits the old text. What comes before the path and what comes after it keep their characters,
            // and the last two ends moved with the latter, so the new layout fits too.
            *layout = Layout::new(old.scheme_end(), start, path_end, query_end);
            debug_assert!(layout.fits_text(text), "a new path keeps the ends around it");
        } else {
            let composed = Identifier::compose(Parts { path, ..self.parts() });
            *self = composed;
        }
    }

    /// Replaces or removes the query.
    ///
    /// ```
    /// use iri_rs::{Iri, component::Query};
    ///
    /// let mut iri = Iri::parse(String::from("http://a/b#f")).unwrap();
    /// iri.set_query(Some(Query::parse("q=1").unwrap()));
    /// assert_eq!(iri, "http://a/b?q=1#f");
    /// ```
    ///
    /// # Panics
    ///
    /// When the identifier would grow past 4 GiB, which `parse` rejects. The identifier is then unchanged.
    pub fn set_query(&mut self, query: Option<Query<'_, C>>) {
        let Identifier { text, layout, .. } = self;
        let old = *layout;
        let start = old.path_end();
        let written = match query {
            // The `?` of a query already there stays.
            Some(query) if old.query().is_some() => splice(text, layout, start + 1..old.query_end(), "", query.as_str()),
            Some(query) => splice(text, layout, start..old.query_end(), "?", query.as_str()),
            None => splice(text, layout, start..old.query_end(), "", ""),
        };
        if written {
            let query_end = start + query.map_or(0, |query| query.as_str().len() + 1);
            // The old layout fits the old text. The text up to the path's end is the same, a `?` follows it where there
            // is a query, and the query ends where the fragment or the text does, so the new layout fits too.
            *layout = Layout::new(old.scheme_end(), old.authority_end(), start, query_end);
            debug_assert!(layout.fits_text(text), "a new query keeps the ends before it");
        } else {
            let composed = Identifier::compose(Parts { query, ..self.parts() });
            *self = composed;
        }
    }

    /// Replaces or removes the fragment.
    ///
    /// ```
    /// use iri_rs::Iri;
    ///
    /// let mut iri = Iri::parse(String::from("http://a/b#f")).unwrap();
    /// iri.set_fragment(None);
    /// assert_eq!(iri, "http://a/b");
    /// ```
    ///
    /// # Panics
    ///
    /// When the identifier would grow past 4 GiB, which `parse` rejects. The identifier is then unchanged.
    pub fn set_fragment(&mut self, fragment: Option<Fragment<'_, C>>) {
        let Identifier { text, layout, .. } = self;
        let old = *layout;
        let removed = old.query_end()..text.len();
        let written = match fragment {
            Some(fragment) => splice(text, layout, removed, "#", fragment.as_str()),
            None => splice(text, layout, removed, "", ""),
        };
        if written {
            // The old layout fits the old text, whose part up to the last end stays, and a `#` or nothing follows it.
            *layout = old;
            debug_assert!(layout.fits_text(text), "a new fragment keeps the ends before it");
        } else {
            let composed = Identifier::compose(Parts { fragment, ..self.parts() });
            *self = composed;
        }
    }
}

#[cfg(test)]
mod tests;
