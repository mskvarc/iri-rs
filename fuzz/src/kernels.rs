//! The checks of `kernels_any`.

use std::str;

use iri_rs::{
    Identifier,
    charset::{Ascii, Charset, Unicode},
    form::{Full, Reference, Relative},
};

use iri_rs::fuzzing::{kernels_agree, whole_scan_agrees};

use crate::{calls::FormCalls, parse::assert_const_agrees};

/// The pieces of a text that the whole-text scan reads in a way of its own.
const PIECES: [&str; 16] = [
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
    "a",
    ":",
];

/// The text of the pieces that the low four bits of each byte pick. The high bits say how often the `a` comes, once to
/// 16 times.
fn sequence(data: &[u8]) -> String {
    data.iter()
        .take(64)
        .filter_map(|&byte| {
            let piece = PIECES.get(usize::from(byte % 16))?;
            Some(piece.repeat(if *piece == "a" { usize::from(byte / 16) + 1 } else { 1 }))
        })
        .collect()
}

/// Parses `text` as the production of `C` and `F` with `parse` and `parse_const`, and checks that they agree.
fn kernels_as<C: Charset, F: FormCalls>(text: &str) {
    assert_const_agrees(text, &Identifier::<&str, C, F>::parse(text));
}

/// Checks the class-skip kernels through the public API, since they are private to iri-rs. The first byte selects a
/// character class, and the other bytes, made UTF-8 with `from_utf8_lossy`, become the component of that class inside a
/// fixed identifier.
///
/// | First byte modulo 5 | Class | Text |
/// |---|---|---|
/// | 0 | path | `http://h/` and the bytes |
/// | 1 | query | `http://h/p?` and the bytes |
/// | 2 | fragment | `http://h/p#` and the bytes |
/// | 3 | user info | `http://`, the bytes and `@h/p` |
/// | 4 | reg-name | `http://`, the bytes and `/p` |
///
/// `parse` sends the longer class skips to the SIMD kernel of the host, and `parse_const`, called at run time, runs the
/// table and SWAR kernels. The two return the same components or the same error, for the text as a full identifier and
/// as a reference, and for the text without `http:` as a relative reference, each as an IRI and as a URI.
///
/// Each of these texts, and the bytes made UTF-8 alone, also goes to the whole-text scan of every level that the host
/// supports, and so does a text of the pieces that the bytes pick, because random bytes seldom make two IP literals or
/// a long user info. A layout that the scan gives is that of `parse_const` and fits the text, which the accessors rely
/// on.
///
/// The bytes themselves also go to the private kernels through the hidden `fuzzing` module of iri-rs: the first byte
/// modulo 8 picks a class, and every kernel the host supports, from every start, returns what the table kernel returns.
///
/// # Panics
///
/// When the two scanners disagree, or a kernel disagrees with the table.
pub fn kernels_any(data: &[u8]) {
    let Some((&selector, rest)) = data.split_first() else { return };
    kernels_agree(selector, rest);
    let body = String::from_utf8_lossy(rest);
    let text = match selector % 5 {
        0 => format!("http://h/{body}"),
        1 => format!("http://h/p?{body}"),
        2 => format!("http://h/p#{body}"),
        3 => format!("http://{body}@h/p"),
        _ => format!("http://{body}/p"),
    };
    whole_scan_agrees(&text);
    whole_scan_agrees(&body);
    whole_scan_agrees(&sequence(rest));
    kernels_as::<Unicode, Full>(&text);
    kernels_as::<Unicode, Reference>(&text);
    kernels_as::<Ascii, Full>(&text);
    kernels_as::<Ascii, Reference>(&text);
    if let Some(relative) = text.strip_prefix("http:") {
        whole_scan_agrees(relative);
        kernels_as::<Unicode, Relative>(relative);
        kernels_as::<Ascii, Relative>(relative);
    }
}
