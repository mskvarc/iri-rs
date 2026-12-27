#[cfg(feature = "alloc")]
use std::string::String;

use crate::{
    charset::Unicode,
    form::{Reference, Relative},
    identifier::Identifier,
    parts::Parts,
};
#[cfg(feature = "alloc")]
use crate::{
    charset::{Ascii, Charset},
    component::{Authority, Path, Scheme},
    form::{Form, Full},
    testing::{
        self,
        corpus::{CORPUS, FULL_INPUTS, RELATIVE_INPUTS},
        generator,
    },
};

#[test]
fn parts_borrow_every_component() {
    let identifier = Identifier::<&str, Unicode, Reference>::parse("s://u@h:1/p?q#f").unwrap();
    let parts = identifier.parts();
    assert_eq!(parts.scheme.map(|scheme| scheme.as_str()), Some("s"));
    assert_eq!(parts.authority.map(|authority| authority.as_str()), Some("u@h:1"));
    assert_eq!(
        (
            parts.path.as_str(),
            parts.query.map(|query| query.as_str()),
            parts.fragment.map(|fragment| fragment.as_str())
        ),
        ("/p", Some("q"), Some("f"))
    );
    assert_eq!(parts, identifier.into_parts());
    let relative: Parts<'_, Unicode, Relative> = Parts::default();
    assert_eq!(
        (relative.authority, relative.path.as_str(), relative.query, relative.fragment),
        (None, "", None, None)
    );
}

#[cfg(feature = "alloc")]
#[test]
fn compose_applies_the_path_guards() {
    let full = Identifier::<String, Unicode, Full>::compose(Parts {
        scheme: Scheme::HTTP,
        authority: Some(Authority::parse("a").unwrap()),
        path: Path::parse("b").unwrap(),
        query: None,
        fragment: None,
    });
    assert_eq!(full, "http://a/b");
    assert_eq!(full.path().as_str(), "/b");
    let relative = Identifier::<String, Unicode, Relative>::compose(Parts {
        path: Path::parse("a:b").unwrap(),
        ..Parts::default()
    });
    assert_eq!(relative, "./a:b");
    let rootless = Identifier::<String, Unicode, Full>::compose(Parts {
        scheme: Scheme::parse("x").unwrap(),
        authority: None,
        path: Path::parse("//p").unwrap(),
        query: None,
        fragment: None,
    });
    assert_eq!(rootless, "x:/.//p");
    assert!(rootless.authority().is_none());
    let reference = Identifier::<String, Unicode, Reference>::compose(Parts {
        authority: Some(Authority::parse("h").unwrap()),
        ..Parts::default()
    });
    assert_eq!(reference, "//h");
}

/// Checks `compose(x.parts()) == x`, with the same components, for `text` as `C` and `F` where it parses.
#[cfg(feature = "alloc")]
fn round_trip<C: Charset, F: Form>(text: &str) {
    let Ok(identifier) = Identifier::<&str, C, F>::parse(text) else { return };
    let composed = Identifier::<String, C, F>::compose(identifier.parts());
    assert_eq!(composed, identifier, "{text:?}");
    assert_eq!(testing::components(&composed), testing::components(&identifier), "{text:?}");
}

/// [`round_trip`] for every production.
#[cfg(feature = "alloc")]
fn round_trip_every_production(text: &str) {
    round_trip::<Unicode, Full>(text);
    round_trip::<Unicode, Reference>(text);
    round_trip::<Unicode, Relative>(text);
    round_trip::<Ascii, Full>(text);
    round_trip::<Ascii, Reference>(text);
    round_trip::<Ascii, Relative>(text);
}

#[cfg(feature = "alloc")]
#[test]
fn compose_inverts_parts() {
    for text in CORPUS.iter().chain(FULL_INPUTS).chain(RELATIVE_INPUTS) {
        round_trip_every_production(text);
    }
}

#[cfg(feature = "alloc")]
proptest::proptest! {
    #![proptest_config(testing::config(2000))]

    #[test]
    fn compose_inverts_parts_on_generated_identifiers(text in generator::identifiers()) {
        round_trip_every_production(&text);
    }
}
