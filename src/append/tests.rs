use std::{
    format,
    panic::{self, AssertUnwindSafe},
    string::String,
    vec::Vec,
};

use crate::append::{Writer, append, append_lowercase, append_normal_escapes};

/// The lengths that cover every size class of the copy, its overlapping steps, and the call of `memcpy`.
const LENGTHS: usize = if cfg!(miri) { 70 } else { 100 };

/// The lengths to test. Under Miri they are the short ones and those around each multiple of a step of 16.
fn lengths() -> impl Iterator<Item = usize> {
    (0..=LENGTHS).filter(|len| !cfg!(miri) || *len < 9 || matches!(len % 16, 0 | 1 | 15))
}

#[test]
fn a_text_is_appended_whole() {
    let text: String = ('!'..='~').cycle().take(LENGTHS).collect();
    for len in lengths() {
        for start in [0, 1, 7] {
            let part = text.get(start.min(len)..len).unwrap();
            for capacity in [0, part.len() + 3, 200] {
                let mut out = String::with_capacity(capacity);
                out.push_str("abc");
                append(&mut out, part);
                assert_eq!(out, format!("abc{part}"), "{len} {start} {capacity}");
                append(&mut out, part);
                assert_eq!(out, format!("abc{part}{part}"), "{len} {start} {capacity}");
            }
        }
    }
}

#[test]
fn a_writer_takes_what_it_has_room_for() {
    let text: String = ('!'..='~').cycle().take(LENGTHS).collect();
    for first in lengths().step_by(3) {
        for second in lengths() {
            let (first, second) = (text.get(..first).unwrap(), text.get(..second).unwrap());
            let room = first.len() + second.len();
            for mut writer in [
                Writer::with_room(room),
                Writer::reusing(String::from("junk"), room),
                Writer::reusing(String::with_capacity(300), room),
            ] {
                assert!(!writer.append::<false>(first));
                assert_eq!(writer.append::<true>(second), second.contains("/."));
                assert_eq!(writer.len(), room);
                assert_eq!(writer.finish(), format!("{first}{second}"));
            }
        }
    }
    let kept = Writer::reusing(String::with_capacity(300), 10).finish();
    assert_eq!((kept.as_str(), kept.capacity()), ("", 300));
    let full = Writer::reusing(String::with_capacity(300), 300).finish();
    assert_eq!((full.as_str(), full.capacity()), ("", 300));
}

#[test]
fn a_writer_never_grows() {
    let mut writer = Writer::reusing(String::with_capacity(3), 3);
    let long = "a".repeat(400);
    let grown = panic::catch_unwind(AssertUnwindSafe(|| writer.append::<false>(&long)));
    let message = grown.unwrap_err();
    assert_eq!(message.downcast_ref::<&str>(), Some(&"the room for a text was counted before it"));
    assert_eq!(writer.finish(), "");
}

#[test]
fn a_text_is_appended_in_lowercase() {
    let text: String = ('@'..='\u{ff}').cycle().take(LENGTHS).collect();
    for (len, _) in text.char_indices() {
        let part = text.get(len..).unwrap();
        let mut out = String::from("ABC");
        append_lowercase(&mut out, part);
        assert_eq!(out, format!("ABC{}", part.to_ascii_lowercase()));
        let part = text.get(..len).unwrap();
        let mut out = String::with_capacity(len);
        append_lowercase(&mut out, part);
        assert_eq!(out, part.to_ascii_lowercase());
    }
}

#[test]
fn a_slash_before_a_dot_is_seen_at_every_place() {
    let watch = |text: &str| {
        let mut writer = Writer::with_room(text.len());
        let found = writer.append::<true>(text);
        assert_eq!(writer.finish(), text);
        found
    };
    for len in lengths() {
        // Neither byte alone counts, nor do the two in the other order.
        for filler in ["a", "/", "."] {
            assert!(!watch(&filler.repeat(len)), "{len} of {filler}");
        }
        for at in (0..len.saturating_sub(1)).step_by(if cfg!(miri) { 7 } else { 1 }) {
            let text = format!("{}/.{}", "a".repeat(at), "a".repeat(len - at - 2));
            assert!(watch(&text), "{text}");
            let text = text.replace("/.", "./");
            assert!(!watch(&text), "{text}");
        }
    }
}

#[test]
fn an_appended_text_ends_where_its_memory_ends() {
    // Each text and each buffer is an allocation of its exact length, so Miri and the sanitizers see a step that
    // leaves one of them.
    for len in lengths() {
        let text = "\u{e9}/.".repeat(len).into_boxed_str();
        let mut out = Writer::with_room(text.len());
        out.append::<true>(&text);
        assert_eq!(*out.finish(), *text);
        let mut out = String::with_capacity(text.len());
        append(&mut out, &text);
        assert_eq!(*out, *text);
        let mut out = String::with_capacity(text.len());
        append_normal_escapes(&mut out, &text);
        assert_eq!(*out, *text);
        let mut out = String::with_capacity(text.len());
        append_lowercase(&mut out, &text);
        assert_eq!(*out, *text);
    }
}

#[test]
fn escapes_take_their_normal_form() {
    for (text, expected) in [
        ("", ""),
        ("%41%5a%61%7A%30%39%2d%2E%5f%7e", "AZaz09-._~"),
        ("%2f%c3%A9%3a%00%fF", "%2F%C3%A9%3A%00%FF"),
        (
            "caf\u{e9}%7e\u{65e5}\u{672c}\u{8a9e}%e6%97%a5 and a longer tail",
            "caf\u{e9}~\u{65e5}\u{672c}\u{8a9e}%E6%97%A5 and a longer tail",
        ),
        // No valid text holds these.
        ("%", "%"),
        ("%4", "%4"),
        ("%4g%g4%\u{e9}\u{e9}", "%4g%g4%\u{e9}\u{e9}"),
        ("%%41", "%A"),
        // The neighbours of the hex digits.
        ("%4/%4:%4@%4G%4`%:4%@1%`1", "%4/%4:%4@%4G%4`%:4%@1%`1"),
    ] {
        // The same escapes at every place of a step.
        for before in (0..20).step_by(if cfg!(miri) { 6 } else { 1 }) {
            for after in [0, 1, 17] {
                let (before, after) = ("b".repeat(before), "\u{e9}".repeat(after));
                let mut out = String::from("x");
                append_normal_escapes(&mut out, &[before.as_str(), text, after.as_str()].concat());
                assert_eq!(out, format!("x{before}{expected}{after}"), "{text:?}");
            }
        }
    }
}

#[test]
fn every_escape_takes_its_normal_form() {
    for byte in 0..=u8::MAX {
        let upper = format!("%{byte:02X}");
        let unreserved = byte.is_ascii_alphanumeric() || b"-._~".contains(&byte);
        let expected = if unreserved { String::from(char::from(byte)) } else { upper.clone() };
        for text in [upper, format!("%{byte:02x}")] {
            let mut out = String::new();
            append_normal_escapes(&mut out, &text);
            assert_eq!(out, expected, "{text}");
        }
    }
    let every: Vec<String> = (0..=u8::MAX).map(|byte| format!("%{byte:02X}")).collect();
    let mut out = String::new();
    append_normal_escapes(&mut out, &every.concat());
    assert_eq!(out.len(), 256 * 3 - 66 * 2);
}
