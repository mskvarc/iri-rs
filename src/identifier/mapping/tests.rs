use core::{fmt::Write, ptr};
use std::{borrow::Cow, string::String, vec::Vec};

use proptest::{
    collection,
    prelude::{Strategy, any},
    sample::select,
};

use crate::{
    charset::{Ascii, Unicode},
    form::{Full, Reference},
    identifier::Identifier,
    testing::{self, components},
};

/// An IRI reference of `text`.
fn iri(text: &str) -> Identifier<&str, Unicode, Reference> {
    Identifier::parse(text).unwrap()
}

/// A URI reference of `text`.
fn uri(text: &str) -> Identifier<&str, Ascii, Reference> {
    Identifier::parse(text).unwrap()
}

/// Checks that the mapping of `text` is `expected`, with the components parsing gives.
fn maps(text: &str, expected: &str) {
    let source = iri(text);
    let mapped = source.to_uri();
    assert_eq!(mapped.as_str(), expected, "{text:?}");
    assert_eq!(components(&mapped), components(&uri(expected)), "{text:?}");
}

#[test]
fn ascii_iri_maps_to_itself_borrowed() {
    let text = "http://a/%7e/b?c#d";
    assert!(matches!(iri(text).to_uri().into_inner(), Cow::Borrowed(borrowed) if ptr::eq(borrowed, text)));
}

#[test]
fn non_ascii_characters_are_utf8_percent_encoded_in_uppercase() {
    maps("https://example.org/Par\u{ed}s", "https://example.org/Par%C3%ADs");
    maps("http://a/\u{1f600}", "http://a/%F0%9F%98%80");
    maps("http://a/\u{4e2d}\u{6587}", "http://a/%E4%B8%AD%E6%96%87");
    maps("http://a/%7e%2f/\u{e9}", "http://a/%7e%2f/%C3%A9");
}

#[test]
fn every_component_is_mapped() {
    let source = iri("http://\u{fc}ser@b\u{fc}cher.example/p\u{e5}th?q\u{e9}=\u{e9}&\u{e000}#fr\u{e4}g");
    let mapped = source.to_uri();
    assert_eq!(mapped.authority().map(|a| a.as_str()), Some("%C3%BCser@b%C3%BCcher.example"));
    assert_eq!(mapped.path().as_str(), "/p%C3%A5th");
    assert_eq!(mapped.query().map(|q| q.as_str()), Some("q%C3%A9=%C3%A9&%EE%80%80"));
    assert_eq!(mapped.fragment().map(|f| f.as_str()), Some("fr%C3%A4g"));
}

#[test]
fn the_mapping_has_the_layout_parsing_gives() {
    for text in ["https://example.org/Par\u{ed}s?\u{e9}#\u{e9}", "foo:\u{e9}", "http://[::1]/\u{e9}"] {
        let source = iri(text);
        let mapped = source.to_uri();
        assert_eq!(components(&mapped), components(&uri(mapped.as_str())), "{text:?}");
    }
}

#[test]
fn a_relative_reference_maps_to_a_uri_reference() {
    maps("../caf\u{e9}?\u{e9}", "../caf%C3%A9?%C3%A9");
    assert!(matches!(iri("a/b").to_uri().into_inner(), Cow::Borrowed("a/b")));
}

#[test]
fn mapping_aligns_an_escape_with_the_character_it_encodes() {
    let spelled = Identifier::<&str, Unicode, Full>::parse("HTTP://Example.org/Par\u{ed}s").unwrap();
    let escaped = Identifier::<&str, Unicode, Full>::parse("http://example.org/Par%c3%ads").unwrap();
    assert!(!spelled.equivalent(&escaped));
    assert!(spelled.to_uri().equivalent(&escaped.to_uri()));
    assert_eq!(spelled.to_uri().normalized(), escaped.to_uri().normalized());
    for identifier in [spelled, escaped] {
        let mapped = identifier.to_uri();
        let normal = mapped.normalized();
        assert_eq!(normal.to_iri().as_str(), "http://example.org/Par\u{ed}s");
    }
}

