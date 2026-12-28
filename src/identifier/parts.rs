//! An identifier taken apart into its [`Parts`], with [`parts`](Identifier::parts) and
//! [`into_parts`](Identifier::into_parts), and put together again, with `compose`.

#[cfg(feature = "alloc")]
use alloc::string::String;
use core::ops::Deref;

use crate::{
    charset::Charset,
    component::{Authority, Fragment, Path, Query, Scheme},
    form::Form,
    identifier::Identifier,
    layout::Fitting,
    parts::Parts,
};
#[cfg(feature = "alloc")]
use crate::{
    identifier::guard::{Context, guard},
    layout::{Layout, check, total},
};

/// The components of `$text`, a [`Parsed`](crate::layout::Parsed) or a [`Fitting`].
macro_rules! split {
    ($text:expr) => {{
        let text = $text;
        Parts {
            scheme: F::scheme_from_option(text.scheme().map(Scheme::new)),
            authority: text.authority().map(Authority::new),
            path: Path::new(text.path()),
            query: text.query().map(Query::new),
            fragment: text.fragment().map(Fragment::new),
        }
    }};
}

impl<S: Deref<Target = str>, C: Charset, F: Form> Identifier<S, C, F> {
    /// The components, borrowed from the identifier.
    ///
    /// ```
    /// let iri = iri_rs::Iri::parse("http://a/b?c").unwrap();
    /// let parts = iri.parts();
    /// assert_eq!(parts.path.as_str(), "/b");
    /// # #[cfg(feature = "alloc")]
    /// assert_eq!(iri_rs::Iri::compose(parts), iri);
    /// ```
    #[inline]
    #[must_use]
    pub fn parts(&self) -> Parts<'_, C, F> {
        if let Some(fitting) = self.fitting() {
            split!(fitting)
        } else {
            split!(self.parsed())
        }
    }
}

impl<'a, C: Charset, F: Form> Identifier<&'a str, C, F> {
    /// The components, borrowed from the text rather than from the identifier, so they live as long as the text.
    ///
    /// ```
    /// use iri_rs::{Iri, component::Path};
    ///
    /// fn path_of(text: &str) -> Path<'_> {
    ///     Iri::parse(text).unwrap().into_parts().path
    /// }
    /// assert_eq!(path_of("http://a/b").as_str(), "/b");
    /// ```
    #[inline]
    #[must_use]
    pub fn into_parts(self) -> Parts<'a, C, F> {
        let (text, layout) = self.into_raw();
        // SAFETY: `&str` is a stable storage, so the layout of the identifier fits its text.
        #[expect(unsafe_code, reason = "a layout that fits the text over a stable storage")]
        let fitting = unsafe { Fitting::new(text, layout) };
        split!(fitting)
    }
}

#[cfg(feature = "alloc")]
impl<C: Charset, F: Form> Identifier<String, C, F> {
    /// The identifier written from `parts`: the scheme and `:`, `//` and the authority, the path guard, the path, `?`
    /// and the query, and `#` and the fragment. The path guard is the prefix that keeps the path a path: `/` before a
    /// path that does not start with `/` under an authority, `/.` before a path that starts with `//` without one, and
    /// `./` before a first segment that holds a `:` without a scheme or an authority.
    ///
    /// `Identifier::compose(x.parts()) == x` for every identifier `x` that `parse` accepts.
    ///
    /// # Panics
    ///
    /// When the text would be longer than 4 GiB, which `parse` rejects.
    #[must_use]
    pub fn compose(parts: Parts<'_, C, F>) -> Identifier<String, C, F> {
        let scheme = F::scheme_into_option(parts.scheme);
        let guard = guard(Context::of(scheme.as_ref(), parts.authority.as_ref()), parts.path.as_str());
        let len = total([
            scheme.map_or(0, |scheme| scheme.as_str().len() + 1),
            parts.authority.map_or(0, |authority| authority.as_str().len() + 2),
            guard.len(),
            parts.path.as_str().len(),
            parts.query.map_or(0, |query| query.as_str().len() + 1),
            parts.fragment.map_or(0, |fragment| fragment.as_str().len() + 1),
        ]);
        check(len);
        let mut text = String::with_capacity(len);
        if let Some(scheme) = scheme {
            text.push_str(scheme.as_str());
            text.push(':');
        }
        let scheme_end = text.len();
        if let Some(authority) = parts.authority {
            text.push_str("//");
            text.push_str(authority.as_str());
        }
        let authority_end = text.len();
        text.push_str(guard);
        text.push_str(parts.path.as_str());
        let path_end = text.len();
        if let Some(query) = parts.query {
            text.push('?');
            text.push_str(query.as_str());
        }
        let query_end = text.len();
        if let Some(fragment) = parts.fragment {
            text.push('#');
            text.push_str(fragment.as_str());
        }
        // SAFETY: `text` is made of whole texts, and each end was taken between two of them, in order. A `:` was written
        // before the end of a scheme, a `//` where an authority starts, and a `?` or nothing after the path.
        #[expect(unsafe_code, reason = "a layout taken while the text was written")]
        unsafe {
            Identifier::scanned(text, Layout::new(scheme_end, authority_end, path_end, query_end))
        }
    }
}

#[cfg(test)]
mod tests;
