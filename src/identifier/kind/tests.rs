use crate::{
    charset::{Ascii, Unicode},
    form::{Full, Reference, Relative},
    identifier::{Identifier, ReferenceKind},
    testing::{
        components,
        corpus::{FULL_INPUTS, RELATIVE_INPUTS},
    },
};

#[test]
fn classify_splits_full_from_relative() {
    for text in ["http://a", "x:"] {
        let reference = Identifier::<&str, Unicode, Reference>::parse(text).unwrap();
        assert!(matches!(reference.classify(), ReferenceKind::Full(full) if full == text), "{text:?}");
    }
    for text in ["a", "", "//h", "#f"] {
        let reference = Identifier::<&str, Unicode, Reference>::parse(text).unwrap();
        assert!(
            matches!(reference.classify(), ReferenceKind::Relative(relative) if relative == text),
            "{text:?}"
        );
    }
}

#[test]
fn kinds_are_equal_by_variant_and_text() {
    let kind = |text| Identifier::<&str, Unicode, Reference>::parse(text).unwrap().classify();
    assert_eq!(kind("x:y"), kind("x:y"));
    assert_ne!(kind("x:y"), kind("x:z"));
    assert_eq!(kind("/y"), kind("/y"));
    assert_ne!(kind("/y"), kind("x:/y"));
    // Storage and charset do not count, as they do not for the identifiers.
    let uri = Identifier::<&str, Ascii, Reference>::parse("x:y").unwrap().classify();
    assert_eq!(kind("x:y"), uri);
    // A text decides its variant, so only an unchecked identifier gives two variants one text.
    let full = ReferenceKind::Full(Identifier::<&str, Unicode, Full>::parse_unchecked("y"));
    let relative = ReferenceKind::Relative(Identifier::<&str, Unicode, Relative>::parse_unchecked("y"));
    assert_ne!(full, relative);
}

#[test]
fn as_full_borrows_only_full_references() {
    let reference = Identifier::<&str, Ascii, Reference>::parse("x:y").unwrap();
    let full = reference.as_full().unwrap();
    assert_eq!(components(&full), components(&Identifier::<&str, Ascii, Full>::parse("x:y").unwrap()));
    assert!(Identifier::<&str, Ascii, Reference>::parse("/y").unwrap().as_full().is_none());
}

#[test]
fn widening_keeps_the_layout() {
    for text in FULL_INPUTS {
        let widened = Identifier::<&str, Unicode, Reference>::from(Identifier::<&str, Unicode, Full>::parse(text).unwrap());
        assert_eq!(
            components(&widened),
            components(&Identifier::<&str, Unicode, Reference>::parse(text).unwrap()),
            "{text:?}"
        );
    }
    for text in RELATIVE_INPUTS {
        let widened = Identifier::<&str, Unicode, Reference>::from(Identifier::<&str, Unicode, Relative>::parse(text).unwrap());
        assert_eq!(
            components(&widened),
            components(&Identifier::<&str, Unicode, Reference>::parse(text).unwrap()),
            "{text:?}"
        );
    }
}
