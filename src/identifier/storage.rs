//! The conversions between storages of one text, each of which keeps the text and the layout.

#[cfg(feature = "alloc")]
use alloc::string::String;
use core::ops::Deref;

use crate::{charset::Charset, form::Form, identifier::Identifier};

impl<S, C: Charset, F: Form> Identifier<S, C, F> {
    /// The storage, given back.
    ///
    /// ```
    /// let iri = iri_rs::Iri::parse(String::from("http://a")).unwrap();
    /// assert_eq!(iri.into_inner(), "http://a");
    /// ```
    #[must_use]
    pub fn into_inner(self) -> S {
        self.text
    }
}

impl<S: Deref<Target = str>, C: Charset, F: Form> Identifier<S, C, F> {
    /// The identifier over borrowed text.
    #[inline]
    #[must_use]
    pub fn as_borrowed(&self) -> Identifier<&str, C, F> {
        Identifier::carried::<S>(self.as_str(), self.layout)
    }

    /// The identifier over its own `String`, with no copy when the storage already owns one. For a storage that does
    /// not convert into `String`, such as `Arc<str>`, `as_borrowed().into_owned()` copies the text. The layout is kept,
    /// so `S::into` must keep the text, as the standard string types do.
    ///
    /// ```
    /// use iri_rs::{Iri, iri};
    ///
    /// let owned: Iri = iri!("http://a/b").into_owned();
    /// assert_eq!(owned.path().as_str(), "/b");
    /// ```
    #[cfg(feature = "alloc")]
    #[inline]
    #[must_use]
    pub fn into_owned(self) -> Identifier<String, C, F>
    where
        S: Into<String>,
    {
        Identifier::carried::<S>(self.text.into(), self.layout)
    }

    /// The identifier over storage of type `T`, made from the storage with `From`. The layout is kept, so `T::from`
    /// must keep the text.
    ///
    /// ```
    /// use iri_rs::Iri;
    /// use std::sync::Arc;
    ///
    /// let shared: Iri<Arc<str>> = Iri::parse("http://a/b").unwrap().into_storage();
    /// assert_eq!(shared.path().as_str(), "/b");
    /// ```
    #[inline]
    #[must_use]
    pub fn into_storage<T: From<S> + Deref<Target = str>>(self) -> Identifier<T, C, F> {
        Identifier::carried::<S>(T::from(self.text), self.layout)
    }
}

/// Copies borrowed text into a `String`, so that `.into()` owns a literal where the target type is known.
///
/// ```
/// use iri_rs::{Iri, iri};
///
/// let owned: Iri = iri!("http://a/b").into();
/// assert_eq!(owned, "http://a/b");
/// ```
#[cfg(feature = "alloc")]
impl<'a, C: Charset, F: Form> From<Identifier<&'a str, C, F>> for Identifier<String, C, F> {
    #[inline]
    fn from(identifier: Identifier<&'a str, C, F>) -> Identifier<String, C, F> {
        identifier.into_owned()
    }
}

/// Borrows the text of any identifier, so that a function taking `impl Into<Iri<&'a str>>` accepts owned and borrowed
/// identifiers alike.
///
/// ```
/// use iri_rs::{Iri, iri};
///
/// fn text<'a>(iri: impl Into<Iri<&'a str>>) -> &'a str {
///     iri.into().into_inner()
/// }
/// let owned = Iri::parse(String::from("http://a")).unwrap();
/// assert_eq!(text(&owned), "http://a");
/// assert_eq!(text(iri!("http://b")), "http://b");
/// ```
impl<'a, S: Deref<Target = str>, C: Charset, F: Form> From<&'a Identifier<S, C, F>> for Identifier<&'a str, C, F> {
    #[inline]
    fn from(identifier: &'a Identifier<S, C, F>) -> Identifier<&'a str, C, F> {
        identifier.as_borrowed()
    }
}

/// The text of the identifier, with no copy when the storage already owns a `String`.
///
/// ```
/// let iri = iri_rs::Iri::parse(String::from("http://a")).unwrap();
/// assert_eq!(String::from(iri), "http://a");
/// ```
#[cfg(feature = "alloc")]
impl<S: Deref<Target = str> + Into<String>, C: Charset, F: Form> From<Identifier<S, C, F>> for String {
    #[inline]
    fn from(identifier: Identifier<S, C, F>) -> String {
        identifier.into_inner().into()
    }
}
