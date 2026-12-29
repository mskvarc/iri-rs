use std::string::String;

use proptest::{bool::ANY, collection, prelude::Strategy};

use crate::{
    charset::Unicode,
    form::{Full, Reference},
    identifier::Identifier,
    testing::{self, generator},
};

/// A full IRI of `text`.
fn iri(text: &str) -> Identifier<&str, Unicode, Full> {
    Identifier::parse(text).unwrap()
}

/// Checks each target's reference relative to `base`, and that resolving it gives what the target resolves to.
fn relativizes(base: &str, cases: &[(&str, &str)]) {
    let base = iri(base);
    for (target, expected) in cases {
        let target = iri(target);
        let reference = target.relative_to(&base);
        assert_eq!(reference, *expected, "{target} against {base}");
        assert_eq!(
            reference.resolve_against(&base),
            target.resolve_against(&base),
            "{target} against {base}: round trip"
        );
    }
}

#[test]
fn relativizes_within_one_authority() {
    relativizes(
        "http://a/b/c",
        &[
            ("http://a/b/c", ""),
            ("http://a/b/c#x", "#x"),
            ("http://a/b/c/d", "c/d"),
            ("http://a/b/d?q#f", "d?q#f"),
            ("http://a/b/foo:bar", "./foo:bar"),
        ],
    );
    relativizes("http://a/b/c?q1", &[("http://a/b/c?q2", "?q2")]);
    relativizes("http://a/b/c/d", &[("http://a/b/c/e", "e"), ("http://a/b/x", "../x")]);
    relativizes("http://a/b/c/d/e", &[("http://a/x", "../../../x")]);
    relativizes("http://a", &[("http://a/x", "/x")]);
}

#[test]
fn different_authority_uses_a_network_path_reference() {
    relativizes("http://a/x", &[("http://b/y", "//b/y")]);
    relativizes("http://a/path", &[("http://b/path", "//b/path"), ("http://b/other", "//b/other")]);
}

#[test]
fn mismatched_scheme_keeps_the_target() {
    relativizes("http://a/x", &[("https://a/x", "https://a/x")]);
    relativizes("http://a/path", &[("https://a/path", "https://a/path"), ("ftp://a/path", "ftp://a/path")]);
}

#[test]
fn a_base_that_names_a_file_relativizes() {
    relativizes(
        "https://w3c.github.io/json-ld-api/tests/compact/0066-in.jsonld",
        &[
            ("https://w3c.github.io/json-ld-api/tests/compact/link", "link"),
            (
                "https://w3c.github.io/json-ld-api/tests/compact/0066-in.jsonld#fragment-works",
                "#fragment-works",
            ),
            ("https://w3c.github.io/json-ld-api/tests/compact/0066-in.jsonld?query=works", "?query=works"),
            ("https://w3c.github.io/json-ld-api/tests/", "../"),
            ("https://w3c.github.io/json-ld-api/", "../../"),
            ("https://w3c.github.io/json-ld-api/parent", "../../parent"),
            ("https://w3c.github.io/json-ld-api/parent#fragment", "../../parent#fragment"),
            ("https://w3c.github.io/parent-parent-eq-root", "../../../parent-parent-eq-root"),
            ("http://example.org/scheme-relative", "http://example.org/scheme-relative"),
            ("https://w3c.github.io/json-ld-api/tests/compact/0066-in.jsonld", ""),
        ],
    );
}

#[test]
fn relativizes_against_an_empty_base_path() {
    relativizes(
        "http://a",
        &[
            ("http://a/", "/"),
            ("http://a/g", "/g"),
            ("http://a/g/h", "/g/h"),
            ("http://a?q", "?q"),
            ("http://a#f", "#f"),
            ("http://a?q#f", "?q#f"),
        ],
    );
}

#[test]
fn relativizes_against_a_root_base_path() {
    relativizes(
        "http://a/",
        &[
            ("http://a/", ""),
            ("http://a/g", "g"),
            ("http://a/g/h", "g/h"),
            ("http://a/?q", "?q"),
            ("http://a/#f", "#f"),
        ],
    );
}

#[test]
fn authority_on_one_side_only_keeps_the_target() {
    relativizes("http://a/path", &[("http:/path", "http:/path")]);
    relativizes("http:/path", &[("http://a/path", "http://a/path")]);
}

