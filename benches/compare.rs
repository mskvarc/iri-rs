//! The `compare` benchmark. It measures iri-rs 4.1.1 and 5 on the same inputs in one binary, and oxiri 0.3.1,
//! fluent-uri 0.4.1 and iri-string 0.7.16 for parsing and the operations they share.
//!
//! Every ID has the form `<suite>/<case>/<crate>`, where the crate is `v4`, `v5`, `oxiri`, `fluent-uri` or
//! `iri-string`. `IRI_RS_COMPARE_ORDER=v5-first` measures 5 before 4.1.1 within each group, and `v4-first`, the
//! default, the other way round. The release measurement runs both orders and takes the mean of the two medians.
//!
//! - `parse_iri`, `parse_iri_ref` and `parse_uri` parse the corpus of 4.1.1 (`inputs`) as `Iri`, `IriRef` and `Uri`.
//!   `parse_iri_ref` adds the references of the corpus.
//! - `accessors` reads the five components of each IRI of the corpus.
//! - `resolve` resolves the vectors of RFC 3986 section 5.4 against their base.
//! - `relative_to` relativises the results of the normal vectors of RFC 3986 section 5.4.1 against that base.
//! - `normalized` normalises each IRI of the corpus.
//! - `equivalent` compares each IRI of the corpus with an equal copy and with the next IRI, and equivalent
//!   pairs that are not equal.
//! - `set_path`, `set_query` and `to_uri` edit or map each IRI of the corpus.
//! - `pathological` resolves and normalises three deep paths with n = 100,000.
//!
//! oxiri, fluent-uri and iri-string are measured on parse, the accessors and resolve, and fluent-uri and iri-string on
//! `normalized` too. oxiri has no URI parser, so `parse_uri` leaves it out.

use std::{env, hint::black_box};

use criterion::{BatchSize, BenchmarkGroup, Criterion, criterion_group, criterion_main, measurement::WallTime};
use iri_rs::component::{Path, Query};
use iri_string::{
    format::ToDedicatedString,
    types::{IriAbsoluteStr, IriReferenceStr, IriStr, UriStr},
};

#[expect(
    clippy::allow_attributes_without_reason,
    reason = "the shared corpus allows dead code, because each bench uses a different part of it"
)]
mod inputs;

use inputs::{Case, IRI_CORPUS, REF_CORPUS, RFC3986_ABNORMAL, RFC3986_BASE, RFC3986_NORMAL, URI_CORPUS};

/// One group of measurements.
type Group<'a> = BenchmarkGroup<'a, WallTime>;

/// The path that `set_path` writes.
const NEW_PATH: &str = "/x/y/z/w";

/// The query that `set_query` writes.
const NEW_QUERY: &str = "k=v&m=n";

/// The depth of the deep paths.
const DEPTH: usize = 100_000;

/// The base that the deep paths are resolved against.
const DEEP_BASE: &str = "http://a/b/c/d;p?q";

/// The equivalent pairs of the unit test `equivalent_agrees_with_normalized` that are not equal.
const EQUIVALENT_PAIRS: &[(&str, &str)] = &[
    ("HTTP://a/b", "http://a/b"),
    ("http://A.com/b", "http://a.com/b"),
    ("http://a/%7Eb", "http://a/~b"),
    ("http://a/%2f", "http://a/%2F"),
    ("http://a/b/../c", "http://a/c"),
    ("../..", "../../"),
    ("./a", "a"),
    ("a/../b", "b"),
    ("../a/..", "../"),
    ("x/./y", "x/y"),
    ("http://host/b/..//a", "http://host//a"),
    ("urn:/a:b", "urn:/./a:b"),
    ("http://UsEr%7e@a/", "http://UsEr~@a/"),
    ("http://a/b/%2E%2E/c", "http://a/c"),
    ("foo:/.", "foo:/"),
];

/// Whether `IRI_RS_COMPARE_ORDER` asks for 5 before 4.1.1.
fn v5_first() -> bool {
    env::var("IRI_RS_COMPARE_ORDER").is_ok_and(|order| order == "v5-first")
}

