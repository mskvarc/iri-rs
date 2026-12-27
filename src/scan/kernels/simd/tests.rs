#[cfg(target_arch = "x86_64")]
use crate::scan::kernels::simd::x86_64::{avx2_onward, ssse3_onward};
use crate::{
    scan::{
        class::{DIGIT, HEX, PATH, QUERY, REG_NAME, SCHEME, SEGMENT, USER_INFO, is_ucschar},
        kernels::simd::{assert_agree, beyond::run_classes, onward},
    },
    testing::CLASSES,
};

/// The SSSE3 and AVX2 kernels onward pass the escapes of a step and the bytes beyond ASCII of a run of an IRI.
#[cfg(target_arch = "x86_64")]
#[expect(unsafe_code, reason = "calls of target-feature kernels whose feature is checked")]
#[test]
fn x86_64_kernels_onward_pass_escapes_and_text_beyond_ascii() {
    let mut escaped = std::vec![b'/'; 64];
    escaped[4..7].copy_from_slice(b"%4a");
    let beyond = "/путь".repeat(8);
    for (bytes, start, expected) in [(&escaped[..], 4, 64), (beyond.as_bytes(), 1, beyond.len())] {
        if std::is_x86_feature_detected!("ssse3") {
            // SAFETY: SSSE3 was detected just now.
            assert_eq!(unsafe { ssse3_onward::<PATH, true>(bytes, start) }, expected, "SSSE3 on {bytes:?}");
        }
        if std::is_x86_feature_detected!("avx2") {
            // SAFETY: AVX2 was detected just now.
            assert_eq!(unsafe { avx2_onward::<PATH, true>(bytes, start) }, expected, "AVX2 on {bytes:?}");
        }
    }
}

/// Whether the dispatcher has a kernel onward: NEON on `aarch64`, and on `x86_64` SSSE3 known at compile time or, with
/// `std`, at run time.
#[cfg(target_arch = "aarch64")]
const fn onward_runs() -> bool {
    true
}

/// Whether the dispatcher has a kernel onward: NEON on `aarch64`, and on `x86_64` SSSE3 known at compile time or, with
/// `std`, at run time.
#[cfg(target_arch = "x86_64")]
fn onward_runs() -> bool {
    cfg!(target_feature = "ssse3") || (cfg!(feature = "std") && std::is_x86_feature_detected!("ssse3"))
}

/// The dispatched kernel onward passes escapes, those that the end of a step cuts too, and stops at the next byte
/// outside the class. In a URI it stops at a byte beyond ASCII.
#[test]
fn the_kernel_onward_passes_escapes() {
    let mut bytes = std::vec![b'/'; 64];
    if !onward_runs() {
        bytes[4..7].copy_from_slice(b"%4a");
        assert_eq!(onward::<PATH, false>(&bytes, 4), 4, "no kernel onward runs here");
        return;
    }
    bytes[4..7].copy_from_slice(b"%4a");
    bytes[18..21].copy_from_slice(b"%4b");
    bytes[24..27].copy_from_slice(b"%C3");
    // The ends of a 16-byte and of a 32-byte step from 4 cut these two.
    bytes[34..37].copy_from_slice(b"%4c");
    bytes[40] = b'#';
    assert_eq!(onward::<PATH, false>(&bytes, 4), 40);
    assert_eq!(onward::<PATH, true>(&bytes, 24), 40);
    bytes[30] = 0xD0;
    assert_eq!(onward::<PATH, false>(&bytes, 4), 30, "a URI stops beyond ASCII");
    bytes[5] = b'g';
    assert_eq!(onward::<PATH, false>(&bytes, 4), 4, "an invalid escape stays");
}

/// The bytes from `0x80` up that a run of an IRI passes without decoding are the continuation bytes and the lead bytes
/// whose every character is a `ucschar`. A lead byte with a character that is none, such as `0xC2` with the C1
/// controls, stays with the scanner.
#[test]
fn a_run_of_an_iri_passes_only_the_bytes_that_settle_their_character() {
    let mut settled = [true; 256];
    for character in ('\u{80}'..=char::MAX).filter(|&character| !is_ucschar(u32::from(character))) {
        settled[usize::from(character.encode_utf8(&mut [0; 4]).as_bytes()[0])] = false;
    }
    for byte in 0x80..=0xFFu8 {
        let passes = run_classes::<true>()[usize::from(byte)] & PATH != 0;
        let expected = match byte {
            0x80..=0xBF => true,
            0xC2..=0xF4 => settled[usize::from(byte)] && byte < 0xF0,
            _ => false,
        };
        assert_eq!(passes, expected, "{byte:#04x}");
        assert_eq!(run_classes::<false>()[usize::from(byte)], 0, "{byte:#04x} in a URI");
    }
}

/// Every start in the last 32 bytes of inputs around the widths of the kernels, the end included, with each stop byte
/// at each of those 32 positions, over the class `K`. The first step of a kernel is a window that ends at the end of
/// the input where fewer bytes remain, so it holds bytes before the start.
fn near_the_end<const K: u8>() {
    let filler = CLASSES.iter().find(|(class, _)| *class == K).map_or(0, |&(_, filler)| filler);
    for len in [16, 17, 23, 31, 32, 33, 40, 47, 48, 63, 64, 65] {
        let mut bytes = std::vec![filler; len];
        for start in len.saturating_sub(32)..=len {
            // A stop before the start falls inside the window of a kernel and must not count.
            for position in len.saturating_sub(32)..len {
                for stop in 0..=255u8 {
                    bytes[position] = stop;
                    assert_agree::<K>(&bytes, start);
                }
                bytes[position] = filler;
            }
        }
    }
}

/// Writes one test of [`near_the_end`] per class, so that the classes run in parallel.
macro_rules! near_the_end {
    ($($name:ident: $class:ident),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                near_the_end::<$class>();
            }
        )*
    };
}

near_the_end! {
    scheme_kernels_agree_near_the_end: SCHEME,
    reg_name_kernels_agree_near_the_end: REG_NAME,
    user_info_kernels_agree_near_the_end: USER_INFO,
    path_kernels_agree_near_the_end: PATH,
    query_kernels_agree_near_the_end: QUERY,
    segment_kernels_agree_near_the_end: SEGMENT,
    hex_kernels_agree_near_the_end: HEX,
    digit_kernels_agree_near_the_end: DIGIT,
}
