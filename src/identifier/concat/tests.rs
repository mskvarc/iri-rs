use std::{
    borrow::ToOwned,
    cell::Cell,
    ops::Deref,
    string::{String, ToString},
};

use crate::{
    charset::Unicode,
    error::SyntaxError,
    form::{Form, Full, Reference},
    identifier::Identifier,
};

/// A storage that the crate knows nothing of, so it tests every layout over it.
struct Other(String);

impl Deref for Other {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

/// The components of an identifier, each read by its accessor.
fn components<S: Deref<Target = str>, F: Form>(identifier: &Identifier<S, Unicode, F>) -> [Option<String>; 4] {
    [
        identifier.authority().map(|authority| authority.as_str().to_owned()),
        Some(identifier.path().as_str().to_owned()),
        identifier.query().map(|query| query.as_str().to_owned()),
        identifier.fragment().map(|fragment| fragment.as_str().to_owned()),
    ]
}

/// Checks `head` over each kind of storage, joined with `suffix`, against what `parse` gives for the joined text.
fn check<F: Form>(head: &str, suffix: &str) {
    let text = [head, suffix].concat();
    let expected = Identifier::<&str, Unicode, F>::parse(&text);
    let joined = [
        Identifier::<&str, Unicode, F>::parse(head).unwrap().concat(suffix),
        Identifier::<String, Unicode, F>::parse(head.to_string()).unwrap().concat(suffix),
        Identifier::<Other, Unicode, F>::parse(Other(head.to_string())).unwrap().concat(suffix),
    ];
    for joined in joined {
        match (&joined, &expected) {
            (Ok(joined), Ok(expected)) => {
                assert_eq!(joined.as_str(), text);
                assert_eq!(components(joined), components(expected), "{head:?} and {suffix:?}");
            }
            (Err(joined), Err(expected)) => assert_eq!(SyntaxError::from(joined.clone()), *expected, "{head:?} and {suffix:?}"),
            _ => panic!("{head:?} and {suffix:?}: {joined:?}, and parse gives {expected:?}"),
        }
    }
}

/// The components of a joined text come from its layout without a test over the string types of the standard library,
/// so the layout has to fit whatever component the suffix goes on with.
#[test]
fn a_joined_text_has_the_components_that_parse_gives() {
    let heads = [
        "http://a/",
        "http://a",
        "http://a/b?q",
        "http://a/b#f",
        "http://a/b?q#f",
        "a:",
        "a:b/",
        "a:b?",
        "a:/\u{e9}",
    ];
    let ends = ["", "?q", "#f", "?\u{e9}#\u{e9}", " ", "%2"];
    let (heads_step, ends_step) = if cfg!(miri) { (2, 3) } else { (1, 1) };
    for head in heads.into_iter().step_by(heads_step) {
        for len in [0, 1, 15, 16, 17, 31, 32, 33] {
            for end in ends.into_iter().step_by(ends_step) {
                for filler in ["b", "\u{e9}"] {
                    let suffix = [&filler.repeat(len), end].concat();
                    check::<Full>(head, &suffix);
                    check::<Reference>(head, &suffix);
                }
            }
        }
    }
}

/// A suffix may give the first components of a reference another meaning, and then the whole text is scanned.
#[test]
fn a_suffix_may_change_the_components_before_it() {
    for head in ["", "a", "/", "b/c", "?", "#", "//a"] {
        for suffix in ["", ":", ":b", "/", "//b", "/b", "?q", "#f", "@b", ":80", ":x"] {
            check::<Reference>(head, suffix);
        }
    }
}

/// A storage that gives its two texts in turns.
struct Turning {
    /// The two texts.
    texts: [&'static str; 2],
    /// How many times `deref` was called.
    calls: Cell<usize>,
}

impl Deref for Turning {
    type Target = str;

    fn deref(&self) -> &str {
        self.texts[self.calls.replace(self.calls.get() + 1) % 2]
    }
}

/// The layout of the first text says nothing of the second, which the join copies. The result owns a `String`, whose
/// components are read without a test, so its layout has to be tested here.
#[test]
fn a_storage_that_changes_its_text_gives_a_layout_that_fits() {
    for texts in [
        ["http://ab/c/d", "a:\u{e9}\u{e9}"],
        ["a:\u{e9}\u{e9}", "http://ab/c/d"],
        ["http://ab/c?d", "\u{e9}"],
    ] {
        let storage = Turning { texts, calls: Cell::new(0) };
        let joined = Identifier::<Turning, Unicode, Full>::parse(storage).unwrap().concat("n\u{e9}");
        if let Ok(joined) = joined {
            assert!(joined.layout.fits_text(joined.as_str()), "{texts:?}");
        }
    }
}
