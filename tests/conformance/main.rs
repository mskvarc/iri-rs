//! Differential tests of iri-rs 5 against iri-rs 4.1.1, and of its acceptance against oxiri 0.3.1, fluent-uri 0.4.1 and
//! iri-string 0.7.16.
//!
//! iri-rs 4.1.1 is the behavioural oracle of 5.0. Each property in [`checks`] runs one operation on both versions and
//! compares the results as strings. [`v4`] and [`v5`] run the operations, and [`properties`] holds one check per
//! property. [`rfc_crates`](properties::rfc_crates) compares acceptance with the three other parsers, and
//! [`known_differences`] lists each disagreement with the clause of RFC 3986 or RFC 3987 that decides it.
//!
//! Every property runs on the fixed inputs of [`inputs`], which take in the [`corpus`] of the unit tests, and on the
//! generators of [`generate`]. [`run`] drives them, with 2,000 cases per generator unless `PROPTEST_CASES` sets another
//! number. [`lists`] runs those of one identifier on millions of real ones, which have to be downloaded first.
//!
//! The intended changes from 4.1.1 are left out by the predicates of [`changes`], and a resolution that 4.1.1 refuses
//! by 4.1.1's own result. Nothing else is left out.

use core::fmt;

pub mod changes;
mod checks;
#[path = "../../src/testing/corpus.rs"]
pub mod corpus;
pub mod generate;
pub mod inputs;
pub mod known_differences;
mod lists;
pub mod others;
pub mod properties;
pub mod run;
pub mod v4;
pub mod v5;

/// One of the six productions of RFC 3986 and RFC 3987.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Production {
    /// `IRI` of RFC 3987.
    Iri,
    /// `IRI-reference` of RFC 3987.
    IriRef,
    /// `irelative-ref` of RFC 3987.
    RelativeIri,
    /// `URI` of RFC 3986.
    Uri,
    /// `URI-reference` of RFC 3986.
    UriRef,
    /// `relative-ref` of RFC 3986.
    RelativeUri,
}

impl Production {
    /// The six productions.
    pub const ALL: [Production; 6] = [
        Production::Iri,
        Production::IriRef,
        Production::RelativeIri,
        Production::Uri,
        Production::UriRef,
        Production::RelativeUri,
    ];

    /// The four productions that iri-rs 4.1.1 has a type for, and that oxiri, fluent-uri and iri-string parse.
    pub const SHARED: [Production; 4] = [Production::Iri, Production::IriRef, Production::Uri, Production::UriRef];

    /// The name of the production's type in iri-rs 5.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Production::Iri => "Iri",
            Production::IriRef => "IriRef",
            Production::RelativeIri => "RelativeIri",
            Production::Uri => "Uri",
            Production::UriRef => "UriRef",
            Production::RelativeUri => "RelativeUri",
        }
    }

    /// Whether the production is an IRI production of RFC 3987, which allows characters beyond ASCII.
    #[must_use]
    pub const fn is_unicode(self) -> bool {
        matches!(self, Production::Iri | Production::IriRef | Production::RelativeIri)
    }

    /// Whether every identifier of the production has a scheme.
    #[must_use]
    pub const fn is_full(self) -> bool {
        matches!(self, Production::Iri | Production::Uri)
    }

    /// Whether no identifier of the production has a scheme.
    #[must_use]
    pub const fn is_relative(self) -> bool {
        matches!(self, Production::RelativeIri | Production::RelativeUri)
    }
}

/// The charset an operation runs in, which picks the alias of each version that a check calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flavour {
    /// IRIs of RFC 3987.
    Iri,
    /// URIs of RFC 3986.
    Uri,
}

/// The normal form a check compares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rung {
    /// `normalized()`.
    Syntax,
    /// `normalized_for_scheme()`.
    Scheme,
}

/// The mapping of an IRI to a URI that a check compares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mapping {
    /// `to_uri()`, or `to_uri_ref()` in 4.1.1.
    Plain,
    /// `to_uri_with_idna_host()`, or `to_uri_ref_with_idna_host()` in 4.1.1.
    Idna,
}

/// The identifiers a pair generator gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// Identifiers with a scheme.
    Full,
    /// Any reference.
    Any,
}

impl Production {
    /// The charset of the production.
    #[must_use]
    pub const fn flavour(self) -> Flavour {
        if self.is_unicode() { Flavour::Iri } else { Flavour::Uri }
    }
}

impl fmt::Display for Production {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// The five components of a parsed identifier, as the strings its accessors return.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Components {
    /// The scheme without its `:`, if there is one.
    pub scheme: Option<String>,
    /// The authority without its `//`, if there is one.
    pub authority: Option<String>,
    /// The path, which may be empty.
    pub path: String,
    /// The query without its `?`, if there is one.
    pub query: Option<String>,
    /// The fragment without its `#`, if there is one.
    pub fragment: Option<String>,
}

/// What one operation gave on one version, in a form both versions share.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// An input of the operation does not parse as the production it needs.
    Rejected,
    /// The operation refused, with the message of its error.
    Failed(String),
    /// The operation's result, as a string.
    Value(String),
}

impl Outcome {
    /// The outcome of a parse, with `value` run on the parsed identifier.
    pub fn of<T, E>(parsed: Result<T, E>, value: impl FnOnce(T) -> Outcome) -> Outcome {
        parsed.map_or(Outcome::Rejected, value)
    }
}

impl fmt::Display for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Outcome::Rejected => f.write_str("rejected"),
            Outcome::Failed(message) => write!(f, "failed ({message})"),
            Outcome::Value(value) => write!(f, "{value:?}"),
        }
    }
}

/// A case on which a property fails, with what each side gave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mismatch {
    /// The name of the property.
    pub property: &'static str,
    /// The input, and the production, operation or base the case uses.
    pub case: String,
    /// What each side gave, under the name of the crate and version.
    pub results: Vec<(&'static str, String)>,
}

impl Mismatch {
    /// A mismatch of `property` on `case` between 4.1.1 and 5.0.
    pub fn versions(property: &'static str, case: String, v4: impl fmt::Display, v5: impl fmt::Display) -> Mismatch {
        Mismatch {
            property,
            case,
            results: vec![("iri-rs 4.1.1", v4.to_string()), ("iri-rs 5", v5.to_string())],
        }
    }
}

impl fmt::Display for Mismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} fails on {}", self.property, self.case)?;
        for (side, result) in &self.results {
            write!(f, "\n    {side}: {result}")?;
        }
        Ok(())
    }
}
