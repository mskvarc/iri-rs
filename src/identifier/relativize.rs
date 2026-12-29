//! Relativisation, the inverse of resolution: [`Identifier::relative_to`].
//!
//! The rules assume a base whose path holds no dot segment and resolves as written. A reference built within a shared
//! authority on two such paths needs no proof. Any other is resolved once against the base, and replaced by a longer
//! one when it resolves elsewhere.

use alloc::string::String;
use core::ops::Deref;

use crate::{
    append::Writer,
    charset::Charset,
    form::{Full, Reference},
    identifier::{
        Identifier,
        dot_segments::{has_dot_segments, remove},
        guard::bare_is_plain,
        rfc8141::is_urn,
    },
    layout::{Layout, Parsed, fits, total},
    search::{self, same},
};

/// The reference that a rule of [`Identifier::relative_to`] gives within a shared authority, described without writing
/// it: `../` `ups` times, then `prefix`, then the target from the offset `from`.
#[derive(Clone, Copy)]
struct Plan {
    /// How many `../` start the reference.
    ups: usize,
    /// `./` or nothing.
    prefix: &'static str,
    /// The offset in the target where the copied suffix starts: in its path, at the end of its path, or at the end of
    /// its query.
    from: usize,
    /// Whether the reference reads back with the components the plan gives it. A relative reference whose path starts
    /// with `//`, or whose first segment holds a `:`, would read as one with an authority or a scheme. Such a reference
    /// resolves elsewhere than the target, whose own scheme comes first, so the caller takes the next rule.
    reads: bool,
    /// Whether the path of the base may hold a dot segment past what the two texts share.
    dots: bool,
}

/// The bytes `../` that climb one level.
const UP: &str = "../";

/// As many climbs as one step writes. Few references climb further.
const UPS: &str = "../../../../../../../../../../../../../../../../";

impl Plan {
    /// Whether the reference has a relative path, which stands for the part of the path of `target` after a shared one.
    const fn writes_a_path(self, target: Parsed<'_>) -> bool {
        self.ups > 0 || !self.prefix.is_empty() || self.from < target.layout.path_end()
    }

    /// Whether the reference for `target` and its resolution against `base`, which checks it, both stay within 4 GiB.
    /// The resolution writes at most the base, a `/`, the reference and a guard of two bytes. Only texts of gigabytes
    /// fail this, or a reference that climbs a great many segments, and the target itself then serves, which fits.
    fn fits_layout(self, base: Parsed<'_>, target: Parsed<'_>) -> bool {
        let suffix = target.text.len().saturating_sub(self.from);
        fits(total([UP.len().saturating_mul(self.ups), self.prefix.len(), suffix, base.text.len(), 3]))
    }

    /// Writes the reference for `target` into a buffer of its exact length, with its layout, and tells whether the
    /// suffix of the target may hold a dot segment. Its sums do not overflow, because the caller writes a plan only
    /// where [`fits_layout`](Plan::fits_layout) holds.
    fn write(self, target: Parsed<'_>) -> (String, Layout, bool) {
        let suffix = target.get(self.from..);
        let start = UP.len() * self.ups + self.prefix.len();
        let mut out = Writer::with_room(start + suffix.len());
        let mut left = UP.len() * self.ups;
        while left > 0 {
            let step = left.min(UPS.len());
            out.append::<false>(UPS.get(..step).unwrap_or_default());
            left -= step;
        }
        out.append::<false>(self.prefix);
        let dots = out.append::<true>(suffix) || suffix.starts_with('.');
        let end = |end: usize| start + end.saturating_sub(self.from);
        (
            out.finish(),
            Layout::new(0, 0, end(target.layout.path_end()), end(target.layout.query_end())),
            dots,
        )
    }
}

/// The target as written.
fn whole(target: Parsed<'_>) -> (String, Layout) {
    (String::from(target.text), target.layout)
}

/// The target without its scheme, a network-path reference.
fn without_scheme(target: Parsed<'_>) -> (String, Layout) {
    let scheme_end = target.layout.scheme_end();
    let end = |end: usize| end.saturating_sub(scheme_end);
    let layout = target.layout;
    (
        String::from(target.get(scheme_end..)),
        Layout::new(0, end(layout.authority_end()), end(layout.path_end()), end(layout.query_end())),
    )
}

/// The reference for `target` relative to `base`, by the first rule that fits, with its layout.
fn relativize<C: Charset>(base: Parsed<'_>, target: Parsed<'_>) -> (String, Layout) {
    let has_authority = target.layout.has_authority();
    let head = target.layout.authority_end();
    // One comparison of the texts tells how much of each component the two share.
    let (shared, dots_shared) = search::common_prefix_watching(base.text.as_bytes(), target.text.as_bytes());
    if shared < head || base.layout.authority_end() != head || base.layout.scheme_end() != target.layout.scheme_end() {
        let same_scheme = same(base.scheme_part(), target.scheme_part());
        return if same_scheme && has_authority && base.layout.has_authority() {
            without_scheme(target)
        } else {
            whole(target)
        };
    }
    let Some(plan) = within_authority(base, target, shared) else {
        return whole(target);
    };
    if plan.writes_a_path(target) && is_urn(target) {
        return whole(target);
    }
    if plan.reads && plan.fits_layout(base, target) {
        let (text, layout, dots) = plan.write(target);
        // Under an authority both paths are empty or start with `/`. Where neither has a dot segment, a merge keeps the
        // shared directory and restates the rest of the target's path, and nothing else in it changes. The directory
        // they share is the base's, so the suffix is all that is left of the target to look at.
        let watched = dots_shared || plan.dots;
        let certain = has_authority && !dots && target.layout.path_end() > target.layout.authority_end() && (!watched || !has_dot_segments(base.path()));
        if certain || resolves_to_target::<C>(base, target, Parsed { text: &text, layout }) {
            return (text, layout);
        }
    }
    if has_authority { without_scheme(target) } else { whole(target) }
}