#[test]
fn to_iri_reverses_the_mapping() {
    for (text, expected) in [
        ("urn:ngsi-ld:Ciudad:Par%C3%ADs%7E%2F", "urn:ngsi-ld:Ciudad:Par\u{ed}s%7E%2F"),
        ("https://example.org/%FF/caf%C3%A9?%EE%80%80", "https://example.org/%FF/caf\u{e9}?\u{E000}"),
        ("https://example.org/%E2%80%8E", "https://example.org/%E2%80%8E"),
        ("https://example.org/%EE%80%80", "https://example.org/%EE%80%80"),
        ("http://%C3%BC@b%C3%BCcher.example/", "http://\u{fc}@b\u{fc}cher.example/"),
    ] {
        let source = uri(text);
        let mapped = source.to_iri();
        assert_eq!(mapped.as_str(), expected, "{text:?}");
        assert_eq!(components(&mapped), components(&iri(expected)), "{text:?}");
    }
    let text = "http://a/b";
    assert!(matches!(uri(text).to_iri().into_inner(), Cow::Borrowed(borrowed) if ptr::eq(borrowed, text)));
    assert!(matches!(uri("http://a/%7E").to_iri().into_inner(), Cow::Borrowed(_)));
}

/// The readable normal form of `iri`: its mapping to a URI, the scheme-based normal form of that, and the mapping back.
/// With the feature `idna`, a host under a scheme with a default port is mapped as a domain name, both ways.
fn readable(iri: &Identifier<&str, Unicode, Full>) -> Identifier<String, Unicode, Full> {
    #[cfg(feature = "idna")]
    if iri.scheme().default_port().is_some() {
        return iri.to_uri_with_idna_host().normalized_for_scheme().to_iri_with_idna_host().into_owned();
    }
    iri.to_uri().normalized_for_scheme().to_iri().into_owned()
}

/// Checks that each of `spellings` has the readable normal form `expected`, that `expected` is its own, and that it is
/// in scheme-based normal form.
fn reads(spellings: &[&str], expected: &str) {
    for text in spellings.iter().chain([&expected]).copied() {
        let form = readable(&Identifier::parse(text).unwrap());
        assert_eq!(form.as_str(), expected, "{text:?}");
        assert_eq!(form.normalized_for_scheme().as_str(), expected, "{text:?}");
        assert_eq!(components(&form), components(&iri(expected)), "{text:?}");
    }
}

#[test]
fn the_readable_normal_form_is_one_for_every_spelling() {
    reads(
        &[
            "HTTPS://Example.org:443/Par%c3%ads/./%7e",
            "https://example.org/Par%C3%ADs/~",
            "https://example.org:0443/Par\u{ed}s/%7E",
        ],
        "https://example.org/Par\u{ed}s/~",
    );
    reads(&["URN:Example:Par%c3%ads%2f", "urn:example:Par%C3%ADs%2F"], "urn:example:Par\u{ed}s%2F");
    reads(
        &["URN:UUID:F81D4FAE-7DEC-11D0-A765-00A0C91E6BF6?=%c3%a9"],
        "urn:uuid:f81d4fae-7dec-11d0-a765-00a0c91e6bf6?=\u{e9}",
    );
    // The escape of a bidirectional formatting character stays, so the escaped spelling is the form.
    reads(&["foo://H/\u{200e}", "foo://h/%e2%80%8e"], "foo://h/%E2%80%8E");
}

#[cfg(feature = "idna")]
#[test]
fn the_readable_normal_form_writes_a_domain_name_in_unicode() {
    reads(
        &[
            "https://xn--bcher-kva.example/",
            "HTTPS://B\u{dc}CHER.example:443",
            "https://b%c3%bccher.example/",
        ],
        "https://b\u{fc}cher.example/",
    );
    // ToUnicode refuses the first, and `foo` has no default port.
    reads(&["https://XN--A.example"], "https://xn--a.example/");
    reads(&["foo://xn--bcher-kva.example"], "foo://xn--bcher-kva.example/");
    reads(&["foo://b%C3%BCcher.example"], "foo://b\u{fc}cher.example/");
}

