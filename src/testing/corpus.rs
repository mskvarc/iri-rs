//! The fixed inputs and the pieces of generated ones that the unit tests share with the conformance tests, which
//! include this file by its path.

/// The identifiers and references that the tests of whole operations run over. They pair spellings that the
/// syntax-based normal form makes equal with spellings it keeps apart.
pub(crate) const CORPUS: &[&str] = &[
    "http://a/b",
    "HTTP://A/b",
    "http://a/%7Eb",
    "http://a/%7eb",
    "http://a/~b",
    "http://a/%2f",
    "http://a/%2F",
    "http://a/b/../c",
    "http://a/c",
    "http://a/b/%2E%2E/c",
    "http://a/b/%2e%2E/c/",
    "http://exa%6Dple.org/",
    "http://EXAMPLE.org/",
    "http://example.org/",
    "http://U%7e@h/",
    "http://U~@h/",
    "http://u~@h/",
    "http://a:80/",
    "http://a/",
    "http://a",
    "http://host//a",
    "http://host/b/..//a",
    "http:/.//a",
    "http:/b/..//a",
    "urn:a:b",
    "urn:./a:b",
    "../a",
    "a",
    "./a",
    "..",
    "",
    "../..",
    "../../",
    "x/../a:b",
    "./a:b",
    ".",
    "./",
    "a/..",
    "%2E",
    ".?q",
    "./?q",
    "?q",
    "foo:a/..",
    "foo:",
    "foo:.",
    "foo:a/../b",
    "foo:a/%2E%2E/b",
    "foo:/a/../b",
    "foo:/b",
    "foo:b",
    "http://a/?Q=%7e",
    "http://a/?Q=~",
    "http://a/?q=~",
    "http://a/#%7E",
    "http://a/#~",
    "http://[::A]/",
    "http://[::a]/",
    "http://A%c3%a9/",
    "http://a%C3%A9/",
    "http://a/%ff",
    "http://a/%FF",
    "http://a/%c3x",
    "http://a/%C3x",
    "http://\u{e9}.org/%C3%A9",
    "http://\u{c9}.org/%c3%a9",
];

/// Every full input of the grammar tests that `Iri` accepts.
pub(crate) const FULL_INPUTS: &[&str] = &[
    "http://a/b",
    "HTTP://user@Example.COM:8042/over/there?name=ferret#nose",
    "urn:example:weather/zurich?+ttl=60?=lang=en#frag",
    "foo:a/../b",
    "http://[::1]:80/%7e",
    "s:",
    "file:///etc/hosts",
    "mailto:a@b.example",
    "tag:example.com,2026-01-01:foo/bar",
    "foo://",
    "http://a:/",
    "http://a:99999/",
    "http://u:p@h",
    "x:/a:b",
    "http://[v1.abc]/",
    "http://[V7.x:y]",
    "https://b\u{fc}cher.example/caf\u{e9}",
    "http://x/?\u{E000}",
    "http://\u{e9}/",
    "a:b",
    "http://[::]/",
    "http://[1:2:3:4:5:6:1.2.3.4]/",
    "http://[::ffff:1.2.3.4]/",
    "http://[ABCD:ef01::]/",
];

/// Every relative input of the grammar tests that `IriRef` accepts.
pub(crate) const RELATIVE_INPUTS: &[&str] = &[
    "",
    "../a",
    "./%7E",
    "?q",
    "#f",
    "?",
    "#",
    "//host/p",
    "//",
    "a/b?c#d",
    "a#b:c",
    "./a:b",
    "a?b:c",
    "a/b:c",
    "/rel",
    "caf\u{e9}?\u{e9}",
];

/// The schemes, one with a NID, so that the path may make a URN, and `""` for none.
pub(crate) const SCHEMES: &[&str] = &["http:", "HTTP:", "foo:", "urn:", "urn:ex:", "s:", ""];
/// The authorities, `""` for none.
pub(crate) const AUTHORITIES: &[&str] = &[
    "",
    "//",
    "//h",
    "//H",
    "//u@h",
    "//u:p@h:80",
    "//[::1]",
    "//[::A]:",
    "//[v1.x]",
    "//\u{e9}.org",
    "//%61",
    "//h:",
];
/// The segments.
pub(crate) const SEGMENTS: &[&str] = &[
    "", "a", ".", "..", "%2E", "%2e%2E", "a:b", "\u{e9}", "%7e", "%7E", "~", "%C3%A9", "%ff", "b..", ".g",
];
/// The queries, `""` for none.
pub(crate) const QUERIES: &[&str] = &["", "?", "?q", "?a=b&c", "?%7e", "?\u{E000}", "?\u{e9}"];
/// The fragments, `""` for none.
pub(crate) const FRAGMENTS: &[&str] = &["", "#", "#f", "#%7E", "#\u{e9}"];
/// The noise characters.
pub(crate) const NOISE: &[&str] = &[" ", "%", "%G", "[", "]", "#", "\u{E000}", "\u{FFFF}", "\\", "{"];
