//! The operations of iri-rs 5, each run on strings and returning strings in the form that [`v4`](crate::v4) gives.

use iri_rs::{
    Identifier,
    Iri,
    IriRef,
    RelativeIri,
    RelativeUri,
    Uri,
    UriRef,
    charset::{Ascii, Charset, Unicode},
    component::{Authority, Fragment, Path, Query, Scheme},
    form::{Form, Full, Reference},
};

use crate::{Components, Flavour, Mapping, Outcome, Production, Rung, generate::Setter};

/// Parses `$input` as `$production` and gives the [`Outcome`] of `$body` on the parsed identifier `$id`, or
/// [`Outcome::Rejected`]. The body is written once and checked for each of the six types.
macro_rules! on_parsed {
    ($production:expr, $input:expr, |$id:ident| $body:expr) => {
        match $production {
            Production::Iri => Outcome::of(Iri::<&str>::parse($input), |$id| $body),
            Production::IriRef => Outcome::of(IriRef::<&str>::parse($input), |$id| $body),
            Production::RelativeIri => Outcome::of(RelativeIri::<&str>::parse($input), |$id| $body),
            Production::Uri => Outcome::of(Uri::<&str>::parse($input), |$id| $body),
            Production::UriRef => Outcome::of(UriRef::<&str>::parse($input), |$id| $body),
            Production::RelativeUri => Outcome::of(RelativeUri::<&str>::parse($input), |$id| $body),
        }
    };
}

/// The components of a reference, copied.
fn reference_components<C: Charset>(reference: &Identifier<&str, C, Reference>) -> Components {
    Components {
        scheme: reference.scheme().map(|scheme| scheme.as_str().to_owned()),
        authority: reference.authority().map(|authority| authority.as_str().to_owned()),
        path: reference.path().as_str().to_owned(),
        query: reference.query().map(|query| query.as_str().to_owned()),
        fragment: reference.fragment().map(|fragment| fragment.as_str().to_owned()),
    }
}

/// The components that 5.0 finds in `input` as `production`, or `None` when it rejects the input. A full or relative
/// identifier is widened to a reference with `From`, which keeps its layout.
#[must_use]
pub fn components(production: Production, input: &str) -> Option<Components> {
    match production {
        Production::Iri => Iri::<&str>::parse(input).ok().map(|iri| reference_components(&IriRef::from(iri))),
        Production::IriRef => IriRef::<&str>::parse(input).ok().map(|iri| reference_components(&iri)),
        Production::RelativeIri => RelativeIri::<&str>::parse(input).ok().map(|iri| reference_components(&IriRef::from(iri))),
        Production::Uri => Uri::<&str>::parse(input).ok().map(|uri| reference_components(&UriRef::from(uri))),
        Production::UriRef => UriRef::<&str>::parse(input).ok().map(|uri| reference_components(&uri)),
        Production::RelativeUri => RelativeUri::<&str>::parse(input).ok().map(|uri| reference_components(&UriRef::from(uri))),
    }
}

/// Whether 5.0 accepts `input` as `production`.
#[must_use]
pub fn accepts(production: Production, input: &str) -> bool {
    components(production, input).is_some()
}

/// `resolve_against()` of `reference` as `production` against `base`, which is parsed as an `Iri` for an IRI production
/// and as a `Uri` for a URI production.
#[must_use]
pub fn resolve(production: Production, reference: &str, base: &str) -> Outcome {
    if production.is_unicode() {
        let Ok(base) = Iri::<&str>::parse(base) else {
            return Outcome::Rejected;
        };
        match production {
            Production::Iri => Outcome::of(Iri::<&str>::parse(reference), |r| Outcome::Value(r.resolve_against(&base).into_inner())),
            Production::IriRef => Outcome::of(IriRef::<&str>::parse(reference), |r| Outcome::Value(r.resolve_against(&base).into_inner())),
            Production::RelativeIri | Production::Uri | Production::UriRef | Production::RelativeUri => {
                Outcome::of(RelativeIri::<&str>::parse(reference), |r| Outcome::Value(r.resolve_against(&base).into_inner()))
            }
        }
    } else {
        let Ok(base) = Uri::<&str>::parse(base) else {
            return Outcome::Rejected;
        };
        match production {
            Production::Uri => Outcome::of(Uri::<&str>::parse(reference), |r| Outcome::Value(r.resolve_against(&base).into_inner())),
            Production::UriRef => Outcome::of(UriRef::<&str>::parse(reference), |r| Outcome::Value(r.resolve_against(&base).into_inner())),
            Production::RelativeUri | Production::Iri | Production::IriRef | Production::RelativeIri => {
                Outcome::of(RelativeUri::<&str>::parse(reference), |r| Outcome::Value(r.resolve_against(&base).into_inner()))
            }
        }
    }
}

