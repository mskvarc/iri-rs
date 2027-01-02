use core::{net::Ipv6Addr, ptr};
use std::{
    borrow::Cow,
    boxed::Box,
    collections::{BTreeSet, HashSet},
    string::String,
    sync::Arc,
    vec::Vec,
};

use proptest::{array, collection, prelude, prelude::Just, sample::select};

use crate::{
    charset::{Ascii, Unicode},
    form::{Full, Reference},
    identifier::{
        Identifier,
        normalize::{
            Normalized,
            SchemeBased,
            Steps,
            SyntaxBased,
            glance::{Glance, glance},
            pieces::{Pieces, is_plainly_normal, write_plain},
        },
    },
    testing::{self, corpus::CORPUS, generator},
};

/// What the text of `reference` holds that its normal form may change.
fn seen(reference: &Identifier<&str, Unicode, Reference>) -> Glance {
    glance(reference.as_str(), reference.parsed().layout.authority_end())
}

/// An IRI reference of `text`.
fn reference(text: &str) -> Identifier<&str, Unicode, Reference> {
    Identifier::parse(text).unwrap()
}

#[test]
fn equivalent_pairs() {
    for (a, b) in [
        ("http://a/b", "http://a/b"),
        ("HTTP://a/b", "http://a/b"),
        ("http://A.com/b", "http://a.com/b"),
        ("http://a/%7Eb", "http://a/~b"),
        ("http://a/%2f", "http://a/%2F"),
        ("http://a/b/../c", "http://a/c"),
        ("../..", "../../"),
        ("./a", "a"),
        ("a/../b", "b"),
        ("../a/..", "../"),
        ("x/./y", "x/y"),
        ("http://host/b/..//a", "http://host//a"),
        ("urn:/a:b", "urn:/./a:b"),
        ("http://UsEr%7e@a/", "http://UsEr~@a/"),
        ("http://a/b/%2E%2E/c", "http://a/c"),
        ("foo:/.", "foo:/"),
        // Authorities of different lengths that an escape or an IPv6 literal makes equivalent.
        ("http://%61/", "http://a/"),
        ("http://%61:8@h/", "http://a:8@H/"),
        ("http://[::1]:5/", "http://[0:0::1]:5/"),
        ("http://[2001:DB8::1]/", "http://[2001:db8:0:0:0:0:0:1]/"),
        ("http://u@h:7/", "http://u@H:7/"),
    ] {
        assert!(reference(a).equivalent(&reference(b)), "{a:?} and {b:?}");
        assert!(reference(b).equivalent(&reference(a)), "{b:?} and {a:?}");
    }
    for (a, b) in [
        ("http://a", "https://a"),
        ("../a", "a"),
        ("..", ""),
        ("a/../..", ""),
        ("../..", ".."),
        ("../a", "./a"),
        ("http://host//a", "http://host/a"),
        ("http://user@a/", "http://USER@a/"),
        (".?q", "?q"),
        ("foo:a/../../b", "foo:../b"),
        ("foo:a/../../b", "foo:/b"),
        ("foo:.", "foo:"),
        ("urn:a:b", "urn:./a:b"),
        ("http://a:80/", "http://a/"),
        ("/foo/bar", "/foo/bar/"),
        ("http://a/A", "http://a/a"),
        // Ports, and hosts and user infos that end in digits or hold a `:`.
        ("http://a:/", "http://a/"),
        ("http://a:8/", "http://a:08/"),
        ("http://1.2.3.4/", "http://1.2.3.4:4/"),
        ("http://u:1@h/", "http://u:1@h:/"),
        ("http://u:1@h/", "http://u:2@h/"),
        ("http://[::1]/", "http://[::1]:1/"),
        ("http://h1/", "http://h:1/"),
    ] {
        assert!(!reference(a).equivalent(&reference(b)), "{a:?} and {b:?}");
        assert!(!reference(b).equivalent(&reference(a)), "{b:?} and {a:?}");
    }
}

/// Hosts and paths of every length that the steps of 16 bytes cut in another way, with one difference at every place.
#[test]
fn a_difference_is_seen_at_every_place() {
    let step = if cfg!(miri) { 23 } else { 1 };
    let same = |a: &str, b: &str, equal: bool| {
        assert_eq!(reference(a).equivalent(&reference(b)), equal, "{a} and {b}");
        assert_eq!(reference(b).equivalent(&reference(a)), equal, "{b} and {a}");
    };
    for before in (0..40).step_by(step) {
        for after in (0..40).step_by(step) {
            let (before, after) = ("a".repeat(before), "b".repeat(after));
            let host = |middle: &str| std::format!("http://{before}{middle}{after}/p");
            same(&host("x"), &host("X"), true);
            same(&host("x"), &host("y"), false);
            same(&host("X"), &host("y"), false);
            same(&host("%7E"), &host("%7e"), true);
            same(&host("%7E"), &host("%7D"), false);
            same(&host("x"), &std::format!("HTTP://{before}x{after}/p"), true);
            let path = |middle: &str| std::format!("http://h/{before}{middle}{after}/p");
            for dots in ["/./", "/%2E/", "/%2e/", "/x/../", "/x/.%2E/"] {
                same(&path(dots), &path("/"), true);
                same(&path(dots), &path("/x/"), false);
            }
        }
    }
}

#[test]
fn syntax_based_equivalents_are_equivalent_but_not_equal() {
    for (a, b) in [
        ("HTTP://A/b", "http://a/b"),
        ("http://a/%7e", "http://a/~"),
        ("http://a/%2f", "http://a/%2F"),
        ("foo:/a/../../b", "foo:/b"),
        ("a/../../b", "../b"),
    ] {
        for (x, y) in [(a, b), (b, a)] {
            assert!(reference(x).equivalent(&reference(y)) && reference(x) != reference(y), "{x:?} and {y:?}");
        }
    }
}

#[test]
fn equivalent_crosses_forms_and_charsets() {
    let iri = Identifier::<&str, Unicode, Full>::parse("HTTP://A/b").unwrap();
    assert!(iri.equivalent(&reference("http://a/b")));
    let uri = Identifier::<&str, Ascii, Full>::parse("http://a/%7e").unwrap();
    assert!(uri.equivalent(&Identifier::<&str, Unicode, Full>::parse("http://a/~").unwrap()));
}

