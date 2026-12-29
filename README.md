# `iri-rs`

`iri-rs` parses, resolves, compares and normalises URIs and IRIs. A URI is an address or a name such as `https://example.org/a?b#c`. An IRI can also hold characters beyond ASCII, as in `https://example.org/café`.

It follows RFC 3986 and RFC 3987, and keeps the text exactly as you wrote it. Parsing works without the standard library or an allocator, and uses SIMD on AArch64 and x86-64. By default, the only dependencies are `pct`, `urn-rs` and `memchr`.

<!-- badges: no-alloc rfc/3986 rfc/3987 rfc/8141 -->

<p>
  <a href="https://crates.io/crates/iri-rs"><img alt="latest version on crates.io" src="https://img.shields.io/crates/v/iri-rs?style=plastic&amp;labelColor=14284c&amp;label=crates.io&amp;color=005fb9"></a>
  <a href="https://docs.rs/iri-rs"><img alt="documentation on docs.rs" src="https://img.shields.io/static/v1?style=plastic&amp;labelColor=14284c&amp;label=docs&amp;message=docs.rs&amp;color=005fb9"></a>
  <a href="#licence"><img alt="licence" src="https://img.shields.io/crates/l/iri-rs?style=plastic&amp;labelColor=14284c&amp;label=licence&amp;color=1f7a37"></a>
  <a href="#stability"><img alt="oldest supported rust version" src="https://img.shields.io/crates/msrv/iri-rs?style=plastic&amp;labelColor=14284c&amp;label=rust&amp;color=b45309"></a>
  <a href="#features"><img alt="supports no_std, no alloc" src="https://img.shields.io/static/v1?style=plastic&amp;labelColor=14284c&amp;label=supports&amp;message=no_std%2C+no+alloc&amp;color=b45309"></a>
  <br>
  <a href="https://github.com/mskvarc/iri-rs/actions/workflows/tests.yaml?query=branch%3Amain"><img alt="tests" src="https://img.shields.io/github/actions/workflow/status/mskvarc/iri-rs/tests.yaml?style=plastic&amp;labelColor=14284c&amp;branch=main&amp;event=push&amp;label=tests"></a>
  <a href="https://github.com/mskvarc/iri-rs/actions/workflows/miri.yaml?query=branch%3Amain"><img alt="miri" src="https://img.shields.io/github/actions/workflow/status/mskvarc/iri-rs/miri.yaml?style=plastic&amp;labelColor=14284c&amp;branch=main&amp;event=push&amp;label=miri"></a>
  <a href="https://www.rfc-editor.org/rfc/rfc3986"><img alt="implements rfc 3986" src="https://img.shields.io/static/v1?style=plastic&amp;labelColor=14284c&amp;label=rfc&amp;message=3986&amp;color=6f42c1"></a>
  <a href="https://www.rfc-editor.org/rfc/rfc3987"><img alt="implements rfc 3987" src="https://img.shields.io/static/v1?style=plastic&amp;labelColor=14284c&amp;label=rfc&amp;message=3987&amp;color=6f42c1"></a>
  <a href="https://www.rfc-editor.org/rfc/rfc8141"><img alt="implements rfc 8141" src="https://img.shields.io/static/v1?style=plastic&amp;labelColor=14284c&amp;label=rfc&amp;message=8141&amp;color=6f42c1"></a>
</p>