#[test]
fn target_without_a_query_restates_the_shared_path() {
    for (base, target, expected) in [
        ("http://a/b/c?q1", "http://a/b/c", "c"),
        ("http://a/b/c?q1", "http://a/b/c#f", "c#f"),
        ("http://a/b/?q1", "http://a/b/", "./"),
        ("http://a/?q1", "http://a/", "./"),
        ("http://a/b/foo:bar?q", "http://a/b/foo:bar", "./foo:bar"),
        ("urn:foo?q", "urn:foo", "foo"),
    ] {
        relativizes(base, &[(target, expected)]);
    }
}

/// RFC 8141 section 4.3 advises against a reference to a URN that needs a relative path. A `urn` text that RFC 8141
/// refuses is a URI like any other.
#[test]
fn a_urn_gives_itself_where_a_path_would_be_written() {
    relativizes(
        "urn:example:x/a?=q",
        &[
            ("urn:example:x/a?=q", ""),
            ("urn:example:x/a?=q#f", "#f"),
            ("urn:example:x/a?=r", "?=r"),
            ("urn:example:x/a", "urn:example:x/a"),
            ("urn:example:x/b", "urn:example:x/b"),
            ("urn:example:b", "urn:example:b"),
            ("urn:example:Par\u{ed}s", "urn:example:Par\u{ed}s"),
            ("urn:example:a/../b", "urn:example:a/../b"),
        ],
    );
    // The path here would be `../` or `./` alone, with nothing of the target behind it.
    relativizes("urn:example:a/b/c/d", &[("urn:example:a/b/", "urn:example:a/b/")]);
    relativizes("urn:example:a/b/c", &[("urn:example:a/b/", "urn:example:a/b/")]);
    relativizes("urn:foo/a", &[("urn:foo/b", "b")]);
}

#[test]
fn target_without_a_query_falls_back_when_the_path_cannot_be_restated() {
    relativizes("http://a?q", &[("http://a", "http://a")]);
    for (base, target) in [("http://a/b/.?q", "http://a/b/."), ("http://a/b/..?q", "http://a/b/..")] {
        assert_eq!(iri(target).relative_to(&iri(base)), target);
    }
}

#[test]
fn falls_back_where_a_shorter_reference_would_resolve_elsewhere() {
    for (base, target, expected) in [
        ("http://h", "http://h//x", "//h//x"),
        ("http://h/a", "http://h", "//h"),
        ("http://h/a", "http://h?q", "//h?q"),
        ("foo:a/b", "foo:c", "foo:c"),
        ("http://h/a/./b", "http://h/a/c", "//h/a/c"),
    ] {
        relativizes(base, &[(target, expected)]);
    }
}

#[test]
fn empty_segment_after_the_shared_directory_keeps_dot_slash() {
    relativizes("http://h/a/b", &[("http://h/a//x", ".//x")]);
    relativizes("http://h/a/b/c", &[("http://h/a//x", "..//x")]);
}

#[test]
fn round_trips_across_bases_and_targets() {
    let targets = [
        "http://a/",
        "http://a/g",
        "http://a/b/g",
        "http://a/b/c/g",
        "http://a/b/c/g/",
        "http://a/b/c/?q",
        "http://a/b/c/#f",
        "http://a/b/c/g?q#f",
    ];
    for base in ["http://a/b/c/d", "http://a/b/c/", "http://a/", "http://a"] {
        for target in targets {
            let (base, target) = (iri(base), iri(target));
            assert_eq!(
                target.relative_to(&base).resolve_against(&base),
                target.resolve_against(&base),
                "{target} against {base}"
            );
        }
    }
}

proptest::proptest! {
    #![proptest_config(testing::config(50_000))]

    #[test]
    fn round_trips_on_generated_pairs(
        base in generator::identifiers().prop_filter("a full IRI", |text| iri_ok(text)),
        target in generator::identifiers().prop_filter("a full IRI", |text| iri_ok(text)),
    ) {
        let (base, target) = (iri(&base), iri(&target));
        proptest::prop_assert_eq!(target.relative_to(&base).resolve_against(&base), target.resolve_against(&base));
    }
}

/// Whether `text` is a full IRI.
fn iri_ok(text: &str) -> bool {
    Identifier::<&str, Unicode, Full>::parse(text).is_ok()
}

/// Relativisation without a plan, as an oracle: it writes each candidate, scans it again for its layout, and resolves
/// it into a buffer to check it. [`relative_to`](Identifier::relative_to) must give the same reference on every pair.
mod rescanning {
    use std::string::String;

