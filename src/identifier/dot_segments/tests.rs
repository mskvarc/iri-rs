use std::string::String;

use proptest::{bool::ANY, collection, sample::select};

use crate::{
    identifier::dot_segments::{has_dot_segments, remove_for_resolution, remove_keeping_climbs},
    testing::{self, rfc3986},
};

/// [`remove_keeping_climbs`] of `path`, as a `String`.
fn keeping_climbs(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    remove_keeping_climbs(path, &mut out);
    out
}

/// The path that `reference` resolves to against a base whose path is `directory`, which ends with `/`: the merge of
/// RFC 3986 section 5.2.3 without its dot segments, or the reference's own path where it starts with `/`.
fn resolved(directory: &str, reference: &str) -> String {
    let merged = if reference.starts_with('/') {
        String::from(reference)
    } else {
        [directory, reference].concat()
    };
    let mut out = String::new();
    remove_for_resolution(&merged, &mut out);
    out
}

#[test]
fn dot_segment_detection() {
    for path in [
        "",
        "/",
        "/a/b/c",
        "/a.b/c.d",
        "/..a/b",
        "/a../b",
        "/a/..b",
        "/a/b..",
        "/...",
        "/a/.../b",
        "foo",
        ".foo",
        "..foo",
        "n.html",
        "/a/.well-known/x",
        "a..b",
        "/.a/",
        "a./b",
        "/a/b.c/d",
    ] {
        assert!(!has_dot_segments(path), "{path:?}");
    }
    for path in [
        ".",
        "..",
        "./",
        "../",
        "./a",
        "../a",
        "/.",
        "/..",
        "/./",
        "/../",
        "/a/./b",
        "/a/../b",
        "/a/.",
        "/a/..",
        "/a.b/../c",
    ] {
        assert!(has_dot_segments(path), "{path:?}");
    }
}

#[test]
fn remove_keeping_climbs_keeps_unresolved_climbs() {
    for (path, expected) in [
        ("/a/b/../c", "/a/c"),
        ("a/./b/../c", "a/c"),
        ("/", "/"),
        ("/.", "/"),
        ("/./", "/"),
        ("/..", "/"),
        ("/a/..", "/"),
        ("/a/./", "/a/"),
        ("/a/../..", "/"),
        ("/../..", "/"),
        ("/a/b/c/../../d", "/a/d"),
        ("..", "../"),
        ("../", "../"),
        ("../a", "../a"),
        ("../..", "../../"),
        ("../../", "../../"),
        ("a/../..", "../"),
        ("../a/..", "../"),
        ("a/../../b", "../b"),
        ("", ""),
        (".", ""),
        ("./", ""),
        ("./a", "a"),
        ("a/..", ""),
        ("a/.", "a/"),
        ("a/b/..", "a/"),
        ("a/b/../", "a/"),
        ("a/b/c/..", "a/b/"),
        ("a/b/c/.", "a/b/c/"),
        ("a/../b", "b"),
        ("x/./y/.././z", "x/z"),
        ("a//b", "a//b"),
        ("a//../b", "a/b"),
        (".//a", ".//a"),
        (".//", ".//"),
        (".//a/..", ".//"),
        (".//..", ""),
        (".//../", ""),
        (".//../b", "b"),
        ("a/..//b", ".//b"),
        ("a/b/../..//c", ".//c"),
        ("././/a", ".//a"),
        ("..//a", "..//a"),
        ("..//", "..//"),
        ("a/../..//b", "..//b"),
        (".///a", ".///a"),
        ("//a", "//a"),
        ("/.//a", "//a"),
        ("/.//", "//"),
        ("/a/..//b", "//b"),
        ("a:b", "a:b"),
        ("./a:b", "a:b"),
        ("x/../a:b", "a:b"),
        ("a/b:c", "a/b:c"),
        ("./a/b:c", "a/b:c"),
        ("/a:b", "/a:b"),
        ("isbn:0451450523", "isbn:0451450523"),
        ("example.com,2026-01-01:foo/bar", "example.com,2026-01-01:foo/bar"),
    ] {
        assert_eq!(keeping_climbs(path), expected, "{path:?}");
    }
}

