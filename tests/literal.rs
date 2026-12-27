//! The literal macros check their text at compile time and give constants over `&'static str`.

use iri_rs::{
    Iri,
    IriRef,
    RelativeIri,
    RelativeUri,
    Uri,
    UriRef,
    charset::Unicode,
    component::{Path, Scheme},
    iri,
    iri_ref,
    relative_iri,
    relative_uri,
    uri,
    uri_ref,
};

/// A literal declared as a constant.
const HOME: Iri<&'static str> = iri!("https://www.rust-lang.org/");

/// A named constant used as a literal.
const BASE: &str = "http://x/";

/// A named constant that bears the name a careless macro would give its own constant.
const LITERAL: &str = "http://y/";

#[test]
fn constants_have_their_components() {
    assert_eq!(HOME.scheme(), Scheme::HTTPS);
    assert_eq!(HOME.authority().map(|authority| authority.as_str()), Some("www.rust-lang.org"));
    assert_eq!(HOME.path().as_str(), "/");
}

#[test]
fn every_macro_gives_its_production() {
    let reference: IriRef<&str> = iri_ref!("../a");
    assert_eq!(reference.path().as_str(), "../a");
    let relative: RelativeIri<&str> = relative_iri!("a?b");
    assert_eq!(relative.query().map(|query| query.as_str()), Some("b"));
    let full: Uri<&str> = uri!("https://example.com/foo");
    assert_eq!(full.path().as_str(), "/foo");
    let uri_reference: UriRef<&str> = uri_ref!("#f");
    assert_eq!(uri_reference.fragment().map(|fragment| fragment.as_str()), Some("f"));
    let relative_uri: RelativeUri<&str> = relative_uri!("//h");
    assert_eq!(relative_uri.authority().map(|authority| authority.as_str()), Some("h"));
}

#[test]
fn constant_expressions_are_accepted() {
    assert_eq!(iri!(concat!("https://a/", "b")), "https://a/b");
    assert_eq!(iri!(BASE), "http://x/");
    assert_eq!(iri!(LITERAL), "http://y/");
    let x = iri!("http://a");
    assert_eq!(x, "http://a");
}

#[cfg(feature = "alloc")]
#[test]
fn the_default_storage_behaves_as_d23_says() {
    let borrowed: Iri<&str> = Iri::parse("http://a").unwrap();
    let owned: Iri = Iri::parse(String::from("http://a")).unwrap();
    assert_eq!(borrowed, owned);
    let into: Iri = iri!("http://a").into();
    let into_owned: Iri = iri!("http://a").into_owned();
    assert_eq!(into, into_owned);
}

#[test]
fn macros_agree_with_parse() {
    assert_eq!(iri!("http://u@h:1/p?q#f").parts(), Iri::<&str>::parse("http://u@h:1/p?q#f").unwrap().parts());
    assert_eq!(iri_ref!("a/b?c#d").parts(), IriRef::<&str>::parse("a/b?c#d").unwrap().parts());
    assert_eq!(relative_iri!("//h/p").parts(), RelativeIri::<&str>::parse("//h/p").unwrap().parts());
    assert_eq!(uri!("urn:example:a").parts(), Uri::<&str>::parse("urn:example:a").unwrap().parts());
    assert_eq!(uri_ref!("?q").parts(), UriRef::<&str>::parse("?q").unwrap().parts());
    assert_eq!(relative_uri!("../x").parts(), RelativeUri::<&str>::parse("../x").unwrap().parts());
}

#[test]
fn into_parts_outlives_the_identifier() {
    /// The path of `text`, which lives as long as the text rather than the identifier.
    fn path_of(text: &str) -> Path<'_, Unicode> {
        Iri::<&str>::parse(text).unwrap().into_parts().path
    }
    assert_eq!(path_of("http://a/b").as_str(), "/b");
}
