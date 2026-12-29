//! The parser and the operations on texts that end at, or start at, a page that cannot be read, so that a vector load
//! past either end of a text faults instead of reading what happens to be there.
#![cfg(unix)]

use iri_rs::{Identifier, Iri, IriRef, UriRef};
use std::{ptr, slice, str};

/// Which end of the readable page a text touches.
#[derive(Clone, Copy, Debug)]
enum Edge {
    /// The text ends where the unreadable page after it starts.
    End,
    /// The text starts where the unreadable page before it ends.
    Start,
}

/// Three pages, the first and the last unreadable, with the middle one to write texts into.
struct GuardedPage {
    /// The start of the mapping.
    base: *mut u8,
    /// The size of one page.
    page: usize,
}

impl GuardedPage {
    /// Maps the three pages and protects the outer two.
    fn new() -> GuardedPage {
        let page = usize::try_from(page_size()).unwrap();
        #[expect(unsafe_code, reason = "maps three pages")]
        // SAFETY: an anonymous private mapping at an address that the system chooses touches no other memory.
        let base = unsafe {
            libc::mmap(
                ptr::null_mut(),
                3 * page,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_PRIVATE | libc::MAP_ANON,
                -1,
                0,
            )
        };
        assert_ne!(base, libc::MAP_FAILED);
        let base = base.cast::<u8>();
        for guard in [base, base.wrapping_add(2 * page)] {
            #[expect(unsafe_code, reason = "protects a page to catch vector loads out of bounds")]
            // SAFETY: the page belongs to the mapping made above, and nothing borrows it.
            let result = unsafe { libc::mprotect(guard.cast(), page, libc::PROT_NONE) };
            assert_eq!(result, 0);
        }
        GuardedPage { base, page }
    }

    /// `text` copied against `edge` of the readable page.
    fn place(&mut self, text: &str, edge: Edge) -> &str {
        assert!(text.len() <= self.page);
        let start = self.base.wrapping_add(match edge {
            Edge::End => 2 * self.page - text.len(),
            Edge::Start => self.page,
        });
        #[expect(unsafe_code, reason = "writes the text into the readable page")]
        // SAFETY: the bytes from `start` lie in the readable and writable middle page, which `self` borrows mutably, so
        // nothing else borrows them.
        unsafe {
            ptr::copy_nonoverlapping(text.as_ptr(), start, text.len());
        }
        #[expect(unsafe_code, reason = "borrows the text from the readable page")]
        // SAFETY: the bytes were written just now, live as long as `self`, and the slice borrows `self` mutably.
        let placed = unsafe { slice::from_raw_parts(start, text.len()) };
        str::from_utf8(placed).unwrap()
    }
}

impl Drop for GuardedPage {
    fn drop(&mut self) {
        #[expect(unsafe_code, reason = "unmaps the pages this value mapped")]
        // SAFETY: the mapping of three pages at `base` was made by `new` and nothing borrows it any more.
        unsafe {
            libc::munmap(self.base.cast(), 3 * self.page);
        }
    }
}

/// The size of a page.
fn page_size() -> libc::c_long {
    #[expect(unsafe_code, reason = "reads the page size")]
    // SAFETY: `sysconf` with a valid name has no preconditions.
    unsafe {
        libc::sysconf(libc::_SC_PAGESIZE)
    }
}

/// What the constructors make of `text`, written with `Debug`.
fn parse_everything(text: &str) -> [String; 4] {
    [
        format!("{:?}", IriRef::parse(text).map(Identifier::into_parts)),
        format!("{:?}", UriRef::parse(text).map(Identifier::into_parts)),
        format!("{:?}", IriRef::parse_bytes(text.as_bytes()).map(Identifier::into_parts)),
        format!("{:?}", Iri::parse_unchecked(text).into_parts()),
    ]
}

#[test]
fn no_parse_reads_past_either_end_of_its_text() {
    let mut page = GuardedPage::new();
    let starts = ["", "https://", "http://[::1]/", "urn:", "//a:80/", "mailto:"];
    let patterns = ["a", "/b", "%41", "?", "#", "\u{e9}", "\u{1f600}", "a b", "%4", "abcdefghijk:"];
    for start in starts {
        for pattern in patterns {
            for len in 0..=200 {
                let mut text = format!("{start}{}", pattern.repeat(len));
                text.truncate((0..=len.min(text.len())).rev().find(|&end| text.is_char_boundary(end)).unwrap());
                // The same text on the heap, whose neighbouring bytes are readable.
                let expected = parse_everything(&text);
                for edge in [Edge::End, Edge::Start] {
                    assert_eq!(parse_everything(page.place(&text, edge)), expected, "{text:?} {edge:?}");
                }
            }
        }
    }
}

/// What the operations make of `text`, alone and beside `other`, which lies elsewhere.
#[cfg(feature = "alloc")]
fn operate(text: &str, other: &str) -> Vec<String> {
    let (Ok(text), Ok(other)) = (IriRef::parse(text), IriRef::parse(other)) else {
        return Vec::new();
    };
    let mut made = vec![
        text.normalized().to_string(),
        text.normalized_for_scheme().to_string(),
        text.to_uri().to_string(),
        format!("{} {}", text.equivalent(&other), other.equivalent(&text)),
    ];
    for (base, reference) in [(text, other), (other, text)] {
        let Ok(base) = Iri::parse(base.text()) else { continue };
        made.push(reference.resolve_against(&base).into_inner());
        if let Ok(target) = Iri::parse(reference.text()) {
            made.push(target.relative_to(&base).into_inner());
        }
    }
    made
}

#[cfg(feature = "alloc")]
#[test]
fn no_operation_reads_past_either_end_of_its_text() {
    let mut page = GuardedPage::new();
    let patterns = ["a", "/b", "/.", "/../c", "%7e", "%C3%A9", "/%2E", "\u{e9}", "A", "?q", "../"];
    let others = ["http://h/", "HTTP://H/a/b/c?q", "http://h/bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb/.c", "../x"];
    for start in ["", "http://h/", "HTTP://H", "http://h/a/../", "a:"] {
        for pattern in patterns {
            for len in 0..=80 {
                let mut text = format!("{start}{}", pattern.repeat(len));
                text.truncate((0..=len.min(text.len())).rev().find(|&end| text.is_char_boundary(end)).unwrap());
                for other in others.iter().copied().chain([text.clone().as_str()]) {
                    let expected = operate(&text, other);
                    for edge in [Edge::End, Edge::Start] {
                        assert_eq!(operate(page.place(&text, edge), other), expected, "{text:?} {other:?} {edge:?}");
                    }
                }
            }
        }
    }
}
