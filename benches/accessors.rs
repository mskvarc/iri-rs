//! The five component accessors, `==` between identifiers, and `Hash` of owned identifiers, over the corpus.

#[expect(
    clippy::allow_attributes_without_reason,
    reason = "the shared corpus allows dead code, because each bench uses a different part of it"
)]
mod inputs;

use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
    hint::black_box,
};

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use iri_rs::{Iri, Uri};

use crate::inputs::{IRI_CORPUS, URI_CORPUS};

/// The IRIs of the corpus, borrowed, with their labels.
fn parsed_iris() -> Vec<(&'static str, Iri<&'static str>)> {
    IRI_CORPUS.iter().filter_map(|c| Iri::parse(c.input).ok().map(|i| (c.label, i))).collect()
}

/// The URIs of the corpus, borrowed, with their labels.
fn parsed_uris() -> Vec<(&'static str, Uri<&'static str>)> {
    URI_CORPUS.iter().filter_map(|c| Uri::parse(c.input).ok().map(|u| (c.label, u))).collect()
}

/// The IRIs of the corpus, owned, with their labels.
fn owned_iris() -> Vec<(&'static str, Iri<String>)> {
    IRI_CORPUS
        .iter()
        .filter_map(|c| Iri::parse(String::from(c.input)).ok().map(|i| (c.label, i)))
        .collect()
}

/// The URIs of the corpus, owned, with their labels.
fn owned_uris() -> Vec<(&'static str, Uri<String>)> {
    URI_CORPUS
        .iter()
        .filter_map(|c| Uri::parse(String::from(c.input)).ok().map(|u| (c.label, u)))
        .collect()
}

/// The scheme, authority, path, query and fragment of each identifier, read one after the other.
fn bench_component_extract(c: &mut Criterion) {
    let iris = parsed_iris();
    let uris = parsed_uris();

    let mut g = c.benchmark_group("accessors/iri_fields_each");
    for (label, iri) in &iris {
        g.bench_with_input(BenchmarkId::from_parameter(label), iri, |b, iri| {
            b.iter(|| {
                let iri = black_box(*iri);
                let scheme = iri.scheme().as_str().len();
                let authority = iri.authority().map_or(0, |authority| authority.as_str().len());
                let path = iri.path().as_str().len();
                let query = iri.query().map_or(0, |query| query.as_str().len());
                let fragment = iri.fragment().map_or(0, |fragment| fragment.as_str().len());
                scheme + authority + path + query + fragment
            });
        });
    }
    g.finish();

    let mut g = c.benchmark_group("accessors/uri_fields_each");
    for (label, uri) in &uris {
        g.bench_with_input(BenchmarkId::from_parameter(label), uri, |b, uri| {
            b.iter(|| {
                let uri = black_box(*uri);
                let scheme = uri.scheme().as_str().len();
                let authority = uri.authority().map_or(0, |authority| authority.as_str().len());
                let path = uri.path().as_str().len();
                let query = uri.query().map_or(0, |query| query.as_str().len());
                let fragment = uri.fragment().map_or(0, |fragment| fragment.as_str().len());
                scheme + authority + path + query + fragment
            });
        });
    }
    g.finish();
}

/// `==` between an identifier and itself, and between each identifier and the next one in the corpus.
fn bench_equality(c: &mut Criterion) {
    let iris = parsed_iris();

    let mut g = c.benchmark_group("eq/iri_same");
    for (label, iri) in &iris {
        g.bench_with_input(BenchmarkId::from_parameter(label), iri, |b, iri| {
            b.iter(|| {
                let left = black_box(*iri);
                let right = black_box(*iri);
                left == right
            });
        });
    }
    g.finish();

    let mut g = c.benchmark_group("eq/iri_mixed");
    for ((label, left), (_, right)) in iris.iter().zip(iris.iter().cycle().skip(1)) {
        g.bench_with_input(BenchmarkId::from_parameter(label), &(*left, *right), |b, (left, right)| {
            b.iter(|| black_box(*left) == black_box(*right));
        });
    }
    g.finish();
}

/// `Hash` of owned identifiers into the standard library's default hasher.
fn bench_hash(c: &mut Criterion) {
    let iris = owned_iris();
    let uris = owned_uris();

    let mut g = c.benchmark_group("hash/iri_buf");
    for (label, iri) in &iris {
        g.bench_with_input(BenchmarkId::from_parameter(label), iri, |b, iri| {
            b.iter(|| {
                let mut hasher = DefaultHasher::new();
                black_box(iri).hash(&mut hasher);
                hasher.finish()
            });
        });
    }
    g.finish();

    let mut g = c.benchmark_group("hash/uri_buf");
    for (label, uri) in &uris {
        g.bench_with_input(BenchmarkId::from_parameter(label), uri, |b, uri| {
            b.iter(|| {
                let mut hasher = DefaultHasher::new();
                black_box(uri).hash(&mut hasher);
                hasher.finish()
            });
        });
    }
    g.finish();
}

criterion_group!(benches, bench_component_extract, bench_equality, bench_hash);
criterion_main!(benches);
