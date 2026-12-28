//! The test cases of other projects, each with the result that project expects. `tests/corpus/sources.md` records where
//! each file is from.

use iri_rs::{Iri, IriRef, charset::Unicode, component::RegName};
use serde::Deserialize;
use serde_json::Value;

/// A reference, and what it resolves to against a base.
#[derive(Deserialize)]
struct Resolution {
    /// The repository the case is from.
    source: String,
    /// The base.
    base: String,
    /// The reference.
    reference: String,
    /// What the reference resolves to.
    target: String,
}

/// The cases of `tests/corpus/resolution.json`.
fn resolutions() -> Vec<Resolution> {
    serde_json::from_str(include_str!("corpus/resolution.json")).unwrap()
}

/// A domain name, and what UTS 46 `ToASCII` makes of it.
#[derive(Deserialize)]
struct Host {
    /// The domain name.
    input: String,
    /// The result, or `None` where `ToASCII` fails.
    output: Option<String>,
}

/// The cases of the `ToASCII` file `json` of web-platform-tests, whose comments are strings between them.
fn hosts(json: &str) -> Vec<Host> {
    // Two names hold a lone surrogate, which no `str` can. U+FFFD, which replaces it on the web, is refused as well.
    let entries: Vec<Value> = serde_json::from_str(&json.replace("\\ud900", "\\ufffd")).unwrap();
    entries
        .into_iter()
        .filter(|entry| !entry.is_string())
        .map(|entry| serde_json::from_value(entry).unwrap())
        .collect()
}

/// Fails with every line of `failures`, where there is one.
#[track_caller]
fn assert_none(failures: &[String]) {
    assert!(failures.is_empty(), "{} cases fail:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn references_resolve_as_other_projects_expect() {
    let mut failures = Vec::new();
    for case in resolutions() {
        let base = Iri::parse(case.base.as_str()).unwrap();
        let resolved = IriRef::parse(case.reference.as_str()).unwrap().resolve_against(&base);
        if resolved != case.target {
            failures.push(format!(
                "{}: {:?} against {:?} gives {resolved}, not {}",
                case.source, case.reference, case.base, case.target
            ));
        }
    }
    assert_none(&failures);
}

/// Each project relativises in its own way, so its reference is only checked to resolve to the target, by the test
/// above.
#[test]
fn targets_relativise_to_references_that_resolve_back() {
    let mut failures = Vec::new();
    for case in resolutions() {
        let (base, target) = (Iri::parse(case.base.as_str()).unwrap(), Iri::parse(case.target.as_str()).unwrap());
        let relative = target.relative_to(&base);
        let resolved = relative.resolve_against(&base);
        if resolved != target {
            failures.push(format!("{}: {target} relative to {base} is {relative}, which gives {resolved}", case.source));
        }
    }
    assert_none(&failures);
}

/// A name that UTS 46 maps to ASCII gives that name as the host of the URI, and a name that UTS 46 refuses stays
/// percent-encoded, as `to_uri()` writes it.
#[test]
fn hosts_map_to_ascii_as_uts_46_does() {
    let mut failures = Vec::new();
    let names = [include_str!("corpus/wpt/IdnaTestV2.json"), include_str!("corpus/wpt/toascii.json")];
    for Host { input, output } in names.into_iter().flat_map(hosts) {
        // A name may hold characters that no host may, such as a space, so it is written as a host first.
        let text = format!("//{}", RegName::<Unicode>::encode(&input));
        let reference = IriRef::parse(text.as_str()).unwrap();
        let mapped = reference.to_uri_with_idna_host();
        // The mapping keeps the case of an ASCII name, and the normal form lowercases it.
        let normal = mapped.normalized();
        let host = normal.authority().unwrap().host();
        let agrees = output.as_ref().map_or_else(|| mapped == reference.to_uri(), |output| host.as_str() == output);
        if !agrees {
            failures.push(format!("{input:?} gives {}, not {output:?}", host.as_str()));
        }
    }
    assert_none(&failures);
}
