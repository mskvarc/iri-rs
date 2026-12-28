//! [`Identifier`], the one type behind the six productions, with its component accessors. Its submodules hold its
//! constructors, its conversions and its operations, so every `impl` of the type is in this module tree, and the raw
//! constructor that skips the check of a text is private to it.

#[cfg(all(feature = "alloc", target_has_atomic = "ptr"))]
use alloc::sync::Arc;
#[cfg(feature = "alloc")]
use alloc::{borrow::Cow, boxed::Box, rc::Rc, string::String};
use core::{marker::PhantomData, ops::Deref};

#[cfg(any(feature = "alloc", feature = "serde"))]
use crate::error::Production;
#[cfg(feature = "alloc")]
use crate::layout::check;
use crate::{
    charset::Charset,
    component::{Authority, Fragment, Path, Query, Scheme},
    form::{Form, Full, Reference, Relative},
    layout::{Fitting, Layout, Parsed, start},
    stable::is_stable,
};

/// The component `$component` of the identifier `$self`, without a test of its bounds over a stable storage.
macro_rules! component {
    ($self:ident.$component:ident()) => {
        match $self.fitting() {
            Some(fitting) => fitting.$component(),
            None => $self.parsed().$component(),
        }
    };
}

mod accepts_suffix;
#[cfg(feature = "alloc")]
mod concat;
#[cfg(feature = "alloc")]
mod dot_segments;
#[cfg(feature = "alloc")]
mod edit;
#[cfg(feature = "alloc")]
mod guard;
#[cfg(feature = "http1")]
mod http;
mod identity;
mod kind;
#[cfg(feature = "alloc")]
mod mapping;
#[cfg(feature = "alloc")]
pub mod normalize;
mod parse;
mod parts;
#[cfg(feature = "alloc")]
mod relativize;
#[cfg(feature = "alloc")]
pub mod resolve;
#[cfg(feature = "alloc")]
mod rfc8141;
#[cfg(feature = "serde")]
mod serde;
mod storage;
#[cfg(feature = "url2")]
mod url;
#[cfg(feature = "urn2")]
mod urn;
mod widen;

pub use crate::identifier::kind::ReferenceKind;

/// A URI or IRI of one of the six productions of RFC 3986 and RFC 3987.
///
/// `S` is the storage of the text, `C` the [`Charset`] ([`Ascii`](crate::charset::Ascii) for a URI,
/// [`Unicode`](crate::charset::Unicode) for an IRI) and `F` the [`Form`] ([`Full`], [`Reference`] or
/// [`Relative`](crate::form::Relative)). The crate root names the six combinations, [`Iri`](crate::Iri),
/// [`IriRef`](crate::IriRef), [`RelativeIri`](crate::RelativeIri), [`Uri`](crate::Uri), [`UriRef`](crate::UriRef) and
/// [`RelativeUri`](crate::RelativeUri), each with `String` as its default storage.
///
/// An identifier keeps its text as written and records where its components end, so every accessor is constant-time.
/// `==`, `Hash` and `Ord` compare the text, which is the simple string comparison of RFC 3987 section 5.3.1.
///
/// The ends are `u32` offsets, so `parse` rejects a text longer than 4 GiB. An operation whose result would grow past
/// that length, such as resolving one long identifier against another, panics instead, as `String` does past
/// `isize::MAX` bytes, and a setter panics before it changes the identifier. Each says so under Panics.
///
/// ```
/// use iri_rs::Iri;
///
/// let iri = Iri::parse("https://example.org/caf\u{e9}?q#f").unwrap();
/// assert_eq!(iri.scheme().as_str(), "https");
/// assert_eq!(iri.authority().unwrap().host().as_str(), "example.org");
/// assert_eq!(iri.path().as_str(), "/caf\u{e9}");
/// assert_eq!(iri.query().unwrap().as_str(), "q");
/// assert_eq!(iri.fragment().unwrap().as_str(), "f");
/// ```
///
/// # Validity
///
/// An identifier is valid when a checked constructor made it, such as [`parse`](Identifier::parse) or a literal macro,
/// or when an operation made it from valid values. Two things are left to the caller:
///
/// - [`parse_unchecked`](Identifier::parse_unchecked) takes a text without checking it.
/// - The storage must give the same text on every call of `deref`, as the string types of the standard library do.
///
/// Where the caller breaks one of these, what the methods of the identifier give is unspecified, as the results of a
/// `BTreeMap` are under an `Ord` that breaks its contract. It is never undefined behaviour, so both are safe to call,
/// and `unsafe` code must not rely on an identifier being valid.
#[derive(Clone, Copy)]
pub struct Identifier<S, C: Charset, F: Form> {
    /// The text as written.
    text: S,
    /// Where the components end. Over a storage that [`is_stable`] the layout fits the text, as [`Layout::fits_text`]
    /// tells, and the accessors rely on it. [`from_raw`](Identifier::from_raw) tests that, `carried` and `retyped` take
    /// both fields from an identifier where it holds, the caller of `scanned` promises it, and the setters keep it.
    layout: Layout,
    /// The charset and the form, which hold no value.
    marker: PhantomData<fn() -> (C, F)>,
}