/// Measures `v4` and `v5` on `case` in the order that `IRI_RS_COMPARE_ORDER` sets.
fn versions<R4, R5>(group: &mut Group<'_>, case: &str, mut v4: impl FnMut() -> R4, mut v5: impl FnMut() -> R5) {
    if v5_first() {
        group.bench_function(format!("{case}/v5"), |b| b.iter(&mut v5));
        group.bench_function(format!("{case}/v4"), |b| b.iter(&mut v4));
    } else {
        group.bench_function(format!("{case}/v4"), |b| b.iter(&mut v4));
        group.bench_function(format!("{case}/v5"), |b| b.iter(&mut v5));
    }
}

/// Measures `run` on `case` for the crate `krate`.
fn other<R>(group: &mut Group<'_>, case: &str, krate: &str, mut run: impl FnMut() -> R) {
    group.bench_function(format!("{case}/{krate}"), |b| b.iter(&mut run));
}

/// The case label of the vector at `index` in a list named `list`, counted from 1.
fn vector_label(list: &str, index: usize) -> String {
    format!("{list}_{:02}", index + 1)
}

/// The vectors of RFC 3986 section 5.4, each with its label.
fn vectors() -> Vec<(String, &'static str, &'static str)> {
    let normal = RFC3986_NORMAL
        .iter()
        .enumerate()
        .map(|(i, &(reference, result))| (vector_label("normal", i), reference, result));
    let abnormal = RFC3986_ABNORMAL
        .iter()
        .enumerate()
        .map(|(i, &(reference, result))| (vector_label("abnormal", i), reference, result));
    normal.chain(abnormal).collect()
}

/// Parses each input as `Iri`, `IriRef` and `Uri`.
fn parse(c: &mut Criterion) {
    let mut group = c.benchmark_group("parse_iri");
    for &Case { label, input } in IRI_CORPUS {
        versions(
            &mut group,
            label,
            || iri_rs_4::Iri::parse(black_box(input)).is_ok(),
            || iri_rs::Iri::<&str>::parse(black_box(input)).is_ok(),
        );
        other(&mut group, label, "oxiri", || oxiri::Iri::parse(black_box(input)).is_ok());
        other(&mut group, label, "fluent-uri", || fluent_uri::Iri::parse(black_box(input)).is_ok());
        other(&mut group, label, "iri-string", || IriStr::new(black_box(input)).is_ok());
    }
    group.finish();

    let mut group = c.benchmark_group("parse_iri_ref");
    for &Case { label, input } in IRI_CORPUS.iter().chain(REF_CORPUS) {
        versions(
            &mut group,
            label,
            || iri_rs_4::IriRef::parse(black_box(input)).is_ok(),
            || iri_rs::IriRef::<&str>::parse(black_box(input)).is_ok(),
        );
        other(&mut group, label, "oxiri", || oxiri::IriRef::parse(black_box(input)).is_ok());
        other(&mut group, label, "fluent-uri", || fluent_uri::IriRef::parse(black_box(input)).is_ok());
        other(&mut group, label, "iri-string", || IriReferenceStr::new(black_box(input)).is_ok());
    }
    group.finish();

    let mut group = c.benchmark_group("parse_uri");
    for &Case { label, input } in URI_CORPUS {
        versions(
            &mut group,
            label,
            || iri_rs_4::Uri::parse(black_box(input)).is_ok(),
            || iri_rs::Uri::<&str>::parse(black_box(input)).is_ok(),
        );
        other(&mut group, label, "fluent-uri", || fluent_uri::Uri::parse(black_box(input)).is_ok());
        other(&mut group, label, "iri-string", || UriStr::new(black_box(input)).is_ok());
    }
    group.finish();
}

