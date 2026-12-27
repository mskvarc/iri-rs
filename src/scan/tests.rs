use core::str;
use std::{
    format,
    string::{String, ToString},
    vec::Vec,
};

use proptest::prelude;

use crate::{
    charset::Unicode,
    error::{Component, Reason},
    form::Full,
    identifier::Identifier,
    layout::fits,
    testing::{self, Components, corpus::CORPUS, generator, outcomes},
};

/// Accepted as I, IR, U and UR with these components, and rejected as RI and RU with `UnexpectedScheme @ 0`.
const FULL: &[(&str, Components<'static>)] = &[
    ("http://a/b", (Some("http"), Some("a"), "/b", None, None)),
    (
        "HTTP://user@Example.COM:8042/over/there?name=ferret#nose",
        (Some("HTTP"), Some("user@Example.COM:8042"), "/over/there", Some("name=ferret"), Some("nose")),
    ),
    (
        "urn:example:weather/zurich?+ttl=60?=lang=en#frag",
        (Some("urn"), None, "example:weather/zurich", Some("+ttl=60?=lang=en"), Some("frag")),
    ),
    ("foo:a/../b", (Some("foo"), None, "a/../b", None, None)),
    ("http://[::1]:80/%7e", (Some("http"), Some("[::1]:80"), "/%7e", None, None)),
    ("s:", (Some("s"), None, "", None, None)),
    ("file:///etc/hosts", (Some("file"), Some(""), "/etc/hosts", None, None)),
    ("mailto:a@b.example", (Some("mailto"), None, "a@b.example", None, None)),
    (
        "tag:example.com,2026-01-01:foo/bar",
        (Some("tag"), None, "example.com,2026-01-01:foo/bar", None, None),
    ),
    ("foo://", (Some("foo"), Some(""), "", None, None)),
];

/// Accepted as I, IR, U and UR, and rejected as RI and RU with `UnexpectedScheme @ 0`.
const FULL_ACCEPTED: &[&str] = &["http://a:/", "http://a:99999/", "http://u:p@h", "x:/a:b", "http://[v1.abc]/", "http://[V7.x:y]"];

/// Accepted as IR, RI, UR and RU with these components, and rejected as I and U with `MissingScheme @ 0`.
const RELATIVE: &[(&str, Components<'static>)] = &[
    ("", (None, None, "", None, None)),
    ("../a", (None, None, "../a", None, None)),
    ("./%7E", (None, None, "./%7E", None, None)),
    ("?q", (None, None, "", Some("q"), None)),
    ("#f", (None, None, "", None, Some("f"))),
    ("?", (None, None, "", Some(""), None)),
    ("#", (None, None, "", None, Some(""))),
    ("//host/p", (None, Some("host"), "/p", None, None)),
    ("//", (None, Some(""), "", None, None)),
    ("a/b?c#d", (None, None, "a/b", Some("c"), Some("d"))),
    ("a#b:c", (None, None, "a", None, Some("b:c"))),
    ("./a:b", (None, None, "./a:b", None, None)),
    ("a?b:c", (None, None, "a", Some("b:c"), None)),
    ("a/b:c", (None, None, "a/b:c", None, None)),
    ("/rel", (None, None, "/rel", None, None)),
];

#[test]
fn parse_accepts_and_splits_every_production() {
    for (text, components) in FULL {
        let [i, ir, ri, u, ur, ru] = outcomes(text);
        for (production, outcome) in [("I", i), ("IR", ir), ("U", u), ("UR", ur)] {
            assert_eq!(outcome, Ok(*components), "{text:?} as {production}");
        }
        for (production, outcome) in [("RI", ri), ("RU", ru)] {
            assert_eq!(outcome, Err((Reason::UnexpectedScheme, 0)), "{text:?} as {production}");
        }
    }
    for text in FULL_ACCEPTED {
        let [i, ir, ri, u, ur, ru] = outcomes(text);
        for (production, outcome) in [("I", i), ("IR", ir), ("U", u), ("UR", ur)] {
            assert!(outcome.is_ok(), "{text:?} as {production}: {outcome:?}");
        }
        for (production, outcome) in [("RI", ri), ("RU", ru)] {
            assert_eq!(outcome, Err((Reason::UnexpectedScheme, 0)), "{text:?} as {production}");
        }
    }
    for (text, components) in RELATIVE {
        let [i, ir, ri, u, ur, ru] = outcomes(text);
        for (production, outcome) in [("IR", ir), ("RI", ri), ("UR", ur), ("RU", ru)] {
            assert_eq!(outcome, Ok(*components), "{text:?} as {production}");
        }
        for (production, outcome) in [("I", i), ("U", u)] {
            assert_eq!(outcome, Err((Reason::MissingScheme, 0)), "{text:?} as {production}");
        }
    }
}

#[test]
fn parse_accepts_characters_beyond_ascii_only_in_an_iri() {
    let [i, ir, _, u, ur, _] = outcomes("https://b\u{fc}cher.example/caf\u{e9}");
    assert!(i.is_ok() && ir.is_ok());
    let expected = Err((
        Reason::NotAscii {
            character: '\u{fc}',
            component: Component::Host,
        },
        9,
    ));
    assert_eq!((u, ur), (expected, expected));

    let [i, ir, _, u, ur, _] = outcomes("http://x/?\u{E000}");
    assert!(i.is_ok() && ir.is_ok(), "iprivate is allowed in a query");
    let expected = Err((
        Reason::NotAscii {
            character: '\u{E000}',
            component: Component::Query,
        },
        10,
    ));
    assert_eq!((u, ur), (expected, expected));

    let [i, ir, ri, u, ur, ru] = outcomes("caf\u{e9}?\u{e9}");
    assert!(ir.is_ok() && ri.is_ok());
    let expected = Err((
        Reason::NotAscii {
            character: '\u{e9}',
            component: Component::Path,
        },
        3,
    ));
    assert_eq!((ur, ru), (expected, expected));
    assert_eq!((i, u), (Err((Reason::MissingScheme, 0)), Err((Reason::MissingScheme, 0))));

    let [i, ir, _, u, ur, _] = outcomes("http://\u{e9}/");
    assert!(i.is_ok() && ir.is_ok());
    let expected = Err((
        Reason::NotAscii {
            character: '\u{e9}',
            component: Component::Host,
        },
        7,
    ));
    assert_eq!((u, ur), (expected, expected));
}

/// The character class rejection of `character` in `component`.
const fn invalid(character: char, component: Component) -> Reason {
    Reason::InvalidCharacter { character, component }
}

/// Rejected as every production with this error, and as RI and RU with `UnexpectedScheme @ 0` (each has a valid
/// scheme).
const REJECTED: &[(&str, Reason, usize)] = &[
    ("http://host name", invalid(' ', Component::Host), 11),
    ("http://host\0name", invalid('\0', Component::Host), 11),
    ("http://[::1", Reason::UnclosedIpLiteral, 7),
    ("http://ho st/path", invalid(' ', Component::Host), 9),
    ("http://host/pa th", invalid(' ', Component::Path), 14),
    ("http://host?qu ery", invalid(' ', Component::Query), 14),
    ("http://host#fra gment", invalid(' ', Component::Fragment), 15),
    ("http://a/%GG", Reason::InvalidPercentEncoding { component: Component::Path }, 9),
    ("http://a/%4", Reason::InvalidPercentEncoding { component: Component::Path }, 9),
    ("http://a/%", Reason::InvalidPercentEncoding { component: Component::Path }, 9),
    ("http://[::zzz]", Reason::InvalidIpv6Address, 7),
    ("http://[v.x]", Reason::InvalidIpvFuture, 7),
    ("http://[v1.]", Reason::InvalidIpvFuture, 7),
    ("http://[]", Reason::InvalidIpv6Address, 7),
    ("http://[::1]x", invalid('x', Component::Host), 12),
    ("http://a:8x", invalid('x', Component::Port), 10),
    ("http://a:1:2", invalid(':', Component::Port), 10),
    ("http://a@b@c", invalid('@', Component::Host), 10),
    ("http://a/b#c#d", invalid('#', Component::Fragment), 12),
    ("http://a/[", invalid('[', Component::Path), 9),
    ("http://a/b\\c", invalid('\\', Component::Path), 10),
];

#[test]
fn parse_rejects_with_reason_and_offset() {
    for &(text, reason, offset) in REJECTED {
        let [i, ir, ri, u, ur, ru] = outcomes(text);
        for (production, outcome) in [("I", i), ("IR", ir), ("U", u), ("UR", ur)] {
            assert_eq!(outcome, Err((reason, offset)), "{text:?} as {production}");
        }
        for (production, outcome) in [("RI", ri), ("RU", ru)] {
            assert_eq!(outcome, Err((Reason::UnexpectedScheme, 0)), "{text:?} as {production}");
        }
    }
}

/// Text before an `@` is user info, so an error in it names the user info, whatever the host rule or the port rule said
/// of it first. Without an `@` the same characters are an error of the host or the port.
#[test]
fn an_error_before_an_at_sign_is_one_of_the_user_info() {
    let malformed = |component| Reason::InvalidPercentEncoding { component };
    for (text, reason, offset) in [
        // Stopped by the host rule.
        ("http://a b@h", invalid(' ', Component::UserInfo), 8),
        ("http://a b", invalid(' ', Component::Host), 8),
        ("http://%zz@h", malformed(Component::UserInfo), 7),
        ("http://%zz", malformed(Component::Host), 7),
        ("http://a%4@h", malformed(Component::UserInfo), 8),
        // Stopped after a `:`, by the user info rule.
        ("http://a:b c@h", invalid(' ', Component::UserInfo), 10),
        ("http://a:b c", invalid('b', Component::Port), 9),
        ("http://a:%zz@h", malformed(Component::UserInfo), 9),
        ("http://a:%zz", invalid('%', Component::Port), 9),
        ("http://a:1 @h", invalid(' ', Component::UserInfo), 10),
        ("http://a:1 ", invalid(' ', Component::Port), 10),
        // An IP literal is no user info.
        ("http://[::1]@h", invalid('[', Component::UserInfo), 7),
        ("http://[x@h", invalid('[', Component::UserInfo), 7),
        ("http://[::1]x", invalid('x', Component::Host), 12),
        // The `@` of the path does not make the authority one with user info.
        ("http://a b/@", invalid(' ', Component::Host), 8),
        ("http://a:b/@", invalid('b', Component::Port), 9),
        ("http://a:b?@", invalid('b', Component::Port), 9),
        ("http://a:b#@", invalid('b', Component::Port), 9),
    ] {
        let [i, ir, _, u, ur, _] = outcomes(text);
        for (production, outcome) in [("I", i), ("IR", ir), ("U", u), ("UR", ur)] {
            assert_eq!(outcome, Err((reason, offset)), "{text:?} as {production}");
        }
    }
    let [i, _, _, u, _, _] = outcomes("http://\u{e000}@h");
    assert_eq!(i, Err((invalid('\u{e000}', Component::UserInfo), 7)));
    let not_ascii = Reason::NotAscii {
        character: '\u{e000}',
        component: Component::UserInfo,
    };
    assert_eq!(u, Err((not_ascii, 7)));
}

/// The characters at each end of the ranges of `ucschar` and `iprivate`, and beside them, one for every kind of lead
/// byte that the scanner settles in its own way.
const EDGES: &[char] = &[
    '\u{80}',
    '\u{9f}',
    '\u{a0}',
    '\u{bf}',
    '\u{c0}',
    '\u{7ff}',
    '\u{800}',
    '\u{fff}',
    '\u{1000}',
    '\u{d7ff}',
    '\u{e000}',
    '\u{f8ff}',
    '\u{f900}',
    '\u{fdcf}',
    '\u{fdd0}',
    '\u{fdef}',
    '\u{fdf0}',
    '\u{ffef}',
    '\u{fff0}',
    '\u{ffff}',
    '\u{10000}',
    '\u{1fffd}',
    '\u{1fffe}',
    '\u{dffff}',
    '\u{e0000}',
    '\u{e1000}',
    '\u{efffd}',
    '\u{effff}',
    '\u{f0000}',
    '\u{ffffd}',
    '\u{ffffe}',
    '\u{100000}',
    '\u{10fffd}',
    '\u{10ffff}',
];

/// Whether an IRI may hold `character` in its path, and in its query, after the ABNF of RFC 3987 section 2.2.
fn allowed(character: char) -> (bool, bool) {
    let code = u32::from(character);
    let ucschar = matches!(code, 0xA0..=0xD7FF | 0xF900..=0xFDCF | 0xFDF0..=0xFFEF)
        || (0x1_0000..=0xE_FFFF).contains(&code) && code & 0xFFFF <= 0xFFFD && !(0xE_0000..0xE_1000).contains(&code);
    let iprivate = matches!(code, 0xE000..=0xF8FF | 0xF_0000..=0xF_FFFD | 0x10_0000..=0x10_FFFD);
    (ucschar, ucschar || iprivate)
}

/// Each edge character at each place of a run that holds an escape or a character beyond ASCII before it, so that the
/// kernels which run on past those meet it at every place of their steps.
#[test]
fn a_run_stops_at_the_characters_an_iri_may_not_hold() {
    for &character in EDGES {
        let (in_path, in_query) = allowed(character);
        for (before, len) in [("%41", 3), ("\u{e9}", 2), ("\u{4e2d}", 3)] {
            for gap in (0..40).step_by(if cfg!(miri) { 13 } else { 1 }) {
                for tail in [0, 40] {
                    let run = format!("{before}{}{character}{}", "a".repeat(gap), "a".repeat(tail));
                    let offset = 9 + len + gap;
                    let expected = |allowed, component, offset| if allowed { Ok(()) } else { Err((invalid(character, component), offset)) };
                    let [path, ..] = outcomes(&format!("http://h/{run}")).map(|outcome| outcome.map(|_| ()));
                    assert_eq!(path, expected(in_path, Component::Path, offset), "{run:?} as a path");
                    let [query, ..] = outcomes(&format!("http://h?{run}")).map(|outcome| outcome.map(|_| ()));
                    assert_eq!(query, expected(in_query, Component::Query, offset), "{run:?} as a query");
                }
            }
        }
    }
}

#[test]
fn parse_rejects_by_charset() {
    for (text, character, component, offset) in [
        ("http://a/\u{FFFF}", '\u{FFFF}', Component::Path, 9),
        ("http://a/\u{E000}", '\u{E000}', Component::Path, 9),
        ("http://x/#\u{E000}", '\u{E000}', Component::Fragment, 10),
    ] {
        let [i, ir, _, u, ur, _] = outcomes(text);
        let expected = Err((invalid(character, component), offset));
        assert_eq!((i, ir), (expected, expected), "{text:?} as I and IR");
        let expected = Err((Reason::NotAscii { character, component }, offset));
        assert_eq!((u, ur), (expected, expected), "{text:?} as U and UR");
    }
}

#[test]
fn parse_rejects_a_scheme_by_form() {
    for (text, full, relative) in [
        ("htt p://host", (invalid(' ', Component::Scheme), 3), (Reason::ColonInFirstSegment, 5)),
        ("1ab:c", (invalid('1', Component::Scheme), 0), (Reason::ColonInFirstSegment, 3)),
        (":foo", (Reason::EmptyScheme, 0), (Reason::ColonInFirstSegment, 0)),
    ] {
        let [i, ir, ri, u, ur, ru] = outcomes(text);
        for (production, outcome) in [("I", i), ("IR", ir), ("U", u), ("UR", ur)] {
            assert_eq!(outcome, Err(full), "{text:?} as {production}");
        }
        for (production, outcome) in [("RI", ri), ("RU", ru)] {
            assert_eq!(outcome, Err(relative), "{text:?} as {production}");
        }
    }
    let [i, ir, ri, u, ur, ru] = outcomes("a:b");
    assert!(i.is_ok() && ir.is_ok() && u.is_ok() && ur.is_ok());
    assert_eq!((ri, ru), (Err((Reason::UnexpectedScheme, 0)), Err((Reason::UnexpectedScheme, 0))));
    let [i, ir, ri, u, ur, ru] = outcomes("?a#b#");
    for (production, outcome) in [("IR", ir), ("RI", ri), ("UR", ur), ("RU", ru)] {
        assert_eq!(outcome, Err((invalid('#', Component::Fragment), 4)), "?a#b# as {production}");
    }
    assert_eq!((i, u), (Err((Reason::MissingScheme, 0)), Err((Reason::MissingScheme, 0))));
}

#[test]
fn ipv6_literals_follow_the_rfc_3986_abnf() {
    for literal in [
        "::",
        "::1",
        "1::",
        "1:2:3:4:5:6:7:8",
        "1:2:3:4:5:6:7::",
        "::2:3:4:5:6:7:8",
        "1:2:3:4:5:6:1.2.3.4",
        "::ffff:1.2.3.4",
        "fe80::1",
        "ABCD:ef01::",
    ] {
        let text = format!("http://[{literal}]/");
        for outcome in outcomes(&text).into_iter().take(2) {
            assert!(outcome.is_ok(), "{literal:?}: {outcome:?}");
        }
    }
    for literal in [
        "1:2:3:4:5:6:7:8:9",
        "1::2::3",
        "12345::",
        ":1",
        "1:",
        "1.2.3.4",
        "::01.2.3.4",
        "::1.2.3",
        "::256.1.1.1",
        "g::",
        "1:2:3:4:5:6:7:8::",
        "::1%eth0",
    ] {
        let text = format!("http://[{literal}]/");
        for outcome in outcomes(&text).into_iter().take(2) {
            assert_eq!(outcome, Err((Reason::InvalidIpv6Address, 7)), "{literal:?}");
        }
    }
}

#[test]
fn error_display_names_reason_and_offset() {
    let error = Identifier::<&str, Unicode, Full>::parse("http://host name").unwrap_err();
    assert_eq!(error.to_string(), "' ' is not allowed in the host at byte 11");
}

#[cfg(feature = "alloc")]
#[test]
fn a_rejected_string_comes_back_with_its_production() {
    let error = Identifier::<String, Unicode, Full>::try_from("http://host name".to_string()).unwrap_err();
    assert_eq!(error.to_string(), "invalid IRI: ' ' is not allowed in the host at byte 11");
    assert_eq!(error.into_input(), "http://host name");
}

#[cfg(target_pointer_width = "64")]
#[test]
fn length_check_allows_exactly_u32_max() {
    assert!(fits(u32::MAX as usize));
    assert!(!fits(u32::MAX as usize + 1));
}

proptest::proptest! {
    #![proptest_config(testing::config(2000))]

    #[test]
    fn runtime_and_const_scanners_agree(text in generator::identifiers()) {
        let _ = outcomes(&text);
    }

    #[test]
    fn runtime_and_const_scanners_agree_on_any_string(text in prelude::any::<String>()) {
        let _ = outcomes(&text);
    }
}

#[test]
fn runtime_and_const_scanners_agree_on_the_corpus() {
    for text in CORPUS {
        let _ = outcomes(text);
    }
}

/// Texts of 15 to 65 bytes, each with every component and every delimiter. A delimiter put at a position starts a skip
/// there, so the skips meet every remaining length up to the text's, among them 16 and 32, where the run-time kernels
/// change their steps.
fn boundary_texts() -> Vec<String> {
    let mut texts: Vec<String> = [
        "mailto:someone@example.com",
        "urn:isbn:0451450523#x%41",
        "//u:p@host.example:8080/a?q",
        "a/b:c/d/e/f?g=h#i",
        "foo://h/%41%42/%7e?%2f=%3F#%23",
    ]
    .iter()
    .map(|text| (*text).into())
    .collect();
    for len in [15, 16, 17, 31, 32, 33, 47, 63, 64, 65] {
        // The authority, the query and the fragment take 13 or 17 bytes, and path bytes fill the rest.
        let head = if len >= 20 { "http://u@h:8/" } else { "http://h/" };
        let path: String = "ab/c%41".chars().cycle().take(len - head.len() - 4).collect();
        texts.push(format!("{head}{path}?q#f"));
    }
    texts
}

/// Every ASCII byte at every position of texts around the lengths where the skip kernels change, as the six
/// productions. The run-time scanner, with its SIMD kernels, must answer as the const scanner does.
#[test]
fn runtime_and_const_scanners_agree_at_every_byte() {
    for text in boundary_texts() {
        let mut bytes = text.into_bytes();
        for at in 0..bytes.len() {
            let original = bytes[at];
            for byte in (0..0x80u8).step_by(if cfg!(miri) { 17 } else { 1 }) {
                bytes[at] = byte;
                if let Ok(mutated) = str::from_utf8(&bytes) {
                    let _ = outcomes(mutated);
                }
            }
            bytes[at] = original;
        }
    }
}
