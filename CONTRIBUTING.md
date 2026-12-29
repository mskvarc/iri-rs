# Contributing to iri-rs

Thank you for helping improve `iri-rs`. This guide explains how to report a problem, set up the project, and get a change merged.

By taking part you agree to follow the [Code of Conduct](CODE_OF_CONDUCT.md). To report a security issue, follow the [security policy](SECURITY.md) and do not open a public issue.

## Project Principles

Every review comes back to these, so read them before you write code.

- The crate implements [RFC 3986](https://www.rfc-editor.org/rfc/rfc3986) and [RFC 3987](https://www.rfc-editor.org/rfc/rfc3987), and [RFC 8141](https://www.rfc-editor.org/rfc/rfc8141) for an identifier that is a URN. A change to how an identifier is parsed, resolved, compared, normalised, mapped or encoded cites the section that justifies it. Where the WHATWG URL Standard or another library disagrees with the RFCs, the crate follows the RFCs.
- Every public item is a SemVer commitment. After a release, adding is free and removing is breaking, so when in doubt an item stays out.
- One module, one subject: `charset` and `form` hold the marker types, `component` the views of a component, `error` every error, `normalize` the typed normal form and its rungs, `resolve` the prepared base, and the crate root the values.
- No text makes a parse or an accessor panic. An operation panics only where its result would be 4 GiB or longer, or 2 GiB on a 32-bit target.
- `unsafe_code` is denied. Outside the tests `unsafe` appears in these places, each under an `#[expect(unsafe_code, reason = "...")]` and with a `// SAFETY:` comment on each use: `src/scan/kernels/simd/dispatch.rs`, which calls the kernel of the CPU, `src/scan/kernels/simd/whole.rs`, the `whole.rs` of each architecture and `whole_ssse3.rs` on x86-64, which load vectors without a bounds check, `src/layout.rs`, `src/identifier.rs`, `src/identifier/parse.rs` and `src/identifier/parts.rs`, which take the components of a text whose layout is known to fit it, `src/identifier/resolve.rs` and `src/identifier/concat.rs`, which make such a layout from the one of a part, `src/stable.rs`, which tells the storages where that holds, `src/identifier/parse.rs` again, where `parse_bytes` takes ASCII bytes as a `str`, `src/append.rs`, which writes into the room of a `String`, and the forms of 16 lanes in `src/lanes/`. Every load without a bounds check lies inside the text, and `tests/guard_pages.rs` runs the parser and the operations with unreadable memory on both sides of it. No `unsafe` code relies on the text of an `Identifier` being valid, because `parse_unchecked` takes any text. The accessors rely on one thing: over a string type of the standard library the layout fits the text, so its ends are in order, inside the text and between characters. A scan finds such a layout, so `unsafe` code relies on the ends that a scan kernel returns, and a new kernel needs its comparison with the scanner in `assert_whole_agrees` before anything else. `Identifier::from_raw` tests each layout that an operation writes, and the setters keep one that fits while they change the text. Any other storage may give another text on every call, so each slice of it is tested.
- The crate is `no_std`, and without `alloc` it still parses and gives every component.
- Every class skip returns what the table kernel returns, the scan of a whole text returns what the scanner returns or leaves the text to it, and both are tested against them. `--cfg iri_rs_scalar` builds the crate without the SIMD kernels, and with `src/lanes/portable.rs` in place of the vector registers. Miri runs the same code unless `--cfg iri_rs_miri_simd` is set.
- No result depends on a feature. A feature adds items, and the types of another crate enter the API only behind a feature named after that crate and its major version, as `url2`, `http1`, `urn2` and `uuid1` are.

## Reporting a Bug

Open an issue with:

- the crate version and the Cargo features you enabled
- the target, and any `RUSTFLAGS`, since the SIMD kernels differ by CPU
- a minimal code sample that reproduces the problem
- what you expected and what happened
- if the crate disagrees with an RFC, the section and the text that says so

## Proposing a Change

Open a pull request directly for a bug fix or a documentation fix.

Open an issue first for new functionality, a new public item, a new dependency or a breaking change, so the design is agreed before the code is written.

## Setting Up

The stable toolchain is pinned in `rust-toolchain.toml`, and `rustup` installs it on first use. Formatting, Miri, the docs.rs build of the docs and the fuzz targets run on the nightly that `fuzz/rust-toolchain.toml` pins, because `rustfmt.toml` uses unstable options and docs.rs builds with `--cfg docsrs`. The MSRV check needs Rust 1.89.0, the `rust-version` in `Cargo.toml`. The `no_std` check needs the `thumbv7em-none-eabihf` target. The other checks need the tools on the last line.

```sh
rustup toolchain install nightly-2026-09-25 --profile minimal --component rustfmt,miri,rust-src
rustup toolchain install 1.89.0 --profile minimal
rustup target add thumbv7em-none-eabihf
cargo install --locked taplo-cli cargo-nextest cargo-deny cargo-machete cargo-semver-checks cargo-fuzz
```

A newer nightly is a change of its own: it changes the channel of `fuzz/rust-toolchain.toml` and `NIGHTLY` in every workflow that names it.

## Before You Open a Pull Request

Each check below runs in CI and must pass with no warnings. The commands use the nightly of `fuzz/rust-toolchain.toml` as `nightly-2026-09-25`.

| Check | Command |
| --- | --- |
| Format | `cargo +nightly-2026-09-25 fmt --all --check`, and again with `--manifest-path fuzz/Cargo.toml` for the fuzz workspace |
| TOML format | `taplo fmt --check` |
| Clippy | `cargo clippy --all-targets --all-features --locked -- -D warnings`, and under `RUSTFLAGS="--cfg iri_rs_fuzzing"` with `--lib --all-features`, and with `--manifest-path fuzz/Cargo.toml --all-targets` for the fuzz workspace |
| Clippy per build | `cargo clippy --all-targets --no-default-features --features "<set>" --locked -- -D warnings`, once for each set: none, `alloc`, `serde`, `idna`, `url2`, `http1`, `urn2`, `uuid1` and `alloc,serde`; then under `RUSTFLAGS="--cfg iri_rs_scalar"` with `--all-features` and with `--no-default-features` |
| Tests | `cargo test --all-features --locked`, and once more under `RUSTFLAGS="--cfg iri_rs_scalar"` |
| Examples | `cargo run --all-features --locked --example NAME` for each file in `examples/` |
| Tests per build | `cargo test --no-default-features --features "<set>" --locked`, once for each set: none, `alloc`, `serde`, `idna`, `urn2`, `uuid1`, `alloc,serde` and `url2,http1` |
| `no_std` | `cargo build --no-default-features --target thumbv7em-none-eabihf --locked`, and again with `--features idna,serde,uuid1` |
| MSRV | `cargo +1.89.0 check --all-features --lib --locked`, and again with `--no-default-features` in place of `--all-features` |
| Rustdoc | `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features --locked`, and again with `--no-default-features` in place of `--all-features` |
| Rustdoc as docs.rs builds it | `RUSTDOCFLAGS="-D warnings --cfg docsrs" cargo +nightly-2026-09-25 doc --no-deps --all-features --locked -Zunstable-options -Zrustdoc-scrape-examples` |
| Miri | `MIRIFLAGS=-Zmiri-disable-isolation cargo +nightly-2026-09-25 miri nextest run --all-features --lib --locked` |
| Miri on the kernels | on x86-64 `MIRIFLAGS=-Zmiri-disable-isolation cargo +nightly-2026-09-25 miri test --all-features --lib --locked -- reads_inside x86_64_kernels_onward lanes:: append::` under `RUSTFLAGS="--cfg iri_rs_miri_simd -C target-feature=+avx2,+bmi1,+bmi2,+lzcnt,+popcnt"`, which runs the x86 kernels in place of the portable code, and again with `+ssse3` alone |
| SemVer | `cargo semver-checks check-release --all-features` |
| Licences, advisories, bans and sources | `cargo deny check` |
| Unused dependencies | `cargo machete` |

CI also runs the tests on i686, on big-endian s390x, on AArch64, macOS and Windows, and at `x86-64-v3`, and runs the conformance tests on lists of real-world identifiers. On each push to main it runs each fuzz target for a minute.

The lint levels in `Cargo.toml`, `fuzz/Cargo.toml`, `clippy.toml`, `rustfmt.toml`, `.taplo.toml` and `deny.toml` are project policy. Fix the code, not the lint. Do not lower a level or add `#[allow(...)]` or `#[expect(...)]`. If you think a lint is wrong for one specific case, say why in the pull request.

## Tests

- Every module has tests, in a `tests` module next to it or in `tests/`.
- Every rejection the crate promises has a test that matches on the reason and the offset.
- An operation is tested against something other than itself. `src/testing/rfc3986.rs` is resolution written from the text of RFC 3986 on strings, and `tests/conformance` compares each operation with iri-rs 4.1.1, and acceptance with three other parsers, on generated input. `PROPTEST_CASES` sets how many cases each property of `tests/conformance` runs.
- An intended difference from 4.1.1 is a predicate in `tests/conformance/changes.rs`, with the reason. A disagreement with another parser is an entry in `tests/conformance/known_differences.rs`, with the clause of the RFC that decides it.
- `tests/vectors.rs` runs the cases of other projects' test suites, each with the result that suite expects. `tests/conformance/lists.rs` runs the properties of `tests/conformance` on millions of real-world identifiers. Its tests are ignored by default: `tests/corpus/fetch-urls.sh` downloads the lists, and `cargo test --release --all-features --test conformance -- --ignored` runs them. [tests/corpus/sources.md](tests/corpus/sources.md) records where each case and list is from, and its licence.
- `src/testing/corpus.rs` holds the inputs that the unit tests and the conformance tests share. A new spelling worth testing goes there.
- The fuzz targets live in `fuzz/`, a cargo workspace of its own that builds on nightly. Run one with `RUSTFLAGS="--cfg iri_rs_fuzzing" cargo +nightly-2026-09-25 fuzz run <target> -- -dict=fuzz/iri.dict`, for `parse_any`, `resolve_any`, `normalize_any`, `compose_any` and `kernels_any`. `fuzz/fetch-seeds.sh fuzz/seeds` downloads seeds from OSS-Fuzz, which a run reads with `fuzz/corpus/<target> fuzz/seeds` after the name of the target. A change to the scanner or an operation runs the fuzz targets it reaches for a few minutes.
- The benchmarks are `cargo bench --bench <name>`, with `compare` against iri-rs 4.1.1 and other parsers. A change meant to make something faster shows a benchmark before and after it, and a claim of speed in the docs names the benchmark that shows it.

## Dependencies

- Before writing new functionality, look for a well-maintained crate that already does it.
- Every downstream build pays for a dependency. The default build depends on `memchr`, on `pct`, which does the percent-encoding, and on `urn-rs`, which does the URNs. Every other dependency sits behind a feature. When a dependency's default features pull in something the crate doesn't use, or `std`, set `default-features = false` and list only the features it needs.
- Declare full versions (`1.2.3`, never `1` or `1.2`) and no range operators, except the `=` pins of the parsers that the tests compare with. Keep every dependency table in alphabetical order.
- Name a feature after the standard or the crate it enables, and enable optional dependencies with `dep:`.
- `Cargo.lock` and `fuzz/Cargo.lock` are committed, and CI builds with `--locked`.

## Commits

Commit messages follow [Conventional Commits](https://www.conventionalcommits.org), written in lowercase. The types are `feat`, `fix`, `perf`, `refactor`, `docs`, `test`, `style`, `build`, `ci` and `chore`. Mark a breaking change with `!`, as in `feat(component)!: rename the check of the normal form`.

The changelog is generated from commit messages with `git-cliff`, and a commit that does not follow the format is left out of it.

## Pull Requests

- Keep a pull request to one concern.
- A change to an API updates every caller in the same pull request, and nothing is kept around for compatibility.

## Licence

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed under the [Apache License, Version 2.0](LICENSE-APACHE.md) and the [MIT licence](LICENSE-MIT.md), without any additional terms or conditions.
