use std::{borrow::Cow, format, string::String};

use proptest::{collection, sample::select, strategy::Strategy, test_runner::TestCaseError};
use urn_rs::Urn;

use crate::{
    charset::{Ascii, Charset, Unicode},
    form::{Full, Reference},
    identifier::Identifier,
    layout::Parsed,
    testing,
};

/// `text` as a full identifier of the charset `C`.
fn full<C: Charset>(text: &str) -> Identifier<&str, C, Full> {
    Identifier::parse(text).unwrap()
}

#[test]
fn normal_form_of_a_urn_on_both_rungs() {
    for (text, expected) in [
        ("URN:EXAMPLE:a%7e", "urn:example:a%7E"),
        ("urn:example:a/../b", "urn:example:a/../b"),
        ("urn:example:a/./b", "urn:example:a/./b"),
        ("urn:example:a~b", "urn:example:a~b"),
        ("urn:example:a?+R?=Q#F", "urn:example:a?+R?=Q#F"),
        ("urn:EX:a?+%2a?=%2b#%2c", "urn:ex:a?+%2A?=%2B#%2C"),
        ("URN:a_b:%7e", "urn:a_b:~"),
    ] {
        let uri = full::<Ascii>(text);
        assert_eq!(uri.normalized().as_str(), expected, "{text:?} as a URI");
        assert_eq!(uri.normalized_for_scheme().as_str(), expected, "{text:?} as a URI, by its scheme");
        let iri = full::<Unicode>(text);
        assert_eq!(iri.normalized().as_str(), expected, "{text:?} as an IRI");
        assert_eq!(iri.normalized_for_scheme().as_str(), expected, "{text:?} as an IRI, by its scheme");
    }
    let iri = full::<Unicode>("URN:NGSI-LD:Ciudad:Par\u{ed}s%2a");
    assert_eq!(iri.normalized().as_str(), "urn:ngsi-ld:Ciudad:Par\u{ed}s%2A");
    assert_eq!(iri.normalized_for_scheme().as_str(), "urn:ngsi-ld:Ciudad:Par\u{ed}s%2A");
    assert_eq!(iri.normalized().path().as_str(), "ngsi-ld:Ciudad:Par\u{ed}s%2A");
}

/// The scheme-based rung writes a UUID in lowercase, and nothing else that the syntax-based rung keeps.
#[test]
fn a_uuid_is_in_lowercase_on_the_scheme_based_rung() {
    const UPPER: &str = "F81D4FAE-7DEC-11D0-A765-00A0C91E6BF6";
    const LOWER: &str = "f81d4fae-7dec-11d0-a765-00a0c91e6bf6";
    for (before, after, components, normal_components) in [
        ("urn:uuid:", "urn:uuid:", "", ""),
        ("URN:UUID:", "urn:uuid:", "?+R%2a?=Q#F%2b", "?+R%2A?=Q#F%2B"),
        ("urn:uuid:", "urn:uuid:", "#Par\u{ed}s%2a", "#Par\u{ed}s%2A"),
        ("URN:Uuid:", "urn:uuid:", "?=\u{c9}", "?=\u{c9}"),
        // RFC 3986 decodes the NID, which makes a URN of the text.
        ("urn:%55uid:", "urn:uuid:", "", ""),
    ] {
        let text = format!("{before}{UPPER}{components}");
        let iri = full::<Unicode>(&text);
        let (syntax, scheme) = (iri.normalized(), iri.normalized_for_scheme());
        assert_eq!(syntax.as_str(), format!("{after}{UPPER}{normal_components}"), "{text:?}");
        assert_eq!(scheme.as_str(), format!("{after}{LOWER}{normal_components}"), "{text:?} by its scheme");
        assert_eq!(scheme.fragment(), syntax.fragment(), "{text:?}");
        assert_eq!(scheme.normalized_for_scheme().as_str(), scheme.as_str(), "{text:?}: twice");
        assert!(!iri.equivalent(scheme.as_inner()), "{text:?}");
    }
    for text in [
        format!("urn:uuid:{LOWER}"),
        format!("urn:uuid:{LOWER}#\u{ed}"),
        // Neither is the UUID of a `uuid` URN.
        format!("urn:ngsi-ld:{UPPER}"),
        format!("urn:uuid:{UPPER}\u{ed}"),
    ] {
        let iri = full::<Unicode>(&text);
        let normal = iri.normalized_for_scheme().into_inner().into_inner();
        assert!(matches!(normal, Cow::Borrowed(borrowed) if borrowed == text), "{text:?}");
    }
}

