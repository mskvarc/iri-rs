use crate::{
    charset::Unicode,
    form::Reference,
    identifier::{
        Identifier,
        rfc8141::{has_urn_scheme, is_urn},
    },
    layout::Parsed,
};

/// The text and the layout of `text`, an IRI reference.
fn parsed(text: &str) -> Parsed<'_> {
    Parsed {
        text,
        layout: Identifier::<&str, Unicode, Reference>::parse(text).unwrap().layout,
    }
}

/// The test of the scheme is a matter of speed alone, since urn-rs refuses every other scheme, so only a test of it
/// tells when it lets too much through.
#[test]
fn only_the_urn_scheme_passes_the_test_of_the_scheme() {
    for (text, urn) in [
        ("urn:a", true),
        ("URN:example:a", true),
        ("uRn:", true),
        ("urm:a", false),
        ("urnx:a", false),
        ("http://a", false),
        ("urn/a", false),
        ("urn", false),
        ("u:a", false),
    ] {
        assert_eq!(has_urn_scheme(parsed(text)), urn, "{text:?}");
    }
}

#[test]
fn a_urn_is_what_rfc_8141_accepts() {
    for (text, urn) in [
        ("urn:example:a", true),
        ("URN:EXAMPLE:a/../b?+r?=q#f", true),
        ("urn:urn:a", true),
        ("urn:a", false),
        ("urn:a_b:c", false),
        ("urn:example:", false),
        ("http://example.org/", false),
        ("./urn:example:a", false),
    ] {
        assert_eq!(is_urn(parsed(text)), urn, "{text:?}");
    }
}

#[test]
fn an_iri_is_a_urn_through_its_mapping() {
    assert!(is_urn(parsed("urn:ngsi-ld:Ciudad:Par\u{ed}s")));
    assert!(is_urn(parsed("urn:example:a?=\u{e9}")));
    // The mapping gives the NID an escape, which no NID holds.
    assert!(!is_urn(parsed("urn:\u{e9}x:a")));
}
