//! The `.` and `..` segments of a path: the one predicate that finds them, and the two ways of removing them, that of
//! resolution here and that of a relative reference in `climbs`.
//!
//! Both removals keep empty segments, so `//a` stays apart from `/a`, and run in time linear in the path. Neither
//! guards a first segment that holds a `:`, because the callers that drop the context write the guard.

use crate::{
    lanes::{Lanes, WIDTH},
    search,
};

mod climbs;
mod sink;

pub(crate) use crate::identifier::dot_segments::{
    climbs::remove_keeping_climbs,
    sink::{Sink, Stack},
};

/// Whether the segment that starts at `start` in `path` is `.` or `..`.
#[inline]
fn is_dot_segment(path: &[u8], start: usize) -> bool {
    let rest = path.get(start..).unwrap_or_default();
    matches!(rest, [b'.'] | [b'.', b'/', ..] | [b'.', b'.'] | [b'.', b'.', b'/', ..])
}

/// The offset of the first `.` or `..` segment of `path`. Dots inside a segment, as in `n.html`, `.well-known` and
/// `a..b`, do not count.
///
/// Every dot segment but one at the start follows a `/`, so 16 bytes per step are searched for a `/` with a `.` after
/// it, and the few that there are get the exact test.
#[inline]
pub(crate) fn first_dot_segment(path: &[u8]) -> Option<usize> {
    if is_dot_segment(path, 0) {
        return Some(0);
    }
    if path.len() < WIDTH {
        return Lanes::short(path)
            .slash_dot()
            .places()
            .map(|slash| slash + 1)
            .find(|&start| is_dot_segment(path, start));
    }
    let last = path.len() - WIDTH;
    let mut at = 0;
    loop {
        // A step starts at the last byte of the one before it, so every pair of neighbours lies in one step.
        let from = at.min(last);
        let mut starts = Lanes::at(path, from).slash_dot().places().map(|slash| from + slash + 1);
        if let Some(start) = starts.find(|&start| is_dot_segment(path, start)) {
            return Some(start);
        }
        if at >= last {
            return None;
        }
        at += WIDTH - 1;
    }
}

/// Whether `path` holds a `.` or `..` segment.
#[inline]
pub(crate) fn has_dot_segments(path: &str) -> bool {
    first_dot_segment(path.as_bytes()).is_some()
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

/// Appends `path` to `out` with its dot segments removed, as RFC 3986 section 5.2.4 removes them in resolution. The
/// output is the stack that steps 2C and 2D cut back, never below the length `out` had on entry. A `..` with nothing
/// left to climb over is spent, and a path that ends in a dot segment keeps a trailing `/`.
pub(crate) fn remove_for_resolution(path: &str, out: &mut impl Sink) {
    let floor = out.len();
    remove(path, out, floor);
}

/// The leading `.` and `..` segments of a reference applied to a directory, by [`climb_directory`].
pub(crate) struct Climb {
    /// How many bytes of the directory are kept, without the `/` after them.
    pub(crate) kept: usize,
    /// How many bytes of the reference its leading dot segments take. What comes after them starts with none.
    pub(crate) read: usize,
    /// Whether the directory is empty, or its first segment or one dropped from it starts with a `.`, and the merge
    /// cannot be read from the two others.
    pub(crate) dots: bool,
}

/// Applies the leading `.` and `..` segments of the path `reference` to `directory` without writing either.
///
/// RFC 3986 section 5.2.3 merges `directory`, which ends with `/`, and `reference`, which does not start with `/`.
/// Section 5.2.4 then meets each leading `./` of the reference as `/./`, which it drops, and each `../` as `/../`,
/// which drops the last segment of the directory. Applied here to the directory as a slice, they leave the merge as the
/// first `kept` bytes of `directory`, then `/`, then the reference from `read` on.
///
/// A directory that had dot segments of its own would have to lose them first. The result tells whether one can be
/// among the segments dropped, and the caller looks for one in the bytes kept.
#[inline]
pub(crate) fn climb_directory(directory: &[u8], reference: &[u8]) -> Climb {
    let mut kept = directory.len().saturating_sub(1);
    let mut dots = directory.first().is_none_or(|&byte| byte == b'.');
    let mut read = 0;
    loop {
        let climbs = match reference.get(read..) {
            Some([b'.', b'.', b'/', ..]) => {
                read += 3;
                true
            }
            Some([b'.', b'.']) => {
                read += 2;
                true
            }
            Some([b'.', b'/', ..]) => {
                read += 2;
                false
            }
            Some([b'.']) => {
                read += 1;
                false
            }
            _ => return Climb { kept, read, dots },
        };
        if climbs {
            let within = directory.get(..kept).unwrap_or_default();
            let slash = search::rfind(within, b'/');
            dots |= within.get(slash.map_or(0, |slash| slash + 1)) == Some(&b'.');
            kept = slash.unwrap_or(0);
        }
    }
}

/// Appends `path` to `out` with its dot segments removed, as RFC 3986 section 5.2.4 removes them, never cutting back
/// what `out` holds before `floor`. What it holds from there on is empty or ends with a `/`, and `path` goes on with
/// it.
#[inline]
pub(crate) fn remove(path: &str, out: &mut impl Sink, floor: usize) {
    let first = first_dot_segment(path.as_bytes());
    let (run, rest) = first.and_then(|first| path.split_at_checked(first)).unwrap_or((path, ""));
    out.push_str(run);
    remove_from(rest, out, floor);
}

/// What [`remove`] does with the rest of a path from its first dot segment on, `rest`, once `out` holds what comes
/// before it. An empty `rest` changes nothing.
///
/// The text between two dot segments moves as a whole. Section 5.2.4 takes the `/` before a dot segment off its input
/// and puts it back as the start of the rest. Here it stays in the output, and the rest is read from after the `/` that
/// ends the dot segment.
pub(crate) fn remove_from(rest: &str, out: &mut impl Sink, floor: usize) {
    let mut rest = rest;
    while !rest.is_empty() {
        let climbs = rest.starts_with("..");
        rest = rest.get(2 + usize::from(climbs)..).unwrap_or_default();
        // With nothing written, the dot segment starts the path, and steps 2A and 2D drop it with the `/` after it.
        if climbs && out.len() > floor {
            // Step 2C. The `/` that ends the output stays, and the segment before it goes. Where that was the first of
            // a path that starts without a `/`, the rest starts with one.
            let written = out.as_bytes().get(floor..out.len() - 1).unwrap_or_default();
            match search::rfind(written, b'/') {
                Some(slash) => out.truncate(floor + slash + 1),
                None if written.is_empty() => {}
                None => {
                    out.truncate(floor);
                    out.push_str("/");
                }
            }
        }
        let next = first_dot_segment(rest.as_bytes()).unwrap_or(rest.len());
        let (run, segment) = rest.split_at_checked(next).unwrap_or((rest, ""));
        out.push_str(run);
        rest = segment;
    }
}

#[cfg(test)]
mod tests;