    use crate::{
        charset::Charset,
        form::{Full, Reference},
        identifier::{Identifier, dot_segments::has_dot_segments},
        layout::{Layout, Parsed},
        scan::{Unchecked, runtime},
    };

    fn layout_of<C: Charset>(text: &str) -> Layout {
        runtime::scan::<C, Reference, Unchecked>(text).unwrap_or(Layout::new(0, 0, 0, 0))
    }

    pub(super) fn relative_to<C: Charset>(target: &Identifier<&str, C, Full>, base: &Identifier<&str, C, Full>) -> String {
        let mut out = String::new();
        relativize::<C>(base.parsed(), target.parsed(), &mut out);
        out
    }

    fn relativize<C: Charset>(base: Parsed<'_>, target: Parsed<'_>, out: &mut String) -> Layout {
        if base.scheme_part() != target.scheme_part() || base.layout.has_authority() != target.layout.has_authority() {
            out.push_str(target.text);
            return target.layout;
        }
        if base.authority_part() != target.authority_part() {
            out.push_str(target.get(target.layout.scheme_end()..));
            return layout_of::<C>(out);
        }
        within_authority(base, target, out);
        let layout = layout_of::<C>(out);
        if resolves_to_target::<C>(base, target, out, layout) {
            return layout;
        }
        out.clear();
        if target.layout.has_authority() {
            out.push_str(target.get(target.layout.scheme_end()..));
            layout_of::<C>(out)
        } else {
            out.push_str(target.text);
            target.layout
        }
    }

    fn resolves_to_target<C: Charset>(base: Parsed<'_>, target: Parsed<'_>, reference: &str, layout: Layout) -> bool {
        let base = Identifier::<&str, C, Full>::from_raw(base.text, base.layout);
        let got = Identifier::<&str, C, Reference>::from_raw(reference, layout).resolve_against(&base);
        if has_dot_segments(target.path()) {
            got == Identifier::<&str, C, Full>::from_raw(target.text, target.layout).resolve_against(&base)
        } else {
            got == target.text
        }
    }

    fn within_authority(base: Parsed<'_>, target: Parsed<'_>, out: &mut String) {
        if base.path() != target.path() {
            relative_path(base.path(), target.path(), out);
            out.push_str(target.get(target.layout.path_end()..));
            return;
        }
        if base.query() == target.query() {
            if let Some(fragment) = target.fragment() {
                out.push('#');
                out.push_str(fragment);
            }
        } else if target.query().is_none() {
            if !same_path(target.path(), out) {
                out.push_str(target.text);
                return;
            }
            out.push_str(target.get(target.layout.path_end()..));
        } else {
            out.push_str(target.get(target.layout.path_end()..));
        }
    }

    fn same_path(path: &str, out: &mut String) -> bool {
        if path.is_empty() {
            return false;
        }
        let last = path.rsplit_once('/').map_or(path, |(_, last)| last);
        match last {
            "" => out.push_str("./"),
            "." | ".." => return false,
            segment if segment.contains(':') => {
                out.push_str("./");
                out.push_str(segment);
            }
            segment => out.push_str(segment),
        }
        true
    }

    fn relative_path(base: &str, target: &str, out: &mut String) {
        if base.starts_with('/') != target.starts_with('/') {
            out.push_str(target);
            return;
        }
        let (mut base_rest, mut target_rest) = (base, target);
        while let (Some((base_segment, base_after)), Some((target_segment, target_after))) = (base_rest.split_once('/'), target_rest.split_once('/'))
            && base_segment == target_segment
        {
            base_rest = base_after;
            target_rest = target_after;
        }
        let up = base_rest.matches('/').count();
        if up == 0 && target_rest.is_empty() {
            if !base_rest.is_empty() {
                out.push_str("./");
            }
            return;
        }
        for _ in 0..up {
            out.push_str("../");
        }
        if !target_rest.is_empty() {
            if up == 0 {
                let first = target_rest.split('/').next().unwrap_or_default();
                if first.is_empty() || first.contains(':') {
                    out.push_str("./");
                }
            }
            out.push_str(target_rest);
        }
    }
}

