//! Normalisation: [`Normalized`], the typed normal form, with its two rungs [`SyntaxBased`] and [`SchemeBased`], and
//! [`normalized`](Identifier::normalized), [`normalized_for_scheme`](Identifier::normalized_for_scheme) and
//! [`equivalent`](Identifier::equivalent).
//!
//! The comparison ladder of RFC 3987 section 5.3 has three rungs here. `==` is the simple string comparison of section
//! 5.3.1. `equivalent()` and `normalized()` are the syntax-based rung of RFC 3986 section 6.2.2, and
//! `normalized_for_scheme()` adds the scheme-based steps of section 6.2.3.
//!
//! On an IRI the syntax-based rung is not all of RFC 3987 section 5.3.2. It applies no Unicode normalisation, which
//! section 5.3.2.2 leaves to whoever creates the IRI, so `é` as one character and as `e` with a combining accent stay
//! apart. It lowercases the ASCII letters of a host and no other, because section 5.3.2.1 gives a case rule for
//! US-ASCII alone. `to_uri_with_idna_host()`, of the feature `idna`, maps a domain name with both.
//!
//! `==` compares a URN as it compares any text. On the two rungs above it an identifier that RFC 8141 accepts as a URN
//! takes its normal form after RFC 8141 section 3.1, which urn-rs gives. RFC 3986 would decode `%7E` and remove dot
//! segments, which RFC 8141 forbids for a URN, and would keep the case of the NID, which RFC 8141 folds. So
//! `urn:example:a~b` and `urn:example:a%7Eb` are not equivalent, and `URN:EXAMPLE:a` and `urn:example:a` are. The
//! normal form keeps the r-, q- and f-components, so two URNs that differ in one of them are not equivalent. The
//! URN-equivalence of RFC 8141, which ignores the three, is the `equivalent()` of urn-rs, which `urn()` of the feature
//! `urn2` gives access to.
//!
//! A DID has `%7E` for every `~` on both rungs, because its grammar has no `~`. RFC 3986 makes the two equivalent and
//! would decode the escape, which would give a text that is no DID.
//!
//! The scheme-based rung also applies the rules that a URN namespace adds, as RFC 8141 section 3.1 lets it. urn-rs
//! knows those of one namespace, `uuid`, whose UUIDs compare without regard to case, so this rung writes them in
//! lowercase.

mod equivalence;
mod glance;
mod host;
mod percent;
mod pieces;
mod urn;

use alloc::{borrow::Cow, string::String};
use core::{
    cmp::Ordering,
    fmt,
    hash::{Hash, Hasher},
    marker::PhantomData,
    ops::Deref,
};

use crate::{
    charset::Charset,
    form::Form,
    identifier::{
        Identifier,
        normalize::{
            glance::glance,
            pieces::{Pieces, is_plainly_normal, write_plain},
            sealed::Steps,
        },
    },
    layout::{Layout, Parsed},
};

/// Keeps [`Rung`] closed to this crate: the trait that seals it, and [`Steps`], which that trait names.
mod sealed {
    /// The steps of a normal form: those of one rung of the comparison ladder. It is the value of a rung, where
    /// [`Rung`](crate::normalize::Rung) is its type.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Steps {
        /// The syntax-based normal form of RFC 3986 section 6.2.2.
        Syntax,
        /// The syntax-based normal form with the scheme-based steps of RFC 3986 section 6.2.3.
        Scheme,
    }

    /// The steps of a rung, which no other crate can name.
    pub trait Sealed {
        /// The steps of the rung.
        const STEPS: Steps;
    }
}

/// A rung of the comparison ladder, a marker type: [`SyntaxBased`] or [`SchemeBased`].
pub trait Rung: sealed::Sealed + 'static {}

/// The syntax-based normal form of RFC 3986 section 6.2.2: the ASCII letters of the scheme and the host in lowercase,
/// escapes of `unreserved` characters decoded, other escapes in uppercase hex, dot segments removed, and an IPv6
/// address in its RFC 5952 form. The case of the user info, path, query and fragment is kept.
///
/// A path that follows a scheme and no authority and does not start with `/` keeps its dot segments, so
/// `tag:x,2026:a/../b` is its own normal form. A DID has `%7E` for every `~`, because its grammar has no `~`.
///
/// Characters beyond ASCII stay as written: it applies neither the Unicode normalisation (NFC) of RFC 3987 section
/// 5.3.2.2 nor a case mapping to them.
///
/// For a URN that RFC 8141 accepts, it is the RFC 8141 section 3.1 normal form instead: `urn` and the NID in lowercase
/// and the hex digits of every escape in uppercase, with nothing decoded and no dot segment removed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SyntaxBased {}

