//! The charset of an identifier: [`Ascii`] for a URI of RFC 3986, [`Unicode`] for an IRI of RFC 3987.
//!
//! Every URI is an IRI, so an identifier and each of its components widen from `Ascii` to `Unicode` with `From`, and
//! keep their text and layout.

use core::{fmt::Debug, hash::Hash, marker::PhantomData};

/// Keeps [`Charset`] closed to this crate.
pub(crate) mod sealed {
    /// What this crate reads of a charset, which no other crate can name.
    pub trait Sealed {
        /// Whether `ucschar` characters are allowed, and `iprivate` characters in a query (RFC 3987 section 2.2).
        const UNICODE: bool;
    }
}

/// The charset of an identifier, a marker type: [`Ascii`] or [`Unicode`].
pub trait Charset: sealed::Sealed + Copy + Eq + Ord + Hash + Debug + 'static {}

/// The charset of a URI (RFC 3986): ASCII only, with every other character percent-encoded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Ascii {}

/// The charset of an IRI (RFC 3987): ASCII and the `ucschar` characters, and `iprivate` characters in a query.
///
/// `ucschar` holds the bidirectional formatting characters, such as U+200E, which RFC 3987 section 4.1 forbids in an
/// IRI on top of the grammar. `parse` follows the grammar and accepts them. The `encode` functions of the components
/// and `to_iri()` keep to section 4.1: they never write one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Unicode {}

impl sealed::Sealed for Ascii {
    const UNICODE: bool = false;
}

impl sealed::Sealed for Unicode {
    const UNICODE: bool = true;
}

impl Charset for Ascii {}

impl Charset for Unicode {}

/// The marker of a charset, for the components that carry one.
pub(crate) type Marker<C> = PhantomData<fn() -> C>;