/// Reads the scheme, authority, path, query and fragment of each IRI, and sums their lengths.
fn accessors(c: &mut Criterion) {
    let mut group = c.benchmark_group("accessors");
    for &Case { label, input } in IRI_CORPUS {
        let (Ok(v4), Ok(v5)) = (iri_rs_4::Iri::parse(input), iri_rs::Iri::<&str>::parse(input)) else {
            continue;
        };
        versions(
            &mut group,
            label,
            || {
                let iri = black_box(&v4);
                iri.scheme().len()
                    + iri.authority().map_or(0, str::len)
                    + iri.path().len()
                    + iri.query().map_or(0, str::len)
                    + iri.fragment().map_or(0, str::len)
            },
            || {
                let iri = black_box(&v5);
                iri.scheme().as_str().len()
                    + iri.authority().map_or(0, |authority| authority.as_str().len())
                    + iri.path().as_str().len()
                    + iri.query().map_or(0, |query| query.as_str().len())
                    + iri.fragment().map_or(0, |fragment| fragment.as_str().len())
            },
        );
        if let Ok(ox) = oxiri::Iri::parse(input) {
            other(&mut group, label, "oxiri", || {
                let iri = black_box(&ox);
                iri.scheme().len()
                    + iri.authority().map_or(0, str::len)
                    + iri.path().len()
                    + iri.query().map_or(0, str::len)
                    + iri.fragment().map_or(0, str::len)
            });
        }
        if let Ok(fluent) = fluent_uri::Iri::parse(input) {
            other(&mut group, label, "fluent-uri", || {
                let iri = black_box(&fluent);
                iri.scheme().as_str().len()
                    + iri.authority().map_or(0, |authority| authority.as_str().len())
                    + iri.path().as_str().len()
                    + iri.query().map_or(0, |query| query.as_str().len())
                    + iri.fragment().map_or(0, |fragment| fragment.as_str().len())
            });
        }
        if let Ok(string) = IriStr::new(input) {
            other(&mut group, label, "iri-string", || {
                let iri = black_box(string);
                iri.scheme_str().len()
                    + iri.authority_str().map_or(0, str::len)
                    + iri.path_str().len()
                    + iri.query_str().map_or(0, str::len)
                    + iri.fragment_str().map_or(0, str::len)
            });
        }
    }
    group.finish();
}

/// Resolves the vectors of RFC 3986 section 5.4 against their base, each reference parsed beforehand.
fn resolve(c: &mut Criterion) {
    let mut group = c.benchmark_group("resolve");
    let (Ok(base4), Ok(base5), Ok(base_ox), Ok(base_fluent), Ok(base_string)) = (
        iri_rs_4::Iri::parse(RFC3986_BASE),
        iri_rs::Iri::<&str>::parse(RFC3986_BASE),
        oxiri::Iri::parse(RFC3986_BASE),
        fluent_uri::Iri::parse(RFC3986_BASE),
        IriAbsoluteStr::new(RFC3986_BASE),
    ) else {
        return;
    };
    for (label, reference, _) in vectors() {
        let (Ok(v4), Ok(v5)) = (iri_rs_4::IriRef::parse(reference), iri_rs::IriRef::<&str>::parse(reference)) else {
            continue;
        };
        versions(
            &mut group,
            &label,
            || black_box(&v4).resolved(&base4).is_ok(),
            || black_box(&v5).resolve_against(&base5),
        );
        if let Ok(ox) = oxiri::IriRef::parse(reference) {
            other(&mut group, &label, "oxiri", || base_ox.resolve(black_box(&ox)).is_ok());
        }
        if let Ok(fluent) = fluent_uri::IriRef::parse(reference) {
            other(&mut group, &label, "fluent-uri", || black_box(&fluent).resolve_against(&base_fluent).is_ok());
        }
        if let Ok(string) = IriReferenceStr::new(reference) {
            other(&mut group, &label, "iri-string", || {
                black_box(string).resolve_against(base_string).to_dedicated_string()
            });
        }
    }
    group.finish();
}

