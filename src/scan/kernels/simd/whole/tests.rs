use core::{iter, str};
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
        "http://[::ffff:192.0.2.1]/a",
        "http://user:secret@[2001:db8::7]:80/a",
        "https://example.org/?a=\u{e000}\u{f8ff}\u{f0000}",
        "https://example.org/a\u{e000}",
        "file:///usr/share/doc/a%20b/readme.txt",
        "urn:isbn:0451450523",
        "urn:example:a?+b?=c#d",
        "mailto:someone@example.org",
        "tag:example.org,2026-01-01:some/thing",
        "//example.org:80/some/path",
        "../../some/other/path?with=query",
        "index.php?title=a&action=edit",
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

/// Every load lies inside the text. Each text is a heap block of its own length here, so Miri reports one that does
/// not. The lengths are those around which the scan takes another way.
#[test]
fn the_scan_reads_inside_the_text() {
    let edges = [1, 3, 4, 8, 15, 16, 17, 31, 32, 33, 63, 64, 65, 97, 129];
    let (lengths, step): (Vec<usize>, usize) = if cfg!(miri) { (edges.to_vec(), 2) } else { ((1..=200).collect(), 1) };
    for len in lengths {
        for head in ["", "http://a:1", "http://a/", "urn:a:", "http://[::1]/", "a"].into_iter().step_by(step) {
            for end in ["", "?q", "%41", "#f", "\u{e9}", " ", "\u{ee80}", "%4", "@b"].into_iter().step_by(step) {
                let Some(filler) = len.checked_sub(head.len() + end.len()) else {
                    continue;
                };
                let text = [head, &"b".repeat(filler), end].concat().into_boxed_str();
                assert_whole_agrees(&text);
            }
        }
    }
}