/// IRIs whose parts have several spellings: schemes and hosts in both cases, default ports, escapes in both hex cases
/// beside the characters they encode, dot segments, and URNs with and without a rule of their namespace.
fn spelled_iris() -> impl Strategy<Value = String> {
    let scheme = select(&["http:", "HTTPS:", "ws:", "ftp:", "foo:", "file:", "urn:uuid:", "URN:Example:", "urn:"][..]);
    let authority = select(
        &[
            "",
            "//Example.org",
            "//b\u{fc}cher.example",
            "//b%c3%bccher.example",
            "//xn--bcher-kva.example",
            "//B\u{dc}CHER.example:80",
            "//u\u{e9}@a:0443",
            "//[::0:1]:",
            "//xn--a.example",
            "//\u{ad}",
            "//%6CocalHost:",
        ][..],
    );
    let piece = select(
        &[
            "/",
            "a",
            "A",
            "\u{ed}",
            "%C3%AD",
            "%c3%ad",
            "%2f",
            "%2F",
            "%7e",
            "~",
            "..",
            ".",
            "%2E",
            "\u{200e}",
            "%E2%80%8E",
            "%ff",
            ":",
            "F81D4FAE-7DEC-11D0-A765-00A0C91E6BF6",
            "?",
            "#",
            "%EE%80%80",
        ][..],
    );
    (scheme, authority, collection::vec(piece, 0..6)).prop_map(|(scheme, authority, pieces)| std::format!("{scheme}{authority}{}", pieces.concat()))
}

/// The spellings of `iri` that its mappings and its normal forms give.
fn spellings(iri: &Identifier<&str, Unicode, Full>) -> Vec<String> {
    let mapped = iri.to_uri();
    #[cfg_attr(not(feature = "idna"), expect(unused_mut, reason = "the feature `idna` adds a spelling"))]
    let mut spellings = std::vec![
        String::from(mapped.as_str()),
        String::from(mapped.to_iri().as_str()),
        String::from(iri.normalized().as_str()),
        String::from(iri.normalized_for_scheme().as_str()),
    ];
    #[cfg(feature = "idna")]
    if iri.scheme().default_port().is_some() {
        spellings.push(String::from(iri.to_uri_with_idna_host().as_str()));
    }
    spellings
}

/// IRIs without escapes of UTF-8 and without bidirectional formatting characters.
fn plain_iris() -> impl Strategy<Value = String> {
    let piece = select(
        &[
            "a",
            "/",
            "?",
            "#",
            "%41",
            "%7e",
            "\u{e9}",
            "\u{4e2d}",
            "\u{1f600}",
            "\u{E000}",
            ":",
            "@",
            "%2F",
            "\u{fc}",
        ][..],
    );
    collection::vec(piece, 0..12).prop_map(|pieces| std::format!("http://h/{}", pieces.concat()))
}

proptest::proptest! {
    #![proptest_config(testing::config(20_000))]

    #[test]
    fn to_iri_round_trips(text in plain_iris(), bytes in collection::vec(any::<u8>(), 0..16)) {
        if let Ok(iri) = Identifier::<&str, Unicode, Reference>::parse(&text) {
            let mapped = iri.to_uri();
            let back = mapped.to_iri();
            proptest::prop_assert_eq!(back.as_str(), iri.as_str());
        }
        let escapes = |bytes: &[u8]| {
            let mut text = String::new();
            for byte in bytes {
                let _ = write!(text, "%{byte:02X}");
            }
            text
        };
        let (half, rest) = bytes.split_at(bytes.len() / 2);
        let uri_text = std::format!("http://u{}@h{}/p{}?q{}#f{}", escapes(half), escapes(rest), escapes(&bytes), escapes(half), escapes(rest));
        let uri = Identifier::<&str, Ascii, Reference>::parse(&uri_text).unwrap();
        let mapped = uri.to_iri();
        let back = mapped.to_uri();
        proptest::prop_assert_eq!(back.as_str(), uri.as_str());
    }
}

