//! Relativisation, the inverse of resolution: [`Identifier::relative_to`].
//!
//! The rules assume a base whose path holds no dot segment and resolves as written. A reference built within a shared
//! authority is therefore resolved once against the base, and replaced by a longer one when it resolves elsewhere.

use alloc::string::String;
use core::ops::Deref;

use crate::{
    charset::Charset,
    form::{Full, Reference},
    identifier::{
        Identifier,
        dot_segments::{Stack, has_dot_segments},
        guard::bare_is_plain,
        resolve::{Directory, join, write_removing_dots},
        rfc8141::is_urn,
    },
    layout::{Layout, Parsed, fits, total},
    search::{self, same},
};

/// The reference that a rule of [`Identifier::relative_to`] gives, described without writing it.
#[derive(Clone, Copy)]
enum Plan<'a> {
    /// The target as written.
    Whole,
    /// The target without its scheme, a network-path reference.
    WithoutScheme,
    /// A reference without a scheme and an authority: `../` `ups` times, then `prefix`, then `path`, then the target
    /// from the offset `from`, which is the end of its path or of its query.
    Relative {
        /// How many `../` start the reference.
        ups: usize,
        /// `./` or nothing.
        prefix: &'static str,
        /// The path after the `../` and the prefix.
        path: &'a str,
        /// The offset in the target where the copied tail starts.
        from: usize,
    },
}

/// The bytes `../` that climb one level.
const UP: &str = "../";

impl Plan<'_> {
    /// Whether the reference has a relative path, which stands for the part of the target's path after a shared one.
    const fn writes_a_path(self) -> bool {
        match self {
            Plan::Whole | Plan::WithoutScheme => false,
            Plan::Relative { ups, prefix, path, .. } => ups > 0 || !prefix.is_empty() || !path.is_empty(),
        }
    }

    /// Whether the reference reads back with the components the plan gives it. A relative reference whose path starts
    /// with `//`, or whose first segment holds a `:`, would read as one with an authority or a scheme. Such a reference
    /// resolves elsewhere than the target, whose own scheme comes first, so the caller takes the next rule.
    fn reads_as_written(self) -> bool {
        match self {
            Plan::Whole | Plan::WithoutScheme => true,
            Plan::Relative { ups, prefix, path, .. } => ups > 0 || !prefix.is_empty() || bare_is_plain(path),
        }
    }

    /// Whether the reference for `target` and its resolution against `base`, which checks it, both stay within 4 GiB.
    /// The resolution writes at most the base, a `/`, the reference and a guard of two bytes. Only texts of gigabytes
    /// fail this, or a reference that climbs a great many segments, and the target itself then serves, which fits.
    fn fits_layout(self, base: Parsed<'_>, target: Parsed<'_>) -> bool {
        let len = match self {
            Plan::Whole | Plan::WithoutScheme => target.text.len(),
            Plan::Relative { ups, prefix, path, from } => {
                total([UP.len().saturating_mul(ups), prefix.len(), path.len(), target.text.len().saturating_sub(from)])
            }
        };
        fits(total([len, base.text.len(), 3]))
    }

    /// Writes the reference `self` describes for `target` into a buffer of its exact length, with its layout. Its sums
    /// do not overflow, because the caller writes a [`Plan::Relative`] only where [`fits_layout`](Plan::fits_layout)
    /// holds.
    fn write(self, target: Parsed<'_>) -> (String, Layout) {
        match self {
            Plan::Whole => (String::from(target.text), target.layout),
            Plan::WithoutScheme => {
                let scheme_end = target.layout.scheme_end();
                let rest = target.get(scheme_end..);
                let layout = target.layout;
                (
                    String::from(rest),
                    Layout::new(
                        0,
                        layout.authority_end().saturating_sub(scheme_end),
                        layout.path_end().saturating_sub(scheme_end),
                        layout.query_end().saturating_sub(scheme_end),
                    ),
                )
            }
            Plan::Relative { ups, prefix, path, from } => {
                let tail = target.get(from..);
                let path_end = UP.len() * ups + prefix.len() + path.len();
                let mut out = String::with_capacity(path_end + tail.len());
                for _ in 0..ups {
                    out.push_str(UP);
                }
                out.push_str(prefix);
                out.push_str(path);
                out.push_str(tail);
                let query_end = path_end + target.layout.query_end().saturating_sub(from);
                (out, Layout::new(0, 0, path_end, query_end))
            }
        }
    }
}

