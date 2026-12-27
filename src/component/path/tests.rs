use std::vec::Vec;

use crate::{
    charset::{Ascii, Unicode},
    component::{Path, Segment},
    error::{Component, Reason, SyntaxError},
    form::Full,
    identifier::Identifier,
};

/// The segments of the path `text`, front to back.
fn segments(text: &str) -> Vec<&str> {
    Path::<Unicode>::parse(text).unwrap().segments().map(|segment| segment.as_str()).collect()
}

#[test]
fn the_default_path_is_the_empty_path() {
    assert_eq!(Path::<Unicode>::default(), Path::<Unicode>::parse("").unwrap());
    assert_eq!(Path::<Ascii>::default().as_str(), "");
    assert_eq!(Path::<Unicode>::default().segments().count(), 0);
}

#[test]
fn path_segments() {
    assert_eq!(segments("/a/b/c"), ["a", "b", "c"]);
    assert_eq!(segments("a/b/c"), ["a", "b", "c"]);
    assert_eq!(segments("/a/b/"), ["a", "b", ""]);
    assert_eq!(segments(""), Vec::<&str>::new());
    assert_eq!(segments("/"), [""]);
    let doubled = Identifier::<&str, Unicode, Full>::parse("http://h//").unwrap();
    assert_eq!(doubled.path().segments().map(|segment| segment.as_str()).collect::<Vec<_>>(), ["", ""]);
    let reversed: Vec<&str> = Path::<Unicode>::parse("/a/b/c")
        .unwrap()
        .segments()
        .rev()
        .map(|segment| segment.as_str())
        .collect();
    assert_eq!(reversed, ["c", "b", "a"]);
    let mut both = Path::<Unicode>::parse("/a/b/c").unwrap().segments();
    assert_eq!(
        (
            both.next().map(|s| s.as_str()),
            both.next_back().map(|s| s.as_str()),
            both.next().map(|s| s.as_str()),
            both.next()
        ),
        (Some("a"), Some("c"), Some("b"), None)
    );
    assert!(both.next_back().is_none());
    let absolute = |text| Path::<Unicode>::parse(text).unwrap().is_absolute();
    assert!(absolute("/x") && !absolute("x") && !absolute(""));
    assert!(Path::<Unicode>::parse("").unwrap().is_empty());
}

#[test]
fn path_parse_validates_its_class() {
    let error = |result: Result<(), SyntaxError>| result.map_err(|error| (error.reason(), error.offset()));
    assert_eq!(
        error(Path::<Unicode>::parse("/a b").map(|_| ())),
        Err((
            Reason::InvalidCharacter {
                character: ' ',
                component: Component::Path
            },
            2
        ))
    );
    assert_eq!(
        error(Path::<Ascii>::parse("/\u{e9}").map(|_| ())),
        Err((
            Reason::NotAscii {
                character: '\u{e9}',
                component: Component::Path
            },
            1
        ))
    );
    assert_eq!(
        error(Segment::<Unicode>::parse("a/b").map(|_| ())),
        Err((
            Reason::InvalidCharacter {
                character: '/',
                component: Component::Path
            },
            1
        ))
    );
    assert_eq!(
        error(Path::<Unicode>::parse("a?b").map(|_| ())),
        Err((
            Reason::InvalidCharacter {
                character: '?',
                component: Component::Path
            },
            1
        ))
    );
    assert!(Path::<Unicode>::parse("//a:b/%7E/\u{e9}").is_ok());
}