proptest::proptest! {
    #![proptest_config(testing::config(20_000))]

    #[test]
    fn the_readable_normal_form_joins_the_spellings(text in spelled_iris()) {
        let Ok(iri) = Identifier::<&str, Unicode, Full>::parse(&text) else { return Ok(()) };
        let form = readable(&iri);
        let parsed = Identifier::<&str, Unicode, Full>::parse(form.as_str()).unwrap();
        proptest::prop_assert_eq!(components(&form), components(&parsed));
        proptest::prop_assert_eq!(&readable(&parsed), &form, "the form of {} is not its own", text);
        let by_scheme = parsed.normalized_for_scheme();
        proptest::prop_assert_eq!(by_scheme.as_str(), form.as_str(), "the form of {} is not scheme-normal", text);
        for spelling in spellings(&iri) {
            let spelled = Identifier::<&str, Unicode, Full>::parse(&spelling).unwrap();
            proptest::prop_assert_eq!(&readable(&spelled), &form, "{} and {}", text, spelling);
        }
    }

    #[test]
    fn the_mapping_commutes_with_the_normal_forms(text in spelled_iris()) {
        let Ok(iri) = Identifier::<&str, Unicode, Full>::parse(&text) else { return Ok(()) };
        let mapped = iri.to_uri();
        let (normal, by_scheme) = (iri.normalized(), iri.normalized_for_scheme());
        let (normal, by_scheme) = (normal.to_uri(), by_scheme.to_uri());
        let (of_mapped, of_mapped_by_scheme) = (mapped.normalized(), mapped.normalized_for_scheme());
        proptest::prop_assert_eq!(normal.as_str(), of_mapped.as_str(), "{}", text);
        proptest::prop_assert_eq!(by_scheme.as_str(), of_mapped_by_scheme.as_str(), "{} by its scheme", text);
    }
}

#[cfg(feature = "idna")]
#[test]
fn idna_maps_an_international_host() {
    for (text, expected) in [
        (
            "https://\u{fc}ser@B\u{fc}cher.example:8080/caf\u{e9}?\u{e9}#\u{e9}",
            "https://%C3%BCser@xn--bcher-kva.example:8080/caf%C3%A9?%C3%A9#%C3%A9",
        ),
        ("http://\u{4f8b}\u{3048}.\u{30c6}\u{30b9}\u{30c8}/", "http://xn--r8jz45g.xn--zckzah/"),
        ("https://b%C3%BCcher.example/", "https://xn--bcher-kva.example/"),
        ("https://Example.ORG/caf\u{e9}", "https://Example.ORG/caf%C3%A9"),
        ("https://%61.example/", "https://%61.example/"),
        ("http://[::1]/caf\u{e9}", "http://[::1]/caf%C3%A9"),
        ("http://b\u{fc}cher%2Fx.example/", "http://b%C3%BCcher%2Fx.example/"),
        ("http://b\u{fc}cher%40x.example/", "http://b%C3%BCcher%40x.example/"),
        ("//b\u{fc}cher.example/caf\u{e9}", "//xn--bcher-kva.example/caf%C3%A9"),
        ("caf\u{e9}", "caf%C3%A9"),
        ("//%7b\u{4fb}", "//%7b%D3%BB"),
        ("http://%7B\u{e9}.example/", "http://%7B%C3%A9.example/"),
        // ToASCII ignores these characters, and a host of nothing else must not vanish.
        ("https://\u{ad}/evil.example/", "https://%C2%AD/evil.example/"),
        ("https://u@\u{200b}\u{ad}:80/a", "https://u@%E2%80%8B%C2%AD:80/a"),
        ("//%C2%AD/evil.example", "//%C2%AD/evil.example"),
        ("https://a\u{ad}b.example/", "https://ab.example/"),
    ] {
        let source = iri(text);
        let mapped = source.to_uri_with_idna_host();
        assert_eq!(mapped.as_str(), expected, "{text:?}");
        assert_eq!(components(&mapped), components(&uri(expected)), "{text:?}");
    }
    let (escaped, spelled) = (iri("https://b%c3%bccher.example/"), iri("https://b\u{fc}cher.example/"));
    assert_eq!(escaped.to_uri_with_idna_host(), spelled.to_uri_with_idna_host());
    assert!(matches!(iri("https://example.org/a").to_uri_with_idna_host().into_inner(), Cow::Borrowed(_)));
    for text in ["https://\u{fc}@b\u{fc}cher.example:1/\u{e9}?\u{e9}#\u{e9}", "foo://b\u{fc}cher/x"] {
        let source = iri(text);
        let mapped = source.to_uri_with_idna_host();
        assert_eq!(components(&mapped), components(&uri(mapped.as_str())), "{text:?}");
    }
}

