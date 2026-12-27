#[cfg(feature = "alloc")]
use std::{borrow::Cow, string::String};
use std::{
    fmt::{Debug, Display},
    format,
};

use crate::{
    Iri,
    Uri,
    charset::{Ascii, Unicode},
    component::{Authority, Fragment, Host, IpvFuture, Path, Port, Query, RegName, Scheme, Segment, UserInfo},
};

/// Checks that `as_ref` of `value` gives `text`. It is apart from [`reads_as`], whose bounds would take over the `==`.
fn assert_as_ref(value: &impl AsRef<str>, text: &str) {
    assert_eq!(value.as_ref(), text);
}

/// Checks that `value` formats and compares as `text`, and not as `other`.
fn reads_as<'a, T>(value: &T, text: &'a str, other: &'a str)
where
    T: Display + Debug + AsRef<str> + PartialEq<str> + PartialEq<&'a str>,
    str: PartialEq<T>,
    &'a str: PartialEq<T>,
{
    assert_eq!(
        format!("{value}|{value:>20}|{value:*<20}|{value:.2}"),
        format!("{text}|{text:>20}|{text:*<20}|{text:.2}")
    );
    assert_eq!(format!("{value:?}"), format!("{text:?}"));
    assert_as_ref(value, text);
    assert_eq!([*value == *text, *value == text, *text == *value, text == *value], [true; 4], "{text:?}");
    assert_eq!(
        [*value == *other, *value == other, *other == *value, other == *value],
        [false; 4],
        "{text:?} and {other:?}"
    );
}

#[test]
fn every_text_type_formats_and_compares_as_its_text() {
    reads_as(&Iri::parse("http://a/b").unwrap(), "http://a/b", "http://A/b");
    reads_as(&Scheme::HTTP, "http", "https");
    reads_as(&Authority::<Unicode>::parse("u@h:1").unwrap(), "u@h:1", "u@H:1");
    reads_as(&UserInfo::<Unicode>::parse("u:p").unwrap(), "u:p", "u:P");
    reads_as(&Host::<Unicode>::parse("[::1]").unwrap(), "[::1]", "::1");
    reads_as(&RegName::<Unicode>::parse("a.b").unwrap(), "a.b", "A.b");
    reads_as(&IpvFuture::parse("v1.x").unwrap(), "v1.x", "V1.x");
    reads_as(&Port::parse("080").unwrap(), "080", "80");
    reads_as(&Path::<Unicode>::parse("/a/b").unwrap(), "/a/b", "/a/B");
    reads_as(&Segment::<Unicode>::parse("a").unwrap(), "a", "A");
    reads_as(&Query::<Unicode>::parse("a=1").unwrap(), "a=1", "a=2");
    reads_as(&Fragment::<Unicode>::parse("f").unwrap(), "f", "F");
}

#[test]
fn a_scheme_compares_with_a_string_without_regard_to_case() {
    assert_eq!(Scheme::parse("HTTP").unwrap(), "http");
    assert_eq!("Http", Scheme::HTTP);
}

#[cfg(feature = "alloc")]
#[test]
fn components_compare_with_owned_strings() {
    let path = Path::<Unicode>::parse("/a").unwrap();
    let owned = String::from("/a");
    assert_eq!([path == owned, owned == path], [true; 2]);
    let cow = Cow::Borrowed("/a");
    assert_eq!([path == cow, cow == path], [true; 2]);
}

#[test]
fn components_compare_across_charsets() {
    let (iri, uri) = (Iri::parse("http://u@h/a?q#f").unwrap(), Uri::parse("http://u@h/a?q#f").unwrap());
    let (iri_authority, uri_authority) = (iri.authority().unwrap(), uri.authority().unwrap());
    assert_eq!(iri_authority, uri_authority);
    assert_eq!(iri_authority.user_info().unwrap(), uri_authority.user_info().unwrap());
    assert_eq!(uri_authority.host(), iri_authority.host());
    assert_eq!(iri.path(), uri.path());
    assert_eq!(uri.query().unwrap(), iri.query().unwrap());
    assert_eq!(iri.fragment().unwrap(), uri.fragment().unwrap());
    assert!(RegName::<Ascii>::parse("a").unwrap() < RegName::<Unicode>::parse("b").unwrap());
    assert!(Segment::<Unicode>::parse("b").unwrap() > Segment::<Ascii>::parse("a").unwrap());
}