/// The syntax-based normal form with the scheme-based steps of RFC 3986 section 6.2.3: an empty port is dropped, a port
/// loses its leading zeros, the default port of `http`, `https`, `ws`, `wss` and `ftp` is dropped, and an empty path
/// under an authority becomes `/` in an identifier with a scheme.
///
/// Under the scheme `file` a local file has the empty authority, so `file:/a` and `file://localhost/a` are `file:///a`.
///
/// For a URN that RFC 8141 accepts, it is the RFC 8141 section 3.1 normal form, as on the [`SyntaxBased`] rung, with
/// the rules of the URN's namespace that urn-rs knows: the UUID of a `urn:uuid:` URN is in lowercase.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SchemeBased {}

impl sealed::Sealed for SyntaxBased {
    const STEPS: Steps = Steps::Syntax;
}

impl sealed::Sealed for SchemeBased {
    const STEPS: Steps = Steps::Scheme;
}

impl Rung for SyntaxBased {}

impl Rung for SchemeBased {}

/// A value in the normal form of the rung `N`: [`SyntaxBased`], the default, or [`SchemeBased`].
///
/// Only `normalized()`, `normalized_for_scheme()`, their `into_` forms and deserialisation make one, so `==` and `Hash`
/// on it are equivalence on its rung, and a map keyed by `Normalized` values keys identifiers by equivalence. It has no
/// `Borrow<str>`, so such a map cannot be searched with a string that was never normalised.
///
/// ```
/// use iri_rs::{
///     Iri,
///     normalize::{Normalized, SyntaxBased},
/// };
/// use std::collections::HashSet;
///
/// let keys: HashSet<Normalized<Iri, SyntaxBased>> =
///     ["HTTP://A/%7e", "http://a/~", "http://a/./~"]
///         .into_iter()
///         .map(|text| Iri::parse(text).unwrap().normalized().into_owned())
///         .collect();
/// assert_eq!(keys.len(), 1);
/// ```
pub struct Normalized<T, N = SyntaxBased> {
    /// The value in normal form.
    value: T,
    /// The rung, which holds no value.
    marker: PhantomData<fn() -> N>,
}

impl<T, N: Rung> Normalized<T, N> {
    /// `value`, which is in the normal form of `N`.
    #[inline]
    pub(crate) const fn new(value: T) -> Normalized<T, N> {
        Normalized { value, marker: PhantomData }
    }
}

impl<T, N> Normalized<T, N> {
    /// The value in normal form.
    #[inline]
    #[must_use]
    pub const fn as_inner(&self) -> &T {
        &self.value
    }

    /// The value in normal form, given back.
    #[inline]
    #[must_use]
    pub fn into_inner(self) -> T {
        self.value
    }
}

impl<S: Deref<Target = str> + Into<String>, C: Charset, F: Form, N: Rung> Normalized<Identifier<S, C, F>, N> {
    /// The normal form over its own `String`, for a key that outlives the text it was made from. Owned text moves
    /// without a copy.
    #[must_use]
    pub fn into_owned(self) -> Normalized<Identifier<String, C, F>, N> {
        Normalized::new(self.value.into_owned())
    }
}

impl<S: Deref<Target = str>, C: Charset, F: Form, N: Rung> Normalized<Identifier<S, C, F>, N> {
    /// The normal form over borrowed text, which is `Copy` and still typed as the normal form it is.
    ///
    /// ```
    /// use iri_rs::{Iri, normalize::Normalized};
    ///
    /// fn same_key(a: Normalized<Iri<&str>>, b: Normalized<Iri<&str>>) -> bool {
    ///     a == b
    /// }
    /// let a = Iri::parse("HTTP://A/%7e")
    ///     .unwrap()
    ///     .normalized()
    ///     .into_owned();
    /// let b = Iri::parse("http://a/~").unwrap();
    /// assert!(same_key(a.as_borrowed(), b.normalized().as_borrowed()));
    /// ```
    #[inline]
    #[must_use]
    pub fn as_borrowed(&self) -> Normalized<Identifier<&str, C, F>, N> {
        Normalized::new(self.value.as_borrowed())
    }