#[cfg(feature = "idna")]
#[test]
fn idna_maps_an_international_host_back() {
    for (text, expected) in [
        (
            "https://%C3%BCser@xn--bcher-kva.example:8080/caf%C3%A9?%EE%80%80#%C3%A9",
            "https://\u{fc}ser@b\u{fc}cher.example:8080/caf\u{e9}?\u{e000}#\u{e9}",
        ),
        ("http://xn--r8jz45g.xn--zckzah/", "http://\u{4f8b}\u{3048}.\u{30c6}\u{30b9}\u{30c8}/"),
        ("//xn--bcher-kva.example/a?b#c", "//b\u{fc}cher.example/a?b#c"),
        ("https://XN--BCHER-KVA.Example/A", "https://b\u{fc}cher.example/A"),
        ("https://%78n--bcher-kva.example/", "https://b\u{fc}cher.example/"),
        ("https://xn--bcher-kva.b%C3%BCcher.example/", "https://b\u{fc}cher.b\u{fc}cher.example/"),
        // The host is longer in Unicode than in ASCII.
        ("https://xn--fiqaaaa/p?q#f", "https://\u{4e2d}\u{4e2d}\u{4e2d}\u{4e2d}\u{4e2d}/p?q#f"),
        // ToUnicode refuses these.
        ("https://xn--a.example/caf%C3%A9", "https://xn--a.example/caf\u{e9}"),
        ("https://xn--bcher-kva.xn--a/", "https://xn--bcher-kva.xn--a/"),
        ("https://xn--/", "https://xn--/"),
        ("https://xn--bcher-kva%2Fx/", "https://xn--bcher-kva%2Fx/"),
        ("https://xn--bcher-kva%FF/", "https://xn--bcher-kva%FF/"),
        // ToUnicode accepts a `{`, which no host may hold.
        ("https://xn--%7B-ez1da/", "https://xn--%7B-ez1da/"),
        // No label starts with `xn--`.
        ("https://Example.ORG/", "https://Example.ORG/"),
        ("https://axn--b.example/", "https://axn--b.example/"),
        ("https://B%C3%9Ccher.example/", "https://B\u{dc}cher.example/"),
        ("https://[::1]/caf%C3%A9", "https://[::1]/caf\u{e9}"),
        ("xn--bcher-kva.example/a", "xn--bcher-kva.example/a"),
        ("urn:xn--bcher-kva:a", "urn:xn--bcher-kva:a"),
    ] {
        let source = uri(text);
        let mapped = source.to_iri_with_idna_host();
        assert_eq!(mapped.as_str(), expected, "{text:?}");
        assert_eq!(components(&mapped), components(&iri(expected)), "{text:?}");
        assert_eq!(matches!(mapped.into_inner(), Cow::Borrowed(_)), text == expected, "{text:?}");
    }
}

/// `https` IRIs whose host has labels of any characters, so `ToASCII` refuses some.
#[cfg(feature = "idna")]
fn named_iris() -> impl Strategy<Value = String> {
    let character = proptest::prop_oneof![select(&['a', 'Z', '-', '1', '\u{e9}', '\u{df}', '\u{4e2d}'][..]), any::<char>()];
    let label = collection::vec(character, 1..5).prop_map(String::from_iter);
    collection::vec(label, 1..4).prop_map(|labels| std::format!("https://\u{e9}@{}:80/p?q#f", labels.join(".")))
}

#[cfg(feature = "idna")]
proptest::proptest! {
    #![proptest_config(testing::config(20_000))]

    #[test]
    fn idna_host_round_trips(text in named_iris()) {
        if let Ok(iri) = Identifier::<&str, Unicode, Reference>::parse(&text) {
            let mapped = iri.to_uri_with_idna_host();
            let back = mapped.to_iri_with_idna_host();
            let parsed = Identifier::<&str, Unicode, Reference>::parse(back.as_str()).unwrap();
            proptest::prop_assert_eq!(components(&back), components(&parsed));
            let again = back.to_uri_with_idna_host();
            proptest::prop_assert!(again.as_str().eq_ignore_ascii_case(mapped.as_str()), "{} and {}", again, mapped);
        }
    }
}