/// Relativises the results of the normal vectors of RFC 3986 section 5.4.1 against their base.
fn relative_to(c: &mut Criterion) {
    let mut group = c.benchmark_group("relative_to");
    let (Ok(base4), Ok(base5)) = (iri_rs_4::Iri::parse(RFC3986_BASE), iri_rs::Iri::<&str>::parse(RFC3986_BASE)) else {
        return;
    };
    for (index, &(_, target)) in RFC3986_NORMAL.iter().enumerate() {
        let (Ok(v4), Ok(v5)) = (iri_rs_4::Iri::parse(target), iri_rs::Iri::<&str>::parse(target)) else {
            continue;
        };
        let label = vector_label("normal", index);
        versions(&mut group, &label, || black_box(&v4).relative_to(&base4), || black_box(&v5).relative_to(&base5));
    }
    group.finish();
}

/// Normalises each IRI of the corpus.
fn normalized(c: &mut Criterion) {
    let mut group = c.benchmark_group("normalized");
    for &Case { label, input } in IRI_CORPUS {
        let (Ok(v4), Ok(v5)) = (iri_rs_4::Iri::parse(input), iri_rs::Iri::<&str>::parse(input)) else {
            continue;
        };
        versions(&mut group, label, || black_box(&v4).normalized(), || black_box(&v5).normalized().as_str().len());
        if let Ok(fluent) = fluent_uri::Iri::parse(input) {
            other(&mut group, label, "fluent-uri", || black_box(&fluent).normalize());
        }
        if let Ok(string) = IriStr::new(input) {
            other(&mut group, label, "iri-string", || black_box(string).normalize().to_dedicated_string());
        }
    }
    group.finish();
}

/// Compares each IRI of the corpus with an equal copy and with the next IRI, and the equivalent pairs, all as `IriRef`.
fn equivalent(c: &mut Criterion) {
    let mut group = c.benchmark_group("equivalent");
    let mut pairs: Vec<(String, &str, String)> = Vec::new();
    for (index, &Case { label, input }) in IRI_CORPUS.iter().enumerate() {
        pairs.push((format!("equal_{label}"), input, input.to_owned()));
        let next = IRI_CORPUS.get(index + 1).or(IRI_CORPUS.first()).map_or("", |case| case.input);
        pairs.push((format!("different_{label}"), input, next.to_owned()));
    }
    for (index, &(first, second)) in EQUIVALENT_PAIRS.iter().enumerate() {
        pairs.push((vector_label("equivalent", index), first, second.to_owned()));
    }
    for (label, first, second) in &pairs {
        let (Ok(a4), Ok(b4), Ok(a5), Ok(b5)) = (
            iri_rs_4::IriRef::parse(*first),
            iri_rs_4::IriRef::parse(second.as_str()),
            iri_rs::IriRef::<&str>::parse(*first),
            iri_rs::IriRef::<&str>::parse(second.as_str()),
        ) else {
            continue;
        };
        versions(
            &mut group,
            label,
            || black_box(&a4).equivalent(black_box(&b4)),
            || black_box(&a5).equivalent(black_box(&b5)),
        );
    }
    group.finish();
}