    /// The normal form over storage of type `T`, made from the storage with `From`, such as a key that many owners
    /// share. The layout is kept and the text is not normalised again, so `T::from` must keep the text, as the standard
    /// string types do.
    ///
    /// ```
    /// use iri_rs::{Iri, normalize::Normalized};
    /// use std::sync::Arc;
    ///
    /// let normal = Iri::parse("HTTP://A/%7e")
    ///     .unwrap()
    ///     .normalized()
    ///     .into_owned();
    /// let shared: Normalized<Iri<Arc<str>>> = normal.into_storage();
    /// assert_eq!(shared.clone().as_str(), "http://a/~");
    /// ```
    #[inline]
    #[must_use]
    pub fn into_storage<T: From<S> + Deref<Target = str>>(self) -> Normalized<Identifier<T, C, F>, N> {
        Normalized::new(self.value.into_storage())
    }
}

impl<T, N> Deref for Normalized<T, N> {
    type Target = T;

    #[inline]
    fn deref(&self) -> &T {
        &self.value
    }
}

// By hand, here and below, because a derive would ask the same traits of the rung, which holds no value: every trait is
// the value's.
impl<T: Clone, N> Clone for Normalized<T, N> {
    #[inline]
    fn clone(&self) -> Normalized<T, N> {
        Normalized {
            value: self.value.clone(),
            marker: PhantomData,
        }
    }
}

impl<T: Copy, N> Copy for Normalized<T, N> {}

impl<T: PartialEq<U>, U, N> PartialEq<Normalized<U, N>> for Normalized<T, N> {
    #[inline]
    fn eq(&self, other: &Normalized<U, N>) -> bool {
        self.value == other.value
    }
}

impl<T: Eq, N> Eq for Normalized<T, N> {}

impl<T: PartialOrd<U>, U, N> PartialOrd<Normalized<U, N>> for Normalized<T, N> {
    #[inline]
    fn partial_cmp(&self, other: &Normalized<U, N>) -> Option<Ordering> {
        self.value.partial_cmp(&other.value)
    }
}

impl<T: Ord, N> Ord for Normalized<T, N> {
    #[inline]
    fn cmp(&self, other: &Normalized<T, N>) -> Ordering {
        self.value.cmp(&other.value)
    }
}

impl<T: Hash, N> Hash for Normalized<T, N> {
    #[inline]
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.value.hash(state);
    }
}

impl<T: fmt::Display, N> fmt::Display for Normalized<T, N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.value.fmt(f)
    }
}

impl<T: fmt::Debug, N> fmt::Debug for Normalized<T, N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.value.fmt(f)
    }
}

/// The normal form of `parsed` on the rung of `steps` with its layout, or `None` where the text is already normal.
///
/// A URN takes the form of the rung that urn-rs gives. The steps of RFC 3986 can make a URN of a `urn` text that RFC
/// 8141 refused, as `urn:A%2Db:c` becomes `urn:A-b:c`, so their result takes that form too. Otherwise the normal form
/// of a normal form could be another text.
fn normal(parsed: Parsed<'_>, steps: Steps) -> Option<(String, Layout)> {
    let Parsed { text, layout } = parsed;
    if let Some(form) = urn::form(parsed, steps) {
        return match form {
            Cow::Borrowed(_) => None,
            Cow::Owned(form) => Some((form, layout)),
        };
    }
    let seen = glance(text, layout.authority_end());
    if is_plainly_normal(parsed, steps, seen) {
        return None;
    }
    if let Some(written) = write_plain(parsed, steps, seen) {
        return Some(written);
    }
    let pieces = Pieces::of(parsed, steps);
    if pieces.is_unchanged() {
        return None;
    }
    let mut out = String::with_capacity(text.len());
    let layout = pieces.write(&mut out);
    if out == text {
        // A relative path that keeps dot segments, such as `../a` and `./a:b`, is told normal only once it is written,
        // and so is a path after the guard `/.`.
        return None;
    }
    let urn = match urn::form(Parsed { text: &out, layout }, steps) {
        Some(Cow::Owned(form)) => Some(form),
        Some(Cow::Borrowed(_)) | None => None,
    };
    Some((urn.unwrap_or(out), layout))
}

