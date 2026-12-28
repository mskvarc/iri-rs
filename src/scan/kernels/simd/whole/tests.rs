use core::str;
use std::{format, string::String, vec::Vec};

use proptest::{collection, prelude::Strategy, sample::select};

use crate::{
    charset::{Ascii, Charset, Unicode},
    form::{Form, Full, Reference, Relative},
    scan::{
        Checked,
        constant,
        kernels::{Ends, assert_whole_agrees, simd::whole::is_ipv6, whole},
        runtime,
    },
    testing::config,
};

/// Whether the CPU has the scan. Without it `whole` leaves every text to the scanner.
fn runs() -> bool {
    whole::<true>(b"http://a/b") != Ends::UNSETTLED
}

/// Checks the scan of `text` as the production of `C` and `F` against the scanner of constant evaluation, which has no
/// whole-text scan.
fn check_as<C: Charset, F: Form>(text: &str) {
    assert_eq!(
        runtime::parse::<C, F>(text.as_bytes()),
        constant::scan::<C, F, Checked>(text),
        "{text:?} as {:?}",
        F::SCHEME
    );
}

/// [`check_as`] for each charset and form, and the scan of each level by itself.
fn check(text: &str) {
    assert_whole_agrees(text);
    check_as::<Unicode, Full>(text);
    check_as::<Unicode, Reference>(text);
    check_as::<Unicode, Relative>(text);
    check_as::<Ascii, Full>(text);
    check_as::<Ascii, Reference>(text);
    check_as::<Ascii, Relative>(text);
}

/// Whether the scan answers for `text` as an IRI, with a layout or with a fault.
fn answers(text: &str) -> bool {
    whole::<true>(text.as_bytes()) != Ends::UNSETTLED
}

/// The shapes that the scan is there for. If it left one of them to the scanner, every other test would still pass.
#[test]
fn the_scan_answers_for_common_texts() {
    if !runs() {
        return;
    }
    for text in [
        "a",
        "..",
        "#a",
        "?q=1",
        "s:",
        "//h/p",
        "/a/b/c",
        "http://a/",
        "https://a.bc/d?e",
        "http://a@b:80/c",
        "https://example.org",
        "https://example.org/a/b/c.html",
        "http://example.org?q#f",
        "http://localhost:8080/a/b",
        "http://user:secret@example.org:8042/over/there?name=ferret#nose",
        "http://user:123@example.org/over/there",
        "http://192.168.10.254/index.html",
        "http://[2001:db8::7]/c=GB?objectClass?one",
        "http://[::1]:8080",
        "file:///usr/share/doc/a%20b/readme.txt",
        "urn:isbn:0451450523",
        "urn:example:a?+b?=c#d",
        "mailto:someone@example.org",
        "tag:example.org,2026-01-01:some/thing",
        "//example.org:80/some/path",
        "../../some/other/path?with=query",
        "https://example.org/caf\u{e9}/cr\u{e8}me",
        "https://\u{4f8b}\u{3048}.\u{65e5}\u{672c}/\u{30da}\u{30fc}\u{30b8}",
        "https://example.org/\u{1f600}\u{1f601}/\u{1f680}x",
        "https://example.org/\u{ff21}\u{ff22}\u{a0}",
        "https://an-authority-of-more-than-32-bytes.example.org/a/b",
        "https://example.org/a b",
        "https://example.org/a?b=c<d",
        "https://example.org/a#b#c",
        "https://example.org/a/%zz",
    ] {
        assert!(answers(text), "{text:?}");
        // The same path, query or fragment past the first 64, 128 and 256 bytes.
        for len in [64, 128, 256].into_iter().filter(|_| !text.contains(['[', '<', ' ', '%']) && text.len() > 16) {
            let long = format!("{text}{}", "x".repeat(len));
            assert!(answers(&long), "{long:?}");
        }
    }
}

