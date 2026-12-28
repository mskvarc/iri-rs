use std::{
    panic::{self, AssertUnwindSafe},
    string::String,
};

use proptest::{bool::ANY, collection, prelude::Strategy, sample::select};

use crate::{
    charset::Unicode,
    form::{Full, Reference, Relative},
    identifier::{Identifier, resolve::Base, rfc8141::is_urn},
    layout::fits,
    testing::{
        self,
        components,
        corpus::{CORPUS, FULL_INPUTS, RELATIVE_INPUTS},
        generator,
        rfc3986,
    },
};

/// Resolves each reference against `base` and checks the result and its components against parsing the expected text.
fn resolves(base: &str, cases: &[(&str, &str)]) {
    let base = Identifier::<&str, Unicode, Full>::parse(base).unwrap();
    for (reference, expected) in cases {
        let resolved = Identifier::<&str, Unicode, Reference>::parse(reference).unwrap().resolve_against(&base);
        assert_eq!(resolved, *expected, "{reference:?} against {base}");
        let parsed = Identifier::<&str, Unicode, Full>::parse(expected).unwrap();
        assert_eq!(components(&resolved), components(&parsed), "{reference:?} against {base}");
    }
}

#[test]
fn rfc3986_normal_references_resolve() {
    resolves(
        "http://a/b/c/d;p?q",
        &[
            ("g:h", "g:h"),
            ("g", "http://a/b/c/g"),
            ("./g", "http://a/b/c/g"),
            ("g/", "http://a/b/c/g/"),
            ("/g", "http://a/g"),
            ("//g", "http://g"),
            ("?y", "http://a/b/c/d;p?y"),
            ("g?y", "http://a/b/c/g?y"),
            ("#s", "http://a/b/c/d;p?q#s"),
            ("g#s", "http://a/b/c/g#s"),
            ("g?y#s", "http://a/b/c/g?y#s"),
            (";x", "http://a/b/c/;x"),
            ("g;x", "http://a/b/c/g;x"),
            ("g;x?y#s", "http://a/b/c/g;x?y#s"),
            ("", "http://a/b/c/d;p?q"),
            (".", "http://a/b/c/"),
            ("./", "http://a/b/c/"),
            ("..", "http://a/b/"),
            ("../", "http://a/b/"),
            ("../g", "http://a/b/g"),
            ("../..", "http://a/"),
            ("../../", "http://a/"),
            ("../../g", "http://a/g"),
        ],
    );
}

#[test]
fn rfc3986_abnormal_references_resolve() {
    resolves(
        "http://a/b/c/d;p?q",
        &[
            ("../../../g", "http://a/g"),
            ("../../../../g", "http://a/g"),
            ("/./g", "http://a/g"),
            ("/../g", "http://a/g"),
            ("g.", "http://a/b/c/g."),
            (".g", "http://a/b/c/.g"),
            ("g..", "http://a/b/c/g.."),
            ("..g", "http://a/b/c/..g"),
            ("./../g", "http://a/b/g"),
            ("./g/.", "http://a/b/c/g/"),
            ("g/./h", "http://a/b/c/g/h"),
            ("g/../h", "http://a/b/c/h"),
            ("g;x=1/./y", "http://a/b/c/g;x=1/y"),
            ("g;x=1/../y", "http://a/b/c/y"),
            ("g?y/./x", "http://a/b/c/g?y/./x"),
            ("g?y/../x", "http://a/b/c/g?y/../x"),
            ("g#s/./x", "http://a/b/c/g#s/./x"),
            ("g#s/../x", "http://a/b/c/g#s/../x"),
            ("http:g", "http:g"),
        ],
    );
}

#[test]
fn dot_segments_in_the_base_path_are_removed() {
    resolves(
        "http://a/bb/ccc/./d;p?q",
        &[
            ("..", "http://a/bb/"),
            ("../", "http://a/bb/"),
            ("../g", "http://a/bb/g"),
            ("../..", "http://a/"),
            ("../../", "http://a/"),
            ("../../g", "http://a/g"),
        ],
    );
    resolves("http://a/bb/ccc/../d;p?q", &[("../../", "http://a/")]);
}

#[test]
fn empty_segments_in_the_base_path_are_preserved() {
    resolves(
        "http://ab//de//ghi",
        &[("xyz", "http://ab//de//xyz"), ("./xyz", "http://ab//de//xyz"), ("../xyz", "http://ab//de/xyz")],
    );
}