impl<S: Deref<Target = str>, C: Charset, F: Form> Identifier<S, C, F> {
    /// The syntax-based normal form of RFC 3986 section 6.2.2: the ASCII letters of the scheme and the host in
    /// lowercase, escapes of `unreserved` characters decoded, other escapes in uppercase hex, dot segments removed, and
    /// an IPv6 address in its RFC 5952 form. The case of the user info, path, query and fragment is kept, and so are
    /// the port and the order of query parameters. It borrows the text when the text is already in normal form.
    ///
    /// Under an authority, and in a path that starts with `/`, the dot segments go as resolution removes them, so
    /// `foo:/a/../../b` is `foo:/b`, what it resolves to. Here `%2E` is a dot, because its escape is decoded first.
    /// Resolution reads the text as written, where `%2E` is none, so `http://a/b/%2E%2E/..` resolves to `http://a/b/`
    /// and its normal form is `http://a/`. A relative-path reference keeps the `..` segments that climb its future base
    /// and an empty segment that comes first, as in `.//a`, and one whose path empties becomes `./`.
    ///
    /// A path that follows a scheme and no authority and does not start with `/` keeps its dot segments. RFC 3986
    /// section 6.2.2.3 calls them "intended only for use within relative references", and the first segment of such a
    /// path is often no directory. Without them `tag:x,2026:a/../b` and `tag:y,1999:z/../b` would both be `tag:/b`, a
    /// false positive, which section 6.1 rules out. Resolution removes them as section 5.2 says, so `foo:a/../b` is its
    /// own normal form and resolves to `foo:/b`.
    ///
    /// In a DID, which is the path of a `did` identifier up to its first `/`, `~` and its escape both become `%7E`.
    /// They are equivalent, and the grammar of [DID Core section 3.1](https://www.w3.org/TR/did-core/#did-syntax) has
    /// no `~`, so `did:web:example.com:%7Ea` is a DID and `did:web:example.com:~a` is none. The rest of a DID URL
    /// follows RFC 3986, and there both become `~`.
    ///
    /// On an IRI characters beyond ASCII stay as written, with no Unicode normalisation and no case mapping, which RFC
    /// 3987 sections 5.3.2.1 and 5.3.2.2 describe. An escape of one stays escaped: section 5.3.2.3 aligns the two only
    /// for local comparison, through the normal forms of [`to_uri`](Identifier::to_uri).
    ///
    /// For an identifier that RFC 8141 accepts as a URN, through its mapping for an IRI, it is the RFC 8141 section 3.1
    /// normal form, which urn-rs gives: `urn` and the NID in lowercase and the hex digits of every escape in uppercase.
    /// Nothing is decoded and no dot segment is removed, the r-, q- and f-components stay, and characters beyond ASCII
    /// stay as written.
    ///
    /// ```
    /// use iri_rs::Iri;
    ///
    /// let iri = Iri::parse("HTTP://Example.COM/a/./b/../%7e%2f").unwrap();
    /// assert_eq!(iri.normalized().as_str(), "http://example.com/a/~%2F");
    /// let loopback = Iri::parse("http://[0:0:0:0:0:0:0:1]/").unwrap();
    /// assert_eq!(loopback.normalized().as_str(), "http://[::1]/");
    /// let urn = Iri::parse("URN:EXAMPLE:a/./b%7e").unwrap();
    /// assert_eq!(urn.normalized().as_str(), "urn:example:a/./b%7E");
    /// let tag = Iri::parse("tag:x,2026:a/%2E%2E/b").unwrap();
    /// assert_eq!(tag.normalized().as_str(), "tag:x,2026:a/../b");
    /// let did = Iri::parse("did:web:example.com:~alice/%7e").unwrap();
    /// assert_eq!(did.normalized().as_str(), "did:web:example.com:%7Ealice/~");
    /// ```
    ///
    /// # Panics
    ///
    /// When the result would be longer than 4 GiB, which `parse` rejects. Only a text within a few bytes of that length
    /// can reach it, through a `/`, a path guard or a longer form of an IPv6 address that the normal form writes.
    /// Each `~` of a DID becomes an escape of three bytes, so a DID longer than a third of 4 GiB can reach it too.
    #[must_use]
    pub fn normalized(&self) -> Normalized<Identifier<Cow<'_, str>, C, F>, SyntaxBased> {
        Normalized::new(self.to_normal(Steps::Syntax))
    }

    /// The scheme-based normal form of RFC 3986 section 6.2.3: [`normalized`](Identifier::normalized) with an empty
    /// port dropped, a port without its leading zeros, the default port of `http` (80), `https` (443), `ws` (80), `wss`
    /// (443) and `ftp` (21) dropped, and an empty path under an authority written `/` in an identifier with a scheme. A
    /// reference without a scheme keeps its empty path, since its scheme comes from its base.
    ///
    /// The scheme `file` reads no authority, an empty one and `localhost` alike (RFC 3986 section 3.2.2, RFC 8089
    /// section 2), and section 6.2.3 writes such a default as the empty authority. So `file:/a` and
    /// `file://localhost/a` become `file:///a`, whatever the letter case of `localhost`. Any other host stays, and so
    /// does `localhost` with user info or a port. `file:a` stays too, because the path of a `file` URI starts with `/`.
    ///
    /// For an identifier that RFC 8141 accepts as a URN, it is the RFC 8141 section 3.1 normal form, as
    /// [`normalized`](Identifier::normalized) gives it, with the rules of the URN's namespace that urn-rs knows. RFC
    /// 8141 lets a namespace add such rules, and the one known is `uuid`: a UUID compares without regard to case, so
    /// the UUID of a `urn:uuid:` URN is in lowercase.
    ///
    /// It borrows the text when the text is already in normal form.
    ///
    /// ```
    /// use iri_rs::Iri;
    ///
    /// let iri = Iri::parse("HTTP://a:080").unwrap();
    /// assert_eq!(iri.normalized_for_scheme().as_str(), "http://a/");
    /// let file = Iri::parse("file://localhost/etc/hosts").unwrap();
    /// assert_eq!(file.normalized_for_scheme().as_str(), "file:///etc/hosts");
    /// let urn = Iri::parse("URN:EXAMPLE:a%7e").unwrap();
    /// assert_eq!(urn.normalized_for_scheme().as_str(), "urn:example:a%7E");
    /// let uuid = Iri::parse("urn:uuid:F81D4FAE-7DEC-11D0-A765-00A0C91E6BF6").unwrap();
    /// assert_eq!(
    ///     uuid.normalized_for_scheme().as_str(),
    ///     "urn:uuid:f81d4fae-7dec-11d0-a765-00a0c91e6bf6"
    /// );
    /// ```
    ///
    /// # Panics
    ///
    /// When the result would be longer than 4 GiB, which `parse` rejects. Only a text within a few bytes of that length
    /// can reach it, through a `/`, the `//` of an empty authority, a path guard or a longer form of an IPv6 address that
    /// the normal form writes.
    /// Each `~` of a DID becomes an escape of three bytes, so a DID longer than a third of 4 GiB can reach it too.
    #[must_use]
    pub fn normalized_for_scheme(&self) -> Normalized<Identifier<Cow<'_, str>, C, F>, SchemeBased> {
        Normalized::new(self.to_normal(Steps::Scheme))
    }

    /// The normal form of `steps`, borrowing the text when nothing changes.
    fn to_normal(&self, steps: Steps) -> Identifier<Cow<'_, str>, C, F> {
        match normal(self.parsed(), steps) {
            Some((text, layout)) => Identifier::written(Cow::Owned(text), layout),
            None => Identifier::carried::<S>(Cow::Borrowed(self.as_str()), self.layout),
        }
    }
}