#[test]
fn remove_keeping_climbs_is_idempotent() {
    for path in [
        "",
        "/",
        ".",
        "..",
        "./",
        "../",
        "./a",
        "../a",
        "a/..",
        "a/../..",
        "/a/../..",
        "/..",
        "/./",
        "a/b/..",
        "a//b",
        "/.//",
        ".//a",
        ".//",
        "a/..//b",
        ".//a/..",
        "..//a",
        "a:b",
        "./a:b",
        "x/./y/.././z",
    ] {
        let once = keeping_climbs(path);
        assert_eq!(keeping_climbs(&once), once, "{path:?}");
    }
}

#[test]
fn remove_for_resolution_follows_section_5_2_4() {
    for (path, expected) in [
        ("/a/b/c/./../../g", "/a/g"),
        ("mid/content=5/../6", "mid/6"),
        ("/../g", "/g"),
        ("../g", "g"),
        (".", ""),
        ("/.", "/"),
        ("a/..", "/"),
        ("/a/b/..", "/a/"),
        ("//a/../b", "//b"),
    ] {
        let mut out = String::from("prefix:");
        remove_for_resolution(path, &mut out);
        assert_eq!(out.strip_prefix("prefix:"), Some(expected), "{path:?}");
    }
}

proptest::proptest! {
    #![proptest_config(testing::config(50_000))]

    #[test]
    fn has_dot_segments_is_never_optimistic(pieces in collection::vec(select(&[".", ".", ".", "/", "/", "a", ":"][..]), 0..=12)) {
        let path: String = pieces.concat();
        if !has_dot_segments(&path) {
            proptest::prop_assert_eq!(&keeping_climbs(&path), &path);
            let mut out = String::new();
            remove_for_resolution(&path, &mut out);
            proptest::prop_assert_eq!(&out, &path);
        }
    }

    /// The normal form of a path resolves to what the path resolves to, and a relative path stays relative. The base is
    /// deeper than the path can climb, so that no `..` is spent at the root. An emptied relative path stands for `./`,
    /// as normalisation writes it.
    #[test]
    fn remove_keeping_climbs_keeps_the_resolution(pieces in collection::vec(select(&[".", ".", ".", "/", "/", "/", "a", ":"][..]), 0..=12)) {
        let directory = "/1/2/3/4/5/6/7/8/9/10/11/12/13/";
        let path: String = pieces.concat();
        let kept = keeping_climbs(&path);
        let normal = if kept.is_empty() && !path.is_empty() { "./" } else { kept.as_str() };
        proptest::prop_assert_eq!(normal.starts_with('/'), path.starts_with('/'), "{:?} gave {:?}", path, normal);
        proptest::prop_assert_eq!(resolved(directory, normal), resolved(directory, &path), "{:?} gave {:?}", path, normal);
        proptest::prop_assert_eq!(&keeping_climbs(normal), &kept, "{:?} gave {:?}", path, normal);
    }
}

proptest::proptest! {
    #![proptest_config(testing::config(50_000))]

    #[test]
    fn removal_matches_the_rfc_as_written(
        rooted in ANY,
        segments in collection::vec(select(&["", "a", "bc", ".", "..", "...", ".a", "a."][..]), 0..=40),
    ) {
        let mut path = String::from(if rooted { "/" } else { "" });
        path.push_str(&segments.join("/"));
        let mut out = String::new();
        remove_for_resolution(&path, &mut out);
        proptest::prop_assert_eq!(&out, &rfc3986::remove_dot_segments(&path), "{}", path);
        let mut prefixed = String::from("http://h");
        remove_for_resolution(&path, &mut prefixed);
        proptest::prop_assert_eq!(prefixed.strip_prefix("http://h"), Some(out.as_str()), "{} after a prefix", path);
    }
}
