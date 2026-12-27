#[cfg(feature = "alloc")]
use crate::layout::{LONGEST, check, total};
use crate::layout::{Layout, Parsed, fits};

#[test]
fn ranges_follow_the_encoding() {
    let parsed = Parsed {
        text: "http://a/b?c#d",
        layout: Layout::new(5, 8, 10, 12),
    };
    assert_eq!((parsed.scheme(), parsed.authority(), parsed.path()), (Some("http"), Some("a"), "/b"));
    assert_eq!((parsed.query(), parsed.fragment()), (Some("c"), Some("d")));
    let bare = Parsed {
        text: "a",
        layout: Layout::new(0, 0, 1, 1),
    };
    assert_eq!((bare.scheme(), bare.authority(), bare.path()), (None, None, "a"));
    assert_eq!((bare.query(), bare.fragment()), (None, None));
}

#[cfg(feature = "alloc")]
#[test]
fn the_parts_before_a_path_keep_their_delimiters() {
    let parts = |text, layout| {
        let parsed = Parsed { text, layout };
        (parsed.scheme_part(), parsed.authority_part())
    };
    assert_eq!(parts("http://a/b", Layout::new(5, 8, 10, 10)), ("http:", "//a"));
    assert_eq!(parts("a/b", Layout::new(0, 0, 3, 3)), ("", ""));
}

#[test]
fn a_wrong_layout_never_panics() {
    let parsed = Parsed {
        text: "abcd",
        layout: Layout::new(9, 3, 200, 100),
    };
    assert_eq!((parsed.scheme(), parsed.authority(), parsed.path()), (Some(""), None, ""));
    assert_eq!((parsed.query(), parsed.fragment()), (None, None));
    let split = Parsed {
        text: "\u{e9}",
        layout: Layout::new(1, 2, 2, 2),
    };
    assert_eq!((split.scheme(), split.get(1..2)), (Some(""), ""));
}

#[cfg(target_pointer_width = "64")]
#[test]
fn offsets_saturate_past_u32_max() {
    assert!(fits(u32::MAX as usize) && !fits(u32::MAX as usize + 1));
    let layout = Layout::new(1, 2, u32::MAX as usize, u32::MAX as usize + 5);
    assert_eq!((layout.path_end(), layout.query_end()), (u32::MAX as usize, u32::MAX as usize));
}

#[cfg(feature = "alloc")]
#[test]
fn the_longest_text_passes_the_check() {
    check(LONGEST);
}

#[cfg(feature = "alloc")]
#[test]
#[should_panic(expected = "an identifier longer than 4 GiB has no layout")]
fn a_text_past_the_longest_fails_the_check() {
    check(LONGEST + 1);
}

/// An allocation holds at most `isize::MAX` bytes, which a `u32` offset exceeds on a 32-bit target.
#[cfg(target_pointer_width = "32")]
#[test]
fn a_32_bit_target_stops_at_the_longest_allocation() {
    assert!(fits(isize::MAX as usize) && !fits(isize::MAX as usize + 1));
}

/// Several texts of a 32-bit target add up past `usize`, and the sum must not come back small.
#[cfg(feature = "alloc")]
#[test]
fn a_sum_of_lengths_that_overflows_never_fits() {
    assert_eq!(total([1, 2, 3]), 6);
    assert_eq!(total([usize::MAX >> 1, usize::MAX >> 1, 2]), usize::MAX);
    assert!(!fits(total([usize::MAX, 1])));
    assert!(!fits(usize::MAX));
}