impl<'a, C: Charset, F: Form> Identifier<&'a str, C, F> {
    /// [`normalized`](Identifier::normalized) over the borrowed text itself, so the normal form of a text that is
    /// already normal borrows the text for as long as it lives, rather than the identifier.
    ///
    /// ```
    /// use std::borrow::Cow;
    ///
    /// use iri_rs::{Iri, error::SyntaxError};
    ///
    /// fn normal(text: &str) -> Result<Cow<'_, str>, SyntaxError> {
    ///     Ok(Iri::parse(text)?
    ///         .into_normalized_cow()
    ///         .into_inner()
    ///         .into_inner())
    /// }
    /// assert!(matches!(
    ///     normal("http://a/b"),
    ///     Ok(Cow::Borrowed("http://a/b"))
    /// ));
    /// assert_eq!(normal("HTTP://A/%7eb").unwrap(), "http://a/~b");
    /// ```
    ///
    /// # Panics
    ///
    /// When the result would be longer than 4 GiB, which `parse` rejects. Only a text within a few bytes of that length
    /// can reach it, through a `/`, a path guard or a longer form of an IPv6 address that the normal form writes.
    /// Each `~` of a DID becomes an escape of three bytes, so a DID longer than a third of 4 GiB can reach it too.
    #[must_use]
    pub fn into_normalized_cow(self) -> Normalized<Identifier<Cow<'a, str>, C, F>, SyntaxBased> {
        to_rung(self)
    }

    /// [`normalized_for_scheme`](Identifier::normalized_for_scheme) over the borrowed text itself, so the normal form
    /// of a text that is already normal borrows the text for as long as it lives, rather than the identifier.
    ///
    /// ```
    /// use iri_rs::Iri;
    ///
    /// let normal = Iri::parse("http://a:80")
    ///     .unwrap()
    ///     .into_normalized_for_scheme_cow();
    /// assert_eq!(normal.as_str(), "http://a/");
    /// ```
    ///
    /// # Panics
    ///
    /// When the result would be longer than 4 GiB, which `parse` rejects. Only a text within a few bytes of that length
    /// can reach it, through a `/`, the `//` of an empty authority, a path guard or a longer form of an IPv6 address that
    /// the normal form writes.
    /// Each `~` of a DID becomes an escape of three bytes, so a DID longer than a third of 4 GiB can reach it too.
    #[must_use]
    pub fn into_normalized_for_scheme_cow(self) -> Normalized<Identifier<Cow<'a, str>, C, F>, SchemeBased> {
        to_rung(self)
    }
}

