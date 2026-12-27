//! Conversions with `http::Uri`, which splits a text by the forms of a request target and not as RFC 3986 does, and
//! accepts characters RFC 3986 refuses.

use std::error::Error;

use http::uri::{Authority, Scheme};
use iri_rs::{
    UriRef,
    component::Path,
    error::{Component, HttpUriError, Reason},
};
use proptest::{collection::vec, option, prelude::any, prop_assert, prop_assert_eq, proptest, sample::select};

/// The `http::Uri` of the reference `text`.
fn to_http(text: &str) -> Result<http::Uri, HttpUriError> {
    http::Uri::try_from(&UriRef::parse(text).unwrap())
}

/// The components of an `http::Uri`: scheme, authority, path and query.
fn components(uri: &http::Uri) -> (Option<&str>, Option<&str>, &str, Option<&str>) {
    (uri.scheme_str(), uri.authority().map(Authority::as_str), uri.path(), uri.query())
}

#[test]
fn http_uri_converts_both_ways() {
    for text in ["/p?q", "http://a/b?c", "/", "/?", "*", "https://u@[::1]:8/%41?a=b", "foo://h/x"] {
        let uri: http::Uri = text.parse().unwrap();
        let reference = UriRef::try_from(&uri).unwrap();
        assert_eq!(reference, text);
        assert_eq!(components(&to_http(text).unwrap()), components(&uri), "{text:?}");
    }
}

/// The authority form of a `CONNECT` request (RFC 9112 section 3.2.3) stays an authority in both directions.
#[test]
fn authority_form_converts_both_ways() {
    for text in ["example.com:443", "localhost:8080", "example.com", "127.0.0.1:80", "[::1]:80", "u@h:1"] {
        let uri: http::Uri = text.parse().unwrap();
        let reference = UriRef::try_from(&uri).unwrap();
        assert_eq!(reference.scheme(), None, "{text:?}");
        assert_eq!(reference.authority().unwrap(), text);
        assert!(reference.path().is_empty(), "{text:?}");
        let back = http::Uri::try_from(&reference).unwrap();
        assert_eq!((back.authority(), back.path_and_query()), (uri.authority(), None), "{text:?}");
    }
    // The asterisk form is the path `*`, and a host of that name is an authority.
    assert_eq!(components(&to_http("*").unwrap()), (None, None, "*", None));
    assert_eq!(components(&to_http("//*").unwrap()), (None, Some("*"), "", None));
}

/// http reads `//evil.example/steal` as a path. Taken for a network-path reference, it would resolve to another host.
#[test]
fn a_path_never_becomes_an_authority() {
    let uri: http::Uri = "//evil.example/steal?q".parse().unwrap();
    assert_eq!(components(&uri), (None, None, "//evil.example/steal", Some("q")));
    let reference = UriRef::try_from(&uri).unwrap();
    assert_eq!(reference, "/.//evil.example/steal?q");
    assert_eq!(reference.authority(), None);
    let base = iri_rs::uri!("https://good.example/app/");
    assert_eq!(reference.resolve_against(&base), "https://good.example//evil.example/steal?q");
    let rooted: http::Uri = "http://a//b".parse().unwrap();
    assert_eq!(UriRef::try_from(&rooted).unwrap(), "http://a//b");
}

#[test]
fn a_component_that_rfc_3986_refuses_is_named() {
    let invalid = |character, component| Reason::InvalidCharacter { character, component };
    for (text, reason, offset) in [
        ("http://a/b|c", invalid('|', Component::Path), 2),
        ("/a?b={", invalid('{', Component::Query), 2),
        ("http://a:b/", invalid('b', Component::Port), 2),
        ("http://a/%zz", Reason::InvalidPercentEncoding { component: Component::Path }, 1),
    ] {
        let uri: http::Uri = text.parse().unwrap();
        let error = UriRef::try_from(&uri).unwrap_err();
        assert_eq!((error.reason(), error.offset()), (reason, offset), "{text:?}");
    }
}