/// Texts of `len` bytes that hold every component, and texts without most of them.
fn texts(len: usize) -> impl Iterator<Item = String> {
    [
        "https://ab.cd/ef?gh=ij#kl",
        "https://u:p@ab.cd:80/ef",
        "file:///",
        "urn:a:b?+c",
        "x-y.z+1:/a//b?",
        "//ab.cd/ef/g#h?i",
        "ab/cd:ef?g:h",
    ]
    .into_iter()
    .flat_map(move |start| {
        let short: String = start.chars().take(len).collect();
        let long = format!("{start}{}", "y".repeat(len)).chars().take(len).collect();
        [short, long]
    })
}

/// The lengths where the scan changes how it loads, and those beside them.
const LENGTHS: &[usize] = &[
    1, 2, 3, 4, 5, 7, 8, 9, 15, 16, 17, 18, 24, 31, 32, 33, 47, 48, 49, 63, 64, 65, 80, 127, 128, 129, 191, 192, 193, 260,
];

/// Every ASCII byte at every place of texts of every length class.
#[test]
fn the_scan_agrees_with_the_scanner_at_every_byte() {
    for text in LENGTHS.iter().flat_map(|&len| texts(len)) {
        let mut bytes = text.into_bytes();
        for at in 0..bytes.len() {
            let before = bytes[at];
            for byte in (0..0x80).step_by(if at % 8 == 0 || bytes.len() < 40 { 1 } else { 5 }) {
                bytes[at] = byte;
                let text = str::from_utf8(&bytes).unwrap();
                assert_whole_agrees(text);
                check_as::<Ascii, Full>(text);
            }
            bytes[at] = before;
        }
    }
}

/// Two delimiters at every pair of places, so that each order and distance of them meets every step of the scan.
#[test]
fn the_scan_agrees_with_the_scanner_on_two_delimiters() {
    const PAIRS: [(u8, u8); 10] = [
        (b'#', b'#'),
        (b'?', b'#'),
        (b'#', b'?'),
        (b'?', b'/'),
        (b'%', b'#'),
        (b'%', b'%'),
        (b':', b'@'),
        (b'@', b':'),
        (b'@', b'@'),
        (b':', b':'),
    ];
    for len in [12, 16, 17, 31, 40, 64, 70, 128, 140, 200] {
        for start in ["https://ab/", "urn:ab:cd", "abcdefgh"] {
            let mut bytes = format!("{start}{}", "a".repeat(len)).into_bytes();
            bytes.truncate(len);
            for first in 0..len {
                for second in (first + 1..len).step_by(1 + len / 64) {
                    let before = (bytes[first], bytes[second]);
                    for pair in PAIRS {
                        (bytes[first], bytes[second]) = pair;
                        assert_whole_agrees(str::from_utf8(&bytes).unwrap());
                    }
                    (bytes[first], bytes[second]) = before;
                }
            }
        }
    }
}

/// Every character up to U+FFFF, and those of the other planes near the bounds of `ucschar` and `iprivate`, in the path
/// and in the query of a short and of a long text.
#[test]
fn the_scan_takes_only_the_characters_of_an_iri() {
    let near_a_bound = |character: &char| {
        let low = u32::from(*character) & 0xFFFF;
        u32::from(*character) < 0x1_0000 || !(4..=0xFFF8).contains(&low) || (0xFFC..0x1004).contains(&low)
    };
    for (index, character) in ('\u{80}'..=char::MAX).filter(near_a_bound).enumerate() {
        let filling = "a".repeat(index % 70);
        for text in [format!("http://h/{filling}{character}b"), format!("http://h/?{filling}{character}bcdefgh")] {
            assert_whole_agrees(&text);
            check_as::<Unicode, Full>(&text);
        }
    }
}

