//! The checks of `resolve_any`, `normalize_any` and `compose_any`.

use std::{ops::Deref, str};

use iri_rs::{
    Identifier,
    ReferenceKind,
    charset::{Ascii, Charset, Unicode},
    form::{Full, Reference, Relative},
    resolve::Base,
};
use libfuzzer_sys::arbitrary::{Arbitrary, Unstructured};

use crate::calls::{FormCalls, assert_valid, texts};

/// Checks that `concat` of `head`, where it parses, with `tail` gives what `parse` of the joined text gives.
fn concat_as<C: Charset, F: FormCalls>(head: &str, tail: &str) {
    let Ok(identifier) = Identifier::<&str, C, F>::parse(head) else { return };
    let joined = [head, tail].concat();
    let (concatenated, parsed) = (identifier.concat(tail), Identifier::<&str, C, F>::parse(&joined));
    assert_eq!(
        concatenated.as_ref().map(texts).map_err(|error| (error.input(), error.syntax_error())),
        parsed.as_ref().map(texts).map_err(|&error| (&joined, error)),
        "{head:?} {tail:?}"
    );
}

/// Checks that `target` relativised against `base` is valid, and resolves against `base` to what `target` resolves to.
fn assert_round_trip<S: Deref<Target = str>, B: Deref<Target = str>, C: Charset>(target: &Identifier<S, C, Full>, base: &Identifier<B, C, Full>) {
    let relative = target.relative_to(base);
    assert_valid(&relative);
    assert_eq!(
        relative.resolve_against(base),
        target.resolve_against(base),
        "{target:?} against {base:?} as {relative:?}"
    );
}

/// Runs the checks of [`resolve_any`] on `base` and `reference` in the charset `C`.
fn resolve_as<C: Charset>(base: &str, reference: &str) {
    let (Ok(base), Ok(reference)) = (Identifier::<&str, C, Full>::parse(base), Identifier::<&str, C, Reference>::parse(reference)) else {
        return;
    };
    let resolved = reference.resolve_against(&base);
    assert_valid(&resolved);
    assert_eq!(reference.resolve_against_into(&base, String::new()), resolved, "{reference:?} against {base:?}");
    let prepared = Base::new(base);
    assert_eq!(texts(&prepared.resolve(&reference)), texts(&resolved), "{reference:?} against {base:?}");
    assert_eq!(prepared.resolve_into(&reference, String::new()), resolved, "{reference:?} against {base:?}");
    assert_round_trip(&resolved, &base);
    if let Some(target) = reference.as_full() {
        assert_round_trip(&target, &base);
    }
    assert_round_trip(&base, &base);
}

/// Takes two strings and, where the first parses as a full identifier and the second as a reference, resolves the
/// reference against the base. It runs as an IRI, and as a URI where both texts parse as one.
///
/// - The result, and the reference that relativising it against the base gives, have the components that parsing their
///   texts gives. `resolve_against_into`, and `resolve` and `resolve_into` of the base as a `Base`, give what
///   `resolve_against` gives.
/// - `concat` of the first string, where it parses as one of the six productions, with the second gives what `parse`
///   of the joined text gives.
/// - The result, the reference where it has a scheme, and the base, each relativised against the base, resolve to what
///   they resolve to themselves.
///
/// Run with `-max_len=1048576 -timeout=2`, the target also fails on resolution that is superlinear in the number of dot
/// segments.
///
/// # Panics
///
/// When iri-rs breaks one of these properties.
pub fn resolve_any(data: &[u8]) {
    let Ok((base, reference)) = <(&str, &str)>::arbitrary_take_rest(Unstructured::new(data)) else {
        return;
    };
    resolve_as::<Unicode>(base, reference);
    resolve_as::<Ascii>(base, reference);
    concat_as::<Unicode, Full>(base, reference);
    concat_as::<Unicode, Reference>(base, reference);
    concat_as::<Unicode, Relative>(base, reference);
    concat_as::<Ascii, Full>(base, reference);
    concat_as::<Ascii, Reference>(base, reference);
    concat_as::<Ascii, Relative>(base, reference);
}

/// Checks that `normal`, the syntax-based normal form of `value`, is valid, is its own normal form, is equivalent to
/// `value`, and is what normalising an owned copy gives. The scheme-based normal form is valid and is its own normal
/// form too.
fn assert_normal_form<S: Deref<Target = str>, C: Charset>(value: Identifier<&str, C, Reference>, normal: &Identifier<S, C, Reference>) {
    assert_valid(normal);
    assert_eq!(normal.normalized().as_str(), normal.as_str(), "{value:?}");
    assert!(value.equivalent(normal), "{value:?} {normal:?}");
    assert!(normal.equivalent(&value), "{value:?} {normal:?}");
    assert_eq!(value.into_owned().into_normalized().as_str(), normal.as_str(), "{value:?}");
    let by_scheme = value.normalized_for_scheme();
    assert_valid(by_scheme.as_inner());
    assert_eq!(by_scheme.normalized_for_scheme().as_str(), by_scheme.as_str(), "{value:?}");
}