/// Checks `normalized()` of each input against its expected text.
fn normalizes(cases: &[(&str, &str)]) {
    for (text, expected) in cases {
        let source = reference(text);
        let normalized = source.normalized();
        assert_eq!(normalized.as_str(), *expected, "{text:?}");
        let reparsed = reference(expected);
        assert_eq!(testing::components(normalized.as_inner()), testing::components(&reparsed), "{text:?}");
    }
}

#[test]
fn normalized_takes_every_syntax_based_step() {
    normalizes(&[
        ("HTTP://Example.COM/", "http://example.com/"),
        ("http://a/%7e%2f", "http://a/~%2F"),
        ("http://a/b/./c/../d", "http://a/b/d"),
        ("http://a/?q=%7e%3d#%7Ef", "http://a/?q=~%3D#~f"),
        ("http://exa%6Dple.org/", "http://example.org/"),
        ("http://ex%41mple.org/", "http://example.org/"),
        ("http://A%c3%a9/", "http://a%C3%A9/"),
        ("http://a/%ff%c3", "http://a/%FF%C3"),
        ("http://[::A]:8080/", "http://[::a]:8080/"),
        ("tag:Example.COM,2026:Foo", "tag:Example.COM,2026:Foo"),
        ("http://a/b/%2E%2E/c", "http://a/c"),
        ("http://a/b/%2e/c", "http://a/b/c"),
        ("http://UsEr%7e%2f@a/", "http://UsEr~%2F@a/"),
    ]);
    for text in [
        "http://UsEr:PaSs@a/",
        "http://a/Path/To",
        "http://a/p?B=2&a=1",
        "http://a/p#Frag",
        "http://a/p/",
        "http://a/p",
        "http://a",
        "http://a:80/",
        "http://a:/",
        "../a",
        "",
    ] {
        normalizes(&[(text, text)]);
    }
}

#[test]
fn normalized_removes_dot_segments_by_context() {
    normalizes(&[
        (".", "./"),
        ("./", "./"),
        ("a/..", "./"),
        ("%2E", "./"),
        ("a/b/../..", "./"),
        ("./.", "./"),
        (".?q", "./?q"),
    ]);
    normalizes(&[
        ("foo:/a/../../b", "foo:/b"),
        ("foo:/../b", "foo:/b"),
        ("foo:/a/..", "foo:/"),
        ("foo:/.", "foo:/"),
        ("foo:/a/../..", "foo:/"),
        ("foo:/a/..//b", "foo:/.//b"),
        ("http://a/../g", "http://a/g"),
        ("http://a/b/../../../g", "http://a/g"),
        ("//h/../g", "//h/g"),
        ("a/../../b", "../b"),
    ]);
    normalizes(&[("http:/.//a", "http:/.//a"), ("./a:b", "./a:b"), ("x/../a:b", "./a:b")]);
}

/// A path without a root after a scheme and no authority keeps its dot segments, on both rungs and in every call that
/// gives a normal form. RFC 3986 section 6.1 rules out a false positive, such as one form for the first two.
#[test]
fn normalized_keeps_the_dot_segments_of_a_path_without_a_root() {
    for (text, expected) in [
        ("tag:x,2026:a/../b", "tag:x,2026:a/../b"),
        ("tag:y,1999:z/../b", "tag:y,1999:z/../b"),
        ("did:a:b/../c", "did:a:b/../c"),
        ("mailto:a/../b", "mailto:a/../b"),
        ("foo:a/./b", "foo:a/./b"),
        ("foo:a/../b", "foo:a/../b"),
        ("foo:a/../../b", "foo:a/../../b"),
        ("foo:../b", "foo:../b"),
        ("foo:a/..", "foo:a/.."),
        ("foo:.", "foo:."),
        ("foo:..?q#f", "foo:..?q#f"),
        ("foo:a/../..", "foo:a/../.."),
        ("foo:a/..//b", "foo:a/..//b"),
        // The other steps still apply, and an escaped dot is a dot.
        ("foo:a/%2E%2E/b", "foo:a/../b"),
        ("foo:%2e", "foo:."),
        ("FOO:A/%7e/../%2f?%7e", "foo:A/~/../%2F?~"),
        // `%2F` is no `/`, so it makes no root.
        ("foo:%2Fa/../b", "foo:%2Fa/../b"),
        // A path with a root loses them, with an authority and without one.
        ("foo:/a/../b", "foo:/b"),
        ("foo:/a/%2E%2E/b", "foo:/b"),
        ("foo://h/a/../b", "foo://h/b"),
    ] {
        normalizes(&[(text, expected)]);
        let parse = Identifier::<&str, Unicode, Full>::parse;
        let (source, normal) = (parse(text).unwrap(), parse(expected).unwrap());
        assert_eq!(source.normalized_for_scheme().as_str(), expected, "{text:?} by its scheme");
        assert_eq!(source.into_normalized_cow().as_str(), expected, "{text:?} over the text");
        assert_eq!(
            source.into_normalized_for_scheme_cow().as_str(),
            expected,
            "{text:?} over the text, by its scheme"
        );
        assert_eq!(source.into_owned().into_normalized().as_str(), expected, "{text:?} over its buffer");
        assert_eq!(
            source.into_owned().into_normalized_for_scheme().as_str(),
            expected,
            "{text:?} over its buffer, by its scheme"
        );
        assert!(source.equivalent(&normal) && normal.equivalent(&source), "{text:?} and {expected:?}");
        for again in [normal.into_normalized_cow().into_inner(), normal.into_normalized_for_scheme_cow().into_inner()] {
            assert!(
                matches!(again.into_inner(), Cow::Borrowed(lent) if ptr::eq(lent, expected)),
                "{expected:?} is normal"
            );
        }
    }
    for (a, b) in [
        ("tag:x,2026:a/../b", "tag:y,1999:z/../b"),
        ("tag:x,2026:a/../b", "tag:/b"),
        ("foo:a/./b", "foo:a/b"),
        ("foo:a/../b", "foo:b"),
        ("foo:a/../b", "foo:/b"),
        ("foo:a/%2E%2E/b", "foo:/a/%2E%2E/b"),
    ] {
        let (a, b) = (reference(a), reference(b));
        assert!(!a.equivalent(&b) && !b.equivalent(&a), "{a} and {b}");
        assert_ne!(a.normalized(), b.normalized());
    }
}

