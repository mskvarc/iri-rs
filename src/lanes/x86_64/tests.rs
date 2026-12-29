use std::format;

use crate::lanes::{
    changes_one_by_one,
    x86_64::{STEP, WIDE_STEP, changes_an_escape_avx2, changes_an_escape_ssse3},
};

/// Each form that the CPU has, whichever one a text of this length takes, against the test of one escape after another.
#[test]
fn every_form_tells_the_same_escapes() {
    let check = |text: &str| {
        let (bytes, expected) = (text.as_bytes(), changes_one_by_one(text.as_bytes()));
        if bytes.len() >= STEP && std::is_x86_feature_detected!("ssse3") {
            // SAFETY: SSSE3 was detected just now.
            assert_eq!(unsafe { changes_an_escape_ssse3(bytes, bytes.len() - STEP) }, expected, "SSSE3 on {text}");
        }
        if bytes.len() >= WIDE_STEP && std::is_x86_feature_detected!("avx2") {
            // SAFETY: AVX2 was detected just now.
            assert_eq!(unsafe { changes_an_escape_avx2(bytes, bytes.len() - WIDE_STEP) }, expected, "AVX2 on {text}");
        }
    };
    // Hex digits with an escape that stays in every five of them.
    let digits = |len: usize| [&"7a%C3".repeat(len / 5), "77777".get(..len % 5).unwrap_or_default()].concat();
    for byte in (0..=u8::MAX).step_by(if cfg!(miri) { 74 } else { 1 }) {
        for escape in [format!("%{byte:02X}"), format!("%{byte:02x}"), format!("{byte:02x}")] {
            for before in (0..=40).step_by(if cfg!(miri) { 19 } else { 1 }) {
                for after in [0, 1, 15, 16, 17, 33] {
                    check(&[digits(before), escape.clone(), digits(after)].concat());
                    check(&["b".repeat(before), escape.clone(), "7".repeat(after)].concat());
                }
            }
        }
    }
}
