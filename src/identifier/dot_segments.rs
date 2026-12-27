//! The `.` and `..` segments of a path: the one predicate that finds them, and the two ways of removing them, that of
//! resolution here and that of a relative reference in `climbs`.
//!
//! Both removals keep empty segments, so `//a` stays apart from `/a`, and run in time linear in the path. Neither
//! guards a first segment that holds a `:`, because the callers that drop the context write the guard.

use crate::search;

mod climbs;
mod sink;

pub(crate) use crate::identifier::dot_segments::{
    climbs::remove_keeping_climbs,
    sink::{Sink, Stack},
};

/// Whether the `.` at `dot` in `bytes` starts a `.` or `..` segment.
#[inline]
fn starts_dot_segment(bytes: &[u8], dot: usize) -> bool {
    if dot > 0 && bytes.get(dot - 1) != Some(&b'/') {
        return false;
    }
    let rest = bytes.get(dot + 1..).unwrap_or_default();
    let rest = rest.strip_prefix(b".").unwrap_or(rest);
    rest.first().is_none_or(|&byte| byte == b'/')
}

/// Whether `path` holds a `.` or `..` segment. Dots inside a segment, as in `n.html`, `.well-known` and `a..b`, do not
/// count. [`search::any_at`] finds the dots a word at a time, and the segment boundary around each is checked.
#[inline]
pub(crate) fn has_dot_segments(path: &str) -> bool {
    let bytes = path.as_bytes();
    search::any_at(bytes, b'.', |dot| starts_dot_segment(bytes, dot))
}

/// Removes the last segment and the `/` before it from what `out` holds past `floor`.
#[inline]
fn pop_segment(out: &mut impl Sink, floor: usize) {
    let written = out.as_bytes().get(floor..).unwrap_or_default();
    if written.is_empty() {
        // A `..` with nothing left to climb over, as at the root.
        return;
    }
    let cut = search::rfind(written, b'/').map_or(floor, |slash| floor + slash);
    out.truncate(cut);
}

/// The first segment of `input`, with its leading `/` if it has one, and the rest.
#[inline]
fn first_segment(input: &str) -> (&str, &str) {
    let from = usize::from(input.starts_with('/'));
    let end = input
        .as_bytes()
        .get(from..)
        .and_then(|rest| search::find(rest, b'/'))
        .map_or(input.len(), |slash| from + slash);
    input.split_at_checked(end).unwrap_or((input, ""))
}

/// Appends `path` to `out` with its dot segments removed, as RFC 3986 section 5.2.4 removes them in resolution. The
/// output is the stack that steps 2C and 2D cut back, never below the length `out` had on entry. A `..` with nothing
/// left to climb over is spent, and a path that ends in a dot segment keeps a trailing `/`.
pub(crate) fn remove_for_resolution(path: &str, out: &mut impl Sink) {
    let floor = out.len();
    remove(path, out, floor);
}

/// Applies the leading `.` and `..` segments of `reference` to `directory` without writing either.
///
/// RFC 3986 section 5.2.3 merges `directory`, which ends with `/`, and `reference`, which does not start with `/`.
/// Section 5.2.4 then meets each leading `./` of the reference as `/./`, which it drops, and each `../` as `/../`,
/// which drops the last segment of the directory. Applied here to the directory as a slice, they leave the merge as the
/// first `kept` bytes of `directory`, then `/`, then the returned rest of the reference, which starts with no dot
/// segment. A directory that had dot segments of its own would have to lose them first, so the caller passes one
/// without.
#[inline]
pub(crate) fn climb_directory<'a>(directory: &str, reference: &'a str) -> (usize, &'a str) {
    let mut kept = directory.len().saturating_sub(1);
    let mut input = reference;
    loop {
        let (climbs, rest) = if let Some(rest) = input.strip_prefix("../") {
            (true, rest)
        } else if let Some(rest) = input.strip_prefix("./") {
            (false, rest)
        } else if input == ".." {
            (true, "")
        } else if input == "." {
            (false, "")
        } else {
            return (kept, input);
        };
        if climbs {
            let within = directory.as_bytes().get(..kept).unwrap_or_default();
            kept = search::rfind(within, b'/').unwrap_or(0);
        }
        input = rest;
    }
}

/// Appends the merge of `directory` and `reference` to `out` with its dot segments removed, as RFC 3986 section 5.2.4
/// removes them from the concatenation of the two, without writing that concatenation. `directory` is empty, or ends
/// with `/` and holds dot segments: where it holds none, [`climb_directory`] serves. `reference` does not start with
/// `/`.
pub(crate) fn remove_merged(directory: &str, reference: &str, out: &mut impl Sink) {
    let floor = out.len();
    if directory.is_empty() {
        remove(reference, out, floor);
        return;
    }
    remove(directory, out, floor);
    if !out.as_bytes().get(floor..).unwrap_or_default().ends_with(b"/") {
        remove(reference, out, floor);
        return;
    }
    // `.` and `./` leave the directory as it is.
    if reference == "." || reference == "./" {
        return;
    }
    out.truncate(out.len() - 1);
    let input = if reference.starts_with("./") || reference.starts_with("../") || reference == "." || reference == ".." {
        let dots = if reference.starts_with("..") { 2 } else { 1 };
        if dots == 2 {
            pop_segment(out, floor);
        }
        let rest = reference.get(dots..).unwrap_or_default();
        if rest.is_empty() { "/" } else { rest }
    } else {
        let (segment, rest) = reference.split_at(search::find(reference.as_bytes(), b'/').unwrap_or(reference.len()));
        out.push_str("/");
        out.push_str(segment);
        rest
    };
    remove(input, out, floor);
}

/// The loop of RFC 3986 section 5.2.4 over `path`, appending to `out` and cutting it back never below `floor`. The
/// first byte of the input decides which steps can apply, so a plain segment costs one or two byte tests before it
/// moves.
pub(crate) fn remove(path: &str, out: &mut impl Sink, floor: usize) {
    let mut input = path;
    while let Some(&first) = input.as_bytes().first() {
        let bytes = input.as_bytes();
        if first == b'.' {
            match (bytes.get(1), bytes.get(2)) {
                // Step 2D: `.` or `..` alone.
                (None, _) | (Some(b'.'), None) => return,
                // Step 2A: `./` or `../`.
                (Some(b'/'), _) => {
                    input = input.get(2..).unwrap_or_default();
                    continue;
                }
                (Some(b'.'), Some(b'/')) => {
                    input = input.get(3..).unwrap_or_default();
                    continue;
                }
                _ => {}
            }
        } else if first == b'/' && bytes.get(1) == Some(&b'.') {
            match (bytes.get(2), bytes.get(3)) {
                // Step 2B: `/.` alone or `/./`.
                (None, _) => input = "/",
                (Some(b'/'), _) => input = input.get(2..).unwrap_or_default(),
                // Step 2C: `/..` alone or `/../`, which also remove the last segment written.
                (Some(b'.'), None) => {
                    input = "/";
                    pop_segment(out, floor);
                }
                (Some(b'.'), Some(b'/')) => {
                    input = input.get(3..).unwrap_or_default();
                    pop_segment(out, floor);
                }
                _ => {
                    let (segment, rest) = first_segment(input);
                    out.push_str(segment);
                    input = rest;
                }
            }
            continue;
        }
        // Step 2E: the first segment, with its leading `/` if it has one.
        let (segment, rest) = first_segment(input);
        out.push_str(segment);
        input = rest;
    }
}

#[cfg(test)]
mod tests;