/// RFC 8141 accepts the NID `urn`, which RFC 2141 reserved, so such a text takes the URN steps too.
#[test]
fn the_nid_urn_is_a_urn() {
    for text in ["URN:URN:a/./b%7e", "urn:urn:a/./b%7E"] {
        assert_eq!(full::<Unicode>(text).normalized().as_str(), "urn:urn:a/./b%7E", "{text:?}");
    }
}

#[test]
fn ascii_urn_forms_agree() {
    for text in [
        "URN:EXAMPLE:a%7e",
        "urn:example:a/../b",
        "urn:example:a/./b",
        "urn:example:a~b",
        "urn:example:a?+R?=Q#F",
        "urn:ex:A%2f?+r%2a?=q%2b#f%2c",
        "URN:UUID:F81D4FAE-7DEC-11D0-A765-00A0C91E6BF6#F%2c",
    ] {
        let uri = full::<Ascii>(text);
        let urn = Urn::parse(text).unwrap();
        assert_eq!(uri.normalized().as_str(), urn.normalized().as_str(), "{text:?} as a URI");
        assert_eq!(
            uri.normalized_for_scheme().as_str(),
            urn.normalized_for_namespace().as_str(),
            "{text:?} as a URI, by its scheme"
        );
        let iri = full::<Unicode>(text);
        assert_eq!(iri.normalized().as_str(), urn.normalized().as_str(), "{text:?} as an IRI");
        assert_eq!(
            iri.normalized_for_scheme().as_str(),
            urn.normalized_for_namespace().as_str(),
            "{text:?} as an IRI, by its scheme"
        );
    }
}

/// Asserts that `a` and `b` are equivalent or not, as `equal` says, in both directions, as URIs where both are ASCII
/// and as IRIs, and that their normal forms say the same.
fn assert_equivalence(a: &str, b: &str, equal: bool) {
    let (left, right) = (full::<Unicode>(a), full::<Unicode>(b));
    assert_eq!(left.equivalent(&right), equal, "{a:?} and {b:?}");
    assert_eq!(right.equivalent(&left), equal, "{b:?} and {a:?}");
    assert_eq!(left.normalized() == right.normalized(), equal, "{a:?} and {b:?}: normal forms");
    if a.is_ascii() && b.is_ascii() {
        assert_eq!(full::<Ascii>(a).equivalent(&full::<Ascii>(b)), equal, "{a:?} and {b:?} as URIs");
        assert_eq!(full::<Ascii>(a).equivalent(&right), equal, "{a:?} as a URI and {b:?} as an IRI");
        let reference = Identifier::<&str, Unicode, Reference>::parse(b).unwrap();
        assert_eq!(left.equivalent(&reference), equal, "{a:?} and {b:?} as a reference");
    }
}

#[test]
fn urns_are_equivalent_as_rfc_8141_compares_them() {
    for (a, b) in [
        ("URN:EXAMPLE:a", "urn:example:a"),
        ("urn:Example:a", "urn:eXAMPLE:a"),
        ("urn:example:a%2c", "URN:EXAMPLE:a%2C"),
        ("urn:example:a?+r%2a", "urn:EXAMPLE:a?+r%2A"),
        ("urn:example:a?=q%2b#f%2c", "urn:example:a?=q%2B#f%2C"),
        ("urn:ngsi-ld:Ciudad:Par\u{ed}s", "URN:NGSI-LD:Ciudad:Par\u{ed}s"),
        ("urn:ngsi-ld:Ciudad:Par\u{ed}s%2a", "urn:ngsi-ld:Ciudad:Par\u{ed}s%2A"),
    ] {
        assert_equivalence(a, b, true);
    }
}

#[test]
fn urns_that_rfc_8141_keeps_apart_are_not_equivalent() {
    for (a, b) in [
        // No escape is decoded, and no dot segment is removed.
        ("urn:example:a~b", "urn:example:a%7Eb"),
        ("urn:example:a~b", "urn:example:a%7eb"),
        ("urn:example:a/./b", "urn:example:a/b"),
        ("urn:example:a/../b", "urn:example:b"),
        // The NSS keeps its case, and so do the components.
        ("urn:example:a", "urn:example:A"),
        ("urn:example:a?+r", "urn:example:a?+R"),
        ("urn:example:a#f", "urn:example:a#F"),
        ("urn:example:a", "urn:exampl:ea"),
        ("urn:example:a%2Fb", "urn:example:a/b"),
        // An IRI is aligned with its escaped spelling by `to_uri()`, as for every scheme.
        ("urn:ngsi-ld:Ciudad:Par\u{ed}s", "urn:ngsi-ld:Ciudad:Par%C3%ADs"),
    ] {
        assert_equivalence(a, b, false);
    }
}

