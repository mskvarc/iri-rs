//! The operations of iri-rs 4.1.1, the oracle, each run on strings and returning strings.
//!
//! 4.1.1 has no type for the relative productions. An input is a [`RelativeIri`](Production::RelativeIri) for it when
//! its `IriRef` accepts the input and finds no scheme, and likewise a [`RelativeUri`](Production::RelativeUri) with its
//! `UriRef`. Every other operation on a relative production runs on that reference.

use iri_rs_4::{Iri, IriRef, Uri, UriRef};

use crate::{Components, Flavour, Mapping, Outcome, Production, Rung, generate::Setter};

/// The components of `scheme`, `authority`, `path`, `query` and `fragment`, copied.
fn own(scheme: Option<&str>, authority: Option<&str>, path: &str, query: Option<&str>, fragment: Option<&str>) -> Components {
    Components {
        scheme: scheme.map(str::to_owned),
        authority: authority.map(str::to_owned),
        path: path.to_owned(),
        query: query.map(str::to_owned),
        fragment: fragment.map(str::to_owned),
    }
}

/// The components that 4.1.1 finds in `input` as `production`, or `None` when it rejects the input.
#[must_use]
pub fn components(production: Production, input: &str) -> Option<Components> {
    let components = match production {
        Production::Iri => Iri::parse(input)
            .ok()
            .map(|iri| own(Some(iri.scheme()), iri.authority(), iri.path(), iri.query(), iri.fragment())),
        Production::IriRef | Production::RelativeIri => IriRef::parse(input)
            .ok()
            .map(|iri| own(iri.scheme(), iri.authority(), iri.path(), iri.query(), iri.fragment())),
        Production::Uri => Uri::parse(input)
            .ok()
            .map(|uri| own(Some(uri.scheme()), uri.authority(), uri.path(), uri.query(), uri.fragment())),
        Production::UriRef | Production::RelativeUri => UriRef::parse(input)
            .ok()
            .map(|uri| own(uri.scheme(), uri.authority(), uri.path(), uri.query(), uri.fragment())),
    }?;
    if production.is_relative() && components.scheme.is_some() {
        return None;
    }
    Some(components)
}

/// Whether 4.1.1 accepts `input` as `production`.
#[must_use]
pub fn accepts(production: Production, input: &str) -> bool {
    components(production, input).is_some()
}

/// `IriRef::resolved` against the `Iri` `base`, or with `Flavour::Uri` `UriRef::resolved` against the `Uri` `base`.
#[must_use]
pub fn resolve(flavour: Flavour, reference: &str, base: &str) -> Outcome {
    let resolved = if flavour == Flavour::Iri {
        let (Ok(reference), Ok(base)) = (IriRef::parse(reference), Iri::parse(base)) else {
            return Outcome::Rejected;
        };
        reference.resolved(&base).map(IriRef::into_inner)
    } else {
        let (Ok(reference), Ok(base)) = (UriRef::parse(reference), Uri::parse(base)) else {
            return Outcome::Rejected;
        };
        reference.resolved(&base).map(UriRef::into_inner)
    };
    match resolved {
        Ok(resolved) => Outcome::Value(resolved),
        Err(error) => Outcome::Failed(error.to_string()),
    }
}

/// `Iri::relative_to` of `target` against `base`, or with `Flavour::Uri` `Uri::relative_to`.
#[must_use]
pub fn relative_to(flavour: Flavour, target: &str, base: &str) -> Outcome {
    if flavour == Flavour::Iri {
        let (Ok(target), Ok(base)) = (Iri::parse(target), Iri::parse(base)) else {
            return Outcome::Rejected;
        };
        Outcome::Value(target.relative_to(&base).into_inner())
    } else {
        let (Ok(target), Ok(base)) = (Uri::parse(target), Uri::parse(base)) else {
            return Outcome::Rejected;
        };
        Outcome::Value(target.relative_to(&base).into_inner())
    }
}

/// `normalized()` of `input` as `production`, or `normalized_for_scheme()` with `Rung::Scheme`.
#[must_use]
pub fn normalized(production: Production, input: &str, rung: Rung) -> Outcome {
    if !accepts(production, input) {
        return Outcome::Rejected;
    }
    let normal = match production {
        Production::Iri => Iri::parse(input).ok().map(|iri| {
            let normal = if rung == Rung::Scheme {
                iri.normalized_for_scheme()
            } else {
                iri.normalized()
            };
            normal.into_inner()
        }),
        Production::IriRef | Production::RelativeIri => IriRef::parse(input).ok().map(|iri| {
            let normal = if rung == Rung::Scheme {
                iri.normalized_for_scheme()
            } else {
                iri.normalized()
            };
            normal.into_inner()
        }),
        Production::Uri => Uri::parse(input).ok().map(|uri| {
            let normal = if rung == Rung::Scheme {
                uri.normalized_for_scheme()
            } else {
                uri.normalized()
            };
            normal.into_inner()
        }),
        Production::UriRef | Production::RelativeUri => UriRef::parse(input).ok().map(|uri| {
            let normal = if rung == Rung::Scheme {
                uri.normalized_for_scheme()
            } else {
                uri.normalized()
            };
            normal.into_inner()
        }),
    };
    normal.map_or(Outcome::Rejected, Outcome::Value)
}

