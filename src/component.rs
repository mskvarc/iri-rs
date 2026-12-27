//! The components of an identifier, each a borrowed view that its own `parse` or a valid identifier gives.
//!
//! A component comes from an [`Identifier`](crate::Identifier) accessor or from its own `parse`, which checks the rule
//! of RFC 3986 section 3 or RFC 3987 section 2.2 for that component once. [`Parts`](crate::Parts), `compose` and the
//! setters take components, so their text cannot break the grammar. A [`Scheme`] compares, orders and hashes without
//! regard to ASCII case, because RFC 3986 section 3.1 makes schemes case-insensitive. Every other component compares
//! its text.
//!
//! An [`Authority`] splits into [`UserInfo`], [`Host`] and [`Port`], and [`Host::kind`] tells an address from a
//! [`RegName`]. A [`Path`] splits into [`Segments`].
//!
//! The percent-encoded components decode with `decode()`, which gives a [`Decode`], and encode any text with
//! `encode()`, whose result their `parse` accepts. `encode()` escapes what the component may not hold and keeps its
//! delimiters, such as the `/` of a path and the `&` of a query, so encode the parts between them one by one.
//! [`Segment`] does that for a path. The crate has no type for one key or value of a query, and `Query::encode` says
//! how to encode one.
//!
//! ```
//! # #[cfg(feature = "alloc")] {
//! use iri_rs::{
//!     Iri,
//!     charset::Unicode,
//!     component::{Path, Segment},
//! };
//!
//! let path = ["files", "50% off/a.txt"]
//!     .map(Segment::<Unicode>::encode)
//!     .join("/");
//! let mut iri = Iri::parse(String::from("https://example.org")).unwrap();
//! iri.set_path(Path::parse(&path).unwrap());
//! assert_eq!(iri, "https://example.org/files/50%25%20off%2Fa.txt");
//! let last = iri.path().segments().next_back().unwrap();
//! assert_eq!(last.decode().into_utf8().unwrap(), "50% off/a.txt");
//! # }
//! ```
//!
//! `==` and the order compare components of either charset. A [`Port`] has no order. `==` also takes a string on either
//! side, by the rule of the component: a `str`, a `&str`, and with `alloc` a `String` or a `Cow<str>`.

pub use self::{
    authority::{Authority, UserInfo},
    decode::Decode,
    fragment::Fragment,
    host::{Host, HostKind, IpvFuture, RegName},
    path::{Path, Segment, Segments},
    port::Port,
    query::Query,
    scheme::Scheme,
};

pub(crate) mod authority;
mod decode;
mod encoded;
mod fragment;
mod host;
mod identity;
mod path;
mod port;
mod query;
mod scheme;