#[test]
fn references_resolve_against_an_empty_base_path() {
    resolves(
        "http://a",
        &[
            (".", "http://a/"),
            ("./", "http://a/"),
            ("..", "http://a/"),
            ("../", "http://a/"),
            ("../g", "http://a/g"),
            ("g", "http://a/g"),
            ("g/", "http://a/g/"),
            ("g/h", "http://a/g/h"),
            ("?q", "http://a?q"),
            ("#f", "http://a#f"),
        ],
    );
}

#[test]
fn rootless_base_path_keeps_its_colons() {
    resolves("scheme:a:b/", &[("Foo", "scheme:a:b/Foo")]);
}

#[test]
fn longer_base_segments_resolve() {
    resolves("http://a/bb/ccc/d;p?q", &[("#s", "http://a/bb/ccc/d;p?q#s"), ("", "http://a/bb/ccc/d;p?q")]);
}

#[test]
fn resolved_path_starting_with_two_slashes_is_guarded() {
    resolves("http:/a/b", &[("../..//", "http:/.//")]);
    let resolved = Identifier::<&str, Unicode, Reference>::parse("../..//")
        .unwrap()
        .resolve_against(&Identifier::<&str, Unicode, Full>::parse("http:/a/b").unwrap());
    assert_eq!((resolved.authority(), resolved.path().as_str()), (None, "/.//"));
}

#[test]
fn guarded_path_is_a_fixed_point() {
    resolves("http:/.//", &[("", "http:/.//"), (".", "http:/.//")]);
}

#[test]
fn network_path_reference_removes_dot_segments() {
    resolves(
        "http://example.com/some/deep/directory/and/file#with-a-fragment",
        &[
            ("//example.org/../scheme-relative", "http://example.org/scheme-relative"),
            ("//example.org/.././useless/../../scheme-relative", "http://example.org/scheme-relative"),
            ("//example.org/scheme-relative", "http://example.org/scheme-relative"),
        ],
    );
    resolves(
        "http://a/b/c/d;p?q",
        &[("//g/a.b/c..d", "http://g/a.b/c..d"), ("//g/a/../b?y=1#s", "http://g/b?y=1#s")],
    );
}

#[test]
fn full_reference_removes_dot_segments() {
    resolves(
        "http://a/b/c/d;p?q",
        &[
            ("http://a/b/../c", "http://a/c"),
            ("http://a/./b/./c", "http://a/b/c"),
            ("http://a/b/c/../../..", "http://a/"),
            ("https://example.com/a/b?q=.#f.", "https://example.com/a/b?q=.#f."),
            ("http://a/b.c/d..e/.f", "http://a/b.c/d..e/.f"),
            ("http://a/b/../c?y=1#s", "http://a/c?y=1#s"),
            ("urn:foo/../bar", "urn:/bar"),
        ],
    );
}

/// RFC 8141 section 4.3: a URN has no path segments, so none of its name is a dot segment. A `urn` text that RFC 8141
/// refuses is a URI like any other.
#[test]
fn a_urn_is_its_own_resolution() {
    let texts = ["urn:example:a/../b", "URN:EXAMPLE:a/./b?=q#f", "urn:example:..", "urn:example:Par\u{ed}s/../b"];
    for base in ["http://a/b/c/d;p?q", "urn:example:x/y"] {
        resolves(base, &texts.map(|text| (text, text)));
        resolves(base, &[("urn:a_b:c/../d", "urn:/d"), ("foo:a/../b", "foo:/b")]);
        let base = Identifier::<&str, Unicode, Full>::parse(base).unwrap();
        for text in texts {
            let urn = Identifier::<&str, Unicode, Full>::parse(text).unwrap();
            assert!(urn.equivalent(&urn.resolve_against(&base)), "{text:?}");
        }
    }
    resolves("urn:example:x/y", &[("../z", "urn:/z"), ("#f", "urn:example:x/y#f")]);
}

#[test]
fn every_form_resolves() {
    let base = Identifier::<&str, Unicode, Full>::parse("http://a/b/c/d;p?q").unwrap();
    let relative: Identifier<String, Unicode, Full> = Identifier::<&str, Unicode, Relative>::parse("g").unwrap().resolve_against(&base);
    let reference: Identifier<String, Unicode, Full> = Identifier::<&str, Unicode, Reference>::parse("g").unwrap().resolve_against(&base);
    let full: Identifier<String, Unicode, Full> = Identifier::<&str, Unicode, Full>::parse("x:g").unwrap().resolve_against(&base);
    assert_eq!(
        (relative.as_str(), reference.as_str(), full.as_str()),
        ("http://a/b/c/g", "http://a/b/c/g", "x:g")
    );
}