/// The normal form keeps the r-, q- and f-components, so they count here, although RFC 8141 ignores them.
#[test]
fn urns_that_differ_in_a_component_are_not_equivalent() {
    for (a, b) in [
        ("urn:example:a", "urn:example:a?+r"),
        ("urn:example:a", "urn:example:a?=q"),
        ("urn:example:a", "urn:example:a#f"),
        ("urn:example:a?+r", "urn:example:a?+rr"),
        ("URN:EXAMPLE:a?+r", "urn:example:a?=r"),
        ("urn:example:a#%2c", "urn:example:a#%2d"),
    ] {
        assert_equivalence(a, b, false);
        let (left, right) = (Urn::parse(a).unwrap(), Urn::parse(b).unwrap());
        assert!(left.equivalent(&right), "{a:?} and {b:?} are URN-equivalent");
    }
}

/// A `urn` text that RFC 8141 refuses takes the steps of RFC 3986. Where these make a URN of it, the URN takes its RFC
/// 8141 form, so that every normal form is its own normal form.
#[test]
fn a_urn_text_that_rfc_8141_refuses_takes_the_generic_steps() {
    for (text, expected) in [
        ("URN:a_b:%7e/./c", "urn:a_b:~/./c"),
        ("urn:A%2Db:c", "urn:a-b:c"),
        ("urn:%45x:a%2f", "urn:ex:a%2F"),
        ("urn:./EX:a", "urn:./EX:a"),
        ("urn:/./EX:a", "urn:/EX:a"),
        ("urn:%45x:a/%2E%2E/b", "urn:ex:a/../b"),
        ("urn:EX", "urn:EX"),
    ] {
        for normal in [
            full::<Unicode>(text).normalized().into_inner(),
            full::<Unicode>(text).normalized_for_scheme().into_inner(),
        ] {
            assert_eq!(normal.as_str(), expected, "{text:?}");
            assert_eq!(normal.normalized().as_str(), expected, "{text:?}: the normal form of the normal form");
            assert_eq!(normal.normalized_for_scheme().as_str(), expected, "{text:?}: the same by its scheme");
        }
        assert_eq!(full::<Ascii>(text).normalized().as_str(), expected, "{text:?} as a URI");
    }
    assert_equivalence("urn:A%2Db:c", "URN:a-B:c", true);
    assert_equivalence("URN:a_b:%7e", "urn:a_b:~", true);
    assert_equivalence("urn:a_b:c", "urn:a_B:c", false);
    // The first is a URN, which keeps its escape. The second is none until its NID is decoded, and its `%7E` is too.
    assert_equivalence("urn:a-b:c%7E", "urn:a%2Db:c%7E", false);
    assert_equivalence("urn:a-b:c~", "urn:a%2Db:c%7E", true);
}

#[test]
fn a_urn_is_not_equivalent_to_another_scheme() {
    assert_equivalence("urn:example:a", "urm:example:a", false);
    let relative = Identifier::<&str, Unicode, Reference>::parse("./urn:example:a").unwrap();
    assert!(!full::<Unicode>("urn:example:a").equivalent(&relative));
    assert!(!relative.equivalent(&full::<Unicode>("urn:example:a")));
}

#[test]
fn only_two_texts_with_the_urn_scheme_take_the_urn_path() {
    let parsed = |text| Parsed {
        text,
        layout: Identifier::<&str, Unicode, Reference>::parse(text).unwrap().layout,
    };
    let (urn, other) = ("urn:example:a", "http://a/");
    assert_eq!(super::equivalent(parsed(urn), parsed(other)), None);
    assert_eq!(super::equivalent(parsed(other), parsed(urn)), None);
    assert_eq!(super::equivalent(parsed(other), parsed(other)), None);
    assert_eq!(super::equivalent(parsed(urn), parsed("URN:EXAMPLE:a")), Some(true));
    assert_eq!(super::equivalent(parsed(urn), parsed("urn:example:b")), Some(false));
}

