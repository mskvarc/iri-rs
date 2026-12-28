use std::{format, string::String};

use crate::append::{Writer, append};

/// The lengths that cover every size class of the copy, its overlapping steps, and the call of `memcpy`.
const LENGTHS: usize = if cfg!(miri) { 70 } else { 100 };

#[test]
fn a_text_is_appended_whole() {
    let text: String = ('!'..='~').cycle().take(LENGTHS).collect();
    for len in 0..=LENGTHS {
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
    for first in (0..=LENGTHS).step_by(3) {
        for second in (0..=LENGTHS).step_by(if cfg!(miri) { 9 } else { 1 }) {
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
}

#[test]
#[should_panic(expected = "the room for a text was counted before it")]
fn a_writer_never_grows() {
    let mut writer = Writer::with_room(3);
    let room = writer.finish().capacity();
    writer = Writer::with_room(room);
    writer.append::<false>(&"a".repeat(room + 1));
}

#[test]
fn a_slash_before_a_dot_is_seen_at_every_place() {
    let watch = |text: &str| Writer::with_room(text.len()).append::<true>(text);
    for len in (0..=LENGTHS).step_by(if cfg!(miri) { 7 } else { 1 }) {
        // Neither byte alone counts, nor do the two in the other order.
        for filler in ["a", "/", "."] {
            assert!(!watch(&filler.repeat(len)), "{len} of {filler}");
        }
        for at in 0..len.saturating_sub(1) {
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
    for len in 0..=LENGTHS {
        let text = "\u{e9}/.".repeat(len).into_boxed_str();
        let mut out = Writer::with_room(text.len());
        out.append::<true>(&text);
        assert_eq!(*out.finish(), *text);
        let mut out = String::with_capacity(text.len());
        append(&mut out, &text);
        assert_eq!(*out, *text);
    }
}
