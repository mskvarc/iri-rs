use std::{format, string::String};

use crate::identifier::normalize::glance::{Glance, Head, glance, has_normal_escapes};

/// What `text` holds, byte by byte.
fn slowly(text: &str, head: usize) -> Glance {
    let bytes = text.as_bytes();
    Glance {
        escapes: bytes.contains(&b'%'),
        dots: text.contains("/."),
        head: if bytes[..head].iter().any(|byte| b"@%[".contains(byte)) {
            Head::Special
        } else if bytes[..head].iter().any(u8::is_ascii_uppercase) {
            Head::Uppercase
        } else {
            Head::Normal
        },
    }
}

#[test]
fn a_glance_sees_every_place() {
    for len in (0..=50).step_by(if cfg!(miri) { 9 } else { 1 }) {
        for piece in ["", "%", "/.", "./", "A", "Z", "[", "@", "\u{e9}"] {
            for at in 0..=len {
                let text = [&"a".repeat(at), piece, &"a".repeat(len - at)].concat();
                for head in [0, at, (at + 1).min(text.len()), text.len()] {
                    assert_eq!(glance(&text, head), slowly(&text, head), "{text} {head}");
                }
            }
        }
    }
}

#[test]
fn a_normal_escape_is_told_from_any_other() {
    for byte in (0..=u8::MAX).step_by(if cfg!(miri) { 11 } else { 1 }) {
        let unreserved = byte.is_ascii_alphanumeric() || b"-._~".contains(&byte);
        let (upper, lower) = (format!("%{byte:02X}"), format!("%{byte:02x}"));
        for before in (0..20).step_by(if cfg!(miri) { 6 } else { 1 }) {
            for after in [0, 1, 17] {
                let around = |escape: &str| [&"b".repeat(before), escape, &"b".repeat(after)].concat();
                assert_eq!(has_normal_escapes(&around(&upper)), !unreserved, "{upper}");
                assert_eq!(has_normal_escapes(&around(&lower)), !unreserved && upper == lower, "{lower}");
            }
        }
    }
    assert!(has_normal_escapes(""));
    assert!(has_normal_escapes(&"%C3%A9".repeat(9)));
    for cut in ["%", "%C"] {
        assert!(!has_normal_escapes(cut), "{cut}");
        assert!(!has_normal_escapes(&[&"a".repeat(30), cut].concat()), "{cut}");
    }
    let long: String = "/%2Fa".repeat(40);
    assert!(has_normal_escapes(&long));
    assert!(!has_normal_escapes(&[&long, "%2f"].concat()));
}
