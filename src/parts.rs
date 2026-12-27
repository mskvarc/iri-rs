//! [`Parts`], the components of an identifier as one value.

use crate::{
    charset::Charset,
    component::{Authority, Fragment, Path, Query},
    form::Form,
};

/// The components of an identifier of charset `C` and form `F`.
///
/// [`Identifier::parts`](crate::Identifier::parts) gives them. A struct literal of `Parts` is the builder of an
/// identifier: `Identifier::compose` takes it and returns no error, because each component was checked by its own
/// `parse` or comes from a valid identifier. The scheme's field has the type `F` asks for, so a full identifier cannot
/// be written without a scheme. `Default` exists where the scheme may be absent.
///
/// ```
/// # #[cfg(feature = "alloc")] {
/// use iri_rs::{
///     Iri,
///     IriRef,
///     Parts,
///     component::{Authority, Path, Scheme},
/// };
///
/// let iri = Iri::compose(Parts {
///     scheme: Scheme::HTTP,
///     authority: Some(Authority::parse("a").unwrap()),
///     path: Path::parse("b").unwrap(),
///     query: None,
///     fragment: None,
/// });
/// assert_eq!(iri, "http://a/b");
///
/// let reference = IriRef::compose(Parts {
///     path: Path::parse("a:b").unwrap(),
///     ..Parts::default()
/// });
/// assert_eq!(reference, "./a:b");
/// # }
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parts<'a, C: Charset, F: Form> {
    /// The scheme: a [`Scheme`](crate::component::Scheme) for a full identifier, an `Option` of one for a reference,
    /// and `()` for a relative reference.
    pub scheme: F::Scheme<'a>,
    /// The authority, without its `//`.
    pub authority: Option<Authority<'a, C>>,
    /// The path.
    pub path: Path<'a, C>,
    /// The query, without its `?`.
    pub query: Option<Query<'a, C>>,
    /// The fragment, without its `#`.
    pub fragment: Option<Fragment<'a, C>>,
}

/// No scheme, no authority, the empty path, no query and no fragment: the empty reference.
impl<'a, C: Charset, F: Form> Default for Parts<'a, C, F>
where
    F::Scheme<'a>: Default,
{
    fn default() -> Parts<'a, C, F> {
        Parts {
            scheme: F::Scheme::default(),
            authority: None,
            path: Path::new(""),
            query: None,
            fragment: None,
        }
    }
}
