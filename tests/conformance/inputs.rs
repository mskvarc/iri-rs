//! The fixed inputs every property runs on, before the generators of [`generate`](crate::generate) take over.

use crate::corpus::{CORPUS, FULL_INPUTS, RELATIVE_INPUTS};

/// The inputs of the grammar tests of the crate that at least one production rejects for its characters, and those
/// whose host UTS 46 changes. The literals of `ipv6_literals_follow_the_rfc_3986_abnf` stand inside `http://[…]/`, as
/// that test puts them.
pub const GRAMMAR_INPUTS: &[&str] = &[
    "https://\u{ad}/evil.example/",
    "https://u@%C2%AD:80/a",
    // `parse_rejects_with_reason_and_offset`.
    "http://host name",
    "http://host\0name",
    "http://[::1",
    "htt p://host",
    "http://ho st/path",
    "http://host/pa th",
    "http://host?qu ery",
    "http://host#fra gment",
    "http://a/%GG",
    "http://a/%4",
    "http://a/%",
    "http://[::zzz]",
    "http://[v.x]",
    "http://[v1.]",
    "http://[]",
    "http://[::1]x",
    "http://a:8x",
    "http://a:1:2",
    "http://a@b@c",
    "http://a/\u{FFFF}",
    "http://a/\u{E000}",
    "http://x/#\u{E000}",
    "http://a/b#c#d",
    "http://a/[",
    "http://a/b\\c",
    "/rel",
    "1ab:c",
    ":foo",
    "a:b",
    "?a#b#",
    "http://\u{e9}/",
    // `ipv6_literals_follow_the_rfc_3986_abnf`, accepted.
    "http://[::]/",
    "http://[::1]/",
    "http://[1::]/",
    "http://[1:2:3:4:5:6:7:8]/",
    "http://[1:2:3:4:5:6:7::]/",
    "http://[::2:3:4:5:6:7:8]/",
    "http://[1:2:3:4:5:6:1.2.3.4]/",
    "http://[::ffff:1.2.3.4]/",
    "http://[fe80::1]/",
    "http://[ABCD:ef01::]/",
    // `ipv6_literals_follow_the_rfc_3986_abnf`, rejected.
    "http://[1:2:3:4:5:6:7:8:9]/",
    "http://[1::2::3]/",
    "http://[12345::]/",
    "http://[:1]/",
    "http://[1:]/",
    "http://[1.2.3.4]/",
    "http://[::01.2.3.4]/",
    "http://[::1.2.3]/",
    "http://[::256.1.1.1]/",
    "http://[g::]/",
    "http://[1:2:3:4:5:6:7:8::]/",
    "http://[::1%eth0]/",
];

/// The 14 bases that every reference is resolved against.
pub const RESOLUTION_BASES: &[&str] = &[
    "http://a/b/c/d;p?q",
    "http://a/b/c/",
    "http://a",
    "http://a/",
    "foo:/a/b",
    "foo:a/b",
    "foo:",
    "http:/a/b",
    "http://ab//de//ghi",
    "scheme:a:b/",
    "http://example.com/some/deep/directory/and/file#with-a-fragment",
    "http://a/bb/ccc/./d;p?q",
    "file:///etc/",
    "urn:x:y",
];

/// The fixed inputs of a property on one identifier, each once: [`CORPUS`], [`FULL_INPUTS`], [`RELATIVE_INPUTS`] and
/// [`GRAMMAR_INPUTS`].
#[must_use]
pub fn fixed() -> Vec<&'static str> {
    let mut inputs: Vec<&'static str> = Vec::new();
    for &input in [CORPUS, FULL_INPUTS, RELATIVE_INPUTS, GRAMMAR_INPUTS].into_iter().flatten() {
        if !inputs.contains(&input) {
            inputs.push(input);
        }
    }
    inputs
}

/// The fixed inputs of a property on a base and a target, which are [`fixed`] and the [`RESOLUTION_BASES`], each once.
#[must_use]
pub fn fixed_with_bases() -> Vec<&'static str> {
    let mut inputs = fixed();
    for &base in RESOLUTION_BASES {
        if !inputs.contains(&base) {
            inputs.push(base);
        }
    }
    inputs
}