/// The DID that a `did` identifier starts with, up to the first `/` of its path, has every `~` escaped, because the
/// grammar of DID Core section 3.1 has none. It has on both rungs and in every call that gives a normal form.
#[test]
fn normalized_escapes_the_tilde_of_a_did() {
    for (text, expected) in [
        ("did:web:example.com:%7Ealice", "did:web:example.com:%7Ealice"),
        ("did:web:example.com:%7ealice", "did:web:example.com:%7Ealice"),
        ("did:web:example.com:~alice", "did:web:example.com:%7Ealice"),
        ("DID:web:example.com:~alice", "did:web:example.com:%7Ealice"),
        ("DID:web:example.com:%7Ealice", "did:web:example.com:%7Ealice"),
        ("did:ex:%7E", "did:ex:%7E"),
        ("did:ex:%7E%7e%7E", "did:ex:%7E%7E%7E"),
        // A DID holds every other `unreserved` character, so their escapes are decoded, and the rest get uppercase hex.
        ("did:ex:%41%62%31%2D%2e%5F%7e", "did:ex:Ab1-._%7E"),
        ("did:web:example.com%3a3000:user", "did:web:example.com%3A3000:user"),
        ("did:ex:%257E", "did:ex:%257E"),
        ("did:ex:\u{e9}%7e%c3%a9", "did:ex:\u{e9}%7E%C3%A9"),
        ("did:ex:~", "did:ex:%7E"),
        ("did:ex:~~%7e~", "did:ex:%7E%7E%7E%7E"),
        ("did:ex:%25~%2f", "did:ex:%25%7E%2F"),
        ("did:ex:\u{e9}~", "did:ex:\u{e9}%7E"),
        // The path, the query and the fragment of a DID URL follow RFC 3986, which allows a `~`.
        ("did:ex:a/%7e", "did:ex:a/~"),
        ("did:ex:a/~", "did:ex:a/~"),
        ("did:ex:a?~#~", "did:ex:a?~#~"),
        ("did:ex:~/~?~#~", "did:ex:%7E/~?~#~"),
        ("did:ex:%7e/%7e/%2f", "did:ex:%7E/~/%2F"),
        ("did:ex:%7E/a", "did:ex:%7E/a"),
        ("did:ex:%7E/%7E", "did:ex:%7E/~"),
        ("did:ex:%7e?%7e#%7e", "did:ex:%7E?~#~"),
        ("did:ex:%7E?q#f", "did:ex:%7E?q#f"),
        ("did:ex:a/../%7e", "did:ex:a/../~"),
        ("did:ex:~/../%7e", "did:ex:%7E/../~"),
        // `%2F` is no `/`, so the DID goes on.
        ("did:ex:a%2f%7e", "did:ex:a%2F%7E"),
        // With an authority or a root there is no DID, and neither is there under another scheme.
        ("did:/%7e", "did:/~"),
        ("did:/~", "did:/~"),
        ("did://h/%7e", "did://h/~"),
        ("did://~/~", "did://~/~"),
        ("did://%7e/", "did://~/"),
        ("dids:ex:%7e", "dids:ex:~"),
        ("di:ex:%7e", "di:ex:~"),
        ("tag:ex:%7e", "tag:ex:~"),
        ("tag:ex:~", "tag:ex:~"),
        ("./did:ex:%7e", "./did:ex:~"),
    ] {
        normalizes(&[(text, expected)]);
        let (source, normal) = (reference(text), reference(expected));
        let forms = [
            source.normalized_for_scheme().as_str(),
            source.into_normalized_cow().as_str(),
            source.into_normalized_for_scheme_cow().as_str(),
            source.into_owned().into_normalized().as_str(),
            source.into_owned().into_normalized_for_scheme().as_str(),
        ]
        .map(String::from);
        assert_eq!(forms, [expected; 5], "{text:?}");
        assert!(source.equivalent(&normal) && normal.equivalent(&source), "{text:?} and {expected:?}");
        for again in [normal.into_normalized_cow().into_inner(), normal.into_normalized_for_scheme_cow().into_inner()] {
            assert!(
                matches!(again.into_inner(), Cow::Borrowed(lent) if ptr::eq(lent, expected)),
                "{expected:?} is normal"
            );
        }
    }
    for (a, b, equal) in [
        ("did:ex:%7E", "did:ex:%7e", true),
        ("did:ex:%7E", "DID:ex:%7e", true),
        ("did:ex:%7E", "did:ex:~", true),
        ("did:ex:a%7Eb", "DID:ex:a~b", true),
        ("did:ex:%7E~", "did:ex:~%7E", true),
        ("did:ex:~", "did:ex:%257E", false),
        ("did:ex:%7E/~", "did:ex:%7e/%7e", true),
        ("did:ex:~/~", "did:ex:%7e/%7e", true),
        ("did:ex:~/../~", "did:ex:%7e/../%7e", true),
        ("did:ex:~/../~", "did:ex:%7e/~", false),
        ("did:ex:%7E?~#~", "did:ex:%7e?%7e#%7E", true),
        ("did:ex:%7E", "did:ex:%7E/", false),
        ("did:/~", "did:/%7E", true),
        ("did:/a/../~", "did:/%7E", true),
        ("did://~/", "did://%7E/", true),
    ] {
        let (left, right) = (reference(a), reference(b));
        assert_eq!(left.equivalent(&right), equal, "{a:?} and {b:?}");
        assert_eq!(right.equivalent(&left), equal, "{b:?} and {a:?}");
        assert_eq!(left.normalized() == right.normalized(), equal, "{a:?} and {b:?}: normal forms");
    }
}

