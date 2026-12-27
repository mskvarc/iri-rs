//! [`ReferenceKind`], what a reference is, and the two methods that tell: [`classify`](Identifier::classify), which
//! takes the reference, and [`as_full`](Identifier::as_full), which borrows it.

use core::{
    fmt::{self, Debug},
    ops::Deref,
};

use crate::{
    charset::Charset,
    form::{Full, Reference, Relative},
    identifier::Identifier,
};

/// A reference split by whether it has a scheme, from [`classify`](Identifier::classify).
///
/// Two are equal when they are the same variant and their identifiers are equal, which compare their text and take any
/// storage and charset.
#[derive(Clone, Copy)]
pub enum ReferenceKind<S, C: Charset> {
    /// A reference with a scheme, which is a full identifier.
    Full(Identifier<S, C, Full>),
    /// A reference without a scheme.
    Relative(Identifier<S, C, Relative>),
}

// By hand, because a derive would ask for `S: Debug` where the identifier's `Debug` asks for `S: Deref<Target = str>`.
impl<S: Deref<Target = str>, C: Charset> Debug for ReferenceKind<S, C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReferenceKind::Full(identifier) => f.debug_tuple("Full").field(identifier).finish(),
            ReferenceKind::Relative(identifier) => f.debug_tuple("Relative").field(identifier).finish(),
        }
    }
}

// By hand, because equality crosses storage and charset, as that of the identifiers does, which a derive cannot
// express.
impl<S, S2, C, C2> PartialEq<ReferenceKind<S2, C2>> for ReferenceKind<S, C>
where
    S: Deref<Target = str>,
    S2: Deref<Target = str>,
    C: Charset,
    C2: Charset,
{
    fn eq(&self, other: &ReferenceKind<S2, C2>) -> bool {
        match (self, other) {
            (ReferenceKind::Full(a), ReferenceKind::Full(b)) => a == b,
            (ReferenceKind::Relative(a), ReferenceKind::Relative(b)) => a == b,
            (ReferenceKind::Full(_), ReferenceKind::Relative(_)) | (ReferenceKind::Relative(_), ReferenceKind::Full(_)) => false,
        }
    }
}

// By hand, because `PartialEq` above is by hand.
impl<S: Deref<Target = str>, C: Charset> Eq for ReferenceKind<S, C> {}

impl<S: Deref<Target = str>, C: Charset> Identifier<S, C, Reference> {
    /// The reference as a full identifier when it has a scheme, and as a relative reference otherwise. Both keep the
    /// text and the layout.
    ///
    /// ```
    /// use iri_rs::{IriRef, ReferenceKind};
    ///
    /// assert!(matches!(
    ///     IriRef::parse("http://a").unwrap().classify(),
    ///     ReferenceKind::Full(_)
    /// ));
    /// assert!(matches!(
    ///     IriRef::parse("//h").unwrap().classify(),
    ///     ReferenceKind::Relative(_)
    /// ));
    /// ```
    #[must_use]
    pub fn classify(self) -> ReferenceKind<S, C> {
        let (text, layout) = self.into_raw();
        if layout.has_scheme() {
            ReferenceKind::Full(Identifier::from_raw(text, layout))
        } else {
            ReferenceKind::Relative(Identifier::from_raw(text, layout))
        }
    }

    /// The reference as a borrowed full identifier, when it has a scheme.
    ///
    /// ```
    /// use iri_rs::IriRef;
    ///
    /// assert_eq!(
    ///     IriRef::parse("x:y")
    ///         .unwrap()
    ///         .as_full()
    ///         .unwrap()
    ///         .scheme()
    ///         .as_str(),
    ///     "x"
    /// );
    /// assert!(IriRef::parse("/y").unwrap().as_full().is_none());
    /// ```
    #[must_use]
    pub fn as_full(&self) -> Option<Identifier<&str, C, Full>> {
        self.layout.has_scheme().then(|| Identifier::from_raw(self.as_str(), self.layout))
    }
}

#[cfg(test)]
mod tests;
