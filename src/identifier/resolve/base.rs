//! [`Base`], a full identifier prepared as the base of many resolutions.

use alloc::string::String;
use core::{fmt, ops::Deref};

use crate::{
    append::Writer,
    charset::Charset,
    form::{Form, Full},
    identifier::{
        Identifier,
        resolve::{Directory, resolve},
    },
};

/// A full identifier prepared as the base of many resolutions. It finds once the directory of its path that a merge
/// keeps and whether that directory has dot segments, which [`Identifier::resolve_against`] finds on every call, so a
/// document whose references share one base resolves them faster. Its results are those of `resolve_against`.
///
/// ```
/// use iri_rs::{Iri, IriRef, resolve::Base};
///
/// let base = Base::new(Iri::parse("http://a/b/c/d;p?q").unwrap());
/// assert_eq!(base.resolve(&IriRef::parse("g").unwrap()), "http://a/b/c/g");
/// assert_eq!(
///     base.resolve(&IriRef::parse("../g").unwrap()),
///     "http://a/b/g"
/// );
/// assert_eq!(base.as_inner(), "http://a/b/c/d;p?q");
/// ```
#[derive(Clone, Copy)]
pub struct Base<S, C: Charset> {
    /// The base.
    identifier: Identifier<S, C, Full>,
    /// Its directory.
    directory: Directory,
}

impl<S: Deref<Target = str>, C: Charset> Base<S, C> {
    /// Prepares `identifier` as a base.
    #[must_use]
    pub fn new(identifier: Identifier<S, C, Full>) -> Base<S, C> {
        let directory = Directory::of(identifier.parsed());
        Base { identifier, directory }
    }

    /// The base.
    #[must_use]
    pub const fn as_inner(&self) -> &Identifier<S, C, Full> {
        &self.identifier
    }

    /// The base, given back.
    #[must_use]
    pub fn into_inner(self) -> Identifier<S, C, Full> {
        self.identifier
    }

    /// Resolves `reference` against this base, as [`Identifier::resolve_against`] does.
    ///
    /// # Panics
    ///
    /// When the result would be longer than 4 GiB, which `parse` rejects.
    #[must_use]
    pub fn resolve<R: Deref<Target = str>, F: Form>(&self, reference: &Identifier<R, C, F>) -> Identifier<String, C, Full> {
        resolve(self.identifier.parsed(), reference.parsed(), || self.directory, Writer::with_room)
    }

    /// Resolves `reference` against this base into `buffer`, which is cleared and reused, as
    /// [`Identifier::resolve_against_into`] does.
    ///
    /// # Panics
    ///
    /// When the result would be longer than 4 GiB, which `parse` rejects.
    #[must_use]
    pub fn resolve_into<R: Deref<Target = str>, F: Form>(&self, reference: &Identifier<R, C, F>, buffer: String) -> Identifier<String, C, Full> {
        resolve(
            self.identifier.parsed(),
            reference.parsed(),
            || self.directory,
            |room| Writer::reusing(buffer, room),
        )
    }
}

impl<S: Deref<Target = str>, C: Charset> From<Identifier<S, C, Full>> for Base<S, C> {
    fn from(identifier: Identifier<S, C, Full>) -> Base<S, C> {
        Base::new(identifier)
    }
}

// By hand, because a derive would show the directory. It shows the base as `Identifier` does.
impl<S: Deref<Target = str>, C: Charset> fmt::Debug for Base<S, C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Base").field(&self.identifier).finish()
    }
}
