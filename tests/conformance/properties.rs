//! One check per property. Each check runs on one case and returns the first [`Mismatch`] it finds. [`run`](crate::run)
//! drives the checks over the fixed inputs and the generators.
//!
//! A check compares two results only where both versions accept every input, because [`acceptance`] reports a
//! difference there. It leaves out the cases that a predicate of [`changes`] names and a resolution that 4.1.1 refuses,
//! and no other.

use crate::{
    Mapping,
    Mismatch,
    Outcome,
    Production,
    Rung,
    changes,
    generate::Setter,
    inputs::RESOLUTION_BASES,
    known_differences,
    others::{self, Crate},
    v4,
    v5,
};

/// The name of [`acceptance`].
pub const ACCEPTANCE: &str = "acceptance_matches_4_1_1";
/// The name of [`components`].
pub const COMPONENTS: &str = "components_match_4_1_1";
/// The name of [`resolution`].
pub const RESOLUTION: &str = "resolution_matches_4_1_1";
/// The name of [`relativization`].
pub const RELATIVIZATION: &str = "relativization_matches_4_1_1";
/// The name of [`normal_forms`].
pub const NORMAL_FORMS: &str = "normal_forms_match_4_1_1";
/// The name of [`equivalence`].
pub const EQUIVALENCE: &str = "equivalence_matches_4_1_1";
/// The name of [`mapping`].
pub const MAPPING: &str = "mapping_matches_4_1_1";
/// The name of [`setters`].
pub const SETTERS: &str = "setters_match_4_1_1";
/// The name of [`rfc_crates`].
pub const RFC_CRATES: &str = "acceptance_agrees_with_rfc_crates";
/// The name of [`rfc_resolution`].
pub const RFC_RESOLUTION: &str = "resolution_agrees_with_rfc_crates";

/// `accepts` or `rejects`.
const fn verdict(accepted: bool) -> &'static str {
    if accepted { "accepts" } else { "rejects" }
}

/// Fails `property` on `case` when `v4` and `v5` are two values that differ, or a value and a refusal. Two refusals
/// agree whatever their messages, and a rejected input leaves the case to [`acceptance`].
fn compare(property: &'static str, case: impl FnOnce() -> String, v4: Outcome, v5: Outcome) -> Result<(), Mismatch> {
    let agree = match (&v4, &v5) {
        (Outcome::Rejected, _) | (_, Outcome::Rejected) | (Outcome::Failed(_), Outcome::Failed(_)) => true,
        (Outcome::Value(old), Outcome::Value(new)) => old == new,
        (Outcome::Failed(_), Outcome::Value(_)) | (Outcome::Value(_), Outcome::Failed(_)) => false,
    };
    if agree { Ok(()) } else { Err(Mismatch::versions(property, case(), v4, v5)) }
}

/// Whether both versions accept `input` as `production`.
fn both_accept(production: Production, input: &str) -> bool {
    v4::accepts(production, input) && v5::accepts(production, input)
}

/// For each of the six productions, 5.0 accepts `input` exactly when 4.1.1 does. For a relative production
/// 4.1.1 accepts when its reference accepts and finds no scheme.
///
/// # Errors
///
/// The [`Mismatch`] of the first production on which the two differ.
pub fn acceptance(input: &str) -> Result<(), Mismatch> {
    for production in Production::ALL {
        let (old, new) = (v4::accepts(production, input), v5::accepts(production, input));
        if old != new {
            let case = format!("{input:?} as {production}");
            return Err(Mismatch::versions(ACCEPTANCE, case, verdict(old), verdict(new)));
        }
    }
    Ok(())
}

/// Where both versions accept `input` as a production, the scheme, authority, path, query and fragment are equal.
///
/// # Errors
///
/// The [`Mismatch`] of the first production on which the components differ.
pub fn components(input: &str) -> Result<(), Mismatch> {
    for production in Production::ALL {
        if let (Some(old), Some(new)) = (v4::components(production, input), v5::components(production, input))
            && old != new
        {
            let case = format!("{input:?} as {production}");
            return Err(Mismatch::versions(COMPONENTS, case, format!("{old:?}"), format!("{new:?}")));
        }
    }
    Ok(())
}