/// A relative reference whose path starts with an empty segment resolves to another identifier than the one without it,
/// so the segment stays, after the `./` that keeps the path relative.
#[test]
fn normalized_keeps_an_empty_first_segment() {
    normalizes(&[
        (".//a", ".//a"),
        (".//", ".//"),
        ("a/..//b", ".//b"),
        ("%2E//a", ".//a"),
        ("x/%2e%2E//a:b?q", ".//a:b?q"),
        ("..//a", "..//a"),
        (".//../b", "b"),
        ("/.//a", "/.//a"),
    ]);
    for (a, b, equal) in [
        (".//a", "a", false),
        (".//a", "/a", false),
        (".//a", "/.//a", false),
        (".//", "./", false),
        (".//a", "b/..//a", true),
        (".//a", ".//%61", true),
        (".//../b", "b", true),
    ] {
        let (left, right) = (reference(a), reference(b));
        assert_eq!(left.equivalent(&right), equal, "{a:?} and {b:?}");
        assert_eq!(right.equivalent(&left), equal, "{b:?} and {a:?}");
        assert_eq!(left.normalized() == right.normalized(), equal, "{a:?} and {b:?}: normal forms");
    }
    let base = Identifier::<&str, Unicode, Full>::parse("http://b/x/y").unwrap();
    let normal = reference(".//a").normalized().into_owned();
    assert_eq!(normal.resolve_against(&base), "http://b/x//a");
}

/// What RFC 3987 section 5.3.2 describes beyond ASCII and this normal form leaves out.
#[test]
fn normalized_changes_no_character_beyond_ascii() {
    for text in ["http://\u{c9}.org/", "http://a/e\u{301}", "http://a/\u{e9}", "http://a/%C3%A9"] {
        normalizes(&[(text, text)]);
    }
    normalizes(&[("http://\u{c9}X.org/", "http://\u{c9}x.org/")]);
    assert!(!reference("http://a/e\u{301}").equivalent(&reference("http://a/\u{e9}")));
    assert!(!reference("http://\u{c9}.org/").equivalent(&reference("http://\u{e9}.org/")));
}

/// An escaped dot is a dot segment of the normal form and none of resolution.
#[test]
fn an_escaped_dot_is_no_dot_segment_of_resolution() {
    let iri = Identifier::<&str, Unicode, Full>::parse("http://a/b/%2E%2E/..").unwrap();
    let resolved = iri.resolve_against(&iri);
    assert_eq!(resolved, "http://a/b/");
    assert_eq!(iri.normalized().as_str(), "http://a/");
    assert!(!iri.equivalent(&resolved));
}

/// The normal form can be longer than the text: this is the example of 22 bytes that grows to 29.
#[test]
fn a_normal_form_can_grow() {
    let text = "s://[::ffff:ffff:ffff]";
    let source = reference(text);
    let normal = source.normalized_for_scheme();
    assert_eq!(normal.as_str(), "s://[::ffff:255.255.255.255]/");
    assert_eq!((text.len(), normal.as_str().len()), (22, 29));
}

#[test]
fn normalized_writes_ipv6_in_its_rfc_5952_form() {
    normalizes(&[
        ("http://[0:0:0:0:0:0:0:1]/", "http://[::1]/"),
        ("http://[2001:DB8:0:0:0:0:2:1]/", "http://[2001:db8::2:1]/"),
        ("http://[::FFFF:192.0.2.1]/", "http://[::ffff:192.0.2.1]/"),
        ("http://[::A]:8080/", "http://[::a]:8080/"),
        ("http://[V7.X:Y]/", "http://[v7.x:y]/"),
    ]);
}

#[test]
fn normalized_works_on_every_alias() {
    assert_eq!(
        Identifier::<&str, Unicode, Full>::parse("HTTP://A/./b").unwrap().normalized().as_str(),
        "http://a/b"
    );
    assert_eq!(
        Identifier::<&str, Ascii, Full>::parse("HTTP://A/%7e").unwrap().normalized().as_str(),
        "http://a/~"
    );
    assert_eq!(Identifier::<&str, Ascii, Reference>::parse("./%7E").unwrap().normalized().as_str(), "~");
    assert_eq!(reference("A/../\u{e9}").normalized().as_str(), "\u{e9}");
}

#[test]
fn normalized_for_scheme_takes_the_scheme_based_steps() {
    for (text, expected) in [
        ("HTTP://a:80", "http://a/"),
        ("http://a:80/p?q", "http://a/p?q"),
        ("https://a:443/p", "https://a/p"),
        ("http://a", "http://a/"),
        ("https://a?q", "https://a/?q"),
        ("http://a:443/", "http://a:443/"),
        ("https://a:80/", "https://a:80/"),
        ("http://a:8080", "http://a:8080/"),
        ("http://a/p/", "http://a/p/"),
        ("ftp://a:21", "ftp://a/"),
        ("ftp://a", "ftp://a/"),
        ("ws://a:80/x", "ws://a/x"),
        ("wss://a:443", "wss://a/"),
        ("http://a:080/", "http://a/"),
        ("http://a:0081/", "http://a:81/"),
        ("foo://h", "foo://h/"),
        ("http://a:0/", "http://a:0/"),
        ("http:p", "http:p"),
        ("//a:80", "//a:80"),
        ("http://a:/", "http://a/"),
        ("http://a:", "http://a/"),
        ("ftp://a:/x", "ftp://a/x"),
        ("http://u:p@a:/", "http://u:p@a/"),
        ("http://[::1]:/", "http://[::1]/"),
        ("//a:/", "//a/"),
    ] {
        let source = reference(text);
        let normalized = source.normalized_for_scheme();
        assert_eq!(normalized.as_str(), expected, "{text:?}");
        assert_eq!(
            testing::components(normalized.as_inner()),
            testing::components(&reference(expected)),
            "{text:?}"
        );
    }
}

