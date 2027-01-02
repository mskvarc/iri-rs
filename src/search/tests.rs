use std::vec::Vec;

use crate::search::{self, before, contains, find, rfind, same};
#[cfg(feature = "alloc")]
use crate::search::{common_prefix, common_prefix_watching, count_beyond_ascii, count_slashes, is_ascii};

/// Texts of every length from 0 to 80: `a` throughout, with the needle `.` at each position, and with `pairs` at each
/// two of them too, and bytes close to the needle in value, with and without one. Under Miri the lengths go up to 20,
/// with at most one needle.
fn texts(pairs: bool) -> Vec<Vec<u8>> {
    let (longest, pairs) = if cfg!(miri) { (20, false) } else { (80, pairs) };
    let mut texts = Vec::new();
    for len in 0..=longest {
        texts.push(std::vec![b'a'; len]);
        for first in 0..len {
            let mut text = std::vec![b'a'; len];
            text[first] = b'.';
            texts.push(text.clone());
            for second in (first + 1..len).filter(|_| pairs) {
                let mut text = text.clone();
                text[second] = b'.';
                texts.push(text);
            }
        }
        // Bytes next to the needle in value, which an inexact word test mistakes for it.
        let mut text: Vec<u8> = (0..len).map(|at| [b'-', b'/', 0x80, 0xAE, b'.' ^ 1][at % 5]).collect();
        texts.push(text.clone());
        if len > 0 {
            text[len / 2] = b'.';
            texts.push(text);
        }
    }
    texts
}

#[test]
fn searches_agree_with_iterators() {
    for text in texts(true) {
        assert_eq!(find(&text, b'.'), text.iter().position(|&byte| byte == b'.'), "{text:?}");
        assert_eq!(rfind(&text, b'.'), text.iter().rposition(|&byte| byte == b'.'), "{text:?}");
        assert_eq!(contains(&text, b'.'), text.contains(&b'.'), "{text:?}");
        for stop in *b"/a" {
            let expected = text.iter().take_while(|&&byte| byte != stop).any(|&byte| byte == b'.');
            assert_eq!(before(&text, b'.', stop), expected, "{text:?} {stop}");
        }
    }
}

#[test]
fn same_agrees_with_equality() {
    for len in (0..=140usize).step_by(if cfg!(miri) { 35 } else { 1 }) {
        let a: Vec<u8> = (0..len).map(|at| b'a' + u8::try_from(at % 26).unwrap()).collect();
        assert!(same(&a, a.clone()));
        for at in (0..len).step_by(if cfg!(miri) { 19 } else { 1 }) {
            let mut b = a.clone();
            b[at] ^= 0x20;
            assert!(!same(&a, &b), "{len} {at}");
        }
        if len > 0 {
            assert!(!same(&a, &a[..len - 1]));
        }
    }
}

#[test]
fn holds_agrees_with_contains() {
    for text in texts(true) {
        assert_eq!(
            search::holds(&text, *b"./a"),
            [text.contains(&b'.'), text.contains(&b'/'), text.contains(&b'a')],
            "{text:?}"
        );
    }
}

#[cfg(feature = "alloc")]
#[test]
fn common_prefix_agrees_with_iterators() {
    // Only whether two bytes are equal counts here, so a second needle adds no case.
    for text in texts(false) {
        for len in [text.len(), text.len().saturating_sub(3), text.len() + 2] {
            let mut other: Vec<u8> = text.iter().copied().take(len).collect();
            other.resize(len, b'a');
            for at in 0..=len.min(text.len()) {
                if let Some(byte) = other.get_mut(at) {
                    *byte ^= 1;
                }
                let expected = text.iter().zip(&other).take_while(|(x, y)| x == y).count();
                assert_eq!(common_prefix(&text, &other), expected, "{text:?} {other:?}");
                assert_eq!(common_prefix_watching(&text, &other).0, expected, "{text:?} {other:?}");
                if let Some(byte) = other.get_mut(at) {
                    *byte ^= 1;
                }
                if cfg!(miri) {
                    break;
                }
            }
        }
    }
}

#[cfg(feature = "alloc")]
#[test]
fn is_ascii_agrees_with_the_method_of_str() {
    for len in (0..=150).step_by(if cfg!(miri) { 13 } else { 1 }) {
        for beyond in ["", "\u{80}", "\u{e9}", "\u{10ffff}", "\u{7f}"] {
            for at in (0..=len).step_by(if cfg!(miri) { 19 } else { 1 }) {
                let text = [&"a".repeat(at), beyond, &"a".repeat(len - at)].concat();
                assert_eq!(is_ascii(&text), text.is_ascii(), "{text}");
            }
        }
    }
}

#[cfg(feature = "alloc")]
#[test]
fn slashes_are_counted_and_watched() {
    for len in (0..=70).step_by(if cfg!(miri) { 9 } else { 1 }) {
        for period in (1..18).step_by(if cfg!(miri) { 5 } else { 1 }) {
            for dot in (0..=len).step_by(if cfg!(miri) { 7 } else { 1 }) {
                let mut text: Vec<u8> = (0..len).map(|at| if at % period == 0 { b'/' } else { b'a' }).collect();
                if let Some(byte) = text.get_mut(dot) {
                    *byte = b'.';
                }
                let watched = text.windows(2).any(|pair| pair == b"/.");
                assert_eq!(
                    count_slashes(&text),
                    (text.iter().map(|&byte| usize::from(byte == b'/')).sum(), watched),
                    "{text:?}"
                );
                let (shared, seen) = common_prefix_watching(&text, &text);
                assert_eq!(shared, len, "{text:?}");
                assert!(seen || !watched, "{text:?}");
                // The other text is shorter than a step of 16 bytes, and this one is longer or not.
                for cut in [9, 15].into_iter().filter(|&cut| cut <= len) {
                    let prefix = &text[..cut];
                    let (shared, seen) = common_prefix_watching(&text, prefix);
                    assert_eq!(shared, cut, "{text:?}");
                    assert!(seen || !prefix.windows(2).any(|pair| pair == b"/."), "{text:?} {cut}");
                }
            }
        }
    }
}

#[cfg(feature = "alloc")]
#[test]
fn bytes_beyond_ascii_are_counted_at_every_place() {
    for len in 0..=40 {
        for period in 1..=11 {
            let text: Vec<u8> = (0..len).map(|at| if at % period == 0 { 0x80 + at } else { 0x7F - at }).collect();
            let expected = (0..len).step_by(period.into()).count();
            assert_eq!(count_beyond_ascii(&text), expected, "{len} {period}");
        }
    }
    assert_eq!(count_beyond_ascii(&[0xFF; 1000]), 1000);
}
