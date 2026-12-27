//! Parsing the corpus as each production, from borrowed text, from owned text and from bytes, and rejecting invalid
//! text.

#[expect(
    clippy::allow_attributes_without_reason,
    reason = "the shared corpus allows dead code, because each bench uses a different part of it"
)]
mod inputs;

use std::hint::black_box;

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use iri_rs::{Iri, IriRef, Uri, UriRef};

use crate::inputs::{INVALID, IRI_CORPUS, REF_CORPUS, URI_CORPUS};

/// `Iri::parse` over borrowed and owned text.
fn bench_iri(c: &mut Criterion) {
    let mut g = c.benchmark_group("parse/iri_borrowed");
    for case in IRI_CORPUS {
        g.bench_with_input(BenchmarkId::from_parameter(case.label), case.input, |b, s| {
            b.iter(|| Iri::parse(black_box(s)).ok());
        });
    }
    g.finish();

    let mut g = c.benchmark_group("parse/iri_owned");
    for case in IRI_CORPUS {
        g.bench_with_input(BenchmarkId::from_parameter(case.label), case.input, |b, s| {
            b.iter(|| Iri::parse(black_box(String::from(s))).ok());
        });
    }
    g.finish();
}

/// `IriRef::parse` over borrowed and owned text, on full identifiers and relative references.
fn bench_iri_ref(c: &mut Criterion) {
    let mut g = c.benchmark_group("parse/iri_ref_borrowed");
    for case in IRI_CORPUS.iter().chain(REF_CORPUS) {
        g.bench_with_input(BenchmarkId::from_parameter(case.label), case.input, |b, s| {
            b.iter(|| IriRef::parse(black_box(s)).ok());
        });
    }
    g.finish();

    let mut g = c.benchmark_group("parse/iri_ref_owned");
    for case in IRI_CORPUS.iter().chain(REF_CORPUS) {
        g.bench_with_input(BenchmarkId::from_parameter(case.label), case.input, |b, s| {
            b.iter(|| IriRef::parse(black_box(String::from(s))).ok());
        });
    }
    g.finish();
}

/// `Uri::parse` over borrowed and owned text.
fn bench_uri(c: &mut Criterion) {
    let mut g = c.benchmark_group("parse/uri_borrowed");
    for case in URI_CORPUS {
        g.bench_with_input(BenchmarkId::from_parameter(case.label), case.input, |b, s| {
            b.iter(|| Uri::parse(black_box(s)).ok());
        });
    }
    g.finish();

    let mut g = c.benchmark_group("parse/uri_owned");
    for case in URI_CORPUS {
        g.bench_with_input(BenchmarkId::from_parameter(case.label), case.input, |b, s| {
            b.iter(|| Uri::parse(black_box(String::from(s))).ok());
        });
    }
    g.finish();
}

/// `UriRef::parse` over borrowed and owned text, on full identifiers and relative references.
fn bench_uri_ref(c: &mut Criterion) {
    let mut g = c.benchmark_group("parse/uri_ref_borrowed");
    for case in URI_CORPUS.iter().chain(REF_CORPUS) {
        g.bench_with_input(BenchmarkId::from_parameter(case.label), case.input, |b, s| {
            b.iter(|| UriRef::parse(black_box(s)).ok());
        });
    }
    g.finish();

    let mut g = c.benchmark_group("parse/uri_ref_owned");
    for case in URI_CORPUS.iter().chain(REF_CORPUS) {
        g.bench_with_input(BenchmarkId::from_parameter(case.label), case.input, |b, s| {
            b.iter(|| UriRef::parse(black_box(String::from(s))).ok());
        });
    }
    g.finish();
}

/// `Iri::parse_bytes` beside the two ways it stands between: `Iri::parse` of a `str`, whose UTF-8 is known, and
/// `str::from_utf8` followed by `Iri::parse`.
fn bench_bytes(c: &mut Criterion) {
    let mut g = c.benchmark_group("parse/bytes");
    for case in IRI_CORPUS {
        let bytes = case.input.as_bytes();
        g.bench_with_input(BenchmarkId::new("parse_bytes", case.label), bytes, |b, bytes| {
            b.iter(|| Iri::parse_bytes(black_box(bytes)).ok());
        });
        g.bench_with_input(BenchmarkId::new("parse", case.label), case.input, |b, text| {
            b.iter(|| Iri::parse(black_box(text)).ok());
        });
        g.bench_with_input(BenchmarkId::new("from_utf8_and_parse", case.label), bytes, |b, bytes| {
            b.iter(|| str::from_utf8(black_box(bytes)).ok().and_then(|text| Iri::parse(text).ok()));
        });
    }
    g.finish();
}

/// `IriRef::parse` and `UriRef::parse` on text they reject.
fn bench_reject(c: &mut Criterion) {
    let mut g = c.benchmark_group("parse/reject_invalid_iri_ref");
    for case in INVALID {
        g.bench_with_input(BenchmarkId::from_parameter(case.label), case.input, |b, s| {
            b.iter(|| IriRef::parse(black_box(s)).err());
        });
    }
    g.finish();

    let mut g = c.benchmark_group("parse/reject_invalid_uri_ref");
    for case in INVALID {
        g.bench_with_input(BenchmarkId::from_parameter(case.label), case.input, |b, s| {
            b.iter(|| UriRef::parse(black_box(s)).err());
        });
    }
    g.finish();
}

criterion_group!(benches, bench_iri, bench_iri_ref, bench_uri, bench_uri_ref, bench_bytes, bench_reject);
criterion_main!(benches);
