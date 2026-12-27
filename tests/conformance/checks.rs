//! One test per property of [`crate::properties`]. Each runs on [`inputs::CORPUS`](crate::inputs::CORPUS), on every
//! input of [`inputs::GRAMMAR_INPUTS`](crate::inputs::GRAMMAR_INPUTS) and on the generators, and panics with the report
//! of every failure.

use crate::{
    Shape,
    known_differences::KNOWN_DIFFERENCES,
    others::{self, Crate},
    properties,
    run,
};

#[test]
fn acceptance_matches_4_1_1() {
    if let Err(report) = run::single(properties::ACCEPTANCE, properties::acceptance) {
        panic!("{report}");
    }
}

#[test]
fn components_match_4_1_1() {
    if let Err(report) = run::single(properties::COMPONENTS, properties::components) {
        panic!("{report}");
    }
}

#[test]
fn resolution_matches_4_1_1() {
    if let Err(report) = run::single(properties::RESOLUTION, properties::resolution) {
        panic!("{report}");
    }
}

#[test]
fn relativization_matches_4_1_1() {
    if let Err(report) = run::pairs(properties::RELATIVIZATION, Shape::Full, properties::relativization) {
        panic!("{report}");
    }
}

#[test]
fn normal_forms_match_4_1_1() {
    if let Err(report) = run::single(properties::NORMAL_FORMS, properties::normal_forms) {
        panic!("{report}");
    }
}

#[test]
fn equivalence_matches_4_1_1() {
    if let Err(report) = run::pairs(properties::EQUIVALENCE, Shape::Any, properties::equivalence) {
        panic!("{report}");
    }
}

#[test]
fn mapping_matches_4_1_1() {
    if let Err(report) = run::single(properties::MAPPING, properties::mapping) {
        panic!("{report}");
    }
}

#[test]
fn setters_match_4_1_1() {
    if let Err(report) = run::setters(properties::SETTERS, properties::setters) {
        panic!("{report}");
    }
}

#[test]
fn acceptance_agrees_with_rfc_crates() {
    if let Err(report) = run::single(properties::RFC_CRATES, properties::rfc_crates) {
        panic!("{report}");
    }
}

/// The other crates resolve as iri-rs 5 does, but for the one difference that [`properties::rfc_resolution`] names.
#[test]
fn resolution_agrees_with_rfc_crates_but_for_an_ambiguous_path() {
    assert_eq!(properties::rfc_resolution("http://a/b/c/d;p?q#f", "../g;x=1/../y"), Ok(()));
    assert_eq!(others::resolve(Crate::IriRs5, ".//g", "f:/a").as_deref(), Some("f:/.//g"));
    assert!(properties::rfc_resolution("f:/a", ".//g").is_err());
}

/// Each entry of the list still shows its disagreement on its own input, so the list holds no entry that a fix has made
/// stale.
#[test]
fn known_differences_hold() {
    for difference in KNOWN_DIFFERENCES {
        assert!((difference.matches)(difference.input), "{} does not match its own input", difference.name);
        for &production in difference.productions {
            for &krate in difference.accepting {
                assert_eq!(
                    others::accepts(krate, production, difference.input),
                    Some(true),
                    "{}: {krate} does not accept {:?} as {production}",
                    difference.name,
                    difference.input
                );
            }
            for &krate in difference.rejecting {
                assert_eq!(
                    others::accepts(krate, production, difference.input),
                    Some(false),
                    "{}: {krate} does not reject {:?} as {production}",
                    difference.name,
                    difference.input
                );
            }
        }
        let sides = [difference.accepting, difference.rejecting];
        assert!(
            sides.iter().any(|side| side.contains(&Crate::IriRs5)),
            "{} does not place iri-rs 5 on a side",
            difference.name
        );
    }
}