/// Every string of up to 9 of `1`, `:` and `[`, and every address of groups of up to 5 digits with one or two `::`, or
/// none, as an IP literal.
#[test]
fn the_scan_agrees_with_the_scanner_on_ip_literals() {
    for count in 0..3_usize.pow(9) {
        let mut rest = count;
        let mut address = String::new();
        while rest > 0 {
            address.push(['1', ':', '['][rest % 3]);
            rest /= 3;
        }
        check_as::<Ascii, Reference>(&format!("http://[{address}]/a"));
    }
    for groups in 0..=10 {
        for first in 0..=groups {
            for second in first..=groups {
                let mut address = String::new();
                for group in 0..groups {
                    if group > 0 || group == first {
                        address.push(':');
                    }
                    if group == first || group == second {
                        address.push(':');
                    }
                    let digits = 1 + (group + first + second) % if groups % 3 == 0 { 5 } else { 4 };
                    address.extend("12aFe".chars().take(digits));
                }
                for (start, end) in [("http://[", "]"), ("http://[", "]:80/a?b"), ("https://[", "::]/a/b/c?d#e")] {
                    check_as::<Ascii, Reference>(&format!("{start}{address}{end}"));
                }
            }
        }
    }
    assert!(is_ipv6(0b110, 0b1001, 4), "`a::b`");
    assert!(!is_ipv6(0b010, 0b1101, 4), "`a:bc`");
}

/// Pieces of identifiers, with every delimiter, faults, and characters that the scan has to look at twice.
const PIECES: &[&str] = &[
    "a",
    "bc",
    "example.org",
    "/",
    "//",
    "segment-of-a-path",
    ".",
    "z9_~",
    "0123456789abcdef",
    "ABCDEF",
    "?",
    "#",
    ":",
    "@",
    "%41",
    "%c3%A9",
    "%e4%bd%a0",
    ":80",
    "[::1]",
    "[",
    "]",
    "%",
    "%4",
    "%zz",
    " ",
    "\0",
    "\u{7f}",
    "<",
    "\"",
    "`",
    "{",
    "\\",
    "^",
    "|",
    "\u{e9}",
    "\u{4e2d}\u{6587}",
    "\u{1f600}",
    "\u{80}",
    "\u{9f}",
    "\u{a0}",
    "\u{d7ff}",
    "\u{e000}",
    "\u{f8ff}",
    "\u{f900}",
    "\u{fdcf}",
    "\u{fdd0}",
    "\u{fdef}",
    "\u{fdf0}",
    "\u{ff21}",
    "\u{ffef}",
    "\u{fff0}",
    "\u{ffff}",
    "\u{1fffd}",
    "\u{1fffe}",
    "\u{4ffe}",
    "\u{e0000}",
    "\u{e1000}",
    "\u{efffd}",
    "\u{f0000}",
    "\u{10fffd}",
];

/// What an identifier starts with.
const STARTS: &[&str] = &[
    "https://",
    "http://",
    "file://",
    "urn:",
    "urn://",
    "mailto:",
    "a.long+scheme:",
    "a-scheme-of-many-bytes://",
    "HTTPS://",
    "s:",
    "1x:",
    ":",
    "//",
    "/",
    "",
    "https://user:secret@",
    "https://a:80",
    "https://[::1]",
    "https://a.b:8080/",
];

/// Identifiers of the pieces, plain for the most part.
fn identifiers() -> impl Strategy<Value = String> {
    let plain = || select(&PIECES[..10]);
    (
        select(STARTS),
        collection::vec(plain(), 0..12),
        collection::vec(select(PIECES), 0..4),
        collection::vec(plain(), 0..12),
        collection::vec(select(PIECES), 0..3),
    )
        .prop_map(|(start, first, second, third, last)| {
            let pieces: Vec<&str> = [first, second, third, last].concat();
            format!("{start}{}", pieces.concat())
        })
}

proptest::proptest! {
    #![proptest_config(config(100_000))]

    #[test]
    fn the_scan_agrees_with_the_scanner_on_generated_texts(text in identifiers()) {
        check(&text);
    }
}