/// Runs the checks of [`normalize_any`] on `a` and `b` in the charset `C`.
fn normalize_as<C: Charset>(a: &str, b: &str) {
    let (Ok(a), Ok(b)) = (Identifier::<&str, C, Reference>::parse(a), Identifier::<&str, C, Reference>::parse(b)) else {
        return;
    };
    let (normal_a, normal_b) = (a.normalized(), b.normalized());
    assert_eq!(a.equivalent(&b), normal_a == normal_b, "{a:?} {b:?}");
    assert_eq!(a.equivalent(&b), b.equivalent(&a), "{a:?} {b:?}");
    assert_normal_form(a, normal_a.as_inner());
    assert_normal_form(b, normal_b.as_inner());
}

/// Takes two strings and, where both parse as references, compares them under the syntax-based normalisation of RFC
/// 3986 section 6.2.2, which gives a URN its RFC 8141 form. It runs as an IRI, and as a URI where both texts parse as
/// one.
///
/// - `equivalent()` holds exactly when the normal forms are equal, and is symmetric.
/// - Each normal form is valid, is its own normal form, is equivalent to its value, and is what `into_normalized()`
///   gives. The scheme-based normal form is valid and is its own normal form too.
///
/// # Panics
///
/// When iri-rs breaks one of these properties.
pub fn normalize_any(data: &[u8]) {
    let Ok((a, b)) = <(&str, &str)>::arbitrary_take_rest(Unstructured::new(data)) else {
        return;
    };
    normalize_as::<Unicode>(a, b);
    normalize_as::<Ascii>(a, b);
}

/// Checks that `compose` of the parts of `identifier` gives `identifier`, and that each setter shared by every form,
/// given the identifier's own component, gives it back. Returns the owned identifier.
fn assert_composes<C: Charset, F: FormCalls>(identifier: Identifier<&str, C, F>) -> Identifier<String, C, F> {
    let whole = texts(&identifier);
    let parts = identifier.parts();
    assert_eq!(texts(&Identifier::compose(parts)), whole);
    let mut owned = identifier.into_owned();
    owned.set_authority(parts.authority);
    assert_eq!(texts(&owned), whole);
    owned.set_path(parts.path);
    assert_eq!(texts(&owned), whole);
    owned.set_query(parts.query);
    assert_eq!(texts(&owned), whole);
    owned.set_fragment(parts.fragment);
    assert_eq!(texts(&owned), whole);
    owned
}

/// Checks that removing a component of `owned` with its setter gives a valid identifier that keeps every other
/// component, with the path guard the only change to the path.
fn assert_removals<C: Charset, F: FormCalls>(owned: &Identifier<String, C, F>) {
    let whole = texts(owned);
    let mut without = owned.clone();
    without.set_authority(None);
    assert_valid(&without);
    let after = texts(&without);
    assert_eq!(
        (after.scheme, after.authority, after.query, after.fragment),
        (whole.scheme, None, whole.query, whole.fragment)
    );
    assert!(after.path.ends_with(whole.path), "{owned:?} became {without:?}");
    let mut without = owned.clone();
    without.set_query(None);
    without.set_fragment(None);
    assert_valid(&without);
    let after = texts(&without);
    assert_eq!(
        (after.scheme, after.authority, after.path, after.query, after.fragment),
        (whole.scheme, whole.authority, whole.path, None, None)
    );
}

/// Runs the checks of [`compose_any`] on `text` in the charset `C`.
fn compose_as<C: Charset>(text: &str) {
    let Ok(reference) = Identifier::<&str, C, Reference>::parse(text) else {
        return;
    };
    let mut owned = assert_composes(reference);
    owned.set_scheme(reference.scheme());
    assert_eq!(texts(&owned), texts(&reference));
    assert_removals(&owned);
    let mut without = owned.clone();
    without.set_scheme(None);
    assert_valid(&without);
    let (whole, after) = (texts(&owned), texts(&without));
    assert_eq!(
        (after.scheme, after.authority, after.query, after.fragment),
        (None, whole.authority, whole.query, whole.fragment)
    );
    assert!(after.path.ends_with(whole.path), "{owned:?} became {without:?}");
    match reference.classify() {
        ReferenceKind::Full(full) => {
            let mut owned = assert_composes(full);
            owned.set_scheme(full.scheme());
            assert_eq!(texts(&owned), texts(&full));
            assert_removals(&owned);
        }
        ReferenceKind::Relative(relative) => assert_removals(&assert_composes(relative)),
    }
}

/// Takes one string and, where it parses as a reference, puts it together again. It runs as an IRI, and as a URI where
/// the text parses as one, and on the full identifier or relative reference that the reference is.
///
/// - `compose(x.parts())` gives `x`.
/// - Each setter, given the value's own component, gives the value back.
/// - Removing the scheme, the authority, or the query and the fragment gives a valid identifier that keeps every other
///   component, with the path guard the only change to the path.
///
/// # Panics
///
/// When iri-rs breaks one of these properties.
pub fn compose_any(data: &[u8]) {
    let Ok(text) = str::from_utf8(data) else { return };
    compose_as::<Unicode>(text);
    compose_as::<Ascii>(text);
}
