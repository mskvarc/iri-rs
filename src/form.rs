//! The form of an identifier: [`Full`], [`Reference`] or [`Relative`], after the productions of RFC 3986 and RFC 3987.
//!
//! A full identifier is a reference, and so is a relative one, so both widen to [`Reference`] with `From`. A reference
//! splits back into the two with [`classify`](crate::Identifier::classify).

use core::{fmt::Debug, hash::Hash};

use crate::{component::Scheme, form::sealed::SchemeRule};

/// Keeps [`Form`] closed to this crate.
pub(crate) mod sealed {
    use crate::{component::Scheme, form::Form};

    /// Whether a form has a scheme.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum SchemeRule {
        /// Every identifier of the form has a scheme ([`Full`](super::Full)).
        Required,
        /// An identifier of the form may have a scheme ([`Reference`](super::Reference)).
        Optional,
        /// No identifier of the form has a scheme ([`Relative`](super::Relative)).
        Forbidden,
    }

    /// What this crate reads of a form, which no other crate can name.
    pub trait Sealed {
        /// Whether the form has a scheme.
        const SCHEME: SchemeRule;

        /// What the form keeps for `scheme`, the scheme of an identifier of the form.
        fn scheme_from_option(scheme: Option<Scheme<'_>>) -> Self::Scheme<'_>
        where
            Self: Form;

        /// The scheme in what the form keeps for it.
        fn scheme_into_option(scheme: Self::Scheme<'_>) -> Option<Scheme<'_>>
        where
            Self: Form;
    }
}

/// The form of an identifier, a marker type: [`Full`], [`Reference`] or [`Relative`].
pub trait Form: sealed::Sealed + Copy + Eq + Ord + Hash + Debug + 'static {
    /// What the form keeps for its scheme: [`Scheme`] for [`Full`], `Option<Scheme>` for [`Reference`] and `()` for
    /// [`Relative`].
    type Scheme<'a>: Copy;
}

/// The `URI` of RFC 3986 and the `IRI` of RFC 3987: a scheme is required, and a fragment allowed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Full {}

/// The `URI-reference` of RFC 3986 and the `IRI-reference` of RFC 3987: a full identifier or a relative reference.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Reference {}

/// The `relative-ref` of RFC 3986 and the `irelative-ref` of RFC 3987: a reference without a scheme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Relative {}

impl sealed::Sealed for Full {
    const SCHEME: SchemeRule = SchemeRule::Required;

    #[inline]
    fn scheme_from_option(scheme: Option<Scheme<'_>>) -> Scheme<'_> {
        scheme.unwrap_or(Scheme::EMPTY)
    }

    #[inline]
    fn scheme_into_option(scheme: <Full as Form>::Scheme<'_>) -> Option<Scheme<'_>> {
        Some(scheme)
    }
}

impl sealed::Sealed for Reference {
    const SCHEME: SchemeRule = SchemeRule::Optional;

    #[inline]
    fn scheme_from_option(scheme: Option<Scheme<'_>>) -> Option<Scheme<'_>> {
        scheme
    }

    #[inline]
    fn scheme_into_option(scheme: <Reference as Form>::Scheme<'_>) -> Option<Scheme<'_>> {
        scheme
    }
}

impl sealed::Sealed for Relative {
    const SCHEME: SchemeRule = SchemeRule::Forbidden;

    #[inline]
    fn scheme_from_option(_: Option<Scheme<'_>>) {}

    #[inline]
    fn scheme_into_option((): <Relative as Form>::Scheme<'_>) -> Option<Scheme<'_>> {
        None
    }
}

impl Form for Full {
    type Scheme<'a> = Scheme<'a>;
}

impl Form for Reference {
    type Scheme<'a> = Option<Scheme<'a>>;
}

impl Form for Relative {
    type Scheme<'a> = ();
}