/// The scheme `file` reads no authority, an empty one and `localhost` alike (RFC 8089 section 2), so this rung writes the
/// empty one for all three (RFC 3986 section 6.2.3), in every call that gives its form. Each row holds the text, its
/// syntax-based form, which knows no scheme, and its scheme-based form.
#[test]
fn normalized_for_scheme_writes_the_empty_authority_for_a_local_file() {
    for (text, syntax, scheme) in [
        ("file:/a", "file:/a", "file:///a"),
        ("file:///a", "file:///a", "file:///a"),
        ("file://localhost/a", "file://localhost/a", "file:///a"),
        ("file://LOCALHOST/a", "file://localhost/a", "file:///a"),
        ("FILE:/a", "file:/a", "file:///a"),
        ("FILE://LocalHost/A", "file://localhost/A", "file:///A"),
        // The other steps come first: the empty port goes, an escape is decoded, and the empty path gets its `/`.
        ("file://localhost:/a", "file://localhost:/a", "file:///a"),
        ("file://:/a", "file://:/a", "file:///a"),
        ("file://%6Cocalhost/a", "file://localhost/a", "file:///a"),
        ("file://%4COCALHOST:/%7e", "file://localhost:/~", "file:///~"),
        ("file://localhost", "file://localhost", "file:///"),
        ("file://localhost?q", "file://localhost?q", "file:///?q"),
        ("file://", "file://", "file:///"),
        ("file:/", "file:/", "file:///"),
        // The query and the fragment move with the path, and dot segments go as they do under any authority.
        ("file:/a?q#f", "file:/a?q#f", "file:///a?q#f"),
        ("file://localhost/a?q#f", "file://localhost/a?q#f", "file:///a?q#f"),
        ("file:/a/../%7e?%7e#%7e", "file:/~?~#~", "file:///~?~#~"),
        ("file://localhost/a/../b?q#f", "file://localhost/b?q#f", "file:///b?q#f"),
        ("file:/..", "file:/", "file:///"),
        // A path that starts with `//` needs no guard under an authority.
        ("file:/.//a", "file:/.//a", "file:////a"),
        ("file:/a/..//b", "file:/.//b", "file:////b"),
        ("file://localhost//a", "file://localhost//a", "file:////a"),
        // Any other host stays, and so does `localhost` with a port or with user info, even an empty one.
        ("file://host/a", "file://host/a", "file://host/a"),
        ("file://localhost:80/a", "file://localhost:80/a", "file://localhost:80/a"),
        ("file://localhost:0/a", "file://localhost:0/a", "file://localhost:0/a"),
        ("file://user@localhost/a", "file://user@localhost/a", "file://user@localhost/a"),
        ("file://@localhost/a", "file://@localhost/a", "file://@localhost/a"),
        ("file://@/a", "file://@/a", "file://@/a"),
        ("file://localhost./a", "file://localhost./a", "file://localhost./a"),
        ("file://localhosts/a", "file://localhosts/a", "file://localhosts/a"),
        ("file://127.0.0.1/a", "file://127.0.0.1/a", "file://127.0.0.1/a"),
        ("file://[::1]/a", "file://[::1]/a", "file://[::1]/a"),
        // The path of a `file` URI starts with `/`, and `%2F` is no `/`.
        ("file:a", "file:a", "file:a"),
        ("file:a/../b", "file:a/../b", "file:a/../b"),
        ("file:%2Fa", "file:%2Fa", "file:%2Fa"),
        ("file:", "file:", "file:"),
        ("file:?q", "file:?q", "file:?q"),
        // The rule is that of one scheme, so a reference without a scheme and any other scheme keep what they have.
        ("//localhost/a", "//localhost/a", "//localhost/a"),
        ("/a", "/a", "/a"),
        ("files:/a", "files:/a", "files:/a"),
        ("foo:/a", "foo:/a", "foo:/a"),
        ("foo://localhost/a", "foo://localhost/a", "foo://localhost/a"),
        ("http://localhost/a", "http://localhost/a", "http://localhost/a"),
    ] {
        normalizes(&[(text, syntax)]);
        let (source, expected) = (reference(text), reference(scheme));
        let borrowed = source.normalized_for_scheme();
        assert_eq!(borrowed.as_str(), scheme, "{text:?}");
        assert_eq!(testing::components(borrowed.as_inner()), testing::components(&expected), "{text:?}");
        let lent = source.into_normalized_for_scheme_cow();
        assert_eq!(lent.as_str(), scheme, "{text:?} over the text");
        assert_eq!(testing::components(lent.as_inner()), testing::components(&expected), "{text:?} over the text");
        let owned = source.into_owned().into_normalized_for_scheme();
        assert_eq!(owned.as_str(), scheme, "{text:?} over its buffer");
        assert_eq!(
            testing::components(owned.as_inner()),
            testing::components(&expected),
            "{text:?} over its buffer"
        );
        assert_eq!(source.equivalent(&expected), syntax == scheme, "{text:?} and {scheme:?}");
        assert!(
            matches!(expected.into_normalized_for_scheme_cow().into_inner().into_inner(), Cow::Borrowed(lent) if ptr::eq(lent, scheme)),
            "{scheme:?} is normal"
        );
    }
}

/// The CORPUS, every seventh entry of it under Miri.
fn corpus() -> impl Iterator<Item = &'static &'static str> {
    CORPUS.iter().step_by(if cfg!(miri) { 7 } else { 1 })
}

#[test]
fn equivalent_agrees_with_normalized() {
    for a in corpus() {
        let a = reference(a);
        assert!(a.equivalent(a.normalized().as_inner()), "{a} and its normal form");
        assert_eq!(a.normalized().as_inner().normalized(), a.normalized(), "{a}: normalising is idempotent");
        for b in corpus() {
            let b = reference(b);
            assert_eq!(a.equivalent(&b), a.normalized() == b.normalized(), "{a} and {b}");
        }
    }
}

proptest::proptest! {
    #![proptest_config(testing::config(20_000))]

    #[test]
    fn an_iri_is_equivalent_to_its_resolution(
        head in select(&["foo:", "http://h", "foo://"][..]),
        segments in collection::vec(select(&["", "a", "b", ".", "..", "%2E", "%2e%2E", "a:b"][..]), 0..=5),
    ) {
        let mut text = String::from(head);
        for segment in &segments {
            text.push('/');
            text.push_str(segment);
        }
        let Ok(iri) = Identifier::<&str, Unicode, Full>::parse(&text) else { return Ok(()) };
        let base = Identifier::<&str, Unicode, Full>::parse("http://x/y").unwrap();
        let resolved = iri.resolve_against(&base);
        if !text.contains('%') {
            proptest::prop_assert!(iri.equivalent(&resolved), "{} and {}", iri, resolved);
        }
        let normal = iri.normalized();
        let again = normal.as_inner().resolve_against(&base);
        proptest::prop_assert_eq!(again.as_str(), normal.as_str());
    }

    /// Nothing but the escapes changes in a path without a root after a scheme.
    #[test]
    fn a_path_without_a_root_changes_in_its_escapes_alone(
        first in select(&["a", "b", ".", "..", "%2E", "%2e%2E", "a:b"][..]),
        segments in collection::vec(select(&["", "a", "b", ".", "..", "%2E", "%2e%2E", "a:b"][..]), 0..=5),
    ) {
        let text = ["foo:", first].into_iter().chain(segments.into_iter().flat_map(|segment| ["/", segment])).collect::<String>();
        let expected = text.replace("%2E", ".").replace("%2e", ".");
        let parse = Identifier::<&str, Unicode, Full>::parse;
        let (iri, normal) = (parse(&text).unwrap(), parse(&expected).unwrap());
        proptest::prop_assert!(iri.equivalent(&normal), "{} and {}", iri, normal);
        for form in [iri.normalized().into_inner(), iri.normalized_for_scheme().into_inner()] {
            proptest::prop_assert_eq!(form.as_str(), expected.as_str(), "{}", iri);
        }
        proptest::prop_assert!(matches!(normal.normalized().into_inner().into_inner(), Cow::Borrowed(_)), "{}", normal);
    }
}

