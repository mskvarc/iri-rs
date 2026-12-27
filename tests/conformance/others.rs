//! Acceptance and resolution by the three other RFC 3986 and RFC 3987 parsers that iri-rs 5 is compared with.

use core::fmt;

use iri_string::types::{IriAbsoluteStr, IriReferenceStr, IriStr, UriReferenceStr, UriStr};

use crate::{Outcome, Production, v5};

/// A parser that is compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Crate {
    /// iri-rs 5, the crate under test.
    IriRs5,
    /// oxiri 0.3.1, which parses IRIs and IRI references.
    Oxiri,
    /// fluent-uri 0.4.1.
    FluentUri,
    /// iri-string 0.7.16.
    IriString,
}

impl Crate {
    /// The three crates that iri-rs 5 is compared with.
    pub const OTHERS: [Crate; 3] = [Crate::Oxiri, Crate::FluentUri, Crate::IriString];

    /// The crate's name and version.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Crate::IriRs5 => "iri-rs 5",
            Crate::Oxiri => "oxiri 0.3.1",
            Crate::FluentUri => "fluent-uri 0.4.1",
            Crate::IriString => "iri-string 0.7.16",
        }
    }
}

impl fmt::Display for Crate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Whether `krate` accepts `input` as `production`, or `None` when it has no parser for the production. oxiri has
/// parsers for [`Production::Iri`] and [`Production::IriRef`]. fluent-uri and iri-string have parsers for the four
/// productions of [`Production::SHARED`].
#[must_use]
pub fn accepts(krate: Crate, production: Production, input: &str) -> Option<bool> {
    match (krate, production) {
        (Crate::IriRs5, production) => Some(v5::accepts(production, input)),
        (Crate::Oxiri, Production::Iri) => Some(oxiri::Iri::parse(input).is_ok()),
        (Crate::Oxiri, Production::IriRef) => Some(oxiri::IriRef::parse(input).is_ok()),
        (Crate::FluentUri, Production::Iri) => Some(fluent_uri::Iri::parse(input).is_ok()),
        (Crate::FluentUri, Production::IriRef) => Some(fluent_uri::IriRef::parse(input).is_ok()),
        (Crate::FluentUri, Production::Uri) => Some(fluent_uri::Uri::parse(input).is_ok()),
        (Crate::FluentUri, Production::UriRef) => Some(fluent_uri::UriRef::parse(input).is_ok()),
        (Crate::IriString, Production::Iri) => Some(IriStr::new(input).is_ok()),
        (Crate::IriString, Production::IriRef) => Some(IriReferenceStr::new(input).is_ok()),
        (Crate::IriString, Production::Uri) => Some(UriStr::new(input).is_ok()),
        (Crate::IriString, Production::UriRef) => Some(UriReferenceStr::new(input).is_ok()),
        _ => None,
    }
}

/// What `krate` resolves `reference` to against `base`, as an IRI reference against an IRI, or `None` where it refuses.
/// fluent-uri and iri-string take a base without its fragment, which RFC 3986 section 5.1 leaves out of a base.
#[must_use]
pub fn resolve(krate: Crate, reference: &str, base: &str) -> Option<String> {
    let absolute = base.split_once('#').map_or(base, |(absolute, _)| absolute);
    match krate {
        Crate::IriRs5 => match v5::resolve(Production::IriRef, reference, base) {
            Outcome::Value(resolved) => Some(resolved),
            Outcome::Rejected | Outcome::Failed(_) => None,
        },
        Crate::Oxiri => {
            let resolved = oxiri::Iri::parse(base).ok()?.resolve(&oxiri::IriRef::parse(reference).ok()?);
            resolved.ok().map(oxiri::Iri::into_inner)
        }
        Crate::FluentUri => {
            let base = fluent_uri::Iri::parse(absolute).ok()?;
            let resolved = fluent_uri::IriRef::parse(reference).ok()?.resolve_against(&base);
            resolved.ok().map(fluent_uri::Iri::into_string)
        }
        Crate::IriString => {
            let base = IriAbsoluteStr::new(absolute).ok()?;
            Some(IriReferenceStr::new(reference).ok()?.resolve_against(base).to_string())
        }
    }
}