#[test]
fn resolve_into_reuses_the_buffer() {
    let base = Identifier::<&str, Unicode, Full>::parse("http://a/b/c/d;p?q").unwrap();
    let buffer = String::with_capacity(256);
    let pointer = buffer.as_ptr();
    let resolved = Identifier::<&str, Unicode, Reference>::parse("g").unwrap().resolve_against_into(&base, buffer);
    assert_eq!(resolved, "http://a/b/c/g");
    let buffer = resolved.into_inner();
    assert_eq!(buffer.as_ptr(), pointer);
    assert!(buffer.capacity() >= 256);
}

#[test]
fn deep_paths_resolve_and_normalize() {
    let n = if cfg!(miri) { 100 } else { 100_000 };
    let base = Identifier::<&str, Unicode, Full>::parse("http://a/b/c/d;p?q").unwrap();
    let under = Identifier::<&str, Unicode, Full>::parse("http://h/").unwrap();
    let climbs = std::format!("{}{}", "a/".repeat(n), "../".repeat(n));
    let dot = std::format!("{}.", "a/".repeat(n));
    let roots = std::format!("{}/g", "/..".repeat(n));
    let cases = [
        (climbs, String::from("http://a/b/c/")),
        (dot, std::format!("http://a/b/c/{}", "a/".repeat(n))),
        (roots, String::from("http://a/g")),
    ];
    for (text, expected) in &cases {
        let reference = Identifier::<&str, Unicode, Reference>::parse(text.as_str()).unwrap();
        assert!(reference.resolve_against(&base) == expected.as_str(), "a deep path of {} bytes", text.len());
        let joined = if text.starts_with('/') {
            std::format!("http://h{text}")
        } else {
            std::format!("http://h/{text}")
        };
        let joined = Identifier::<String, Unicode, Full>::parse(joined).unwrap();
        assert!(
            joined.normalized() == reference.resolve_against(&under).normalized(),
            "a deep path of {} bytes",
            text.len()
        );
    }
}

#[test]
fn bases_resolve_as_resolve_does_on_the_rfc_examples() {
    let base = Identifier::<&str, Unicode, Full>::parse("http://a/b/c/d;p?q").unwrap();
    let prepared = Base::new(base);
    for reference in [
        "g:h",
        "g",
        "./g",
        "g/",
        "/g",
        "//g",
        "?y",
        "g?y",
        "#s",
        "g#s",
        "",
        ".",
        "./",
        "..",
        "../",
        "../g",
        "../..",
        "../../g",
        "../../../g",
        "/./g",
        "g.",
        ".g",
        "g..",
        "./../g",
        "g;x=1/../y",
    ] {
        let reference = Identifier::<&str, Unicode, Reference>::parse(reference).unwrap();
        let expected = reference.resolve_against(&base);
        let resolved = prepared.resolve(&reference);
        assert_eq!(resolved, expected);
        assert_eq!(components(&resolved), components(&expected));
        assert_eq!(prepared.resolve_into(&reference, String::from("junk")), expected);
    }
    assert_eq!(*prepared.as_inner(), base);
    assert_eq!(prepared.into_inner(), base);
}

proptest::proptest! {
    #![proptest_config(testing::config(3000))]

    #[test]
    fn bases_resolve_as_resolve_does(base in generator::identifiers(), reference in generator::identifiers()) {
        if let (Ok(base), Ok(reference)) = (
            Identifier::<&str, Unicode, Full>::parse(base.as_str()),
            Identifier::<&str, Unicode, Reference>::parse(reference.as_str()),
        ) {
            let prepared = Base::from(base);
            let expected = reference.resolve_against(&base);
            let resolved = prepared.resolve(&reference);
            proptest::prop_assert_eq!(&resolved, &expected);
            proptest::prop_assert_eq!(components(&resolved), components(&expected));
            proptest::prop_assert_eq!(&prepared.resolve_into(&reference, String::new()), &expected);
        }
    }
}

/// Checks the resolution of `reference` against `base` with the oracle, where both parse. A URN is its own resolution,
/// which RFC 3986 alone does not say.
fn agrees_with_the_rfc(base: &str, reference: &str) {
    let (Ok(full), Ok(parsed)) = (
        Identifier::<&str, Unicode, Full>::parse(base),
        Identifier::<&str, Unicode, Reference>::parse(reference),
    ) else {
        return;
    };
    let expected = if is_urn(parsed.parsed()) {
        String::from(reference)
    } else {
        rfc3986::resolve(base, reference)
    };
    let resolved = parsed.resolve_against(&full);
    assert_eq!(resolved, expected, "{reference:?} against {base:?}");
    let reparsed = Identifier::<&str, Unicode, Full>::parse(&expected).unwrap();
    assert_eq!(components(&resolved), components(&reparsed), "{reference:?} against {base:?}");
}