/// A reference and its normal form resolve to equivalent identifiers. An escaped dot is the exception where the result
/// has a path without a root: the normal form of the reference takes it for a dot segment, which resolution then
/// removes, and the result of the reference as written keeps it.
#[test]
fn normalizing_a_reference_keeps_its_resolution() {
    let references = [
        "",
        ".",
        "./",
        "..",
        "../",
        "a/..",
        "a/../..",
        "./a",
        "../a",
        "?q",
        ".?q",
        "#f",
        ".#f",
        "%2E",
        "%2E%2E/a",
        "a/./b/../c",
        "//h/.",
        "//h",
        "/.",
        "/a/..",
        ".//a",
        ".//",
        "a/..//b",
        ".//../b",
        "..//a",
        "/.//a",
    ];
    for base in ["http://a/b/c", "http://a/b/c/", "http://a", "foo:/a/b", "foo:a/b"] {
        let base = Identifier::<&str, Unicode, Full>::parse(base).unwrap();
        for text in references {
            let original = reference(text).resolve_against(&base);
            let normal = reference(text).normalized().as_inner().resolve_against(&base);
            let kept = base == "foo:a/b" && text.contains("%2E");
            assert_eq!(original.equivalent(&normal), !kept, "{text:?} against {base}: {original} and {normal}");
        }
    }
}

#[test]
fn normalized_values_key_by_equivalence() {
    let keys: HashSet<Normalized<Identifier<String, Unicode, Full>>> = ["HTTP://A/%7e", "http://a/~", "http://a/./~"]
        .into_iter()
        .map(|text| Identifier::<&str, Unicode, Full>::parse(text).unwrap().normalized().into_owned())
        .collect();
    assert_eq!(keys.len(), 1);
}

/// The order and the hash of normal forms are those of their texts, so both maps keep a key for each class of
/// equivalent identifiers and no more.
#[test]
fn normalized_values_order_by_their_normal_text() {
    let key = |text| Identifier::<&str, Unicode, Full>::parse(text).unwrap().normalized().into_owned();
    let texts = ["http://b/", "HTTP://A/%7e", "http://a/./~", "http://a/B", "http://a/~", "HTTP://B"];
    let ordered: BTreeSet<Normalized<Identifier<String, Unicode, Full>>> = texts.into_iter().map(key).collect();
    let ordered: Vec<&str> = ordered.iter().map(|normal| normal.as_str()).collect();
    assert_eq!(ordered, ["http://a/B", "http://a/~", "http://b", "http://b/"]);
    let hashed: HashSet<Normalized<Identifier<String, Unicode, Full>>> = texts.into_iter().map(key).collect();
    assert_eq!(hashed.len(), 4);
}

#[test]
fn a_borrowed_normal_form_keeps_its_type_and_its_text() {
    let normal = Identifier::<&str, Unicode, Full>::parse("HTTP://A:80")
        .unwrap()
        .normalized_for_scheme()
        .into_owned();
    let borrowed: Normalized<Identifier<&str, Unicode, Full>, SchemeBased> = normal.as_borrowed();
    assert!(ptr::eq(borrowed.as_str(), normal.as_str()));
    assert_eq!(borrowed, normal);
    assert_eq!(testing::components(&borrowed), testing::components(&normal));
    let copy = borrowed;
    assert_eq!(copy.into_owned(), normal);
}

#[test]
fn a_normal_form_keeps_its_type_in_another_storage() {
    let normal = Identifier::<&str, Unicode, Full>::parse("HTTP://A:80")
        .unwrap()
        .normalized_for_scheme()
        .into_owned();
    // A borrowed form is `Copy`, so without a method of its own this call would reach the one of the identifier.
    let shared: Normalized<Identifier<Arc<str>, Unicode, Full>, SchemeBased> = normal.as_borrowed().into_storage();
    assert_eq!(shared, normal);
    assert_eq!(testing::components(&shared), testing::components(&normal));
    assert!(ptr::eq(shared.clone().as_str(), shared.as_str()));
    let boxed: Normalized<Identifier<Box<str>, Unicode, Full>, SchemeBased> = normal.into_storage();
    assert_eq!(boxed, shared);
}

#[test]
fn normalized_borrows_an_already_normal_identifier() {
    let text = "http://a/b";
    let normal = Identifier::<&str, Unicode, Full>::parse(text).unwrap();
    assert!(matches!(normal.normalized().into_inner().into_inner(), Cow::Borrowed(borrowed) if ptr::eq(borrowed, text)));
    assert!(
        matches!(Identifier::<&str, Unicode, Full>::parse("HTTP://a/b").unwrap().normalized().into_inner().into_inner(), Cow::Owned(owned) if owned == "http://a/b")
    );
    assert!(matches!(normal.normalized_for_scheme().into_inner().into_inner(), Cow::Borrowed(_)));
    for text in ["../a", "./", "./a:b", ".//a", "http:/.//a", "foo:a/../b", "foo:."] {
        assert!(matches!(reference(text).normalized().into_inner().into_inner(), Cow::Borrowed(_)), "{text:?}");
    }
    assert!(
        matches!(Identifier::<&str, Unicode, Full>::parse("http://a:80/b").unwrap().normalized_for_scheme().into_inner().into_inner(), Cow::Owned(owned) if owned == "http://a/b")
    );
}