/// Every text of 1 and 2 ASCII bytes, and every one of 3 of the bytes that a reference reads in its own way.
#[test]
fn the_scan_agrees_with_the_scanner_on_the_shortest_texts() {
    let check_bytes = |bytes: &[u8]| {
        let text = str::from_utf8(bytes).unwrap();
        assert_whole_agrees(text);
        check_as::<Unicode, Reference>(text);
        check_as::<Ascii, Full>(text);
        check_as::<Ascii, Relative>(text);
    };
    for first in 0..0x80 {
        check_bytes(&[first]);
        for second in 0..0x80 {
            check_bytes(&[first, second]);
        }
    }
    let bytes = b"/?#:@%[]a1.-+ <\x7f";
    for &first in bytes {
        for &second in bytes {
            for &third in bytes {
                check_bytes(&[first, second, third]);
            }
        }
    }
    for text in ["\u{e9}", "\u{80}", "a\u{e9}", "?\u{e9}", "#\u{e9}", "\u{4e2d}", "\u{e000}"] {
        check(text);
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
    const PAIRS: [(u8, u8); 13] = [
        (b'#', b'#'),
        (b'?', b'#'),
        (b'?', b'?'),
        (b'?', b'%'),
        (b'?', b' '),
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

/// An escape at every place of a long text, so that the end of a step cuts it, with a delimiter one to three steps on.
/// The bytes between the two are hex digits, so a step that took the wrong bytes for the digits would find some.
#[test]
fn the_scan_checks_an_escape_that_a_step_cuts() {
    for start in ["https://ab/", "https://ab/?", "ab?"] {
        for before in 0..260 {
            for escape in ["%aa", "%ay", "%ya", "%yy"] {
                for after in [60, 70, 130, 190] {
                    for delimiter in ["", "#", "?", "%aa"] {
                        assert_whole_agrees(&[start, &"a".repeat(before), escape, &"a".repeat(after), delimiter, "bc"].concat());
                    }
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

/// Every authority of up to 6 of a letter, a digit, `:` and `@`, with a path, a query or nothing after it, at the start
/// of the text and where it ends at the offsets around 32 and 64.
#[test]
fn the_scan_agrees_with_the_scanner_on_authorities() {
    for len in 0..=6 {
        for number in 0..4_usize.pow(len) {
            let authority: String = (0..len).map(|place| ['h', '8', ':', '@'][number / 4_usize.pow(place) % 4]).collect();
            for end in ["", "/", "/a/path?a=b", "?a=b/c:d@e", "#a:80/b"] {
                check_as::<Ascii, Full>(&format!("https://{authority}{end}"));
                check_as::<Ascii, Reference>(&format!("//{authority}{end}"));
                for filling in (18..=24).chain(50..=56) {
                    let filling = "f".repeat(filling);
                    check_as::<Ascii, Full>(&format!("https://{filling}{authority}{end}"));
                }
            }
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
    for address in [
        "::1.2.3.4",
        "::1.2.3.256",
        "::1.2.3",
        "::1.2.3.4.5",
        "::01.2.3.4",
        "1:2:3:4:5:6:1.2.3.4",
        "1:2:3:4:5:1.2.3.4",
        "1:2:3:4:5:6:7:1.2.3.4",
        "1::5:6:1.2.3.4",
        "1:2:3:4:5::1.2.3.4",
        "1:2:3:4:5:6::1.2.3.4",
        "1.2.3.4",
        ":1.2.3.4",
        "1.2.3.4::",
        "::1.2.3.4:5",
        "::a.2.3.4",
        "::ffff:255.255.255.255",
        "1:::1.2.3.4",
        "12345::1.2.3.4",
        "v1.a:b",
        "v.a",
        "::.",
        "::1.",
        "::1.2.3.4 ",
    ] {
        for (start, end) in [
            ("http://[", "]"),
            ("http://u:p@[", "]:80/a?b"),
            ("https://u@[", "]/a/b/c?d#e"),
            ("//@[", "]:8x"),
            ("http://a:80@[", "]"),
            ("http://a@b@[", "]/"),
        ] {
            check(&format!("{start}{address}{end}"));
        }
    }
    assert!(is_ipv6(0b110, 0b1001, 4), "`a::b`");
    assert!(!is_ipv6(0b010, 0b1101, 4), "`a:bc`");
}

/// After an authority, a `//` belongs to the path, where no second authority starts. The scan reads what follows an IP
/// literal by itself.
#[test]
fn a_path_after_an_ip_literal_may_start_with_two_slashes() {
    let long = format!("/{}", "a/path/of/more/than/64/bytes/".repeat(3));
    for start in ["http://[::1]", "http://[2001:db8::7]:8080", "//[::1]", "a.long+scheme://[::1]:"] {
        for rest in [
            "//",
            "///",
            "//a",
            "//a:b",
            "//a:80",
            "//a@b",
            "//:80",
            "//[::1]",
            "//[::1]:80",
            "//a@[::1]",
            "//%41",
            "//%4",
            "//<",
        ] {
            for tail in [
                "",
                "/a",
                "/a/path/of/more/than/16/bytes",
                "?a=b&c=d&e=f&g=h&i=j#a",
                "#a-fragment-of-many-bytes",
                &long,
            ] {
                check(&format!("{start}{rest}{tail}"));
            }
        }
    }
    let error = runtime::parse::<Unicode, Full>(b"http://[::1]//[::1]/a/path/of/many/bytes").unwrap_err();
    assert_eq!(error.offset(), 14);
}

/// Every sequence of up to 5 pieces that a scan reads in a way of its own. Each is also tried with plain bytes before
/// it, after its second piece or after its last, about as many as fill 16, 32 and 64 bytes, where the loads of the
/// levels end. After the last piece they fill more than 64 bytes, so that what follows an IP literal is a long text by
/// itself. Without optimisation the sequences have up to 4 pieces.
#[test]
fn the_scan_agrees_with_the_scanner_on_every_sequence_of_pieces() {
    const SEQUENCE: [&str; 15] = [
        "http://",
        "http:",
        "//",
        "/",
        "[::1]",
        "[v1.a]",
        "@",
        ":80",
        "?",
        "#",
        "%41",
        "%4",
        "\u{e9}",
        "\u{e000}",
        "abcdefghijklmnopqrst",
    ];
    let longest = if cfg!(debug_assertions) { 4 } else { 5 };
    let mut text = String::new();
    let mut settled = 0;
    for count in 1..=longest {
        for number in 0..SEQUENCE.len().pow(count) {
            let piece = |place: u32| SEQUENCE[number / SEQUENCE.len().pow(place) % SEQUENCE.len()];
            text.clear();
            text.extend((0..count).map(piece));
            assert_whole_agrees(&text);
            let len = text.len();
            for (offset, before) in [
                (16_usize, 0),
                (32, 0),
                (64, 0),
                (16, 2),
                (32, 2),
                (64, 2),
                (16, count),
                (32, count),
                (128, count),
            ] {
                text.clear();
                for place in 0..=count {
                    if place == before {
                        // What follows an IP literal or a port has to start with a delimiter.
                        text.push_str(if place == count { "/" } else { "" });
                        text.extend(iter::repeat_n('f', offset.saturating_sub(len / 2)));
                    }
                    if place < count {
                        text.push_str(piece(place));
                    }
                }
                assert_whole_agrees(&text);
                settled += usize::from(whole::<true>(text.as_bytes()).layout().is_some());
            }
        }
    }
    assert!(!runs() || settled > 10_000, "the scan settled only {settled} texts");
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
    "[v1.a]",
    "[",
    "]",
    "%",
    "%4",
    "%zz",
    "@[::1]",
    "[::1.2.3.4]",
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