/// `equivalent()` of `first` and `second`, both as `production`, as `true` or `false`.
#[must_use]
pub fn equivalent(production: Production, first: &str, second: &str) -> Outcome {
    if !accepts(production, first) || !accepts(production, second) {
        return Outcome::Rejected;
    }
    let equivalent = match production {
        Production::Iri => Iri::parse(first).ok().zip(Iri::parse(second).ok()).map(|(a, b)| a.equivalent(&b)),
        Production::IriRef | Production::RelativeIri => IriRef::parse(first).ok().zip(IriRef::parse(second).ok()).map(|(a, b)| a.equivalent(&b)),
        Production::Uri => Uri::parse(first).ok().zip(Uri::parse(second).ok()).map(|(a, b)| a.equivalent(&b)),
        Production::UriRef | Production::RelativeUri => UriRef::parse(first).ok().zip(UriRef::parse(second).ok()).map(|(a, b)| a.equivalent(&b)),
    };
    equivalent.map_or(Outcome::Rejected, |equivalent| Outcome::Value(equivalent.to_string()))
}

/// The mapping of RFC 3987 section 3.1 of `input` as `production`, which is `to_uri()` for an `Iri` and `to_uri_ref()`
/// for an `IriRef`. With `Mapping::Idna` it is `to_uri_with_idna_host()` or `to_uri_ref_with_idna_host()`. A URI
/// production has no mapping, and gives [`Outcome::Rejected`].
#[must_use]
pub fn to_uri(production: Production, input: &str, mapping: Mapping) -> Outcome {
    if !production.is_unicode() || !accepts(production, input) {
        return Outcome::Rejected;
    }
    let mapped = if production.is_full() {
        Iri::parse(input).ok().map(|iri| {
            let uri = if mapping == Mapping::Idna {
                iri.to_uri_with_idna_host()
            } else {
                iri.to_uri()
            };
            uri.as_str().to_owned()
        })
    } else {
        IriRef::parse(input).ok().map(|iri| {
            let uri = if mapping == Mapping::Idna {
                iri.to_uri_ref_with_idna_host()
            } else {
                iri.to_uri_ref()
            };
            uri.as_str().to_owned()
        })
    };
    mapped.map_or(Outcome::Rejected, Outcome::Value)
}

/// The setter of `setter` called with `value` on the owned `input` as `production`. Only the four productions of
/// [`Production::SHARED`] have setters, and a full identifier keeps its scheme, so other calls give
/// [`Outcome::Rejected`].
#[must_use]
pub fn set(production: Production, input: &str, setter: Setter, value: Option<&str>) -> Outcome {
    let edited = match production {
        Production::Iri => {
            let Ok(mut buffer) = Iri::parse(input.to_owned()) else {
                return Outcome::Rejected;
            };
            let result = match (setter, value) {
                (Setter::Scheme, Some(scheme)) => buffer.set_scheme(scheme),
                (Setter::Scheme, None) => return Outcome::Rejected,
                (Setter::Authority, authority) => buffer.set_authority(authority),
                (Setter::Path, path) => buffer.set_path(path.unwrap_or_default()),
                (Setter::Query, query) => buffer.set_query(query),
                (Setter::Fragment, fragment) => buffer.set_fragment(fragment),
            };
            result.map(|()| buffer.into_inner())
        }
        Production::IriRef => {
            let Ok(mut buffer) = IriRef::parse(input.to_owned()) else {
                return Outcome::Rejected;
            };
            let result = match setter {
                Setter::Scheme => buffer.set_scheme(value),
                Setter::Authority => buffer.set_authority(value),
                Setter::Path => buffer.set_path(value.unwrap_or_default()),
                Setter::Query => buffer.set_query(value),
                Setter::Fragment => buffer.set_fragment(value),
            };
            result.map(|()| buffer.into_inner())
        }
        Production::Uri => {
            let Ok(mut buffer) = Uri::parse(input.to_owned()) else {
                return Outcome::Rejected;
            };
            let result = match (setter, value) {
                (Setter::Scheme, Some(scheme)) => buffer.set_scheme(scheme),
                (Setter::Scheme, None) => return Outcome::Rejected,
                (Setter::Authority, authority) => buffer.set_authority(authority),
                (Setter::Path, path) => buffer.set_path(path.unwrap_or_default()),
                (Setter::Query, query) => buffer.set_query(query),
                (Setter::Fragment, fragment) => buffer.set_fragment(fragment),
            };
            result.map(|()| buffer.into_inner())
        }
        Production::UriRef => {
            let Ok(mut buffer) = UriRef::parse(input.to_owned()) else {
                return Outcome::Rejected;
            };
            let result = match setter {
                Setter::Scheme => buffer.set_scheme(value),
                Setter::Authority => buffer.set_authority(value),
                Setter::Path => buffer.set_path(value.unwrap_or_default()),
                Setter::Query => buffer.set_query(value),
                Setter::Fragment => buffer.set_fragment(value),
            };
            result.map(|()| buffer.into_inner())
        }
        Production::RelativeIri | Production::RelativeUri => return Outcome::Rejected,
    };
    match edited {
        Ok(text) => Outcome::Value(text),
        Err(error) => Outcome::Failed(error.to_string()),
    }
}
