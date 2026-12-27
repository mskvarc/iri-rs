//! [`Fragment`], the fragment of an identifier.

#[cfg(feature = "alloc")]
use alloc::borrow::Cow;
use core::marker::PhantomData;

#[cfg(feature = "alloc")]
use pct::{Encoder, rfc3986, rfc3987};

use crate::{
    charset::{Ascii, Charset, Marker, Unicode},
    component::{
        Decode,
        encoded::{encoded, whole},
    },
    error::{Component, SyntaxError},
    scan::class::QUERY,
};

encoded! {
    /// The fragment of an identifier, without its `#`: `*( ipchar / "/" / "?" )` (RFC 3987 section 2.2),
    /// `*( pchar / "/" / "?" )` in a URI (RFC 3986 section 3.5).
    Fragment, class = QUERY, component = Fragment, sets = (FRAGMENT, IFRAGMENT),
    example = "assert!(iri_rs::component::Fragment::<iri_rs::charset::Unicode>::parse(\"a#b\").is_err());"
}