/// `Iri::relative_to` of `target` against `base`, or with `Flavour::Uri` `Uri::relative_to`.
#[must_use]
pub fn relative_to(flavour: Flavour, target: &str, base: &str) -> Outcome {
    if flavour == Flavour::Iri {
        let (Ok(target), Ok(base)) = (Iri::<&str>::parse(target), Iri::<&str>::parse(base)) else {
            return Outcome::Rejected;
        };
        Outcome::Value(target.relative_to(&base).into_inner())
    } else {
        let (Ok(target), Ok(base)) = (Uri::<&str>::parse(target), Uri::<&str>::parse(base)) else {
            return Outcome::Rejected;
        };
        Outcome::Value(target.relative_to(&base).into_inner())
    }
}

/// `normalized()` of `input` as `production`, or `normalized_for_scheme()` with `Rung::Scheme`.
#[must_use]
pub fn normalized(production: Production, input: &str, rung: Rung) -> Outcome {
    on_parsed!(production, input, |id| {
        let normal = if rung == Rung::Scheme {
            id.normalized_for_scheme().as_str().to_owned()
        } else {
            id.normalized().as_str().to_owned()
        };
        Outcome::Value(normal)
    })
}

/// `equivalent()` of `first` and `second`, both as `production`, as `true` or `false`.
#[must_use]
pub fn equivalent(production: Production, first: &str, second: &str) -> Outcome {
    on_parsed!(production, first, |first| {
        on_parsed!(production, second, |second| Outcome::Value(first.equivalent(&second).to_string()))
    })
}

/// `to_uri()` of `input` as `production`, or `to_uri_with_idna_host()` with `Mapping::Idna`. A URI production has no
/// mapping, and gives [`Outcome::Rejected`].
#[must_use]
pub fn to_uri(production: Production, input: &str, mapping: Mapping) -> Outcome {
    match production {
        Production::Iri => Outcome::of(Iri::<&str>::parse(input), |iri| {
            let uri = if mapping == Mapping::Idna {
                iri.to_uri_with_idna_host()
            } else {
                iri.to_uri()
            };
            Outcome::Value(uri.as_str().to_owned())
        }),
        Production::IriRef => Outcome::of(IriRef::<&str>::parse(input), |iri| {
            let uri = if mapping == Mapping::Idna {
                iri.to_uri_with_idna_host()
            } else {
                iri.to_uri()
            };
            Outcome::Value(uri.as_str().to_owned())
        }),
        Production::RelativeIri => Outcome::of(RelativeIri::<&str>::parse(input), |iri| {
            let uri = if mapping == Mapping::Idna {
                iri.to_uri_with_idna_host()
            } else {
                iri.to_uri()
            };
            Outcome::Value(uri.as_str().to_owned())
        }),
        Production::Uri | Production::UriRef | Production::RelativeUri => Outcome::Rejected,
    }
}

/// Whether `input` as `production` is a URN that RFC 8141 accepts, which is when `urn()` gives `Some(Ok(_))`. A
/// reference is read as a full identifier when it has a scheme, and a relative production is never a URN.
#[must_use]
pub fn is_urn(production: Production, input: &str) -> bool {
    match production {
        Production::Iri => Iri::<&str>::parse(input).is_ok_and(|iri| matches!(iri.urn(), Some(Ok(_)))),
        Production::IriRef => IriRef::<&str>::parse(input).is_ok_and(|iri| iri.as_full().is_some_and(|iri| matches!(iri.urn(), Some(Ok(_))))),
        Production::Uri => Uri::<&str>::parse(input).is_ok_and(|uri| matches!(uri.urn(), Some(Ok(_)))),
        Production::UriRef => UriRef::<&str>::parse(input).is_ok_and(|uri| uri.as_full().is_some_and(|uri| matches!(uri.urn(), Some(Ok(_))))),
        Production::RelativeIri | Production::RelativeUri => false,
    }
}

