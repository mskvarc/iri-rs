//! The texts of an identifier and the calls that differ by form and charset, shared by every check.

use std::{ops::Deref, str};

use iri_rs::{
    Identifier,
    ReferenceKind,
    charset::{Ascii, Charset, Unicode},
    form::{Form, Full, Reference, Relative},
};

/// The text of an identifier and of each of its components, `None` where a component is absent.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Texts<'a> {
    /// The whole text.
    text: &'a str,
    /// The scheme, without its `:`.
    pub(crate) scheme: Option<&'a str>,
    /// The authority, without its `//`.
    pub(crate) authority: Option<&'a str>,
    /// The path.
    pub(crate) path: &'a str,
    /// The query, without its `?`.
    pub(crate) query: Option<&'a str>,
    /// The fragment, without its `#`.
    pub(crate) fragment: Option<&'a str>,
}

/// What the checks need of a form, which is the text of its scheme slot and the methods only that form has.
pub(crate) trait FormCalls: Form {
    /// The text of the scheme that `slot`, the scheme field of a `Parts`, holds.
    fn scheme_text(slot: Self::Scheme<'_>) -> Option<&str>;

    /// Calls the methods only this form has, which every identifier answers, and checks them against its parts.
    fn exercise<S: Deref<Target = str>, C: Charset>(identifier: &Identifier<S, C, Self>);

    /// Calls the methods only a valid identifier of this form answers.
    fn exercise_valid<S: Deref<Target = str>, C: CharsetCalls>(identifier: &Identifier<S, C, Self>);
}

impl FormCalls for Full {
    fn scheme_text(slot: Self::Scheme<'_>) -> Option<&str> {
        Some(slot.as_str())
    }

    fn exercise<S: Deref<Target = str>, C: Charset>(identifier: &Identifier<S, C, Full>) {
        assert_eq!(
            Some(identifier.scheme().as_str()),
            Full::scheme_text(identifier.parts().scheme),
            "{identifier:?}"
        );
    }

    fn exercise_valid<S: Deref<Target = str>, C: CharsetCalls>(identifier: &Identifier<S, C, Full>) {
        C::urn(identifier);
    }
}

impl FormCalls for Reference {
    fn scheme_text(slot: Self::Scheme<'_>) -> Option<&str> {
        slot.map(|scheme| scheme.as_str())
    }

    fn exercise<S: Deref<Target = str>, C: Charset>(identifier: &Identifier<S, C, Reference>) {
        let scheme = identifier.scheme().map(|scheme| scheme.as_str());
        assert_eq!(scheme, Reference::scheme_text(identifier.parts().scheme), "{identifier:?}");
        assert_eq!(identifier.as_full().is_some(), scheme.is_some(), "{identifier:?}");
        let whole = texts(identifier);
        match identifier.as_borrowed().classify() {
            ReferenceKind::Full(full) => assert_eq!(texts(&full), whole),
            ReferenceKind::Relative(relative) => assert_eq!(texts(&relative), whole),
        }
    }

    fn exercise_valid<S: Deref<Target = str>, C: CharsetCalls>(identifier: &Identifier<S, C, Reference>) {
        if let Some(full) = identifier.as_full() {
            C::urn(&full);
        }
    }
}

impl FormCalls for Relative {
    fn scheme_text((): Self::Scheme<'_>) -> Option<&str> {
        None
    }

    fn exercise<S: Deref<Target = str>, C: Charset>(_: &Identifier<S, C, Relative>) {}

    fn exercise_valid<S: Deref<Target = str>, C: CharsetCalls>(_: &Identifier<S, C, Relative>) {}
}

/// What the checks need of a charset, which is the mapping to the other charset and `urn()`, whose types differ by
/// charset.
pub(crate) trait CharsetCalls: Charset {
    /// Maps a valid identifier to the other charset, and checks that each mapping is valid.
    fn map<S: Deref<Target = str>, F: FormCalls>(identifier: &Identifier<S, Self, F>);

    /// Calls `urn()` of a valid full identifier, and checks that a URN it accepts has the text of the URI.
    fn urn<S: Deref<Target = str>>(identifier: &Identifier<S, Self, Full>);
}

impl CharsetCalls for Unicode {
    fn map<S: Deref<Target = str>, F: FormCalls>(identifier: &Identifier<S, Unicode, F>) {
        assert_valid(&identifier.to_uri());
        let mapped = identifier.to_uri_with_idna_host();
        assert_valid(&mapped);
        let empty = |host: &str| host.is_empty();
        assert_eq!(
            mapped.authority().map(|authority| empty(authority.host().as_str())),
            identifier.authority().map(|authority| empty(authority.host().as_str())),
            "the mapping of {identifier:?} emptied its host"
        );
        let back = mapped.to_iri_with_idna_host();
        assert_valid(&back);
        assert_eq!(
            back.to_uri_with_idna_host().to_iri_with_idna_host(),
            back,
            "the way back of {mapped:?} has no way back"
        );
    }

    fn urn<S: Deref<Target = str>>(identifier: &Identifier<S, Unicode, Full>) {
        if let Some(Ok(urn)) = identifier.urn() {
            assert_eq!(urn.as_str(), identifier.to_uri().as_str(), "{identifier:?}");
        }
    }
}

impl CharsetCalls for Ascii {
    fn map<S: Deref<Target = str>, F: FormCalls>(identifier: &Identifier<S, Ascii, F>) {
        assert_valid(&identifier.to_iri());
        assert_valid(&identifier.to_iri_with_idna_host());
    }

    fn urn<S: Deref<Target = str>>(identifier: &Identifier<S, Ascii, Full>) {
        if let Some(Ok(urn)) = identifier.urn() {
            assert_eq!(urn.as_str(), identifier.as_str(), "{identifier:?}");
        }
    }
}

/// The texts of `identifier` and of its components, read through the accessors.
pub(crate) fn texts<S: Deref<Target = str>, C: Charset, F: FormCalls>(identifier: &Identifier<S, C, F>) -> Texts<'_> {
    Texts {
        text: identifier.as_str(),
        scheme: F::scheme_text(identifier.parts().scheme),
        authority: identifier.authority().map(|authority| authority.as_str()),
        path: identifier.path().as_str(),
        query: identifier.query().map(|query| query.as_str()),
        fragment: identifier.fragment().map(|fragment| fragment.as_str()),
    }
}

/// Checks that `identifier`, which an operation of iri-rs made, has the components that parsing its text gives.
pub(crate) fn assert_valid<S: Deref<Target = str>, C: Charset, F: FormCalls>(identifier: &Identifier<S, C, F>) {
    let parsed = Identifier::<&str, C, F>::parse(identifier.as_str());
    assert_eq!(parsed.as_ref().map(texts), Ok(texts(identifier)), "{identifier:?}");
}