/// The production of an identifier of charset `C` and form `F`.
#[cfg(any(feature = "alloc", feature = "serde"))]
const fn production<C: Charset, F: Form>() -> Production {
    use crate::form::sealed::SchemeRule;

    match (C::UNICODE, F::SCHEME) {
        (true, SchemeRule::Required) => Production::Iri,
        (true, SchemeRule::Optional) => Production::IriReference,
        (true, SchemeRule::Forbidden) => Production::RelativeIriReference,
        (false, SchemeRule::Required) => Production::Uri,
        (false, SchemeRule::Optional) => Production::UriReference,
        (false, SchemeRule::Forbidden) => Production::RelativeUriReference,
    }
}

impl<S, C: Charset, F: Form> Identifier<S, C, F> {
    /// The identifier of `text` with the layout that a scan of it found.
    ///
    /// # Safety
    ///
    /// Where the storage `S` is stable, `layout` fits `text`.
    #[inline]
    #[expect(unsafe_code, reason = "a promise of the caller that the accessors rely on")]
    const unsafe fn scanned(text: S, layout: Layout) -> Identifier<S, C, F> {
        Identifier {
            text,
            layout,
            marker: PhantomData,
        }
    }

    /// The same text and layout as an identifier of another charset or form.
    #[inline]
    fn retyped<D: Charset, G: Form>(self) -> Identifier<S, D, G> {
        Identifier {
            text: self.text,
            layout: self.layout,
            marker: PhantomData,
        }
    }

    /// The text and the layout.
    #[inline]
    fn into_raw(self) -> (S, Layout) {
        (self.text, self.layout)
    }
}

#[cfg(feature = "alloc")]
impl<S: Deref<Target = str>, C: Charset, F: Form> Identifier<S, C, F> {
    /// The identifier of `text`, whose layout an operation of this crate wrote and which may be longer than the
    /// operation's input. Panics when `text` is longer than 4 GiB, through [`check`]. It tests the layout, as
    /// [`from_raw`](Identifier::from_raw) does.
    #[inline]
    fn written(text: S, layout: Layout) -> Identifier<S, C, F> {
        check(text.len());
        Identifier::from_raw(text, layout)
    }
}

impl<S: Deref<Target = str>, C: Charset, F: Form> Identifier<S, C, F> {
    /// The identifier of `text`, whose layout an operation of this crate found. Over a stable storage the layout is tested
    /// against the text, once, for all the accessors to come.
    #[inline]
    fn from_raw(text: S, layout: Layout) -> Identifier<S, C, F> {
        let layout = if is_stable::<S>() { layout.fitted_to(&text) } else { layout };
        Identifier {
            text,
            layout,
            marker: PhantomData,
        }
    }

    /// The identifier of `text`, a copy or a borrow of the text of an identifier over the storage `T` with the layout
    /// `layout`. A stable `T` gave the same text to both, and the layout then fits this one too.
    #[inline]
    fn carried<T>(text: S, layout: Layout) -> Identifier<S, C, F> {
        if !is_stable::<T>() {
            return Identifier::from_raw(text, layout);
        }
        debug_assert!(!is_stable::<S>() || layout.fits_text(&text), "a stable storage keeps its text");
        Identifier {
            text,
            layout,
            marker: PhantomData,
        }
    }