#[test]
fn into_normalized_reuses_the_buffer() {
    let buffer = String::from("http://a/b");
    let pointer = buffer.as_ptr();
    let normal = Identifier::<String, Unicode, Full>::parse(buffer).unwrap().into_normalized();
    let buffer = normal.into_inner().into_inner();
    assert_eq!(buffer.as_ptr(), pointer);
    let changed = Identifier::<String, Unicode, Full>::parse(String::from("HTTP://a/b"))
        .unwrap()
        .into_normalized();
    assert_eq!(changed.as_str(), "http://a/b");
    let scheme = Identifier::<String, Unicode, Full>::parse(String::from("http://a:80"))
        .unwrap()
        .into_normalized_for_scheme();
    assert_eq!(scheme.as_str(), "http://a/");
}

#[test]
fn a_borrowed_text_outlives_its_identifier() {
    let text = String::from("http://a/b");
    let normal = |text| {
        Identifier::<&str, Unicode, Full>::parse(text)
            .unwrap()
            .into_normalized_cow()
            .into_inner()
            .into_inner()
    };
    let lent: Cow<'_, str> = normal(text.as_str());
    assert!(matches!(lent, Cow::Borrowed(lent) if ptr::eq(lent, text.as_str())));
    assert_eq!(normal("HTTP://A/%7eb"), "http://a/~b");
    let scheme = Identifier::<&str, Unicode, Full>::parse("http://a:80")
        .unwrap()
        .into_normalized_for_scheme_cow();
    assert_eq!(scheme.as_str(), "http://a/");
}

#[test]
fn normalized_equality_is_equivalence() {
    for a in corpus() {
        for b in corpus() {
            let (a, b) = (reference(a), reference(b));
            assert_eq!(a.normalized() == b.normalized(), a.equivalent(&b), "{a} and {b}");
        }
    }
}

#[test]
fn scheme_based_is_its_own_rung() {
    let (a, b) = (
        Identifier::<&str, Unicode, Full>::parse("http://a:80").unwrap(),
        Identifier::<&str, Unicode, Full>::parse("http://a/").unwrap(),
    );
    assert_eq!(a.normalized_for_scheme(), b.normalized_for_scheme());
    assert_ne!(a.normalized(), b.normalized());
}

proptest::proptest! {
    #![proptest_config(testing::config(20_000))]

    #[test]
    fn the_scheme_based_rung_refines_the_syntax_based_one(text in generator::identifiers()) {
        let Ok(reference) = Identifier::<&str, Unicode, Reference>::parse(&text) else { return Ok(()) };
        let (syntax, scheme) = (reference.normalized(), reference.normalized_for_scheme());
        let through = syntax.normalized_for_scheme();
        proptest::prop_assert_eq!(through.as_str(), scheme.as_str(), "{} through its syntax-based form", text);
        let again = scheme.normalized();
        proptest::prop_assert_eq!(again.as_str(), scheme.as_str(), "the scheme-based form of {} is not syntax-normal", text);
    }

    /// Every spelling of a local file has one scheme-based form: `file://` before the path, the query and the fragment in
    /// their own normal form.
    #[test]
    fn every_spelling_of_a_local_file_has_one_form(
        scheme in select(&["file:", "FILE:"][..]),
        authority in select(&["", "//", "//:", "//localhost", "//LocalHost:", "//%6Cocalhost", "//LOCALHOS%54:"][..]),
        segments in collection::vec(select(&["", "a", "A", ".", "..", "%2E", "%2e%2E", "a:b", "%7e", "%2f"][..]), 0..=5),
        tail in select(&["", "?", "?%7e", "#", "?q#%7E"][..]),
    ) {
        // Without an authority the path must not start with `//`, which would be one.
        let guard = if authority.is_empty() && segments.len() > 1 && segments[0].is_empty() { "/." } else { "" };
        let rest = ["/", &segments.join("/"), tail].concat();
        let (text, plain) = ([scheme, authority, guard, &rest].concat(), ["file://", &rest].concat());
        let (source, plain) = (reference(&text), reference(&plain));
        let (form, expected) = (source.normalized_for_scheme(), plain.normalized());
        proptest::prop_assert_eq!(form.as_str(), expected.as_str(), "{}", text);
        proptest::prop_assert_eq!(testing::components(form.as_inner()), testing::components(expected.as_inner()), "{}", text);
        proptest::prop_assert!(matches!(form.normalized_for_scheme().into_inner().into_inner(), Cow::Borrowed(_)), "{}", form);
    }
}

#[test]
fn normalized_keeps_charset_and_form() {
    let reference = Identifier::<&str, Ascii, Reference>::parse("./%7E").unwrap();
    let normalized: Normalized<Identifier<Cow<'_, str>, Ascii, Reference>, SyntaxBased> = reference.normalized();
    assert_eq!(normalized.as_str(), "~");
}

proptest::proptest! {
    #![proptest_config(testing::config(20_000))]

    #[test]
    fn ipv6_literals_take_the_form_of_ipv6addr(pieces in array::uniform8(proptest::prop_oneof![
        3 => Just(0u16),
        1 => Just(0xFFFFu16),
        2 => prelude::any::<u16>(),
    ])) {
        let [a, b, c, d, e, f, g, h] = pieces;
        let long = std::format!("http://[{a:04X}:{b:04X}:{c:04X}:{d:04X}:{e:04X}:{f:04X}:{g:04X}:{h:04X}]/");
        let normal = std::format!("http://[{}]/", Ipv6Addr::from(pieces));
        let parse = |text: String| Identifier::<String, Unicode, Full>::parse(text).unwrap();
        let (long, normal) = (parse(long), parse(normal));
        let (form, again) = (long.normalized(), normal.normalized());
        proptest::prop_assert_eq!(form.as_str(), normal.as_str());
        proptest::prop_assert!(matches!(again.into_inner().into_inner(), Cow::Borrowed(_)));
        proptest::prop_assert!(long.equivalent(&normal));
    }
}

proptest::proptest! {
    #![proptest_config(testing::config(20_000))]

    #[test]
    fn the_plain_test_never_misses_a_change(text in generator::identifiers()) {
        use crate::identifier::normalize::{
            Steps,
            pieces::{Pieces, is_plainly_normal},
        };
        let Ok(reference) = Identifier::<&str, Unicode, Reference>::parse(&text) else { return Ok(()) };
        for steps in [Steps::Syntax, Steps::Scheme] {
            if is_plainly_normal(reference.parsed(), steps, seen(&reference)) {
                proptest::prop_assert!(Pieces::of(reference.parsed(), steps).is_unchanged(), "{} on {:?}", text, steps);
            }
        }
    }
}