/// The reference for `target` relative to `base`, by the first rule that fits, with its layout.
fn relativize<C: Charset>(base: Parsed<'_>, target: Parsed<'_>) -> (String, Layout) {
    if !same(base.scheme_part(), target.scheme_part()) || base.layout.has_authority() != target.layout.has_authority() {
        return Plan::Whole.write(target);
    }
    if !same(base.authority_part(), target.authority_part()) {
        return Plan::WithoutScheme.write(target);
    }
    let plan = within_authority(base, target);
    if plan.writes_a_path() && is_urn(target) {
        return Plan::Whole.write(target);
    }
    if plan.reads_as_written() && plan.fits_layout(base, target) {
        let (text, layout) = plan.write(target);
        if resolves_to_target::<C>(base, target, Parsed { text: &text, layout }) {
            return (text, layout);
        }
    }
    if target.layout.has_authority() {
        Plan::WithoutScheme.write(target)
    } else {
        Plan::Whole.write(target)
    }
}

/// Whether `reference` resolves against `base` to what `target` resolves to.
///
/// No buffer is written where [`join`] covers the resolution, and a [`Stack`] takes the dot-segment removal of the
/// others, so only a resolution longer than the stack allocates. A target with dot segments resolves to something else
/// than its text, so its resolution is written first.
fn resolves_to_target<C: Charset>(base: Parsed<'_>, target: Parsed<'_>, reference: Parsed<'_>) -> bool {
    let resolved;
    let expected = if has_dot_segments(target.path()) {
        let base = Identifier::<&str, C, Full>::from_raw(base.text, base.layout);
        resolved = Identifier::<&str, C, Full>::from_raw(target.text, target.layout).resolve_against(&base);
        resolved.as_str()
    } else {
        target.text
    };
    let start = match join(base, reference, || Directory::of(base)) {
        Ok(joined) => return joined.spells(expected),
        Err(start) => start,
    };
    let mut stack = Stack::new();
    write_removing_dots(base, reference, start, &mut stack);
    if let Some(written) = stack.written() {
        return same(written, expected);
    }
    let mut written = String::with_capacity(base.text.len() + reference.text.len());
    write_removing_dots(base, reference, start, &mut written);
    written == expected
}

/// The reference for a target that shares the scheme and the authority of the base.
fn within_authority<'a>(base: Parsed<'_>, target: Parsed<'a>) -> Plan<'a> {
    let (base_path, target_path) = (base.path(), target.path());
    if !same(base_path, target_path) {
        return relative_path(base_path, target_path, target.layout.path_end());
    }
    let same_query = match (base.query(), target.query()) {
        (Some(a), Some(b)) => same(a, b),
        (None, None) => true,
        (Some(_), None) | (None, Some(_)) => false,
    };
    if same_query {
        return Plan::Relative {
            ups: 0,
            prefix: "",
            path: "",
            from: target.layout.query_end(),
        };
    }
    if target.query().is_some() {
        return Plan::Relative {
            ups: 0,
            prefix: "",
            path: "",
            from: target.layout.path_end(),
        };
    }
    // A reference overrides the base's query only with a path (RFC 3986 section 5.2.2), so dropping the query means
    // restating the path the two share.
    same_path(target_path, target.layout.path_end()).unwrap_or(Plan::Whole)
}