/// Texts with the `urn` scheme: URNs, with and without components, and texts that RFC 8141 refuses.
fn urn_texts() -> impl Strategy<Value = String> {
    use proptest::strategy::Strategy;
    (
        select(&["urn:", "URN:", "Urn:"][..]),
        select(&["ex", "EX", "Ex", "ngsi-ld", "NGSI-LD", "uuid", "UUID", "a", "a_b", "%45x", "A%2Db", "./ex"][..]),
        collection::vec(
            select(
                &[
                    "a",
                    "A",
                    "%2f",
                    "%2F",
                    "~",
                    "%7e",
                    "%7E",
                    "-",
                    "%2D",
                    ".",
                    "..",
                    "/",
                    "\u{ed}",
                    "%C3%AD",
                    "%c3%ad",
                    ":",
                    "F81D4FAE-7DEC-11D0-A765-00A0C91E6BF6",
                ][..],
            ),
            0..=5,
        ),
        select(
            &[
                "", "", "", "?+r", "?+R", "?+%2a", "?+%2A", "?=q", "?=%2b", "?+r?=q", "#f", "#F", "#%2c", "#%2C", "?x", "#",
            ][..],
        ),
    )
        .prop_map(|(scheme, nid, nss, components)| {
            let mut text = String::from(scheme);
            text.push_str(nid);
            text.push(':');
            text.push_str(&nss.concat());
            text.push_str(components);
            text
        })
}

/// Checks `a` and `b` in the charset `C`, where both parse in it.
fn check_pair<C: Charset>(a: &str, b: &str) -> Result<(), TestCaseError> {
    let (Ok(left), Ok(right)) = (Identifier::<&str, C, Full>::parse(a), Identifier::<&str, C, Full>::parse(b)) else {
        return Ok(());
    };
    let (normal, other) = (left.normalized(), right.normalized());
    proptest::prop_assert_eq!(left.equivalent(&right), normal == other, "{} and {}", a, b);
    proptest::prop_assert_eq!(left.equivalent(&right), right.equivalent(&left), "{} and {}", a, b);
    let again = normal.normalized();
    proptest::prop_assert_eq!(again.as_str(), normal.as_str(), "{}", a);
    let by_scheme = left.normalized_for_scheme();
    let again = by_scheme.normalized_for_scheme();
    proptest::prop_assert_eq!(again.as_str(), by_scheme.as_str(), "{}", a);
    let through = normal.normalized_for_scheme();
    proptest::prop_assert_eq!(through.as_str(), by_scheme.as_str(), "{} through its syntax-based form", a);
    let again = by_scheme.normalized();
    proptest::prop_assert_eq!(again.as_str(), by_scheme.as_str(), "the scheme-based form of {} is not syntax-normal", a);
    proptest::prop_assert!(left.equivalent(normal.as_inner()), "{} and its normal form", a);
    if let (Ok(left_urn), Ok(right_urn)) = (Urn::parse(a), Urn::parse(b)) {
        let (left_normal, right_normal) = (left_urn.normalized(), right_urn.normalized());
        proptest::prop_assert_eq!(normal.as_str(), left_normal.as_str(), "{}", a);
        let for_namespace = left_urn.normalized_for_namespace();
        proptest::prop_assert_eq!(by_scheme.as_str(), for_namespace.as_str(), "{} by its scheme", a);
        proptest::prop_assert_eq!(left.equivalent(&right), left_normal == right_normal, "{} and {}", a, b);
        if left.equivalent(&right) {
            proptest::prop_assert!(left_urn.equivalent(&right_urn), "{} and {} are URN-equivalent", a, b);
        }
    }
    Ok(())
}

proptest::proptest! {
    #![proptest_config(testing::config(20_000))]

    #[test]
    fn urn_equivalence_follows_the_normal_forms_and_urn_rs(a in urn_texts(), b in urn_texts()) {
        check_pair::<Unicode>(&a, &b)?;
        check_pair::<Ascii>(&a, &b)?;
    }

    #[test]
    fn the_form_of_an_iri_maps_to_the_form_of_its_mapping(text in urn_texts()) {
        let Ok(iri) = Identifier::<&str, Unicode, Full>::parse(&text) else { return Ok(()) };
        let mapped = iri.to_uri();
        let (normal, by_scheme) = (iri.normalized(), iri.normalized_for_scheme());
        let (normal, by_scheme) = (normal.to_uri(), by_scheme.to_uri());
        let (of_mapped, of_mapped_by_scheme) = (mapped.normalized(), mapped.normalized_for_scheme());
        proptest::prop_assert_eq!(normal.as_str(), of_mapped.as_str(), "{}", text);
        proptest::prop_assert_eq!(by_scheme.as_str(), of_mapped_by_scheme.as_str(), "{} by its scheme", text);
        // Where the mapping is a URN, urn-rs gives both forms, whatever iri-rs wrote around the characters beyond
        // ASCII.
        if let Ok(urn) = Urn::parse(mapped.as_str()) {
            let (by_urn_rs, for_namespace) = (urn.normalized(), urn.normalized_for_namespace());
            proptest::prop_assert_eq!(normal.as_str(), by_urn_rs.as_str(), "{}", text);
            proptest::prop_assert_eq!(by_scheme.as_str(), for_namespace.as_str(), "{} by its scheme", text);
        }
    }
}