/// Whether `reference` merges with the path of `base` to what the path of `target` is without its dot segments. The
/// three have one scheme and one authority, the path of `base` starts with `/`, and that of `reference` is relative and
/// not empty.
///
/// The paths are written without their dot segments in one buffer, one after the other.
fn merges_to_target(base: Parsed<'_>, target: Parsed<'_>, reference: Parsed<'_>) -> bool {
    let path = base.path();
    let directory = search::rfind(path.as_bytes(), b'/').and_then(|slash| path.get(..=slash)).unwrap_or_default();
    let mut out = String::with_capacity(total([directory.len(), reference.path().len(), target.path().len()]));
    remove(directory, &mut out, 0);
    remove(reference.path(), &mut out, 0);
    let merged = out.len();
    remove(target.path(), &mut out, merged);
    let (merged, expected) = out.as_bytes().split_at(merged);
    merged == expected
}

/// Whether `reference`, which has the query and the fragment of `target`, resolves against `base` to what `target`
/// resolves to.
fn resolves_to_target<C: Charset>(base: Parsed<'_>, target: Parsed<'_>, reference: Parsed<'_>) -> bool {
    // Under one authority only the paths can differ, and no path needs a guard.
    let path = reference.path();
    if target.layout.has_authority() && !path.is_empty() && !path.starts_with('/') && base.path().starts_with('/') {
        return merges_to_target(base, target, reference);
    }
    let base = Identifier::<&str, C, Full>::from_raw(base.text, base.layout);
    let resolved = Identifier::<&str, C, Reference>::from_raw(reference.text, reference.layout).resolve_against(&base);
    // A target with dot segments resolves to something else than its text.
    if has_dot_segments(target.path()) {
        resolved == Identifier::<&str, C, Full>::from_raw(target.text, target.layout).resolve_against(&base)
    } else {
        resolved == target.text
    }
}

/// The reference for a target that shares the scheme and the authority of the base, or `None` when there is none. The
/// two texts share their first `shared` bytes.
fn within_authority(base: Parsed<'_>, target: Parsed<'_>, shared: usize) -> Option<Plan> {
    let layout = target.layout;
    let ends = |end: usize, other: usize| end == other && shared >= end;
    if !ends(layout.path_end(), base.layout.path_end()) {
        return Some(relative_path(base, target, shared));
    }
    let suffix = |from| Plan {
        ups: 0,
        prefix: "",
        from,
        reads: true,
        dots: false,
    };
    if ends(layout.query_end(), base.layout.query_end()) {
        return Some(suffix(layout.query_end()));
    }
    if target.query().is_some() {
        return Some(suffix(layout.path_end()));
    }
    // A reference overrides the base's query only with a path (RFC 3986 section 5.2.2), so dropping the query means
    // restating the path the two share.
    same_path(target.path(), layout.authority_end())
}

/// The shortest non-empty relative path that resolves back to `path` against a base with that same path: its last
/// segment, or `./` when it names a directory. `None` when there is none. `start` is the offset of the path in its
/// text.
fn same_path(path: &str, start: usize) -> Option<Plan> {
    if path.is_empty() {
        return None;
    }
    let last = search::rfind(path.as_bytes(), b'/').map_or(0, |slash| slash + 1);
    let prefix = match path.get(last..).unwrap_or_default() {
        "" => "./",
        // Resolution removes dot segments, so a path that ends in one cannot be restated.
        "." | ".." => return None,
        // A first segment that holds a `:` would read as a scheme (RFC 3986 section 4.2).
        segment if search::contains(segment.as_bytes(), b':') => "./",
        _ => "",
    };
    Some(Plan {
        ups: 0,
        prefix,
        from: start + last,
        reads: true,
        dots: false,
    })
}

/// The path-relative reference from the directory of the path of `base` to the path of `target`, with `../` for each
/// level to climb. The two texts share their first `shared` bytes, their schemes and their authorities among them.
fn relative_path(base: Parsed<'_>, target: Parsed<'_>, shared: usize) -> Plan {
    let start = target.layout.authority_end();
    let (base_path, target_path) = (base.path(), target.path());
    if base_path.starts_with('/') != target_path.starts_with('/') {
        return Plan {
            ups: 0,
            prefix: "",
            from: start,
            reads: bare_is_plain(target_path),
            dots: true,
        };
    }
    // The segments the two share are those of their longest common prefix, up to its last `/`.
    let common = (shared - start).min(base_path.len()).min(target_path.len());
    let shared = search::rfind(target_path.as_bytes().get(..common).unwrap_or_default(), b'/').map_or(0, |slash| slash + 1);
    let base_rest = base_path.get(shared..).unwrap_or_default();
    let target_rest = target_path.get(shared..).unwrap_or_default();
    let (ups, dots) = search::count_slashes(base_rest.as_bytes());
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
    Plan {
        ups,
        prefix,
        from: start + shared,
        reads: true,
        dots: dots || base_rest.starts_with('.'),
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
    /// Where such a reference would resolve elsewhere, as it can against a base with dot segments, the identifier
    /// without its scheme, or the identifier, takes its place. They take its place too where the reference or its
    /// resolution would pass 4 GiB, so the result never does.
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
