use crate::scan::class::{CLASS, DIGIT, HEX, PATH, QUERY, REG_NAME, SCHEME, SEGMENT, USER_INFO, is, is_iprivate, is_ucschar};

/// Whether `byte` is `unreserved`.
const fn unreserved(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~')
}

/// Whether `byte` is `sub-delims`.
const fn sub_delim(byte: u8) -> bool {
    matches!(byte, b'!' | b'$' | b'&' | b'\'' | b'(' | b')' | b'*' | b'+' | b',' | b';' | b'=')
}

/// A class and the rule of RFC 3986 that says which bytes it holds.
type Rule = (u8, fn(u8) -> bool);

#[test]
fn classes_follow_rfc_3986() {
    let rules: [Rule; 8] = [
        (SCHEME, |byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'-' | b'.')),
        (REG_NAME, |byte| unreserved(byte) || sub_delim(byte)),
        (USER_INFO, |byte| unreserved(byte) || sub_delim(byte) || byte == b':'),
        (SEGMENT, |byte| unreserved(byte) || sub_delim(byte) || matches!(byte, b':' | b'@')),
        (PATH, |byte| unreserved(byte) || sub_delim(byte) || matches!(byte, b':' | b'@' | b'/')),
        (QUERY, |byte| unreserved(byte) || sub_delim(byte) || matches!(byte, b':' | b'@' | b'/' | b'?')),
        (HEX, |byte| byte.is_ascii_hexdigit()),
        (DIGIT, |byte| byte.is_ascii_digit()),
    ];
    for (class, rule) in rules {
        for byte in 0..=255u8 {
            assert_eq!(is(byte, class), rule(byte), "{byte:#04x} in class {class:#x}");
        }
    }
    assert!(CLASS[0x80..].iter().all(|&bits| bits == 0), "no class holds a byte from 0x80 up");
}

#[test]
fn ucschar_and_iprivate_follow_rfc_3987() {
    for code in [0xA0, 0xD7FF, 0xF900, 0xFDCF, 0xFDF0, 0xFFEF, 0x1_0000, 0x1_FFFD, 0xD_FFFD, 0xE_1000, 0xE_FFFD] {
        assert!(is_ucschar(code), "{code:#x}");
    }
    for code in [
        0x9F, 0xE000, 0xF8FF, 0xFDD0, 0xFDEF, 0xFFF0, 0xFFFF, 0x1_FFFE, 0xE_0000, 0xE_0FFF, 0xF_0000, 0x10_FFFD,
    ] {
        assert!(!is_ucschar(code), "{code:#x}");
    }
    for code in [0xE000, 0xF8FF, 0xF_0000, 0xF_FFFD, 0x10_0000, 0x10_FFFD] {
        assert!(is_iprivate(code), "{code:#x}");
    }
    for code in [0xDFFF, 0xF900, 0xF_FFFE, 0x10_FFFE] {
        assert!(!is_iprivate(code), "{code:#x}");
    }
}
