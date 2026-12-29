use std::{panic, panic::AssertUnwindSafe, string::String, vec::Vec};

use proptest::sample;

use crate::{
    charset::{Ascii, Unicode},
    component::{Authority, Fragment, Path, Query, Scheme},
    form::{Full, Reference},
    identifier::Identifier,
    parts::Parts,
    testing::{self, generator},
};

/// An owned IRI reference of `text`.
fn reference(text: &str) -> Identifier<String, Unicode, Reference> {
    Identifier::parse(String::from(text)).unwrap()
}

/// An owned IRI of `text`.
fn full(text: &str) -> Identifier<String, Unicode, Full> {
    Identifier::parse(String::from(text)).unwrap()
}

#[test]
fn a_rootless_path_under_an_authority_gets_a_leading_slash() {
    let mut iri = full("http://a");
    iri.set_path(Path::parse("b").unwrap());
    assert_eq!(
        (iri.as_str(), iri.authority().map(|a| a.as_str()), iri.path().as_str()),
        ("http://a/b", Some("a"), "/b")
    );
    let mut with_authority = reference("foo:bar?q");
    with_authority.set_authority(Some(Authority::parse("h").unwrap()));
    assert_eq!((with_authority.as_str(), with_authority.path().as_str()), ("foo://h/bar?q", "/bar"));
    let mut emptied = reference("//h");
    emptied.set_path(Path::parse("").unwrap());
    assert_eq!(emptied, "//h");
    let mut uri = Identifier::<String, Ascii, Full>::parse(String::from("http://a")).unwrap();
    uri.set_path(Path::parse("b").unwrap());
    assert_eq!(uri, "http://a/b");
}

/// The setters of the path, the query and the fragment. The other two compose a new text.
#[test]
fn a_setter_behind_the_authority_writes_in_place() {
    let mut text = String::with_capacity(100);
    text.push_str("http://a/b?q#f");
    let pointer = text.as_ptr();
    let mut iri = Identifier::<String, Unicode, Full>::parse(text).unwrap();
    iri.set_path(Path::parse("/a/longer/path").unwrap());
    iri.set_query(Some(Query::parse("other=query").unwrap()));
    assert_eq!(iri, "http://a/a/longer/path?other=query#f");
    iri.set_query(None);
    iri.set_fragment(None);
    assert_eq!(iri, "http://a/a/longer/path");
    iri.set_query(Some(Query::parse("q").unwrap()));
    iri.set_fragment(Some(Fragment::parse("fragment").unwrap()));
    assert_eq!(iri, "http://a/a/longer/path?q#fragment");
    assert_eq!(iri.as_str().as_ptr(), pointer);
}

#[test]
fn removing_a_scheme_guards_a_first_segment_with_a_colon() {
    let mut value = reference("scheme:a:b/c");
    value.set_scheme(None);
    assert_eq!((value.as_str(), value.scheme(), value.path().as_str()), ("./a:b/c", None, "./a:b/c"));
}

#[test]
fn removing_an_authority_guards_a_path_starting_with_two_slashes() {
    let mut value = reference("//host//path");
    value.set_authority(None);
    assert_eq!(value, "/.//path");
    let mut value = full("http://host//path");
    value.set_authority(None);
    assert_eq!((value.as_str(), value.scheme().as_str()), ("http:/.//path", "http"));
}

#[test]
fn setting_an_ambiguous_path_guards_it() {
    let mut value = full("http:x");
    value.set_path(Path::parse("//foo").unwrap());
    assert_eq!((value.as_str(), value.authority()), ("http:/.//foo", None));
    let mut value = reference("x");
    value.set_path(Path::parse("a:b").unwrap());
    assert_eq!((value.as_str(), value.scheme()), ("./a:b", None));
}

#[test]
fn unambiguous_edits_gain_no_guard() {
    let mut value = full("http://host/path");
    value.set_authority(None);
    assert_eq!(value, "http:/path");
    for (text, expected) in [("scheme:/a/b", "/a/b"), ("scheme:a/b:c", "a/b:c"), ("http://host//path", "//host//path")] {
        let mut value = reference(text);
        value.set_scheme(None);
        assert_eq!(value, expected, "{text:?}");
    }
}

#[test]
fn uri_buffers_guard_the_same_way() {
    let mut value = Identifier::<String, Ascii, Reference>::parse(String::from("//host//path")).unwrap();
    value.set_authority(None);
    assert_eq!(value, "/.//path");
    let mut value = Identifier::<String, Ascii, Reference>::parse(String::from("scheme:a:b/c")).unwrap();
    value.set_scheme(None);
    assert_eq!(value, "./a:b/c");
}

