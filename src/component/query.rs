//! [`Query`], the query of an identifier.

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
    /// The query of an identifier, without its `?`: `*( ipchar / iprivate / "/" / "?" )` (RFC 3987 section 2.2),
    /// `*( pchar / "/" / "?" )` in a URI (RFC 3986 section 3.4). It is the one component that may hold `iprivate`
    /// characters.
    Query, class = QUERY, component = Query, sets = (QUERY, IQUERY),
    example = "assert!(iri_rs::component::Query::<iri_rs::charset::Unicode>::parse(\"a=1&b=\\u{E000}\").is_ok());",
    keeps = "It keeps `&`, `=` and `+`, so it encodes a whole query and not one key or value of a form, where these three have a meaning of their own. To encode one, escape them in the result, which holds every other `%` and delimiter escaped already:\n\n```\n# use iri_rs::{charset::Unicode, component::Query};\nlet value = Query::<Unicode>::encode(\"R&D = 1+1\").replace('&', \"%26\").replace('=', \"%3D\").replace('+', \"%2B\");\nassert_eq!(value, \"R%26D%20%3D%201%2B1\");\n```"
}

#[cfg(test)]
mod tests;