#[test]
fn resolution_matches_the_rfc_on_the_corpus() {
    let bases = CORPUS
        .iter()
        .chain(FULL_INPUTS)
        .chain(&["http://a/b/c/d;p?q#f", "foo:a/b?q#f", "foo:/a/./b/../c#f"]);
    for base in bases.step_by(if cfg!(miri) { 9 } else { 1 }) {
        for reference in CORPUS.iter().chain(FULL_INPUTS).chain(RELATIVE_INPUTS) {
            agrees_with_the_rfc(base, reference);
        }
    }
}

#[test]
fn resolution_matches_the_rfc_at_every_length() {
    // The copy and the search work in steps of 16 bytes, so a dot segment, a plain dot and the end of each part come at
    // every place of a step.
    let longest = if cfg!(miri) { 3 } else { 40 };
    for base_len in 0..longest {
        let segment = "b".repeat(base_len);
        for base in [
            std::format!("http://h/{segment}/c?q"),
            std::format!("http://h/{segment}/.x/c"),
            std::format!("http://h/{segment}/./c"),
            std::format!("http://{segment}#f"),
            std::format!("foo:{segment}/c"),
        ] {
            for len in 0..longest {
                let segment = "g".repeat(len);
                for reference in [
                    std::format!("{segment}?/../q"),
                    std::format!("{segment}/../h#f"),
                    std::format!("{segment}/.h/i"),
                    std::format!("../{segment}/."),
                    std::format!("../../{segment}"),
                    std::format!("/{segment}/..//h"),
                    std::format!("//{segment}/./h"),
                    std::format!("foo:{segment}/../h"),
                ] {
                    agrees_with_the_rfc(&base, &reference);
                }
            }
        }
    }
}

#[cfg(target_pointer_width = "64")]
#[test]
#[ignore = "allocates about 8 GiB"]
fn only_the_result_has_to_fit_4_gib() {
    let base = Identifier::<&str, Unicode, Full>::parse("http://example.org/").unwrap();
    let long = |before: &str, count: usize, after: &str| [before, &"b".repeat(count), after].concat();
    // The dot segments take these below 4 GiB.
    for before in ["/", ""] {
        let text = long(before, (1 << 32) - 20, "/../c?q#f");
        let reference = Identifier::<&str, Unicode, Reference>::parse(&text).unwrap();
        assert!(!fits(base.as_str().len() + text.len() - before.len()));
        let resolved = reference.resolve_against(&base);
        let expected = Identifier::<&str, Unicode, Full>::parse("http://example.org/c?q#f").unwrap();
        assert_eq!(resolved, expected);
        assert_eq!(components(&resolved), components(&expected));
    }
    // These stay too long without theirs.
    for before in ["/a/../", "a/../"] {
        let text = long(before, (1 << 32) - 10, "");
        let reference = Identifier::<&str, Unicode, Reference>::parse(&text).unwrap();
        let payload = panic::catch_unwind(AssertUnwindSafe(|| reference.resolve_against(&base).as_str().len())).unwrap_err();
        let message = payload.downcast_ref::<&'static str>().copied();
        assert_eq!(message, Some("an identifier longer than 4 GiB has no layout"));
    }
}

/// Paths of few segments, so that dot segments, empty segments and climbs past the root meet often.
fn paths() -> impl Strategy<Value = String> {
    let segments = collection::vec(select(&["", "a", "bc", ".", "..", "...", "a:b", "%2E"][..]), 0..=6);
    (ANY, segments).prop_map(|(rooted, segments)| [if rooted { "/" } else { "" }, &segments.join("/")].concat())
}

proptest::proptest! {
    #![proptest_config(testing::config(50_000))]

    #[test]
    fn resolution_matches_the_rfc(
        base_head in select(&["foo:", "foo://", "http://h", "http://u@h:8", "urn:ex:"][..]),
        base_path in paths(),
        base_tail in select(&["", "?p", "#e", "?p#e", "?/../p#/../e"][..]),
        head in select(&["", "", "", "//g", "x:", "foo:", "urn:ex:"][..]),
        path in paths(),
        tail in select(&["", "?q", "#f", "?q#f", "?/../q#/../f"][..]),
    ) {
        agrees_with_the_rfc(&[base_head, &base_path, base_tail].concat(), &[head, &path, tail].concat());
    }

    #[test]
    fn resolution_matches_the_rfc_on_generated_identifiers(base in generator::identifiers(), reference in generator::identifiers()) {
        agrees_with_the_rfc(&base, &reference);
    }
}
