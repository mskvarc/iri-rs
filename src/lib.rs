//! URIs and IRIs after RFC 3986 and RFC 3987: one typed identifier with typed components.
//!
//! [`Identifier<S, C, F>`](Identifier) is the one type behind the six productions. `S` is the storage of the text, `C`
//! the [charset] ([`Ascii`] for a URI, [`Unicode`] for an IRI) and `F` the [form] ([`Full`], [`Reference`] or
//! [`Relative`]). The crate root names the six combinations, each with `String` as its default storage:
//!
//! | | full | reference | relative reference |
//! |---|---|---|---|
//! | IRI (RFC 3987) | [`Iri`] | [`IriRef`] | [`RelativeIri`] |
//! | URI (RFC 3986) | [`Uri`] | [`UriRef`] | [`RelativeUri`] |
//!
//! What `parse` and the operations on parsed values give is valid. [`Identifier`] says what is left to the caller.
//!
//! In a type, `Iri` is `Iri<String>`. In an expression the storage is inferred, so `Iri::parse("…")` borrows its text
//! and `Iri::parse(string)` owns it.
//!
//! ```
//! # #[cfg(feature = "alloc")] {
//! use iri_rs::{Iri, IriRef};
//!
//! let base = Iri::parse("http://example.org/a/b?q")?;
//! assert_eq!(base.authority().unwrap().host().as_str(), "example.org");
//! let resolved: Iri = IriRef::parse("../c#f")?.resolve_against(&base);
//! assert_eq!(resolved, "http://example.org/c#f");
//! # }
//! # Ok::<(), iri_rs::error::SyntaxError>(())
//! ```
//!
//! # Comparing identifiers
//!
//! - `==`, `Hash` and `Ord` compare the text as written, the simple string comparison of RFC 3987 section 5.3.1, and
//!   `Borrow<str>` holds, so a map keyed by identifiers is searched with a `&str`. `==` takes a string on either side.
//! - `equivalent()` is the syntax-based equivalence of RFC 3986 section 6.2.2, and `normalized()` gives its normal
//!   form, typed as `Normalized`.
//! - `normalized_for_scheme()` adds the scheme-based steps of RFC 3986 section 6.2.3, and writes the UUID of a
//!   `urn:uuid:` URN in lowercase.
//! - An identifier that RFC 8141 accepts as a URN takes its RFC 8141 section 3.1 normal form from urn-rs in
//!   `equivalent()`, `normalized()` and `normalized_for_scheme()`. These keep the r-, q- and f-components, which the
//!   URN-equivalence of urn-rs ignores. `urn()`, of the feature `urn2`, gives access to it. `==` compares a URN as it
//!   compares any text.
//!
//! # Features
//!
//! - `std` (default) turns on `alloc` and the run-time detection of SSSE3, AVX2 and the bit manipulation extensions on
//!   `x86_64`.
//! - `alloc` gives owned storage, `compose()` and the setters, `encode()` of the components, resolution,
//!   relativisation, normalisation, `equivalent()`, the mappings and serde of owned values.
//! - `idna` gives `to_uri_with_idna_host()` and `to_iri_with_idna_host()`.
//! - `serde` gives `Serialize` and `Deserialize`, and those of urn-rs for a `Urn` where urn-rs is built.
//! - `url2` and `http1` give `TryFrom` conversions with `url::Url` of url 2 and `http::Uri` of http 1.
//! - `urn2` gives `urn()`, which reads an identifier as a `Urn` of urn-rs 2, and the conversion of one into a [`Uri`].
//! - `uuid1` turns on `urn2` and the `uuid1` feature of urn-rs, whose `to_uuid()` reads the `Urn` of a `urn:uuid:`
//!   identifier as a `Uuid` of uuid 1.
//!
//! Without `alloc` the crate builds on `core` alone, with parsing, every accessor on borrowed storage, the components,
//! the literal macros and the errors but `ParseError`, which holds an owned text.
#![no_std]
#![cfg_attr(docsrs, feature(doc_cfg))]

#[cfg(feature = "alloc")]
extern crate alloc;
#[cfg(any(feature = "std", test))]
extern crate std;

#[cfg(feature = "alloc")]
mod append;
pub mod charset;
pub mod component;
pub mod error;
pub mod form;
#[cfg(iri_rs_fuzzing)]
#[doc(hidden)]
pub mod fuzzing;
mod identifier;
#[cfg(feature = "alloc")]
mod lanes;
mod layout;
mod literal;
mod parts;
mod reads_as_text;
mod scan;
mod search;
mod stable;
#[cfg(test)]
mod testing;
mod word;

#[cfg(feature = "alloc")]
use alloc::string::String;

#[cfg(feature = "alloc")]
pub use crate::identifier::{normalize, resolve};
use crate::{
    charset::{Ascii, Unicode},
    form::{Full, Reference, Relative},
};
pub use crate::{
    identifier::{Identifier, ReferenceKind},
    parts::Parts,
};

/// Writes each alias of [`Identifier`] once with `String` as its default storage, for `alloc`, and once without a
/// default.
macro_rules! aliases {
    ($($(#[$doc:meta])* $name:ident = $charset:ident, $form:ident;)*) => {
        $(
            $(#[$doc])*
            #[cfg(feature = "alloc")]
            pub type $name<S = String> = Identifier<S, $charset, $form>;
            $(#[$doc])*
            #[cfg(not(feature = "alloc"))]
            pub type $name<S> = Identifier<S, $charset, $form>;
        )*
    };
}

aliases! {
    /// An IRI of RFC 3987: a scheme and a path, and optionally an authority, a query and a fragment.
    Iri = Unicode, Full;
    /// An IRI reference of RFC 3987: an IRI, or a relative reference.
    IriRef = Unicode, Reference;
    /// A relative IRI reference of RFC 3987: a reference without a scheme.
    RelativeIri = Unicode, Relative;
    /// A URI of RFC 3986: a scheme and a path, and optionally an authority, a query and a fragment.
    Uri = Ascii, Full;
    /// A URI reference of RFC 3986: a URI, or a relative reference.
    UriRef = Ascii, Reference;
    /// A relative URI reference of RFC 3986: a reference without a scheme.
    RelativeUri = Ascii, Relative;
}

/// The examples of the README, compiled and run as documentation tests.
#[cfg(all(doctest, feature = "std", feature = "idna", feature = "urn2"))]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
