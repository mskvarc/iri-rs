//! Conversions with `url::Url`, which fail where the WHATWG serialisation is no RFC 3986 URI.

use core::ptr;

use iri_rs::Uri;
use url::Url;

#[test]
fn url_converts_where_the_serialisation_is_a_uri() {
    let url = Url::parse("http://a/b c").unwrap();
    let uri = Uri::<&str>::try_from(&url).unwrap();
    assert_eq!(uri, "http://a/b%20c");
    assert!(ptr::eq(uri.as_str(), url.as_str()));
    let pointer = url.as_str().as_ptr();
    let owned = Uri::<String>::try_from(url).unwrap();
    assert_eq!(owned.as_str().as_ptr(), pointer);
}

#[test]
fn url_refuses_what_rfc_3986_refuses() {
    for text in [
        "http://a/b|c",
        "http://a/p?x^y{z}[w]|",
        "http://a/%zz",
        "data:text/plain,a b|c",
        "non-special:a|b",
    ] {
        let url = Url::parse(text).unwrap();
        let error = Uri::<&str>::try_from(&url).unwrap_err();
        assert_eq!(error, Uri::parse(url.as_str()).unwrap_err(), "{text:?}");
        let serialisation = url.as_str().to_owned();
        let owned = Uri::<String>::try_from(url).unwrap_err();
        assert_eq!(owned.syntax_error(), error, "{text:?}");
        assert_eq!(owned.into_input(), serialisation, "{text:?}");
    }
}

#[test]
fn url_from_an_identifier_is_documented_as_rewriting() {
    let uri = Uri::parse("HTTP://A:80/./b").unwrap();
    assert_eq!(Url::try_from(&uri).unwrap().as_str(), "http://a/b");
}