/// Parses `value` as the component of `setter` and writes it into `identifier`, or gives the parse error's message. The
/// scheme is the caller's, because its type depends on the form.
fn set_component<C: Charset, F: Form>(identifier: &mut Identifier<String, C, F>, setter: Setter, value: Option<&str>) -> Result<(), String> {
    match setter {
        Setter::Scheme => return Err(String::from("the scheme is set by the caller")),
        Setter::Authority => {
            let authority = value.map(Authority::<C>::parse).transpose().map_err(|error| error.to_string())?;
            identifier.set_authority(authority);
        }
        Setter::Path => {
            let path = Path::<C>::parse(value.unwrap_or_default()).map_err(|error| error.to_string())?;
            identifier.set_path(path);
        }
        Setter::Query => {
            let query = value.map(Query::<C>::parse).transpose().map_err(|error| error.to_string())?;
            identifier.set_query(query);
        }
        Setter::Fragment => {
            let fragment = value.map(Fragment::<C>::parse).transpose().map_err(|error| error.to_string())?;
            identifier.set_fragment(fragment);
        }
    }
    Ok(())
}

/// `set_scheme` of a full identifier, after `Scheme::parse` of `value`. A full identifier keeps its scheme, so `None`
/// gives an error.
fn set_full<C: Charset>(identifier: &mut Identifier<String, C, Full>, setter: Setter, value: Option<&str>) -> Result<(), String> {
    match (setter, value) {
        (Setter::Scheme, Some(scheme)) => {
            identifier.set_scheme(Scheme::parse(scheme).map_err(|error| error.to_string())?);
            Ok(())
        }
        (Setter::Scheme, None) => Err(String::from("a full identifier keeps its scheme")),
        (setter, value) => set_component(identifier, setter, value),
    }
}

/// `set_scheme` of a reference, after `Scheme::parse` of `value` when it is `Some`.
fn set_reference<C: Charset>(identifier: &mut Identifier<String, C, Reference>, setter: Setter, value: Option<&str>) -> Result<(), String> {
    if setter == Setter::Scheme {
        let scheme = value.map(Scheme::parse).transpose().map_err(|error| error.to_string())?;
        identifier.set_scheme(scheme);
        return Ok(());
    }
    set_component(identifier, setter, value)
}

/// The text of `identifier` after `edit`, or the message of the error that the component's `parse` gave.
fn edited<C: Charset, F: Form>(mut identifier: Identifier<String, C, F>, edit: impl FnOnce(&mut Identifier<String, C, F>) -> Result<(), String>) -> Outcome {
    match edit(&mut identifier) {
        Ok(()) => Outcome::Value(identifier.into_inner()),
        Err(message) => Outcome::Failed(message),
    }
}

/// The component of `setter` parsed from `value` and written with its setter into the owned `input` as `production`.
/// The value's `parse` decides whether the call happens, because 5.0's setters cannot fail. A full identifier keeps its
/// scheme, and the relative productions are not compared with 4.1.1, so those calls give [`Outcome::Rejected`].
#[must_use]
pub fn set(production: Production, input: &str, setter: Setter, value: Option<&str>) -> Outcome {
    if production.is_full() && setter == Setter::Scheme && value.is_none() {
        return Outcome::Rejected;
    }
    let input = input.to_owned();
    match production {
        Production::Iri => Outcome::of(Iri::<String>::parse(input), |iri| {
            edited::<Unicode, Full>(iri, |iri| set_full(iri, setter, value))
        }),
        Production::IriRef => Outcome::of(IriRef::<String>::parse(input), |iri| {
            edited::<Unicode, Reference>(iri, |iri| set_reference(iri, setter, value))
        }),
        Production::Uri => Outcome::of(Uri::<String>::parse(input), |uri| {
            edited::<Ascii, Full>(uri, |uri| set_full(uri, setter, value))
        }),
        Production::UriRef => Outcome::of(UriRef::<String>::parse(input), |uri| {
            edited::<Ascii, Reference>(uri, |uri| set_reference(uri, setter, value))
        }),
        Production::RelativeIri | Production::RelativeUri => Outcome::Rejected,
    }
}