impl<C: Charset, F: Form> Identifier<String, C, F> {
    /// [`normalized`](Identifier::normalized) over the identifier's own buffer, which is kept when nothing changes.
    ///
    /// # Panics
    ///
    /// When the result would be longer than 4 GiB, which `parse` rejects. Only a text within a few bytes of that length
    /// can reach it, through a `/`, a path guard or a longer form of an IPv6 address that the normal form writes.
    /// Each `~` of a DID becomes an escape of three bytes, so a DID longer than a third of 4 GiB can reach it too.
    #[must_use]
    pub fn into_normalized(self) -> Normalized<Identifier<String, C, F>, SyntaxBased> {
        Normalized::new(self.into_normal(Steps::Syntax))
    }

    /// [`normalized_for_scheme`](Identifier::normalized_for_scheme) over the identifier's own buffer, which is kept
    /// when nothing changes.
    ///
    /// # Panics
    ///
    /// When the result would be longer than 4 GiB, which `parse` rejects. Only a text within a few bytes of that length
    /// can reach it, through a `/`, the `//` of an empty authority, a path guard or a longer form of an IPv6 address that
    /// the normal form writes.
    /// Each `~` of a DID becomes an escape of three bytes, so a DID longer than a third of 4 GiB can reach it too.
    #[must_use]
    pub fn into_normalized_for_scheme(self) -> Normalized<Identifier<String, C, F>, SchemeBased> {
        Normalized::new(self.into_normal(Steps::Scheme))
    }

    /// The normal form of `steps`, in the identifier's own buffer when nothing changes.
    fn into_normal(self, steps: Steps) -> Identifier<String, C, F> {
        match normal(self.parsed(), steps) {
            Some((text, layout)) => Identifier::written(text, layout),
            None => self,
        }
    }
}

/// Normalises an owned identifier into the rung `N`, as deserialisation does.
#[cfg(feature = "serde")]
pub(crate) fn into_rung<C: Charset, F: Form, N: Rung>(identifier: Identifier<String, C, F>) -> Normalized<Identifier<String, C, F>, N> {
    Normalized::new(identifier.into_normal(<N as sealed::Sealed>::STEPS))
}

/// Normalises a borrowed identifier into the rung `N`, borrowing its text when the text is already in normal form.
pub(crate) fn to_rung<C: Charset, F: Form, N: Rung>(identifier: Identifier<&str, C, F>) -> Normalized<Identifier<Cow<'_, str>, C, F>, N> {
    let (text, layout) = identifier.into_raw();
    Normalized::new(match normal(Parsed { text, layout }, <N as sealed::Sealed>::STEPS) {
        Some((text, layout)) => Identifier::written(Cow::Owned(text), layout),
        None => Identifier::carried::<&str>(Cow::Borrowed(text), layout),
    })
}

#[cfg(test)]
mod tests;