#[test]
fn percent_encoded_values_survive_editing() {
    let mut value = full("scheme://user:pass@example.com:8080/path");
    value.set_authority(Some(Authority::parse("%6Eew_long_host.org").unwrap()));
    assert_eq!(value, "scheme://%6Eew_long_host.org/path");
    let mut value = full("scheme://%65xample.com:8080/path");
    value.set_authority(Some(Authority::parse("example.com").unwrap()));
    assert_eq!(value.authority().map(|a| a.as_str()), Some("example.com"));
    let mut value = full("scheme://authority/path");
    value.set_query(Some(Query::parse("%71uery").unwrap()));
    value.set_fragment(Some(Fragment::parse("%66rag").unwrap()));
    assert_eq!(value, "scheme://authority/path?%71uery#%66rag");
    value.set_fragment(None);
    assert_eq!(value, "scheme://authority/path?%71uery");
    value.set_scheme(Scheme::HTTP);
    assert_eq!(value, "http://authority/path?%71uery");
}

#[test]
fn guarded_results_resolve_to_the_intended_path() {
    let mut value = reference("//host//path");
    value.set_authority(None);
    let base = Identifier::<&str, Unicode, Full>::parse("http://example.org/a/b").unwrap();
    let resolved = value.resolve_against(&base);
    assert_eq!(
        (resolved.as_str(), resolved.authority().map(|a| a.as_str()), resolved.path().as_str()),
        ("http://example.org//path", Some("example.org"), "//path")
    );
}

proptest::proptest! {
    #![proptest_config(testing::config(50_000))]

    #[test]
    fn edits_in_place_match_compose(
        text in generator::identifiers(),
        path in sample::select(&["", "a", "/a", "//a", "a:b", "a:b/c", "/.//x", "\u{e9}/%7e", "b/c/d/e/f/g/h"][..]),
        query in sample::select(&[None, Some(""), Some("q"), Some("a=b&c=\u{e9}"), Some("long-query-value-0123456789")][..]),
        fragment in sample::select(&[None, Some(""), Some("f"), Some("frag/\u{e9}?")][..]),
    ) {
        use crate::parts::Parts;
        let Ok(original) = Identifier::<String, Unicode, Reference>::parse(text) else { return Ok(()) };
        let path = Path::parse(path).unwrap();
        let query = query.map(|query| Query::parse(query).unwrap());
        let fragment = fragment.map(|fragment| Fragment::parse(fragment).unwrap());

        let mut edited = original.clone();
        edited.set_path(path);
        let composed = Identifier::compose(Parts { path, ..original.parts() });
        proptest::prop_assert_eq!((edited.as_str(), edited.layout), (composed.as_str(), composed.layout));

        let mut edited = original.clone();
        edited.set_query(query);
        let composed = Identifier::compose(Parts { query, ..original.parts() });
        proptest::prop_assert_eq!((edited.as_str(), edited.layout), (composed.as_str(), composed.layout));

        let mut edited = original.clone();
        edited.set_fragment(fragment);
        let composed = Identifier::compose(Parts { fragment, ..original.parts() });
        proptest::prop_assert_eq!((edited.as_str(), edited.layout), (composed.as_str(), composed.layout));
        let reparsed = Identifier::<&str, Unicode, Reference>::parse(edited.as_str()).unwrap();
        proptest::prop_assert_eq!(reparsed.layout, edited.layout);
    }
}

/// The text of `len` bytes that `prefix` starts and `byte` fills, in one allocation.
fn filled(prefix: &str, byte: u8, len: usize) -> String {
    let mut bytes = Vec::with_capacity(len);
    bytes.extend_from_slice(prefix.as_bytes());
    bytes.resize(len, byte);
    String::from_utf8(bytes).unwrap()
}

/// The message of the panic that `run` raises, which must be one.
fn panic_message(run: impl FnOnce()) -> &'static str {
    let payload = panic::catch_unwind(AssertUnwindSafe(run)).unwrap_err();
    payload.downcast_ref::<&'static str>().copied().unwrap()
}

#[test]
#[ignore = "allocates about 9 GiB"]
fn a_text_past_4_gib_panics_and_leaves_the_identifier_unchanged() {
    let half = (1 << 31) + (1 << 26);
    let mut iri = Identifier::<String, Unicode, Full>::parse(filled("http://a/", b'p', half)).unwrap();
    let text = filled("", b'f', half);
    let fragment = Fragment::parse(&text).unwrap();
    let message = "an identifier longer than 4 GiB has no layout";
    assert_eq!(panic_message(|| iri.set_fragment(Some(fragment))), message);
    assert_eq!((iri.as_str().len(), iri.fragment()), (half, None));
    assert_eq!(
        panic_message(|| drop(Identifier::compose(Parts {
            fragment: Some(fragment),
            ..iri.parts()
        }))),
        message
    );
}