/// Where both versions accept `reference` as a production, its resolution against each of the 14 bases is equal as a
/// string. An IRI production resolves against the base as an `Iri`, and a URI production against it as a `Uri`. A case
/// that 4.1.1 refuses to resolve is left out, because resolution in 5.0 cannot fail, and so is a URN, which 5.0 gives
/// back as written.
///
/// # Errors
///
/// The [`Mismatch`] of the first production and base on which the results differ.
pub fn resolution(reference: &str) -> Result<(), Mismatch> {
    for production in Production::ALL {
        if !both_accept(production, reference) || changes::is_urn(production, reference) {
            continue;
        }
        for base in RESOLUTION_BASES {
            let old = v4::resolve(production.flavour(), reference, base);
            if matches!(old, Outcome::Failed(_)) {
                continue;
            }
            let new = v5::resolve(production, reference, base);
            compare(RESOLUTION, || format!("{reference:?} as {production} against {base:?}"), old, new)?;
        }
    }
    Ok(())
}

/// Where both versions accept `base` and `target` as full identifiers, `target.relative_to(base)` is equal as a string,
/// as an `Iri` and as a `Uri`. A target that is a URN is left out, because 5.0 writes no relative path for it.
///
/// # Errors
///
/// The [`Mismatch`] of the first charset on which the results differ.
pub fn relativization(base: &str, target: &str) -> Result<(), Mismatch> {
    for production in [Production::Iri, Production::Uri] {
        if !both_accept(production, base) || !both_accept(production, target) || changes::is_urn(production, target) {
            continue;
        }
        let old = v4::relative_to(production.flavour(), target, base);
        let new = v5::relative_to(production.flavour(), target, base);
        compare(RELATIVIZATION, || format!("{target:?} relative to {base:?} as {production}"), old, new)?;
    }
    Ok(())
}

/// Where both versions accept `input` as a production, `normalized()` and `normalized_for_scheme()` are equal as
/// strings. A URN, an IPv6 literal that 5.0 rewrites, an empty first segment that 5.0 keeps, the dot segments that a path
/// without a root keeps and the `~` that a DID has escaped leave out both forms, and the scheme-based steps that 5.0
/// changes leave out `normalized_for_scheme()`.
///
/// # Errors
///
/// The [`Mismatch`] of the first production and form on which the results differ.
pub fn normal_forms(input: &str) -> Result<(), Mismatch> {
    for production in Production::ALL {
        if !both_accept(production, input) {
            continue;
        }
        let Some(components) = v4::components(production, input) else {
            continue;
        };
        if changes::is_urn(production, input) || changes::normal_form_changed(&components) || changes::did_tilde_escaped(&components) {
            continue;
        }
        let old = v4::normalized(production, input, Rung::Syntax);
        let new = v5::normalized(production, input, Rung::Syntax);
        compare(NORMAL_FORMS, || format!("normalized() of {input:?} as {production}"), old, new)?;
        if changes::scheme_steps_changed(&components) {
            continue;
        }
        let old = v4::normalized(production, input, Rung::Scheme);
        let new = v5::normalized(production, input, Rung::Scheme);
        compare(NORMAL_FORMS, || format!("normalized_for_scheme() of {input:?} as {production}"), old, new)?;
    }
    Ok(())
}

/// Where both versions accept `first` and `second` as a production, `equivalent()` agrees. A pair with a URN, with an
/// IPv6 literal that 5.0 rewrites, with an empty first segment that 5.0 keeps or with the dot segments that a path
/// without a root keeps is left out.
///
/// # Errors
///
/// The [`Mismatch`] of the first production on which the results differ.
pub fn equivalence(first: &str, second: &str) -> Result<(), Mismatch> {
    for production in Production::ALL {
        if !both_accept(production, first) || !both_accept(production, second) {
            continue;
        }
        let rewritten = |input: &str| changes::is_urn(production, input) || v4::components(production, input).is_some_and(|c| changes::normal_form_changed(&c));
        if rewritten(first) || rewritten(second) {
            continue;
        }
        let old = v4::equivalent(production, first, second);
        let new = v5::equivalent(production, first, second);
        compare(EQUIVALENCE, || format!("{first:?} equivalent to {second:?} as {production}"), old, new)?;
    }
    Ok(())
}

