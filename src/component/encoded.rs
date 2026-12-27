//! The shared shape of the percent-encoded components: [`Path`](crate::component::Path),
//! [`Segment`](crate::component::Segment), [`Query`](crate::component::Query),
//! [`Fragment`](crate::component::Fragment), [`UserInfo`](crate::component::UserInfo) and
//! [`RegName`](crate::component::RegName).

use crate::{
    charset::Charset,
    error::{Component, SyntaxError},
    scan::{runtime, text::invalid},
};

/// Checks that all of `text` is a run of the class `K` with its escapes, as `component` holds it.
#[inline]
pub(crate) fn whole<C: Charset, const K: u8>(text: &str, component: Component) -> Result<(), SyntaxError> {
    let bytes = text.as_bytes();
    let end = runtime::run::<C, K>(bytes, 0, component)?;
    if end == bytes.len() {
        Ok(())
    } else {
        Err(invalid::<C>(bytes, end, component))
    }
}

/// Writes a percent-encoded component type: a borrowed, `Copy` view of a text that the scanner has checked, with
/// `parse`, `as_str`, `decode`, `encode`, and the widening from `Ascii` to `Unicode`. Its formatting and its
/// comparisons are in [`identity`](crate::component::identity).
///
/// `class` is the class of the scanner and `component` the name in an error. `sets` are the sets of pct that `encode`
/// keeps in a URI and in an IRI. `example` is the doc test of `parse`, and `keeps` adds to the docs of `encode` which
/// characters it keeps or escapes that a caller may not expect.
macro_rules! encoded {
    (
        $(#[$doc:meta])* $name:ident, class = $class:ident, component = $component:ident, sets = ($uri:ident, $iri:ident),
        example = $example:literal $(, keeps = $keeps:literal)?
    ) => {
        $(#[$doc])*
        #[derive(Clone, Copy)]
        pub struct $name<'a, C: Charset = Unicode> {
            /// The text as written, escapes included.
            text: &'a str,
            /// The charset, which holds no value.
            marker: Marker<C>,
        }

        impl<'a, C: Charset> $name<'a, C> {
            /// The component over `text`, which this crate has checked.
            #[inline]
            pub(crate) const fn new(text: &'a str) -> $name<'a, C> {
                $name { text, marker: PhantomData }
            }

            /// Parses `text` as this component, keeping it as written.
            ///
            /// ```
            #[doc = $example]
            /// ```
            ///
            /// # Errors
            ///
            /// The [`SyntaxError`] of the first character that the component may not hold, or of the first
            /// malformed escape. Its offset counts bytes of `text`.
            #[inline]
            pub fn parse(text: &'a str) -> Result<$name<'a, C>, SyntaxError> {
                whole::<C, { $class }>(text, Component::$component)?;
                Ok($name::new(text))
            }

            /// The text as written, escapes included.
            #[inline]
            #[must_use]
            pub const fn as_str(&self) -> &'a str {
                self.text
            }

            /// The bytes the component stands for, with every `%XX` decoded.
            ///
            /// ```
            /// # use iri_rs::{charset::Unicode, component::*};
            #[doc = concat!("let component = ", stringify!($name), "::<Unicode>::parse(\"a%20b\").unwrap();")]
            /// assert_eq!(component.decode().collect::<Vec<u8>>(), b"a b");
            /// ```
            #[inline]
            #[must_use]
            pub fn decode(&self) -> Decode<'a> {
                Decode::new(self.text)
            }

            /// Percent-encodes `text` as the text of this component. A character that the component may not hold
            /// becomes `%XX` with uppercase hex digits, one for each byte of its UTF-8 form, and a `%` becomes `%25`.
            /// In a URI that is every character beyond ASCII. In an IRI it is those that RFC 3987 section 2.2 leaves
            /// out, and the bidirectional formatting characters, which section 4.1 forbids.
            $(#[doc = concat!("\n", $keeps, "\n")])?
            /// It borrows `text` when nothing needs encoding.
            ///
            /// ```
            /// # use iri_rs::{charset::{Ascii, Unicode}, component::*};
            #[doc = concat!("assert_eq!(", stringify!($name), "::<Unicode>::encode(\"50% \u{e9}\"), \"50%25%20\u{e9}\");")]
            #[doc = concat!("assert_eq!(", stringify!($name), "::<Ascii>::encode(\"50% \u{e9}\"), \"50%25%20%C3%A9\");")]
            /// ```
            #[cfg(feature = "alloc")]
            #[must_use]
            pub fn encode(text: &str) -> Cow<'_, str> {
                const URI: Encoder = rfc3986::$uri.encoder();
                const IRI: Encoder = rfc3987::$iri.encoder();
                if C::UNICODE { IRI.encode(text).into_cow() } else { URI.encode(text).into_cow() }
            }
        }

        /// The component of a URI is the same component of an IRI (RFC 3987 section 2.2).
        impl<'a> From<$name<'a, Ascii>> for $name<'a, Unicode> {
            #[inline]
            fn from(component: $name<'a, Ascii>) -> $name<'a, Unicode> {
                $name::new(component.text)
            }
        }
    };
}

pub(crate) use encoded;

#[cfg(all(test, feature = "alloc"))]
mod tests;