/// Writes a new path and a new query into each IRI of the corpus. 5.0 parses the component in the measured call,
/// because 4.1.1's setter checks it there.
fn setters(c: &mut Criterion) {
    let mut group = c.benchmark_group("set_path");
    for &Case { label, input } in IRI_CORPUS {
        let (Ok(v4), Ok(v5)) = (iri_rs_4::Iri::parse(input.to_owned()), iri_rs::Iri::<String>::parse(input.to_owned())) else {
            continue;
        };
        let mut run = |first: bool| {
            if first {
                group.bench_function(format!("{label}/v4"), |b| {
                    b.iter_batched_ref(|| v4.clone(), |iri| iri.set_path(black_box(NEW_PATH)).is_ok(), BatchSize::SmallInput);
                });
            } else {
                group.bench_function(format!("{label}/v5"), |b| {
                    b.iter_batched_ref(
                        || v5.clone(),
                        |iri| Path::parse(black_box(NEW_PATH)).map(|path| iri.set_path(path)).is_ok(),
                        BatchSize::SmallInput,
                    );
                });
            }
        };
        let order = if v5_first() { [false, true] } else { [true, false] };
        for first in order {
            run(first);
        }
    }
    group.finish();

    let mut group = c.benchmark_group("set_query");
    for &Case { label, input } in IRI_CORPUS {
        let (Ok(v4), Ok(v5)) = (iri_rs_4::Iri::parse(input.to_owned()), iri_rs::Iri::<String>::parse(input.to_owned())) else {
            continue;
        };
        let mut run = |first: bool| {
            if first {
                group.bench_function(format!("{label}/v4"), |b| {
                    b.iter_batched_ref(|| v4.clone(), |iri| iri.set_query(Some(black_box(NEW_QUERY))).is_ok(), BatchSize::SmallInput);
                });
            } else {
                group.bench_function(format!("{label}/v5"), |b| {
                    b.iter_batched_ref(
                        || v5.clone(),
                        |iri| Query::parse(black_box(NEW_QUERY)).map(|query| iri.set_query(Some(query))).is_ok(),
                        BatchSize::SmallInput,
                    );
                });
            }
        };
        let order = if v5_first() { [false, true] } else { [true, false] };
        for first in order {
            run(first);
        }
    }
    group.finish();
}

/// Maps each IRI of the corpus to a URI.
fn to_uri(c: &mut Criterion) {
    let mut group = c.benchmark_group("to_uri");
    for &Case { label, input } in IRI_CORPUS {
        let (Ok(v4), Ok(v5)) = (iri_rs_4::Iri::parse(input), iri_rs::Iri::<&str>::parse(input)) else {
            continue;
        };
        versions(
            &mut group,
            label,
            || black_box(&v4).to_uri().as_str().len(),
            || black_box(&v5).to_uri().as_str().len(),
        );
    }
    group.finish();
}

/// The three deep references, each with its case label. They are `a/` n times then `../` n times, `a/` n times then
/// `.`, and `/..` n times then `/g`.
fn deep_references() -> [(&'static str, String); 3] {
    [
        ("climb", format!("{}{}", "a/".repeat(DEPTH), "../".repeat(DEPTH))),
        ("dot", format!("{}.", "a/".repeat(DEPTH))),
        ("root", format!("{}/g", "/..".repeat(DEPTH))),
    ]
}

/// Resolves the deep references against their base, and normalises each under `http://h`. A reference that starts with
/// `/` follows `http://h` directly, and any other follows `http://h/`.
fn pathological(c: &mut Criterion) {
    let mut group = c.benchmark_group("pathological");
    let (Ok(base4), Ok(base5)) = (iri_rs_4::Iri::parse(DEEP_BASE), iri_rs::Iri::<&str>::parse(DEEP_BASE)) else {
        return;
    };
    let references = deep_references();
    for (label, reference) in &references {
        let (Ok(v4), Ok(v5)) = (iri_rs_4::IriRef::parse(reference.as_str()), iri_rs::IriRef::<&str>::parse(reference.as_str())) else {
            continue;
        };
        versions(
            &mut group,
            &format!("resolve_{label}"),
            || black_box(&v4).resolved(&base4).is_ok(),
            || black_box(&v5).resolve_against(&base5),
        );
    }
    for (label, reference) in &references {
        let joiner = if reference.starts_with('/') { "" } else { "/" };
        let iri = format!("http://h{joiner}{reference}");
        let (Ok(v4), Ok(v5)) = (iri_rs_4::Iri::parse(iri.as_str()), iri_rs::Iri::<&str>::parse(iri.as_str())) else {
            continue;
        };
        versions(
            &mut group,
            &format!("normalize_{label}"),
            || black_box(&v4).normalized(),
            || black_box(&v5).normalized().as_str().len(),
        );
    }
    group.finish();
}

criterion_group!(
    benches,
    parse,
    accessors,
    resolve,
    relative_to,
    normalized,
    equivalent,
    setters,
    to_uri,
    pathological
);
criterion_main!(benches);
