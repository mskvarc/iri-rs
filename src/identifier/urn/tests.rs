use core::{hash::BuildHasher, ptr};
use std::{borrow::Cow, collections::hash_map::RandomState, string::String};

use urn_rs::{
    Urn,
    component::Nid,
    error::{Component, Reason},
};

use crate::{
    charset::{Ascii, Unicode},
    form::Full,
    identifier::Identifier,
    testing::components,
};

#[test]
fn urn_reads_the_urn_scheme_in_any_case() {
    for text in ["urn:example:a", "URN:EXAMPLE:a"] {
        let uri = Identifier::<&str, Ascii, Full>::parse(text).unwrap();
        let urn = uri.urn().unwrap().unwrap();
        assert_eq!(urn.as_str(), text);
        assert!(ptr::eq(urn.as_str(), text), "{text:?} is borrowed");
    }
    for text in ["http://a", "urnx:a:b"] {
        assert!(Identifier::<&str, Ascii, Full>::parse(text).unwrap().urn().is_none(), "{text:?}");
        assert!(Identifier::<&str, Unicode, Full>::parse(text).unwrap().urn().is_none(), "{text:?}");
    }
}

#[test]
fn urn_refuses_what_rfc_8141_refuses() {
    for (text, reason, offset) in [
        (
            "urn:a_b:c",
            Reason::InvalidCharacter {
                character: '_',
                component: Component::Nid,
            },
            5,
        ),
        ("urn:a", Reason::NidLength, 4),
        ("urn:ab-:c", Reason::NidHyphen, 6),
        ("URN:EXAMPLE:a?foo", Reason::BareQuestionMark, 13),
        ("urn:example:", Reason::Empty { component: Component::Nss }, 12),
    ] {
        let error = Identifier::<&str, Ascii, Full>::parse(text).unwrap().urn().unwrap().unwrap_err();
        assert_eq!((error.reason(), error.offset()), (reason, offset), "{text:?}");
    }
}

#[test]
fn iri_urn_goes_through_the_mapping() {
    let iri = Identifier::<&str, Unicode, Full>::parse("URN:NGSI-LD:Ciudad:Par\u{ed}s").unwrap();
    let urn = iri.urn().unwrap().unwrap();
    assert_eq!(urn.as_str(), "URN:NGSI-LD:Ciudad:Par%C3%ADs");
    assert_eq!(urn.normalized().as_str(), "urn:ngsi-ld:Ciudad:Par%C3%ADs");
    assert_eq!(urn.nid(), Nid::parse("ngsi-ld").unwrap());
    let ascii = Identifier::<&str, Unicode, Full>::parse("urn:example:a").unwrap();
    assert!(matches!(ascii.urn().unwrap().unwrap().into_inner(), Cow::Borrowed(_)));
}

/// The URN inputs of `uri_from_urn_has_the_layout_parsing_gives`.
const URNS: &[&str] = &[
    "urn:example:a",
    "urn:example:a?+r",
    "urn:example:a?=q",
    "urn:example:a#f",
    "urn:example:a?+r?=q#f",
    "urn:example:a#",
    "urn:ex:a/b:c?+r?=q=1#f/x",
];

#[test]
fn uri_from_urn_has_the_layout_parsing_gives() {
    for text in URNS {
        let parsed = Identifier::<&str, Ascii, Full>::parse(text).unwrap();
        let borrowed = Identifier::<&str, Ascii, Full>::from(Urn::parse(*text).unwrap());
        assert_eq!(components(&borrowed), components(&parsed), "{text:?}");
        let owned = Identifier::<String, Ascii, Full>::from(Urn::parse(String::from(*text)).unwrap());
        assert_eq!(components(&owned), components(&parsed), "{text:?}");
        assert_eq!(owned, *text);
    }
    let uri = Identifier::<&str, Ascii, Full>::from(Urn::parse("urn:ex:a/b:c?+r?=q=1#f/x").unwrap());
    assert_eq!(
        (uri.path().as_str(), uri.query().map(|q| q.as_str()), uri.fragment().map(|f| f.as_str())),
        ("ex:a/b:c", Some("+r?=q=1"), Some("f/x"))
    );
}

#[test]
fn uri_from_urn_moves_the_buffer() {
    let urn = Urn::parse(String::from("urn:example:a")).unwrap();
    let pointer = urn.as_str().as_ptr();
    let uri = Identifier::<String, Ascii, Full>::from(urn);
    assert_eq!(uri.as_str().as_ptr(), pointer);
}

#[test]
fn equality_survives_the_conversion() {
    let state = RandomState::new();
    for (a, b, equal) in [
        ("urn:example:a", "urn:example:a#f", false),
        ("urn:example:a", "URN:EXAMPLE:a", false),
        ("urn:example:a%2c", "urn:example:a%2C", false),
        ("urn:example:a", "urn:example:a", true),
    ] {
        let (left, right) = (Urn::parse(a).unwrap(), Urn::parse(b).unwrap());
        assert_eq!(left == right, equal, "{a:?} and {b:?} as URNs");
        assert_eq!(state.hash_one(left) == state.hash_one(right), equal);
        let (left, right) = (Identifier::<&str, Ascii, Full>::from(left), Identifier::<&str, Ascii, Full>::from(right));
        assert_eq!(left == right, equal, "{a:?} and {b:?} as URIs");
        assert_eq!(state.hash_one(left) == state.hash_one(right), equal);
    }
}

/// The feature `uuid1` turns on that of urn-rs, so the `Urn` that `urn()` gives reads its UUID.
#[cfg(feature = "uuid1")]
#[test]
fn the_urn_of_a_uuid_identifier_gives_its_uuid() {
    let text = "urn:uuid:F81D4FAE-7DEC-11D0-A765-00A0C91E6BF6";
    let uuid = Identifier::<&str, Ascii, Full>::parse(text).unwrap().urn().unwrap().unwrap().to_uuid().unwrap();
    assert_eq!(uuid.as_u128(), 0xF81D_4FAE_7DEC_11D0_A765_00A0_C91E_6BF6);
    let iri = Identifier::<&str, Unicode, Full>::parse(text).unwrap();
    assert_eq!(iri.urn().unwrap().unwrap().to_uuid(), Some(uuid));
    assert!(
        Identifier::<&str, Ascii, Full>::parse("urn:example:a")
            .unwrap()
            .urn()
            .unwrap()
            .unwrap()
            .to_uuid()
            .is_none()
    );
}