**Use** &nbsp;[Getting&nbsp;started](#getting-started) · [Store](#choose-how-the-text-is-stored) · [Read](#read-the-components) · [Build](#build-and-change) · [Resolve](#resolve-links) · [Compare](#compare) · [Convert](#convert-between-iris-and-uris) · [URNs](#work-with-urns) · [Literals](#check-literals-when-you-compile) · [No&nbsp;allocator](#work-without-an-allocator) · [Examples](#complete-examples)<br>
**Details** &nbsp;[Where&nbsp;it&nbsp;fits](#where-it-fits) · [Standards](#standards) · [Features](#features) · [Stability](#stability) · [Correctness](#correctness) · [Benchmarks](#benchmarks)<br>
**Project** &nbsp;[Upgrading](#upgrading-from-4x) · [Community](#community) · [Licence](#licence)

## What is an IRI

Most addresses on the web are URIs, and people often call them URLs. An IRI is the same with characters of any language. There are also references, which can leave out the beginning, such as `../c` in the link of a page. They only mean something together with a base, such as the address of that page.

Each of these has a type. The ones with `Uri` in their name only allow ASCII.

| Type | What it holds |
|---|---|
| `Iri`, `Uri` | A complete one, such as `https://a.test/b` |
| `RelativeIri`, `RelativeUri` | A relative one, such as `../c` |
| `IriRef`, `UriRef` | Either of them |

## Getting started

```bash
cargo add iri-rs
```

`Iri::parse` borrows the text and finds the components. You can compare a component with a string.

```rust
use iri_rs::{Iri, IriRef};

fn main() -> Result<(), iri_rs::error::SyntaxError> {
    let page = Iri::parse("https://example.org/guide/start?lang=en")?;
    assert_eq!(page.scheme(), "https");
    assert_eq!(page.path(), "/guide/start");

    let link = IriRef::parse("../map.png")?;
    assert_eq!(link.resolve_against(&page), "https://example.org/map.png");

    let error = Iri::parse("https://example.org/a b").unwrap_err();
    assert_eq!(error.to_string(), "' ' is not allowed in the path at byte 21");
    Ok(())
}
```

The full API is on [docs.rs](https://docs.rs/iri-rs). There are also [complete examples](#complete-examples) for tasks that need more than one call.

## Usage

The examples use `Iri` and `IriRef`. `Uri` and `UriRef` have the same methods, except for the [conversions](#convert-between-iris-and-uris).

### Choose how the text is stored

`Iri<S>` works with any type that holds a string. `Iri<&str>` borrows the text, and a plain `Iri` owns a `String`. Changing from one to the other doesn't parse the text again.

```rust
use std::sync::Arc;

use iri_rs::Iri;

fn main() -> Result<(), iri_rs::error::SyntaxError> {
    let borrowed = Iri::parse("https://example.org/")?;
    let owned: Iri = borrowed.into_owned();
    let shared: Iri<Arc<str>> = owned.clone().into_storage();
    assert_eq!(shared, owned);

    // If a `String` isn't an IRI, the error gives it back.
    let error = Iri::try_from("example.org".to_owned()).unwrap_err();
    assert_eq!(error.into_input(), "example.org");
    Ok(())
}
```

`path()` and the other accessors borrow from the `Iri`. If a component has to live longer than that, call `into_parts()` on an `Iri<&str>`. Its parts borrow from the original text.

### Read the components

The host can be an IP address, and the path splits into segments. For the scheme, upper and lower case are the same.

```rust
use iri_rs::Iri;
use iri_rs::component::HostKind;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let iri = Iri::parse("HTTP://me@[::1]:8080/files/50%25.txt?v=2")?;
    assert_eq!(iri.scheme(), "http");
    assert!(iri.query().is_some_and(|query| query == "v=2"));

    let authority = iri.authority().ok_or("no host")?;
    assert!(matches!(authority.host().kind(), HostKind::Ipv6(_)));
    assert_eq!(u16::try_from(authority.port().ok_or("no port")?)?, 8080);

    let name = iri.path().segments().next_back().ok_or("no name")?;
    assert_eq!(name, "50%25.txt");
    assert_eq!(name.decode().into_utf8()?, "50%.txt");
    Ok(())
}
```

Split a path before you decode it. An escaped `/` is part of a name, and after decoding it looks like any other `/`.

Browsers and some other programs also read hosts such as `127.1` or `2130706433` as an IP address. For `iri-rs` they are names, so `HostKind` alone isn't enough to block an address.

### Build and change

`Iri::compose` builds an IRI from its parts, and a setter replaces one of them. Each part is checked when you make it, so these calls don't return an error. `encode` escapes what the part can't hold.

```rust
use iri_rs::component::{Authority, Path, Query, Scheme, Segment};
use iri_rs::{Parts, Uri, charset::Ascii};

fn main() -> Result<(), iri_rs::error::SyntaxError> {
    let path = format!("/files/{}", Segment::<Ascii>::encode("Q3/Q4 50%"));
    let mut uri = Uri::compose(Parts {
        scheme: Scheme::HTTPS,
        authority: Some(Authority::parse("example.org")?),
        path: Path::parse(&path)?,
        query: None,
        fragment: None,
    });
    assert_eq!(uri, "https://example.org/files/Q3%2FQ4%2050%25");

    uri.set_query(Some(Query::parse("page=2")?));
    uri.set_path(Path::parse("/")?);
    assert_eq!(uri, "https://example.org/?page=2");
    Ok(())
}
```

`Segment::encode` escapes a `/`, and `Path::encode` keeps it. `Query::encode` is for a whole query, so it keeps `&`, `=` and `+`. The example [for text that a user typed](examples/build_url.rs) shows how to encode a single value.

### Resolve links

`resolve_against` gives the complete IRI for a link on a page. If a page has many links, `resolve::Base` prepares the address of the page once. `relative_to` goes the other way and makes a short link.

```rust
use iri_rs::resolve::Base;
use iri_rs::{Iri, IriRef};

fn main() -> Result<(), iri_rs::error::SyntaxError> {
    let page = Base::new(Iri::parse("https://example.org/guide/start")?);
    let map = page.resolve(&IriRef::parse("maps/city.png")?);
    assert_eq!(map, "https://example.org/guide/maps/city.png");

    let link = map.relative_to(page.as_inner());
    assert_eq!(link, "maps/city.png");
    Ok(())
}
```

Resolving a complete IRI only removes `.` and `..` from its path. It doesn't change the case, the escapes or the port.

### Compare

There are three ways to compare IRIs. `==` compares the text, so every difference counts. `equivalent()` ignores the differences that RFC 3986 lists for every scheme.

| Two IRIs that differ in | `equivalent()` |
|---|---|
| the case of the scheme or the host | equal |
| an escape that isn't needed, such as `%7E` and `~` | equal |
| the case of an escape, such as `%2f` and `%2F` | equal |
| `/a/../b` and `/b` | equal |
| `http://a:80`, `http://a` and `http://a/` | different |
| the case of the path | different |
| `é` and `%C3%A9` | different |

RFC 3987 also treats `é` and `%C3%A9` as the same. If you need that, compare the [URIs](#convert-between-iris-and-uris).

The third way also knows some schemes. `normalized_for_scheme()` drops the default port of `http`, `https`, `ws`, `wss` and `ftp`, and writes an empty path as `/`. With it, the three spellings of `http://a` are equal.

As the key of a map, an `Iri` compares like `==`, and you can look it up with a `&str`. If you need another comparison there, use the normal form as the key. It is a `Normalized<Iri>`, so the code doesn't compile if you forget to normalise.

```rust
use std::collections::HashSet;

use iri_rs::{Iri, normalize::Normalized};

fn main() -> Result<(), iri_rs::error::SyntaxError> {
    let first = Iri::parse("HTTP://Example.org/docs/../%7Euser")?;
    let second = Iri::parse("http://example.org/~user")?;
    assert!(first != second && first.equivalent(&second));

    let pages: HashSet<Normalized<Iri>> = [first, second]
        .iter()
        .map(|iri| iri.normalized().into_owned())
        .collect();
    assert_eq!(pages.len(), 1);

    let shop = Iri::parse("https://example.org:443")?;
    assert_eq!(shop.normalized_for_scheme().as_str(), "https://example.org/");
    Ok(())
}
```

Most of the time, `equivalent()` doesn't have to write a normal form. `normalized()` borrows your text if there is nothing to change.

### Convert between IRIs and URIs

Most protocols, such as HTTP, only take URIs. `to_uri()` escapes the characters beyond ASCII, and `to_iri()` makes them readable again. With the `idna` feature, two more methods also convert the host name as browsers do.

```rust
use iri_rs::Iri;

fn main() -> Result<(), iri_rs::error::SyntaxError> {
    let iri = Iri::parse("https://bücher.example/café")?;
    let uri = iri.to_uri_with_idna_host();
    assert_eq!(uri, "https://xn--bcher-kva.example/caf%C3%A9");
    assert_eq!(uri.to_iri_with_idna_host(), iri);

    assert_eq!(iri.to_uri(), "https://b%C3%BCcher.example/caf%C3%A9");
    Ok(())
}
```

To find out whether an IRI and a URI are the same, turn the IRI into a URI first, as in `iri.to_uri().equivalent(&uri)`.

### Work with URNs

A URN such as `urn:isbn:0451450523` is a URI too, but RFC 8141 has other rules for its normal form, and `iri-rs` follows them. It also leaves a URN as it is when you resolve it. The `urn2` feature adds `urn()`, which returns the `Urn` type of [`urn-rs`](https://crates.io/crates/urn-rs), a crate that I also write.

```rust
use iri_rs::Uri;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let uri = Uri::parse("URN:ISBN:0451450523#page=7")?;
    assert_eq!(uri.normalized().as_str(), "urn:isbn:0451450523#page=7");

    let urn = uri.urn().ok_or("not a URN")??;
    assert_eq!(urn.nid(), "isbn");
    assert_eq!(urn.nss(), "0451450523");
    Ok(())
}
```

By RFC 8141, two URNs are the same even if one has a `#page=7` and the other doesn't. `equivalent()` on a `Urn` ignores such a difference, and `equivalent()` on a `Uri` doesn't.

### Check literals when you compile

A mistake in `iri!` stops the build, and `cargo check` finds it too. The other types have the macros `iri_ref!`, `relative_iri!`, `uri!`, `uri_ref!` and `relative_uri!`. They aren't procedural macros, and they need no feature.

```rust
use iri_rs::{Iri, iri};

const HOME: Iri<&str> = iri!("https://example.org/");

fn main() {
    assert_eq!(HOME.path(), "/");
}
```

### Work without an allocator

With default features off, `iri-rs` still parses, reads and decodes the components. Everything that writes a new text needs `alloc`, and so does `equivalent()`.

```rust
use iri_rs::Uri;

fn main() -> Result<(), iri_rs::error::SyntaxError> {
    let uri = Uri::parse("coap://sensor.example/temp%C3%A9rature")?;
    assert!(uri.authority().is_some_and(|a| a.host() == "sensor.example"));
    assert!(uri.path().decode().eq("/température".bytes()));

    // This checks the longer text without writing it.
    assert!(uri.accepts_suffix("?unit=c") && !uri.accepts_suffix("?a b"));
    Ok(())
}
```

### Complete examples

Each of these programs answers one question and points out a mistake that is easy to make. The command `cargo run --all-features --example page_links` runs the first one.

- [Turn the links of a page into complete URLs](examples/page_links.rs)
- [Build a URL from text that a user typed](examples/build_url.rs)
- [Find a URL in a map when it can be written in different ways](examples/map_key.rs)
- [Check that a link stays on your site](examples/same_site.rs)
- [Show an address to people, and still send it to a server](examples/show_address.rs)
- [Expand short names with a prefix](examples/short_names.rs)
- [Read URLs from JSON without copying each one](examples/read_json.rs)
- [Pass a URI to a crate that uses `url` or `http`](examples/url_and_http.rs)

## Where it fits

`iri-rs` is a good fit in these cases.

- You go through a lot of URLs, for example in logs or in a crawler. At the times under [Benchmarks](#benchmarks), one core parses and normalises a billion URLs in about two minutes. With `fluent-uri` or `url`, that takes about 13 minutes, and with the C++ library Ada two and a half.
- Some of your URIs are URNs. `fluent-uri` and `iri-string` normalise `urn:example:a%7Eb` to `urn:example:a~b`, and by RFC 8141 that is another URN.
- You show addresses to people and send them to servers, and need both forms of a host name.
- You keep URIs in a map and want equivalent ones to find the same entry.

Something else is a better fit in these.

- Your URLs have to behave as they do in a browser. Use [`url`](https://crates.io/crates/url), which follows the URL Standard. It repairs text that `iri-rs` refuses, such as `https://example.org/a b`, and it reads `http://127.1/` as `http://127.0.0.1/`.
- You only pass URLs on to an HTTP client. Use the type that it takes, which is often `url::Url` or `http::Uri`.
- You mostly read and write query strings. `iri-rs` returns a query in one piece. Use [`form_urlencoded`](https://crates.io/crates/form_urlencoded) or [`pct`](https://crates.io/crates/pct), which I also write.
- You don't want `unsafe` code in your parser. [`fluent-uri`](https://crates.io/crates/fluent-uri) forbids it. `iri-rs` has some, and [Correctness](#correctness) says where.

## Standards

| Standard | What `iri-rs` covers |
|---|---|
| [RFC&nbsp;3986](https://www.rfc-editor.org/rfc/rfc3986) | The syntax of URIs, and how to resolve, compare and normalise them |
| [RFC&nbsp;3987](https://www.rfc-editor.org/rfc/rfc3987) | The same for IRIs, and the conversion to URIs and back |
| [RFC&nbsp;8141](https://www.rfc-editor.org/rfc/rfc8141) | The normal form of URNs |
| [RFC&nbsp;5952](https://www.rfc-editor.org/rfc/rfc5952) | How a normal form writes an IPv6 address |
| [UTS&nbsp;46](https://www.unicode.org/reports/tr46/) | Domain names beyond ASCII, with the `idna` feature |

The rules for URNs come from `urn-rs`, and those for domain names from the `idna` crate. `iri-rs` doesn't follow the [URL Standard](https://url.spec.whatwg.org/) of browsers.

Parsers differ on unusual input. The [details for each rule](docs/standards.md) show what `iri-rs` does with it, and which section decides it.

## Features

| Feature | What it adds |
|---|---|
| `std` | Picks SSSE3 or AVX2 on x86-64 at run time. Turns on `alloc` |
| `alloc` | Owned text, building, resolving, normalising and converting |
| `idna` | Converts domain names beyond ASCII for a URI, and back. Turns on `alloc` |
| `serde` | `Serialize` and `Deserialize` for IRIs, URIs and their normal forms |
| `url2` | Conversions from and to `url::Url`. Turns on `std` |
| `http1` | Conversions from and to `http::Uri`. Turns on `std` |
| `urn2` | `urn()`, and `Uri::from` for a `Urn` |
| `uuid1` | `to_uuid()` for the `Urn` of a UUID. Turns on `urn2` |

`std` is on by default. With default features off, `iri-rs` needs neither `std` nor an allocator, and its only direct dependency is `pct`. With `serde`, an IRI is checked when it is read. Turning on a feature never changes what a call returns.

## Stability

`iri-rs` follows [Semantic Versioning](https://semver.org). It needs Rust 1.89.0 or later, and I only raise that in a minor release.

`url2`, `http1`, `urn2` and `uuid1` have the major version of the other crate in their names. When one of these crates has a new major version, a new feature can support it, and code that uses the old one still compiles.

## Correctness

`iri-rs` is tested with about 350 cases for resolving from three other projects, and with more than 2,700 domain names from the tests of browsers. On about 2.9 million real URLs and IRIs, the tests compare its results with those of other parsers and of version 4.1.1. The [list of test sources](tests/corpus/sources.md) says where they come from.

- Property tests compare the operations with version 4.1.1. They also check that `oxiri`, `fluent-uri` and `iri-string` accept the same text, and that these resolve 10,000 real links in the same way.
- Every SIMD version is tested against portable code, also by fuzzing. Resolving is tested against a second implementation, which follows RFC 3986 step by step.
- The tests run on Linux, macOS and Windows, and on x86-64, AArch64, i686 and big-endian s390x.
- `unsafe` is denied by default. It is allowed for vector code, for writing results into reserved memory and for bytes that are known to be ASCII. It is also allowed for cutting out a component without testing its ends again, and for telling the string types of the standard library from others. Miri runs the library tests with the portable code, and some of them with the SSSE3 and AVX2 code.
- Parsing never panics, whatever the text is. An operation panics only if its result would be too long. The limit is 4&nbsp;GiB, or 2&nbsp;GiB on a 32-bit target.

## Benchmarks

I measured the average time on real URLs and IRIs, on an Intel Core i9-9980HK at 2.4&nbsp;GHz. Lower is better.

<!-- table: short Parse parse_iri:url parse_iri:japanese -->

| Parse | A URL | An IRI |
|---|--:|--:|
| **`iri-rs`** | **39&nbsp;ns** | **22&nbsp;ns** |
| `oxiri` 0.3.1 | 167&nbsp;ns | 140&nbsp;ns |
| `iri-string` 0.7.16 | 281&nbsp;ns | 140&nbsp;ns |
| `fluent-uri` 0.4.1 | 317&nbsp;ns | 187&nbsp;ns |

<!-- /table -->

<!-- table: short After_parsing resolve:link:Resolve_a_link normalize_owned:url:Normalise -->

| After parsing | Resolve a link | Normalise |
|---|--:|--:|
| **`iri-rs`** | **80&nbsp;ns** | **69&nbsp;ns** |
| `oxiri` 0.3.1 | 128&nbsp;ns | – |
| `fluent-uri` 0.4.1 | 289&nbsp;ns | 349&nbsp;ns |
| `iri-string` 0.7.16 | 671&nbsp;ns | 1,092&nbsp;ns |

<!-- /table -->

<!-- table: short Parse_and_normalise parse_normalize:url parse_normalize:escaped -->

| Parse and normalise | A URL | A URL with escapes |
|---|--:|--:|
| **`iri-rs`** | **115&nbsp;ns** | 230&nbsp;ns |
| Ada (C++) 4.1.1 | 151&nbsp;ns | **191&nbsp;ns** |
| `fluent-uri` 0.4.1 | 760&nbsp;ns | 1,744&nbsp;ns |
| `url` 2.5.9 | 796&nbsp;ns | 1,151&nbsp;ns |

<!-- /table -->

The URLs are from popular websites, and the IRIs are from the Japanese Wikipedia. The links are generated. `oxiri` doesn't normalise. On an Apple M3 Max, the same library has the lowest time in each column.

Ada and `url` follow the URL Standard, which always normalises while it parses. The last table only has URLs for which all four libraries give the same result. If a URL has escapes, Ada is faster than `iri-rs`, on both computers.

All of these libraries are quick, and even the slowest one here parses and normalises a thousand URLs in less than two milliseconds. The difference matters if you process a lot of them.

The [full benchmark results](docs/benchmarks.md) cover both CPUs, more libraries and more operations. They also show how to run a smaller benchmark yourself. The program behind these tables isn't published yet.

### What makes it fast

Of 100,000 URLs from popular websites, 76% have no query, no fragment and no escape, and 99% are already in their normal form. `iri-rs` is built for that kind of text first.

- SIMD instructions test 16 or 32 bytes at once. They tell whether all characters are ones that a path can have without an escape, and mark each `/`, `:` and `@` on the way. If they all are, there is no query, fragment or escape, and only the start is left to check.
- For other text, `iri-rs` notes the place of every `?`, `#` and `%` as bits in a number. The first bits show where the path and the query end, and a few steps of arithmetic check all escapes together.
- The parser remembers where each component ends, so `path()` doesn't search again.
- `normalized()` first looks through the text once for anything that it may have to change. Most of the time there is nothing, and then it borrows your text.
- With `std`, `iri-rs` checks once what an x86-64 CPU can do, and then uses AVX2, SSSE3 or SSE2. Without `std`, the target of the build decides. On Linux and Windows that is SSE2, unless you choose another CPU. With SSE2, the parser goes through the components one after another. That can take up to five times as long, as the [times for older CPUs](docs/benchmarks.md#older-x86-cpus) show.

The [design of the SIMD code](docs/simd.md) describes this in more detail, and also what didn't work.

## Upgrading from 4.x

Version 5 is a complete rewrite and shares no library code with [`iref`](https://crates.io/crates/iref) by Timothée Haudebourg, which `iri-rs` was forked from. Most version 4 code doesn't compile unchanged. After you have changed the names, some calls compile again and give another result. These are the main ones.

- The normal form of a URN now follows RFC 8141. Version 4 turned `URN:EXAMPLE:a%7e` into `urn:EXAMPLE:a~`, and version 5 turns it into `urn:example:a%7E`. If you store normal forms of URNs, make them again.
- A URN stays as it is when you resolve it. Version 4 removed `..` from it.
- `normalized_for_scheme()` also drops the default ports of `ws`, `wss` and `ftp`. If there is a host, it now writes an empty path as `/` for every scheme.
- An IPv6 address gets its short form when you normalise, so `[0:0::1]` becomes `[::1]`.
- The path `/` has one empty segment. In version 4, it had none.

The [notes on version 5.0.0](CHANGELOG.md#500---2026-12-27) list the others, and the replacement for every name that changed. The derive macro for enums is gone.

## Community

- Ask questions in [discussions](https://github.com/mskvarc/iri-rs/discussions).
- Report bugs and suggest features in [issues](https://github.com/mskvarc/iri-rs/issues). If something is slower than it should be, that belongs there too.
- [Contributing](CONTRIBUTING.md) covers the setup and the checks that a pull request has to pass.
- Please report security problems privately, as the [security policy](SECURITY.md) explains.

Everyone here follows the [Code of Conduct](CODE_OF_CONDUCT.md).

## Licence

Licensed under either of the [Apache License, Version 2.0](LICENSE-APACHE.md) or the [MIT licence](LICENSE-MIT.md), at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