/// The shortest non-empty relative path that resolves back to `path` against a base with that same path, followed by
/// the target from `from`: its last segment, or `./` when it names a directory. `None` when there is none.
fn same_path(path: &str, from: usize) -> Option<Plan<'_>> {
    if path.is_empty() {
        return None;
    }
    let last = search::rfind(path.as_bytes(), b'/').map_or(path, |slash| path.get(slash + 1..).unwrap_or_default());
    let (prefix, path) = match last {
        "" => ("./", ""),
        // Resolution removes dot segments, so a path that ends in one cannot be restated.
        "." | ".." => return None,
        // A first segment that holds a `:` would read as a scheme (RFC 3986 section 4.2).
        segment if search::contains(segment.as_bytes(), b':') => ("./", segment),
        segment => ("", segment),
    };
    Some(Plan::Relative { ups: 0, prefix, path, from })
}

/// The path-relative reference from the directory of `base` to `target`, with `../` for each level to climb, followed
/// by the target from `from`.
fn relative_path<'a>(base: &str, target: &'a str, from: usize) -> Plan<'a> {
    if base.starts_with('/') != target.starts_with('/') {
        return Plan::Relative {
            ups: 0,
            prefix: "",
            path: target,
            from,
        };
    }
    // The segments the two share are those of their longest common prefix, up to its last `/`.
    let common = search::common_prefix(base.as_bytes(), target.as_bytes());
    let shared = search::rfind(base.as_bytes().get(..common).unwrap_or_default(), b'/').map_or(0, |slash| slash + 1);
    let base_rest = base.get(shared..).unwrap_or_default();
    let target_rest = target.get(shared..).unwrap_or_default();
    let ups = search::count(base_rest.as_bytes(), b'/');
    let prefix = if ups > 0 {
        ""
    } else if target_rest.is_empty() {
        if base_rest.is_empty() { "" } else { "./" }
    } else {
        // An empty first segment would make the path absolute, and one that holds a `:` would read as a scheme (RFC
        // 3986 section 4.2).
        if target_rest.starts_with('/') || search::before(target_rest.as_bytes(), b':', b'/') {
            "./"
        } else {
            ""
        }
    };
    Plan::Relative {
        ups,
        prefix,
        path: target_rest,
        from,
    }
}

impl<S: Deref<Target = str>, C: Charset> Identifier<S, C, Full> {
    /// A reference that resolves against `base` to what this identifier resolves to, which is the identifier without
    /// the dot segments of its path. It applies the first rule that fits.
    ///
    /// - A different scheme, or an authority on one side only, gives the identifier.
    /// - A different authority gives the identifier without its scheme.
    /// - A different path gives a path-relative reference with `../` as needed.
    /// - The same path with a different query gives `?query`, and the same path without a query restates the last
    ///   segment.
    /// - The same path and query give `#fragment`, or the empty reference.
    ///
    /// An identifier that RFC 8141 accepts as a URN gives itself where one of these rules would write a path, because a
    /// URN has no path segments to share, and RFC 8141 section 4.3 advises against such a reference.
    ///
    /// The reference is resolved once against the base, and when it resolves elsewhere, as it can against a base with
    /// dot segments, the identifier without its scheme, or the identifier, takes its place. They take its place too
    /// where the reference or that resolution would pass 4 GiB, so the result never does.
    ///
    /// ```
    /// use iri_rs::Iri;
    ///
    /// let base = Iri::parse("http://a/b/c/d").unwrap();
    /// assert_eq!(
    ///     Iri::parse("http://a/b/x").unwrap().relative_to(&base),
    ///     "../x"
    /// );
    /// assert_eq!(
    ///     Iri::parse("http://b/y").unwrap().relative_to(&base),
    ///     "//b/y"
    /// );
    /// ```
    #[must_use]
    pub fn relative_to<B: Deref<Target = str>>(&self, base: &Identifier<B, C, Full>) -> Identifier<String, C, Reference> {
        let (reference, layout) = relativize::<C>(base.parsed(), self.parsed());
        Identifier::from_raw(reference, layout)
    }
}

#[cfg(test)]
mod tests;