/// Full IRIs over few schemes, authorities and segments, so that pairs often share a scheme, an authority or a path.
fn related_iris() -> impl Strategy<Value = String> {
    use proptest::sample::select;
    (
        select(&["http:", "foo:"][..]),
        select(&["", "//a", "//b", "//"][..]),
        ANY,
        collection::vec(select(&["", "a", "b", ".", "..", "a:b", "g;x", "%2E"][..]), 0..=4),
        select(&["", "?", "?q", "?r"][..]),
        select(&["", "#", "#f"][..]),
    )
        .prop_map(|(scheme, authority, rooted, segments, query, fragment)| {
            let mut text = String::from(scheme);
            text.push_str(authority);
            if rooted || !authority.is_empty() {
                text.push('/');
            }
            text.push_str(&segments.join("/"));
            text.push_str(query);
            text.push_str(fragment);
            text
        })
}

#[test]
fn planned_references_match_rescanned_ones_where_resolution_cuts_back() {
    // Resolving the planned reference writes part of the base's directory that a later `..` cuts back, and a base path
    // that is all empty segments and dots.
    for (base, target) in [("foo://a/a:b/", "foo://a/"), ("http:///.//", "http:///")] {
        let (base, target) = (iri(base), iri(target));
        assert_eq!(
            target.relative_to(&base).as_str(),
            rescanning::relative_to(&target, &base).as_str(),
            "{target} against {base}"
        );
    }
}

proptest::proptest! {
    #![proptest_config(testing::config(100_000))]

    #[test]
    fn planned_references_match_rescanned_ones(
        base in related_iris().prop_filter("a full IRI", |text| iri_ok(text)),
        target in related_iris().prop_filter("a full IRI", |text| iri_ok(text)),
    ) {
        let (base, target) = (iri(&base), iri(&target));
        let planned = target.relative_to(&base);
        let rescanned = rescanning::relative_to(&target, &base);
        proptest::prop_assert_eq!(planned.as_str(), rescanned.as_str(), "{} against {}", target, base);
        let reparsed = Identifier::<&str, Unicode, Reference>::parse(planned.as_str()).unwrap();
        proptest::prop_assert_eq!(reparsed.layout, planned.layout, "{}", planned);
        proptest::prop_assert_eq!(planned.resolve_against(&base), target.resolve_against(&base));
    }
}

#[test]
fn resolutions_longer_than_the_stack_buffer_are_checked_in_a_string() {
    // A base with dot segments makes the check resolve the reference with dot removal, and past 256 bytes it writes it
    // into a `String`.
    let long = "s".repeat(300);
    let base = std::format!("http://a/{long}/./b/c");
    let base = iri(&base);
    for target in [
        std::format!("http://a/{long}/x"),
        std::format!("http://a/{long}/b/y?q"),
        String::from("http://a/z"),
    ] {
        let target = iri(&target);
        let reference = target.relative_to(&base);
        assert_eq!(reference.resolve_against(&base), target.resolve_against(&base), "{target} against {base}");
        assert_eq!(reference.as_str(), rescanning::relative_to(&target, &base), "{target} against {base}");
    }
}

#[test]
fn a_dot_segment_of_the_base_is_seen_at_every_place() {
    let longest = if cfg!(miri) { 4 } else { 24 };
    for shared in 0..longest {
        for rest in 0..longest {
            let (shared, rest) = ("s".repeat(shared), "r".repeat(rest));
            for tail in ["./x", "../x", ".x/y", "x/./y", "x/../y", "x/..", "x/.y"] {
                let base = std::format!("http://h/{shared}/{rest}/{tail}");
                for target in [
                    std::format!("http://h/{shared}/{rest}/"),
                    std::format!("http://h/{shared}/{rest}/z"),
                    std::format!("http://h/{shared}/z?q"),
                    std::format!("http://h/{shared}/{rest}/{tail}"),
                ] {
                    let (base, target) = (iri(&base), iri(&target));
                    let reference = target.relative_to(&base);
                    assert_eq!(reference.resolve_against(&base), target.resolve_against(&base), "{target} against {base}");
                }
            }
        }
    }
}

#[cfg(target_pointer_width = "64")]
#[test]
fn a_reference_past_4_gib_gives_way_to_the_target() {
    use crate::identifier::relativize::Plan;

    let (base, target) = (iri("http://a/b/c"), iri("http://a/x"));
    let (base, target) = (base.parsed(), target.parsed());
    let from = target.layout.path_end() - 1;
    let near = Plan {
        ups: 1,
        prefix: "",
        from,
        reads: true,
        dots: false,
    };
    let far = Plan {
        ups: usize::MAX / 4,
        prefix: "",
        from,
        reads: true,
        dots: false,
    };
    assert!(near.fits_layout(base, target));
    assert!(!far.fits_layout(base, target));
}
