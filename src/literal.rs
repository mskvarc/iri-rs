//! The literal macros, which check an identifier at compile time and give a constant over `&'static str`.
//!
//! Each macro takes any constant `&'static str` expression, `concat!` and named constants included, and evaluates
//! `parse_const` in a `const` item of its own. An invalid literal stops that evaluation, which is a compile error. A
//! `const` item rather than an inline `const` block holds the evaluation, because `cargo check` evaluates `const` items
//! and leaves inline `const` blocks to code generation, so an invalid literal shows in `cargo check` and in an editor.
//! The macros need no feature.

/// An [`Iri<&'static str>`](crate::Iri) checked at compile time.
///
/// ```
/// use iri_rs::{Iri, component::Scheme, iri};
///
/// const HOME: Iri<&'static str> = iri!("https://www.rust-lang.org/");
/// assert_eq!(HOME.scheme(), Scheme::HTTPS);
/// # #[cfg(feature = "alloc")] {
/// let owned: Iri = iri!("http://a/b").into_owned();
/// assert_eq!(owned.path().as_str(), "/b");
/// # }
/// ```
///
/// An invalid literal does not compile.
///
/// ```compile_fail
/// let iri = iri_rs::iri!("not an iri");
/// ```
#[macro_export]
macro_rules! iri {
    ($text:expr) => {
        $crate::__literal!(Iri, $text)
    };
}

/// An [`IriRef<&'static str>`](crate::IriRef) checked at compile time.
///
/// ```
/// assert_eq!(iri_rs::iri_ref!("../a").path().as_str(), "../a");
/// ```
#[macro_export]
macro_rules! iri_ref {
    ($text:expr) => {
        $crate::__literal!(IriRef, $text)
    };
}

/// A [`RelativeIri<&'static str>`](crate::RelativeIri) checked at compile time.
///
/// ```
/// assert_eq!(iri_rs::relative_iri!("a?b").query().unwrap().as_str(), "b");
/// ```
#[macro_export]
macro_rules! relative_iri {
    ($text:expr) => {
        $crate::__literal!(RelativeIri, $text)
    };
}

/// A [`Uri<&'static str>`](crate::Uri) checked at compile time.
///
/// ```
/// assert_eq!(
///     iri_rs::uri!("https://example.com/foo").path().as_str(),
///     "/foo"
/// );
/// ```
#[macro_export]
macro_rules! uri {
    ($text:expr) => {
        $crate::__literal!(Uri, $text)
    };
}

/// A [`UriRef<&'static str>`](crate::UriRef) checked at compile time.
///
/// ```
/// assert_eq!(iri_rs::uri_ref!("#f").fragment().unwrap().as_str(), "f");
/// ```
#[macro_export]
macro_rules! uri_ref {
    ($text:expr) => {
        $crate::__literal!(UriRef, $text)
    };
}

/// A [`RelativeUri<&'static str>`](crate::RelativeUri) checked at compile time.
///
/// ```
/// assert_eq!(
///     iri_rs::relative_uri!("//h").authority().unwrap().as_str(),
///     "h"
/// );
/// ```
#[macro_export]
macro_rules! relative_uri {
    ($text:expr) => {
        $crate::__literal!(RelativeUri, $text)
    };
}

/// The body of the literal macros: `parse_const` of the alias `$alias` over `$text` in a `const` item, which aborts
/// constant evaluation on a rejection. Not part of the API.
#[doc(hidden)]
#[macro_export]
macro_rules! __literal {
    ($alias:ident, $text:expr) => {{
        const __IRI_RS_LITERAL: $crate::$alias<&'static str> = match $crate::$alias::<&'static str>::parse_const($text) {
            ::core::result::Result::Ok(value) => value,
            ::core::result::Result::Err(error) => error.abort(),
        };
        __IRI_RS_LITERAL
    }};
}