#[test]
fn the_plain_test_holds_for_plain_identifiers() {
    for (text, syntax, scheme) in [
        ("http://example.com/a/b?q#f", true, true),
        ("http://example.com", true, false),
        ("http://example.com:80/", true, false),
        ("http://example.com:8080/", true, true),
        ("http://example.com:/", true, false),
        ("HTTP://example.com/", false, false),
        ("http://Example.com/", false, false),
        ("http://[::1]/", true, true),
        ("http://[::0:1]/", false, false),
        ("http://[2001:DB8::1]/", false, false),
        ("http://[v1.x]/", true, true),
        ("http://[V1.x]/", false, false),
        ("http://a/%7e", false, false),
        ("http://a/%E4%B8%AD?q=%2F#%C3%A9", true, true),
        ("http://a/%2f", false, false),
        ("http://a/%2E%2E/b", false, false),
        ("http://%41/", false, false),
        ("http://u%2F@a/", true, true),
        ("http://u%2f@a/", false, false),
        ("http://a/./b", false, false),
        ("a:b/c", true, true),
        ("a:b/../c", true, true),
        ("a:b/%2E%2E/c", false, false),
        ("a:/b/../c", false, false),
        ("did:ex:a", true, true),
        ("did:ex:~", false, false),
        ("did:ex:~/a", false, false),
        ("did:ex:a/~", true, true),
        ("did:ex:a?~", true, true),
        ("did:/~", true, true),
        ("did://h/~", true, true),
        ("tag:ex:~", true, true),
        ("did:ex:a%2F", true, true),
        ("file:///a", true, true),
        ("file:/a", true, false),
        ("file:a", true, true),
        ("file://localhost/a", true, false),
        ("file://localhost:/a", true, false),
        ("file://localhost:80/a", true, true),
        ("file://u@localhost/a", true, true),
        ("file://host/a", true, true),
        ("foo:/a", true, true),
        ("foo://localhost/a", true, true),
        ("//localhost/a", true, true),
        ("a/b", true, true),
        ("//h", true, true),
    ] {
        let reference = reference(text);
        assert_eq!(is_plainly_normal(reference.parsed(), Steps::Syntax, seen(&reference)), syntax, "{text}");
        assert_eq!(is_plainly_normal(reference.parsed(), Steps::Scheme, seen(&reference)), scheme, "{text}");
    }
}

proptest::proptest! {
    #![proptest_config(testing::config(50_000))]

    /// Two spellings of one sequence of characters, of which a few differ, so that the texts part and meet again at
    /// every place, inside of an escape too.
    #[test]
    fn equivalence_is_equality_of_the_normal_forms(
        heads in array::uniform2(select(
            &["http://a", "HTTP://A", "http://b", "http://u@a", "http://%61", "http:", "HTTP:", "http:a", "HTTP:a", "", "//a", "//A:80", "did:a:%7E", "did:a:~", "DID:a:%7e"][..]
        )),
        spellings in collection::vec((0..9_usize, 0..3_usize, 0..3_usize), 0..=12),
        tails in array::uniform2(select(&["", "", "?", "?q", "?%71", "#f", "?/../a", "a"][..])),
    ) {
        const SPELLINGS: [[&str; 3]; 9] = [
            ["/", "/./", "/x/../"],
            ["~", "%7E", "%7e"],
            [".", "%2E", "%2e"],
            ["%2F", "%2f", "/"],
            ["\u{e9}", "%C3%A9", "%c3%a9"],
            ["a", "%61", "A"],
            ["a-longer-segment", "a-longer-segment", "a-longer-segmenT"],
            ["/", "/", "/%2E/"],
            ["..", ".", "%2E."],
        ];
        let spell = |head: &str, tail: &str, which: fn(&(usize, usize, usize)) -> usize| {
            let path: String = spellings.iter().map(|spelling| SPELLINGS[spelling.0][which(spelling)]).collect();
            [head, "/", &path, tail].concat()
        };
        let (a, b) = (spell(heads[0], tails[0], |spelling| spelling.1), spell(heads[1], tails[1], |spelling| spelling.2));
        let parse = Identifier::<&str, Unicode, Reference>::parse;
        if let (Ok(a), Ok(b)) = (parse(&a), parse(&b)) {
            proptest::prop_assert_eq!(a.equivalent(&b), a.normalized() == b.normalized(), "{} and {}", a, b);
            proptest::prop_assert_eq!(b.equivalent(&a), a.equivalent(&b), "{} and {}", b, a);
        }
    }

    /// A text that [`write_plain`] writes in place takes the form that its pieces give.
    #[test]
    fn a_plain_authority_takes_the_form_of_its_pieces(text in generator::identifiers()) {
        if let Ok(identifier) = Identifier::<&str, Unicode, Reference>::parse(&text) {
            for steps in [Steps::Syntax, Steps::Scheme] {
                if let Some((written, layout)) = write_plain(identifier.parsed(), steps, seen(&identifier)) {
                    let mut expected = String::new();
                    let expected_layout = Pieces::of(identifier.parsed(), steps).write(&mut expected);
                    proptest::prop_assert_eq!((&written, layout), (&expected, expected_layout), "{} {:?}", text, steps);
                }
            }
        }
    }
}

#[test]
fn equivalent_paths_longer_than_the_stack_buffer() {
    // Dot segments in paths past the 256 bytes of the stack buffer go through a `String`.
    let long = "s".repeat(300);
    for (a, b, equal) in [
        (std::format!("http://h/{long}/x/../y"), std::format!("http://h/{long}/y"), true),
        (std::format!("http://h/{long}/x/../y"), std::format!("http://h/{long}/z"), false),
        (std::format!("{long}/a/../../b"), String::from("b"), true),
        (std::format!("{long}/./a"), std::format!("{long}/a"), true),
    ] {
        let (a, b) = (reference(&a), reference(&b));
        assert_eq!(a.equivalent(&b), equal, "{a} and {b}");
        assert_eq!(a.normalized() == b.normalized(), equal, "{a} and {b}: normal forms");
    }
}
