//! `equivalent()`, the syntax-based equivalence of RFC 3986 section 6.2.2, over pairs that differ in nothing, in their
//! escapes, in their dot segments and in the case of their scheme.

use std::hint::black_box;

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use iri_rs::Iri;

/// Two texts to compare, and the label of the pair.
struct Pair {
    /// The label of the benchmark.
    label: &'static str,
    /// The first text.
    a: &'static str,
    /// The second text.
    b: &'static str,
}

/// The pair `a`, `b` under `label`.
const fn p(label: &'static str, a: &'static str, b: &'static str) -> Pair {
    Pair { label, a, b }
}

/// Pairs without escapes, dot segments or uppercase letters.
const PLAIN_PAIRS: &[Pair] = &[
    p("root_eq", "http://example.com/", "http://example.com/"),
    p(
        "long_path_eq",
        "http://example.com/a/b/c/d/e/f/g/h/i/j/k/l/m/n.html",
        "http://example.com/a/b/c/d/e/f/g/h/i/j/k/l/m/n.html",
    ),
    p(
        "query_eq",
        "http://example.com/p?a=1&b=2&c=3&d=4&e=5&f=6&g=7&h=8",
        "http://example.com/p?a=1&b=2&c=3&d=4&e=5&f=6&g=7&h=8",
    ),
    p(
        "last_seg_ne",
        "http://example.com/a/b/c/d/e/f/g/h/i/j/k/l/m/n.html",
        "http://example.com/a/b/c/d/e/f/g/h/i/j/k/l/m/n.htmX",
    ),
];

/// Pairs that differ in their escapes.
const PCT_PAIRS: &[Pair] = &[
    p("tilde_encoded", "http://a/%7Eb", "http://a/~b"),
    p("hex_case", "http://a/%2f", "http://a/%2F"),
    p(
        "long_pct",
        "http://example.com/%E4%B8%AD%E6%96%87?q=%E6%B5%8B%E8%AF%95",
        "http://example.com/%E4%B8%AD%E6%96%87?q=%E6%B5%8B%E8%AF%95",
    ),
];

/// Pairs that differ in their dot segments.
const DOT_PAIRS: &[Pair] = &[
    p("shallow_dot", "http://a/b/c/./../../g", "http://a/g"),
    p("deep_dot", "http://a/./b/./c/../d/../e/./f/../../g", "http://a/e/g"),
];

/// Pairs that differ in the case of their scheme.
const SCHEME_CASE_PAIRS: &[Pair] = &[
    p("http_vs_HTTP", "http://example.com/", "HTTP://example.com/"),
    p(
        "https_mixed",
        "HttPs://user:pass@host.example:8443/x/y",
        "https://user:pass@host.example:8443/x/y",
    ),
];

/// The pairs, parsed as IRIs, with their labels.
fn parse_pairs(pairs: &[Pair]) -> Vec<(&'static str, Iri<&'static str>, Iri<&'static str>)> {
    pairs
        .iter()
        .filter_map(|pair| Iri::parse(pair.a).ok().zip(Iri::parse(pair.b).ok()).map(|(a, b)| (pair.label, a, b)))
        .collect()
}

/// `equivalent()` of each pair.
fn bench_equivalent(c: &mut Criterion) {
    for (group, pairs) in [
        ("normalize/equivalent/plain", PLAIN_PAIRS),
        ("normalize/equivalent/pct", PCT_PAIRS),
        ("normalize/equivalent/dot", DOT_PAIRS),
        ("normalize/equivalent/scheme_case", SCHEME_CASE_PAIRS),
    ] {
        let parsed = parse_pairs(pairs);
        let mut g = c.benchmark_group(group);
        for (label, a, b) in &parsed {
            g.bench_with_input(BenchmarkId::from_parameter(label), &(a, b), |bencher, (a, b)| {
                bencher.iter(|| black_box(a).equivalent(black_box(b)));
            });
        }
        g.finish();
    }
}

criterion_group!(benches, bench_equivalent);
criterion_main!(benches);