#[test]
fn http_uri_changes_what_its_docs_name() {
    for (text, expected) in [
        ("http://a/b#f", (Some("http"), Some("a"), "/b", None)),
        ("http://a", (Some("http"), Some("a"), "/", None)),
        ("http://a?q", (Some("http"), Some("a"), "/", Some("q"))),
        ("http://a#f", (Some("http"), Some("a"), "/", None)),
        ("/b#f", (None, None, "/b", None)),
    ] {
        assert_eq!(components(&to_http(text).unwrap()), expected, "{text:?}");
    }
    let shouted = to_http("HTTPS://a/x").unwrap();
    assert_eq!(shouted.scheme(), Some(&Scheme::HTTPS));
}

/// Each of these has a scheme, an authority or a path that http would read as another component, or no form at all.
#[test]
fn what_http_has_no_form_for_is_refused() {
    for text in [
        "tel:+1",
        "localhost:8080",
        "urn:example:a",
        "http:/a",
        "file:///etc/hosts",
        "//a/b",
        "//a?q",
        "a",
        "a/b",
        "../a",
        "./x:y",
    ] {
        let error = to_http(text).unwrap_err();
        assert_eq!(error.to_string(), "http refuses the identifier", "{text:?}");
        assert!(error.source().is_some(), "{text:?}");
    }
    for text in ["", "?q", "#f", "?q#f"] {
        let error = to_http(text).unwrap_err();
        assert_eq!(
            error.to_string(),
            "http has no form for a reference with an empty path and no authority",
            "{text:?}"
        );
        assert!(error.source().is_none(), "{text:?}");
    }
}

proptest! {
    /// Where the conversion succeeds, http holds the same components, and the way back gives the reference, but for the
    /// changes its docs name.
    #[test]
    fn a_converted_reference_keeps_its_components(
        scheme in option::of(select(&["http", "HTTPS", "foo", "tel"][..])),
        authority in option::of(select(&["", "a", "a:80", "u:p@h:1", "[::1]", "*", "%41"][..])),
        rooted in any::<bool>(),
        segments in vec(select(&["", "a", ".", "..", "x:y", "*", "%41", "@", "8080"][..]), 0..4),
        query in option::of(select(&["", "q", "a=b&c", "/?"][..])),
        fragment in option::of(select(&["", "f"][..])),
    ) {
        let scheme = scheme.map_or(String::new(), |scheme| format!("{scheme}:"));
        let path = format!("{}{}", if rooted || authority.is_some() && !segments.is_empty() { "/" } else { "" }, segments.join("/"));
        let authority = authority.map_or(String::new(), |authority| format!("//{authority}"));
        let query = query.map_or(String::new(), |query| format!("?{query}"));
        let fragment = fragment.map_or(String::new(), |fragment| format!("#{fragment}"));
        let Ok(reference) = UriRef::<String>::parse(format!("{scheme}{authority}{path}{query}{fragment}")) else { return Ok(()) };
        let Ok(uri) = http::Uri::try_from(&reference) else { return Ok(()) };
        let path = match reference.path().as_str() {
            "" if reference.scheme().is_some() => "/",
            path => path,
        };
        prop_assert_eq!(uri.scheme_str().map(str::to_owned), reference.scheme().map(|scheme| scheme.as_str().to_ascii_lowercase()));
        prop_assert_eq!(uri.authority().map(Authority::as_str), reference.authority().map(|authority| authority.as_str()));
        prop_assert_eq!((uri.path(), uri.query()), (path, reference.query().map(|query| query.as_str())));
        let back = UriRef::try_from(&uri).unwrap();
        let mut expected = reference.clone();
        expected.set_fragment(None);
        if path == "/" {
            expected.set_path(Path::parse("/").unwrap());
        }
        let base = iri_rs::uri!("x://y/z");
        prop_assert!(back.resolve_against(&base).equivalent(&expected.resolve_against(&base)), "{} and {}", back, expected);
    }
}