/// Where both versions accept `input` as an IRI production, `to_uri()` and `to_uri_with_idna_host()` are equal as
/// strings. 4.1.1 names them `to_uri_ref()` and `to_uri_ref_with_idna_host()` on a reference.
/// [`changes::idna_host_emptied`] and [`changes::idna_host_broken`] leave out the hosts that 4.1.1 emptied and those it
/// wrote with a character that no host may hold.
///
/// # Errors
///
/// The [`Mismatch`] of the first production and mapping on which the results differ.
pub fn mapping(input: &str) -> Result<(), Mismatch> {
    for production in [Production::Iri, Production::IriRef, Production::RelativeIri] {
        if !both_accept(production, input) {
            continue;
        }
        for (mapping, name) in [(Mapping::Plain, "to_uri()"), (Mapping::Idna, "to_uri_with_idna_host()")] {
            let old = v4::to_uri(production, input, mapping);
            let new = v5::to_uri(production, input, mapping);
            if let (Outcome::Value(old), Outcome::Value(new)) = (&old, &new)
                && changes::idna_host_broken(old)
                && v5::accepts(Production::UriRef, new)
            {
                continue;
            }
            if let Outcome::Value(mapped) = &old
                && let (Some(before), Some(after)) = (v4::components(production, input), v4::components(Production::UriRef, mapped))
                && changes::idna_host_emptied(&before, &after)
            {
                continue;
            }
            compare(MAPPING, || format!("{name} of {input:?} as {production}"), old, new)?;
        }
    }
    Ok(())
}

/// Where both versions accept `input` as one of the four productions with setters, the component `parse` of 5.0 accepts
/// `value` exactly when 4.1.1's setter succeeds, and the results are equal. A full identifier keeps its scheme, so
/// `set_scheme` with `None` is left out on it.
///
/// # Errors
///
/// The [`Mismatch`] of the first production on which the results differ.
pub fn setters(input: &str, setter: Setter, value: Option<&str>) -> Result<(), Mismatch> {
    for production in Production::SHARED {
        if production.is_full() && setter == Setter::Scheme && value.is_none() {
            continue;
        }
        let old = v4::set(production, input, setter, value);
        let new = v5::set(production, input, setter, value);
        compare(SETTERS, || format!("{}({value:?}) on {input:?} as {production}", setter.method()), old, new)?;
    }
    Ok(())
}

/// For each of the four productions of [`Production::SHARED`], iri-rs 5 accepts `input` exactly when oxiri, fluent-uri
/// and iri-string do, or [`known_differences`] lists the disagreement.
///
/// # Errors
///
/// The [`Mismatch`] of the first production with a disagreement that no entry explains, with the verdict of each crate.
pub fn rfc_crates(input: &str) -> Result<(), Mismatch> {
    for production in Production::SHARED {
        let ours = v5::accepts(production, input);
        let unexplained = Crate::OTHERS.into_iter().any(|krate| {
            others::accepts(krate, production, input)
                .is_some_and(|theirs| theirs != ours && known_differences::explain(input, production, krate, theirs).is_none())
        });
        if unexplained {
            let mut results = vec![(Crate::IriRs5.name(), verdict(ours).to_owned())];
            for krate in Crate::OTHERS {
                if let Some(theirs) = others::accepts(krate, production, input) {
                    results.push((krate.name(), verdict(theirs).to_owned()));
                }
            }
            return Err(Mismatch {
                property: RFC_CRATES,
                case: format!("{input:?} as {production}"),
                results,
            });
        }
    }
    Ok(())
}

/// iri-rs 5 resolves `reference` against `base` to what oxiri, fluent-uri and iri-string resolve it to. It holds for a
/// reference that a page links to, and not for every one: the crates differ where a path without an authority would
/// begin with `//`.
///
/// # Errors
///
/// The [`Mismatch`] with what each crate gives.
pub fn rfc_resolution(base: &str, reference: &str) -> Result<(), Mismatch> {
    let ours = others::resolve(Crate::IriRs5, reference, base);
    if Crate::OTHERS.into_iter().all(|krate| others::resolve(krate, reference, base) == ours) {
        return Ok(());
    }
    let results = [Crate::IriRs5].into_iter().chain(Crate::OTHERS);
    Err(Mismatch {
        property: RFC_RESOLUTION,
        case: format!("{reference:?} against {base:?}"),
        results: results
            .map(|krate| (krate.name(), format!("{:?}", others::resolve(krate, reference, base))))
            .collect(),
    })
}
