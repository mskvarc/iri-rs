//! The setters of an owned reference, each given a component parsed before the timed loop.

use std::hint::black_box;

use criterion::{BatchSize, Criterion, criterion_group, criterion_main};
use iri_rs::{
    IriRef,
    charset::Unicode,
    component::{Authority, Fragment, Path, Query, Scheme},
};

/// The reference each setter changes.
const SEED: &str = "http://example.com/a/b/c?q=1#frag";

/// Each setter, replacing a component and, where the component is optional, removing it.
fn bench_setters(c: &mut Criterion) {
    let Ok(seed) = IriRef::parse(String::from(SEED)) else { return };
    let Ok(authority) = Authority::<Unicode>::parse("user@other.example:9000") else {
        return;
    };
    let Ok(path) = Path::<Unicode>::parse("/x/y/z/w") else { return };
    let Ok(query) = Query::<Unicode>::parse("k=v&m=n") else { return };
    let Ok(fragment) = Fragment::<Unicode>::parse("section-42") else { return };

    c.bench_function("mutate/set_scheme", |b| {
        b.iter_batched_ref(|| seed.clone(), |iri| iri.set_scheme(Some(black_box(Scheme::HTTPS))), BatchSize::SmallInput);
    });

    c.bench_function("mutate/set_authority_replace", |b| {
        b.iter_batched_ref(|| seed.clone(), |iri| iri.set_authority(Some(black_box(authority))), BatchSize::SmallInput);
    });

    c.bench_function("mutate/set_authority_clear", |b| {
        b.iter_batched_ref(|| seed.clone(), |iri| iri.set_authority(None), BatchSize::SmallInput);
    });

    c.bench_function("mutate/set_path_longer", |b| {
        b.iter_batched_ref(|| seed.clone(), |iri| iri.set_path(black_box(path)), BatchSize::SmallInput);
    });

    c.bench_function("mutate/set_query_replace", |b| {
        b.iter_batched_ref(|| seed.clone(), |iri| iri.set_query(Some(black_box(query))), BatchSize::SmallInput);
    });

    c.bench_function("mutate/set_query_clear", |b| {
        b.iter_batched_ref(|| seed.clone(), |iri| iri.set_query(None), BatchSize::SmallInput);
    });

    c.bench_function("mutate/set_fragment_replace", |b| {
        b.iter_batched_ref(|| seed.clone(), |iri| iri.set_fragment(Some(black_box(fragment))), BatchSize::SmallInput);
    });

    c.bench_function("mutate/set_fragment_clear", |b| {
        b.iter_batched_ref(|| seed.clone(), |iri| iri.set_fragment(None), BatchSize::SmallInput);
    });
}

criterion_group!(benches, bench_setters);
criterion_main!(benches);
