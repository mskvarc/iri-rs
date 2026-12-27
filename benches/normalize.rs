//! Walking the segments of a path, and the syntax-based normal form of RFC 3986 section 6.2.2, over the corpus and over
//! a path dense with dot segments.

#[expect(
    clippy::allow_attributes_without_reason,
    reason = "the shared corpus allows dead code, because each bench uses a different part of it"
)]
mod inputs;

use std::hint::black_box;

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use iri_rs::Iri;

use crate::inputs::IRI_CORPUS;

/// An IRI whose path holds dot segments at several depths.
const PATHOLOGICAL: &str = "http://a/x/./y/../z/./a/./b/../../c/./d/./e/../../../f/g/h/./i/j/../../k";

/// `segments()` of each path of the corpus, and `normalized()` of each IRI of the corpus.
fn bench_segment_iter(c: &mut Criterion) {
    let iris: Vec<(&str, Iri<&str>)> = IRI_CORPUS.iter().filter_map(|c| Iri::parse(c.input).ok().map(|i| (c.label, i))).collect();

    let mut g = c.benchmark_group("normalize/segments_iter");
    for (label, iri) in &iris {
        g.bench_with_input(BenchmarkId::from_parameter(label), iri, |b, iri| {
            b.iter(|| {
                black_box(iri)
                    .path()
                    .segments()
                    .fold(0usize, |n, segment| n.wrapping_add(segment.as_str().len()))
            });
        });
    }
    g.finish();

    let mut g = c.benchmark_group("normalize/normalized");
    for (label, iri) in &iris {
        g.bench_with_input(BenchmarkId::from_parameter(label), iri, |b, iri| {
            b.iter(|| black_box(iri).normalized().as_str().len());
        });
    }
    g.finish();
}

/// `normalized()` of the IRI whose path is dense with dot segments.
fn bench_pathological(c: &mut Criterion) {
    let Ok(iri) = Iri::parse(PATHOLOGICAL) else { return };

    c.bench_function("normalize/pathological/normalized", |b| {
        b.iter(|| black_box(&iri).normalized().as_str().len());
    });
}

criterion_group!(benches, bench_segment_iter, bench_pathological);
criterion_main!(benches);
