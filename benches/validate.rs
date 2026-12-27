//! The `parse` of each component on its own, in a URI and in an IRI, over samples and over the paths of the corpus.

#[expect(
    clippy::allow_attributes_without_reason,
    reason = "the shared corpus allows dead code, because each bench uses a different part of it"
)]
mod inputs;

use std::hint::black_box;

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use iri_rs::{
    Iri,
    charset::{Ascii, Unicode},
    component::{Authority, Fragment, Path, Query},
};

use crate::inputs::{IRI_CORPUS, URI_CORPUS};

/// The components of one sample, each as it stands on its own.
struct Sample {
    /// The label of the benchmark.
    label: &'static str,
    /// A path.
    path: &'static str,
    /// A query, without its `?`.
    query: &'static str,
    /// A fragment, without its `#`.
    fragment: &'static str,
    /// An authority, without its `//`.
    authority: &'static str,
}

/// The sample `label` of these components.
const fn s(label: &'static str, path: &'static str, query: &'static str, fragment: &'static str, authority: &'static str) -> Sample {
    Sample {
        label,
        path,
        query,
        fragment,
        authority,
    }
}

/// Samples that are valid in a URI.
const ASCII_SAMPLES: &[Sample] = &[
    s("short", "/a/b/c", "q=1&r=2", "frag", "user:pass@host.example:8443"),
    s(
        "long",
        "/a/b/c/d/e/f/g/h/i/j/k/l/m/n.html",
        "a=1&b=2&c=3&d=4&e=5&f=6&g=7&h=8",
        "section-2",
        "user:pass@host.example.longname:65535",
    ),
    s("pct", "/%20%21%2F%3F%23", "q=%26reserved", "f%20rag", "u%3Aer@host.example:80"),
    s(
        "xl_path",
        "/aaaa/bbbb/cccc/dddd/eeee/ffff/gggg/hhhh/iiii/jjjj/kkkk/llll/mmmm/nnnn/oooo/pppp/qqqq/rrrr/ssss/tttt/uuuu/vvvv/wwww/xxxx/yyyy/zzzz/resource.html",
        "q=a+very+long+query+string+with+many+terms+and+symbols+%26+reserved",
        "section",
        "host.example",
    ),
];

/// Samples that are valid in an IRI only.
const UNICODE_SAMPLES: &[Sample] = &[
    s("idn_jp", "/パス/ファイル", "q=パラメータ", "節", "例え.テスト"),
    s("mixed", "/café/naïve", "q=hello&r=résumé", "frag", "пример.рф"),
];

/// The `parse` of each component, in a URI over the ASCII samples and in an IRI over every sample.
fn bench_validate_components(c: &mut Criterion) {
    let mut g = c.benchmark_group("validate/path/uri");
    for sample in ASCII_SAMPLES {
        g.bench_with_input(BenchmarkId::from_parameter(sample.label), sample.path, |b, text| {
            b.iter(|| Path::<Ascii>::parse(black_box(text)).ok());
        });
    }
    g.finish();

    let mut g = c.benchmark_group("validate/path/iri");
    for sample in ASCII_SAMPLES.iter().chain(UNICODE_SAMPLES) {
        g.bench_with_input(BenchmarkId::from_parameter(sample.label), sample.path, |b, text| {
            b.iter(|| Path::<Unicode>::parse(black_box(text)).ok());
        });
    }
    g.finish();

    let mut g = c.benchmark_group("validate/query/uri");
    for sample in ASCII_SAMPLES {
        g.bench_with_input(BenchmarkId::from_parameter(sample.label), sample.query, |b, text| {
            b.iter(|| Query::<Ascii>::parse(black_box(text)).ok());
        });
    }
    g.finish();

    let mut g = c.benchmark_group("validate/query/iri");
    for sample in ASCII_SAMPLES.iter().chain(UNICODE_SAMPLES) {
        g.bench_with_input(BenchmarkId::from_parameter(sample.label), sample.query, |b, text| {
            b.iter(|| Query::<Unicode>::parse(black_box(text)).ok());
        });
    }
    g.finish();

    let mut g = c.benchmark_group("validate/fragment/uri");
    for sample in ASCII_SAMPLES {
        g.bench_with_input(BenchmarkId::from_parameter(sample.label), sample.fragment, |b, text| {
            b.iter(|| Fragment::<Ascii>::parse(black_box(text)).ok());
        });
    }
    g.finish();

    let mut g = c.benchmark_group("validate/fragment/iri");
    for sample in ASCII_SAMPLES.iter().chain(UNICODE_SAMPLES) {
        g.bench_with_input(BenchmarkId::from_parameter(sample.label), sample.fragment, |b, text| {
            b.iter(|| Fragment::<Unicode>::parse(black_box(text)).ok());
        });
    }
    g.finish();

    let mut g = c.benchmark_group("validate/authority/uri");
    for sample in ASCII_SAMPLES {
        g.bench_with_input(BenchmarkId::from_parameter(sample.label), sample.authority, |b, text| {
            b.iter(|| Authority::<Ascii>::parse(black_box(text)).ok());
        });
    }
    g.finish();

    let mut g = c.benchmark_group("validate/authority/iri");
    for sample in ASCII_SAMPLES.iter().chain(UNICODE_SAMPLES) {
        g.bench_with_input(BenchmarkId::from_parameter(sample.label), sample.authority, |b, text| {
            b.iter(|| Authority::<Unicode>::parse(black_box(text)).ok());
        });
    }
    g.finish();
}

/// `Path::parse` of the path of each identifier of the corpus, found where `parse` finds it.
fn bench_validate_corpus_paths(c: &mut Criterion) {
    let iri_paths: Vec<(&str, &str)> = IRI_CORPUS.iter().map(|c| (c.label, path_of(c.input))).collect();
    let uri_paths: Vec<(&str, &str)> = URI_CORPUS.iter().map(|c| (c.label, path_of(c.input))).collect();

    let mut g = c.benchmark_group("validate/corpus_path/iri");
    for (label, path) in &iri_paths {
        g.bench_with_input(BenchmarkId::from_parameter(label), *path, |b, text| {
            b.iter(|| Path::<Unicode>::parse(black_box(text)).ok());
        });
    }
    g.finish();

    let mut g = c.benchmark_group("validate/corpus_path/uri");
    for (label, path) in &uri_paths {
        g.bench_with_input(BenchmarkId::from_parameter(label), *path, |b, text| {
            b.iter(|| Path::<Ascii>::parse(black_box(text)).ok());
        });
    }
    g.finish();
}

/// The path of `text`, at the delimiters where a valid IRI has it.
fn path_of(text: &str) -> &str {
    Iri::<&str>::parse_unchecked(text).into_parts().path.as_str()
}

criterion_group!(benches, bench_validate_components, bench_validate_corpus_paths);
criterion_main!(benches);
