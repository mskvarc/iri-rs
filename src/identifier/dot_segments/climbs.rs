//! The dot-segment removal of a relative reference, which has no base yet: [`remove_keeping_climbs`].

use crate::{
    identifier::dot_segments::{pop_segment, sink::Sink},
    search,
};

/// Removes the dot segments of `path`, which has no base yet, into `out`, which is empty: the removal that
/// normalisation applies to the path of a relative reference.
///
/// - A `..` with nothing to climb over is kept, because it still climbs whatever base the reference is later resolved
///   against, so `a/../..` becomes `../`. The root of an absolute path absorbs it, so `/a/../..` becomes `/`.
/// - A relative path emptied by `..` does not gain a leading `/`.
/// - A relative path whose first segment is left empty is written after `./`, so `.//a` and `a/..//b` stay `.//a` and
///   `.//b`. Without the `./` they would read as the absolute paths `/a` and `/b`, and without the empty segment as `a`
///   and `b`, which resolve to other identifiers.
pub(crate) fn remove_keeping_climbs(path: &str, out: &mut impl Sink) {
    let root = if path.starts_with('/') { Root::Absolute } else { Root::Relative };
    let mut kept = Kept {
        out,
        floor: 0,
        root,
        hollow: false,
    };
    // Past the first segment the input starts with the `/` before its next segment, so each dot segment is found with
    // that `/` and leaves the one after it.
    let mut input = path;
    while !input.is_empty() {
        if input.starts_with("../") {
            input = input.get(2..).unwrap_or_default();
            kept.climb();
        } else if input.starts_with("./") {
            input = input.get(1..).unwrap_or_default();
        } else if input.starts_with("/./") {
            input = input.get(2..).unwrap_or_default();
        } else if input == "/." {
            input = "/";
        } else if input.starts_with("/../") {
            input = input.get(3..).unwrap_or_default();
            kept.climb();
        } else if input == "/.." || input == ".." {
            // A path that ends in `..` ends in the directory it climbs to, as one that ends in `.` does.
            kept.climb();
            kept.push("");
            input = "";
        } else if input == "." {
            input = "";
        } else {
            let rest = input.strip_prefix('/').unwrap_or(input);
            let (segment, rest) = rest.split_at(search::find(rest.as_bytes(), b'/').unwrap_or(rest.len()));
            kept.push(segment);
            input = rest;
        }
    }
    kept.finish();
}

/// Whether a path starts at a root.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Root {
    /// The path starts with `/`, and its root absorbs a `..` with nothing to climb over.
    Absolute,
    /// The path does not start with `/`, and keeps a `..` with nothing to climb over.
    Relative,
}

/// The segments that [`remove_keeping_climbs`] has kept so far, as the text of their path.
///
/// After a root or a kept `..`, every segment is written with a `/` before it. The first segment of a relative path has
/// none, so the empty text stands both for no segment and for one empty segment, and `hollow` tells the two apart.
struct Kept<'a, S: Sink> {
    /// The path written so far.
    out: &'a mut S,
    /// The length of the `..` segments kept so far, which no later `..` removes.
    floor: usize,
    /// Whether the path starts at a root.
    root: Root,
    /// Whether the path is relative and holds one segment, which is empty, so that nothing is written yet.
    hollow: bool,
}

impl<S: Sink> Kept<'_, S> {
    /// Appends `segment`.
    fn push(&mut self, segment: &str) {
        if self.root == Root::Relative && self.out.len() == 0 && !self.hollow {
            // The first segment of a relative path.
            if segment.is_empty() {
                self.hollow = true;
            } else {
                self.out.push_str(segment);
            }
            return;
        }
        self.hollow = false;
        self.out.push_str("/");
        self.out.push_str(segment);
    }

    /// One `..`: it removes the last segment, or is kept when there is none to remove and the path is relative.
    fn climb(&mut self) {
        if self.hollow {
            self.hollow = false;
            return;
        }
        if self.out.len() > self.floor {
            // A relative path that starts with `/` starts with an empty segment, which is the one left where the
            // removal empties the text.
            let empty_first = self.root == Root::Relative && self.out.as_bytes().first() == Some(&b'/');
            pop_segment(self.out, self.floor);
            self.hollow = empty_first && self.out.len() == 0;
            return;
        }
        if self.root == Root::Relative {
            if self.floor > 0 {
                self.out.push_str("/");
            }
            self.out.push_str("..");
            self.floor = self.out.len();
        }
    }

    /// Writes `./` before a relative path whose first segment is empty, which would otherwise start with `/`.
    fn finish(self) {
        if self.root == Root::Relative && self.out.as_bytes().first() == Some(&b'/') {
            self.out.insert_str(0, "./");
        }
    }
}
