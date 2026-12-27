use crate::{
    charset::{Ascii, Unicode},
    component::{Fragment, Path, Query},
    error::{Component, Reason, SyntaxError},
    form::Full,
    identifier::Identifier,
};

#[test]
fn query_and_fragment_presence() {
    let parse = |text| Identifier::<&str, Unicode, Full>::parse(text).unwrap();
    assert_eq!(parse("http://a?").query().map(|query| query.as_str()), Some(""));
    assert_eq!(parse("http://a").query(), None);
    assert_eq!(parse("http://a#").fragment().map(|fragment| fragment.as_str()), Some(""));
    assert_eq!(parse("http://a").fragment(), None);
}

#[test]
fn component_parse_validates_its_own_class() {
    let error = |result: Result<(), SyntaxError>| result.map_err(|error| (error.reason(), error.offset()));
    assert!(Query::<Unicode>::parse("\u{E000}").is_ok());
    assert_eq!(
        error(Fragment::<Unicode>::parse("\u{E000}").map(|_| ())),
        Err((
            Reason::InvalidCharacter {
                character: '\u{E000}',
                component: Component::Fragment
            },
            0
        ))
    );
    assert_eq!(
        error(Query::<Unicode>::parse("a#b").map(|_| ())),
        Err((
            Reason::InvalidCharacter {
                character: '#',
                component: Component::Query
            },
            1
        ))
    );
    assert_eq!(
        error(Query::<Ascii>::parse("%zz").map(|_| ())),
        Err((Reason::InvalidPercentEncoding { component: Component::Query }, 0))
    );
    assert!(Query::<Unicode>::parse("a=b&c?/").is_ok());
}

#[test]
fn ascii_components_widen_to_unicode() {
    let uri = Identifier::<&str, Ascii, Full>::parse("http://a/p?q#f").unwrap();
    let path: Path<'_, Unicode> = uri.path().into();
    let query: Query<'_, Unicode> = uri.query().unwrap().into();
    let fragment: Fragment<'_, Unicode> = uri.fragment().unwrap().into();
    assert_eq!((path.as_str(), query.as_str(), fragment.as_str()), ("/p", "q", "f"));
}