    /// The text as written.
    #[inline]
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// The text with the layout that fits it, over a stable storage.
    #[inline]
    #[expect(unsafe_code, reason = "a layout that fits the text over a stable storage")]
    fn fitting(&self) -> Option<Fitting<'_>> {
        // SAFETY: over a stable storage the layout fits the text, as its field says, and the text is still the same.
        is_stable::<S>().then(|| unsafe { Fitting::new(&self.text, self.layout) })
    }

    /// The text and the layout, which every operation reads.
    #[inline]
    fn parsed(&self) -> Parsed<'_> {
        Parsed {
            text: self.as_str(),
            layout: self.layout,
        }
    }

    /// The authority, without its `//`, if there is one.
    #[inline]
    #[must_use]
    pub fn authority(&self) -> Option<Authority<'_, C>> {
        component!(self.authority()).map(Authority::new)
    }

    /// The path, which every identifier has, and which may be empty.
    #[inline]
    #[must_use]
    pub fn path(&self) -> Path<'_, C> {
        Path::new(component!(self.path()))
    }

    /// The query, without its `?`, if there is one.
    #[inline]
    #[must_use]
    pub fn query(&self) -> Option<Query<'_, C>> {
        component!(self.query()).map(Query::new)
    }

    /// The fragment, without its `#`, if there is one.
    #[inline]
    #[must_use]
    pub fn fragment(&self) -> Option<Fragment<'_, C>> {
        component!(self.fragment()).map(Fragment::new)
    }
}

impl<'a, C: Charset, F: Form> Identifier<&'a str, C, F> {
    /// The text as written, borrowed for as long as the text lives rather than the identifier, in constant evaluation
    /// too. [`into_parts`](Identifier::into_parts) gives the components the same way.
    ///
    /// ```
    /// use iri_rs::{Iri, iri};
    ///
    /// const HOME: Iri<&str> = iri!("https://www.rust-lang.org/");
    /// const TEXT: &str = HOME.text();
    /// assert_eq!(TEXT, "https://www.rust-lang.org/");
    /// ```
    #[inline]
    #[must_use]
    pub const fn text(&self) -> &'a str {
        self.text
    }
}

impl<S: Deref<Target = str>, C: Charset> Identifier<S, C, Full> {
    /// The scheme, without its `:`.
    #[inline]
    #[must_use]
    pub fn scheme(&self) -> Scheme<'_> {
        // A full identifier has a scheme, so its end needs no test. An unchecked one without a scheme ends it at 0, and
        // no text reaches the wrapped end before that, so the slice is empty, as `Scheme::EMPTY` is.
        Scheme::new(match self.fitting() {
            Some(fitting) => fitting.scheme_or_empty(),
            None => start(self.as_str(), self.layout.scheme_end().wrapping_sub(1)),
        })
    }
}

impl<S: Deref<Target = str>, C: Charset> Identifier<S, C, Reference> {
    /// The scheme, without its `:`, if there is one.
    #[inline]
    #[must_use]
    pub fn scheme(&self) -> Option<Scheme<'_>> {
        component!(self.scheme()).map(Scheme::new)
    }
}

/// Writes `Default` for the reference and the relative reference over each storage. The storages are listed, because
/// an impl for every storage that has a `Default` would rely on that default being the empty text.
macro_rules! empty {
    ($($(#[$attribute:meta])* $storage:ty),*) => {
        $(
            /// The empty reference, which names the base it is resolved against (RFC 3986 section 5.2.2). Name the
            /// storage where the code around the call does not give it, as in `IriRef::<String>::default()`.
            $(#[$attribute])*
            impl<C: Charset> Default for Identifier<$storage, C, Reference> {
                #[inline]
                fn default() -> Self {
                    Identifier::from_raw(<$storage>::default(), Layout::new(0, 0, 0, 0))
                }
            }

            /// The empty relative reference, which names the base it is resolved against (RFC 3986 section 5.2.2).
            /// Name the storage where the code around the call does not give it, as in
            /// `RelativeIri::<String>::default()`.
            $(#[$attribute])*
            impl<C: Charset> Default for Identifier<$storage, C, Relative> {
                #[inline]
                fn default() -> Self {
                    Identifier::from_raw(<$storage>::default(), Layout::new(0, 0, 0, 0))
                }
            }
        )*
    };
}

empty!(&'_ str);
#[cfg(feature = "alloc")]
empty!(String, Cow<'_, str>, Box<str>, Rc<str>, #[cfg(target_has_atomic = "ptr")] Arc<str>);

#[cfg(test)]
mod tests;
