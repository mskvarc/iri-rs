//! Resolution of references against a base, after RFC 3986 section 5.2. It covers the examples of RFC 3986 section 5.4,
//! realistic references, a base prepared once for many references, and resolution into a reused buffer.

#[expect(
    clippy::allow_attributes_without_reason,
    reason = "the shared corpus allows dead code, because each bench uses a different part of it"
)]
mod inputs;

use std::{hint::black_box, mem::take};

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use iri_rs::{Iri, IriRef, resolve::Base};

use crate::inputs::{RFC3986_ABNORMAL, RFC3986_BASE, RFC3986_NORMAL};

/// A base whose path is several segments deep.
const DEEP_BASE: &str = "http://example.com/some/deep/directory/and/file";

/// Realistic references as (label, base, reference), one per branch of the resolver, with representative path lengths.
const REALISTIC: &[(&str, &str, &str)] = &[
    ("abs_clean", RFC3986_BASE, "https://api.example.com/ngsi-ld/v1/entities/urn:ngsi-ld:Device:001"),
    ("abs_ext", RFC3986_BASE, "https://cdn.example.com/assets/js/app.bundle.min.js"),
    ("net_ext", RFC3986_BASE, "//cdn.example.com/assets/app.min.js"),
    ("rel_deep_clean", DEEP_BASE, "other-resource"),
    ("rel_deep_ext", DEEP_BASE, "other.file.v2.json"),
    ("abs_path_long_clean", DEEP_BASE, "/api/v2/collections/items/12345/attributes/temperature"),
];

/// `resolve_against` of the normal and abnormal examples of RFC 3986 section 5.4 against their base.
fn bench_resolved(c: &mut Criterion) {
    let Ok(base) = Iri::parse(RFC3986_BASE) else { return };

    for (group, examples) in [("resolve/rfc3986_normal", RFC3986_NORMAL), ("resolve/rfc3986_abnormal", RFC3986_ABNORMAL)] {
        let mut g = c.benchmark_group(group);
        for (text, _) in examples {
            let Ok(reference) = IriRef::parse(*text) else { continue };
            g.bench_with_input(BenchmarkId::from_parameter(text), &reference, |b, reference| {
                b.iter(|| black_box(reference).resolve_against(black_box(&base)));
            });
        }
        g.finish();
    }
}

/// `resolve_against` of the realistic references.
fn bench_realistic(c: &mut Criterion) {
    let mut g = c.benchmark_group("resolve/realistic");
    for (label, base, text) in REALISTIC {
        let (Ok(base), Ok(reference)) = (Iri::parse(*base), IriRef::parse(*text)) else {
            continue;
        };
        g.bench_with_input(BenchmarkId::from_parameter(label), &reference, |b, reference| {
            b.iter(|| black_box(reference).resolve_against(black_box(&base)));
        });
    }
    g.finish();
}

/// The realistic references resolved against a `Base`, which finds the directory of the base once, and with
/// `resolve_against`, which finds it for every reference that merges with it.
fn bench_prepared(c: &mut Criterion) {
    let mut g = c.benchmark_group("resolve/prepared");
    for (label, base, text) in REALISTIC {
        let (Ok(base), Ok(reference)) = (Iri::parse(*base), IriRef::parse(*text)) else {
            continue;
        };
        let prepared = Base::new(base);
        g.bench_with_input(BenchmarkId::new("base", label), &reference, |b, reference| {
            b.iter(|| black_box(&prepared).resolve(black_box(reference)));
        });
        g.bench_with_input(BenchmarkId::new("resolve_against", label), &reference, |b, reference| {
            b.iter(|| black_box(reference).resolve_against(black_box(&base)));
        });
    }
    g.finish();
}

/// `resolve_against_into` of the examples of RFC 3986 section 5.4, with the buffer of each result reused by the next,
/// so no iteration allocates.
fn bench_in_place(c: &mut Criterion) {
    let Ok(base) = Iri::parse(RFC3986_BASE) else { return };

    let mut g = c.benchmark_group("resolve/in_place");
    for (text, _) in RFC3986_NORMAL.iter().chain(RFC3986_ABNORMAL) {
        let Ok(reference) = IriRef::parse(*text) else { continue };
        g.bench_with_input(BenchmarkId::from_parameter(text), &reference, |b, reference| {
            let mut buffer = String::with_capacity(RFC3986_BASE.len() + text.len());
            b.iter(|| {
                let resolved = black_box(reference).resolve_against_into(black_box(&base), take(&mut buffer));
                buffer = resolved.into_inner();
                buffer.len()
            });
        });
    }
    g.finish();
}

criterion_group!(benches, bench_resolved, bench_realistic, bench_prepared, bench_in_place);
criterion_main!(benches);
