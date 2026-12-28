<h1 align="center">iri-rs</h1>

<p align="center">
  <strong>RFC 3986 URIs and RFC 3987 IRIs for Rust.</strong><br>
  Parses URIs and IRIs, gives each component its own type, and resolves, relativises, normalises, compares and maps them. It is <code>no_std</code>, parsing never allocates and uses SIMD on AArch64 and x86-64, and the default build depends only on <code>pct</code>, <code>urn-rs</code> and <code>memchr</code>.
</p>

<p align="center">
  <a href="#overview">Overview</a> ·
  <a href="#usage">Usage</a> ·
  <a href="#features">Features</a> ·
  <a href="#correctness">Correctness</a> ·
  <a href="#scope">Scope</a> ·
  <a href="#licence">Licence</a>
</p>

<p align="center">
  <a href="https://crates.io/crates/iri-rs"><img alt="crates.io" src="https://img.shields.io/crates/v/iri-rs"></a>
  <a href="https://docs.rs/iri-rs"><img alt="docs.rs" src="https://img.shields.io/docsrs/iri-rs"></a>
  <a href="#licence"><img alt="licence: MIT OR Apache-2.0" src="https://img.shields.io/badge/licence-MIT%20OR%20Apache--2.0-blue"></a>
  <img alt="msrv: 1.89" src="https://img.shields.io/badge/msrv-1.89-orange">
</p>

<p align="center">
  <a href="https://github.com/mskvarc/iri-rs/actions/workflows/tests.yaml"><img alt="tests" src="https://github.com/mskvarc/iri-rs/actions/workflows/tests.yaml/badge.svg"></a>
  <a href="https://github.com/mskvarc/iri-rs/actions/workflows/clippy.yaml"><img alt="clippy" src="https://github.com/mskvarc/iri-rs/actions/workflows/clippy.yaml/badge.svg"></a>
  <a href="https://github.com/mskvarc/iri-rs/actions/workflows/miri.yaml"><img alt="miri" src="https://github.com/mskvarc/iri-rs/actions/workflows/miri.yaml/badge.svg"></a>
  <a href="https://github.com/mskvarc/iri-rs/actions/workflows/deny.yaml"><img alt="deny" src="https://github.com/mskvarc/iri-rs/actions/workflows/deny.yaml/badge.svg"></a>
</p>

---

## Overview

A URI names a resource, such as `https://example.org/a/b?q#f`, and an IRI is a URI that can hold characters beyond ASCII. [RFC 3986](https://www.rfc-editor.org/rfc/rfc3986) and [RFC 3987](https://www.rfc-editor.org/rfc/rfc3987) give their syntax, the resolution of a relative reference against a base, and the comparisons that find two spellings of one identifier.

- `Identifier<S, C, F>` is the one type behind the six productions of the two RFCs, which the crate root names `Iri`, `IriRef`, `RelativeIri`, `Uri`, `UriRef` and `RelativeUri`. It works over any string storage. `Iri<&str>` borrows the text, plain `Iri` owns a `String`, and `Iri<Arc<str>>` or `Iri<Cow<str>>` work the same way.
- What a parse and the operations on parsed values give is valid, and the type of an operation's result says what the RFC guarantees about it.
- Each component has its own type, which checks its rule once. You build and edit an identifier from checked components, so those calls return no error.
- `==` compares the text as written, so you can look up a `HashMap<Iri, _>` with a `&str`. The equivalence of RFC 3986 is a separate method, `equivalent()`, and a normal form has a type of its own.
- If a text isn't an identifier, the error has the reason and the byte offset.
- The scanner checks a text in one pass, with NEON on AArch64 and SSE2, SSSE3 or AVX2 on x86-64. On AArch64, and on x86-64 with SSSE3 or AVX2, it classifies up to 64 bytes at once and finds the components of most texts with a few bit operations. Other targets get a portable version.

## Usage

```sh
cargo add iri-rs
```

### One identifier type

In `Identifier<S, C, F>`, `S` is the storage of the text, `C` the charset and `F` the form.

- The charset is `Ascii` for a URI and `Unicode` for an IRI.
- The form is `Full` (`URI`, `IRI`), `Reference` (`URI-reference`, `IRI-reference`) or `Relative` (`relative-ref`, `irelative-ref`).

The crate root names the six combinations, each with `String` as its default storage.

| | full | reference | relative reference |
|---|---|---|---|
| IRI | `Iri` | `IriRef` | `RelativeIri` |
| URI | `Uri` | `UriRef` | `RelativeUri` |

In a type, `Iri` is `Iri<String>`. In an expression the storage is inferred, so `Iri::parse("…")` borrows its text and `Iri::parse(string)` owns it. To borrow from a `String`, pass `string.as_str()`, because a `&String` is no storage and `Iri::parse(&string)` does not compile. Any `S: Deref<Target = str>` works that gives the same text on every call, as `Arc<str>` and `Cow<str>` do, and `into_storage()` moves between them.

```rust
use iri_rs::{Iri, IriRef};

fn main() -> Result<(), iri_rs::error::SyntaxError> {
    let base = Iri::parse("https://example.org/a/b?q")?;
    let resolved: Iri = IriRef::parse("../c#f")?.resolve_against(&base);
    assert_eq!(resolved, "https://example.org/c#f");

    let error = Iri::parse("https://example.org/a b").unwrap_err();
    assert_eq!(error.to_string(), "' ' is not allowed in the path at byte 21");
    Ok(())
}
```

The accessors borrow from the identifier. Over a `&str`, `into_parts()` gives the components borrowed from the text itself, and `text()` the text, in constant evaluation too, so a function can return a component of a text it was given.

A rejection is a `SyntaxError`, with the reason and the byte offset of the first offending character. It borrows nothing, so `?` turns it into any error type. To get a rejected `String` back, parse it with `Iri::try_from(string)`, whose `ParseError` holds it and names the production.

An identifier records where its components end in four `u32` offsets, so every accessor is constant-time, an owned `Iri` takes 40 bytes, and input longer than 4 GiB is rejected. An operation whose result would be longer panics.

`parse_bytes()` parses bytes as UTF-8 and as the production at once. Bytes that are all ASCII take one scan and no UTF-8 check. Other bytes are checked as UTF-8 and then parsed, after that scan, so where most texts hold characters beyond ASCII `str::from_utf8()` followed by `parse()` is faster. The group `parse/bytes` of `benches/parse.rs` measures `parse_bytes()` against those two calls and against `parse()` of a `str`. `concat()` appends a local name to a parsed namespace, and scans only the local name where it cannot change an earlier component. `accepts_suffix()` gives the verdict alone and allocates nothing.

```rust
use iri_rs::Iri;

fn main() -> Result<(), iri_rs::error::SyntaxError> {
    let schema = Iri::parse_bytes(b"https://schema.org/")?;
    let name = schema.concat("name").unwrap();
    assert_eq!(name, "https://schema.org/name");
    Ok(())
}
```

`parse_unchecked()` takes a text without checking it, for one that was parsed before. It is a safe function: on a text that `parse()` rejects, what the identifier gives is unspecified, and never undefined behaviour. So `unsafe` code must not rely on an identifier being valid.

### Components

Each component is a borrowed view with its own type. `scheme()` gives a `Scheme`, and `authority()`, `path()`, `query()` and `fragment()` give an `Authority`, a `Path`, a `Query` and a `Fragment`. An `Authority` splits into `UserInfo`, `Host` and `Port`, a `Host` tells an IPv4 or IPv6 address from an `IPvFuture` literal and a registered name, and a `Path` yields its `Segment`s from either end. Each component has a `parse` of its own, which checks its rule once.

```rust
use iri_rs::{Iri, component::{HostKind, Scheme}};

fn main() -> Result<(), iri_rs::error::SyntaxError> {
    let iri = Iri::parse("HTTP://user@[::1]:8080/a/b/?q#f")?;
    assert_eq!(iri.scheme(), Scheme::HTTP);
    let authority = iri.authority().unwrap();
    assert!(matches!(authority.host().kind(), HostKind::Ipv6(_)));
    assert_eq!(authority.port().map(u16::try_from), Some(Ok(8080)));
    let segments: Vec<&str> = iri.path().segments().map(|segment| segment.as_str()).collect();
    assert_eq!(segments, ["a", "b", ""]);
    Ok(())
}
```

`Scheme` compares without regard to ASCII case, as RFC 3986 section 3.1 asks. The other components compare their text. Every component compares with a string on either side of `==` too, so `iri.path() == "/a"` compiles, and with the same component of the other charset. A `Port` has no order, since `80` and `080` are one number and two texts. Convert it to `u16` to compare numbers.

`encode()` turns any text into the text of a percent-encoded component, and `decode()` turns it back. Encode each segment of a path on its own, because `Segment` escapes `/` and `Path` keeps it. `Query` keeps `&`, `=` and `+` the same way, and has no counterpart of `Segment` for one key or value of a form. Its docs show how to encode one.

```rust
use iri_rs::{Iri, charset::Unicode, component::{Path, Segment}};

fn main() -> Result<(), iri_rs::error::SyntaxError> {
    let mut iri = Iri::parse(String::from("https://example.org"))?;
    let path = ["files", "50% off/a.txt"].map(Segment::<Unicode>::encode).join("/");
    iri.set_path(Path::parse(&path)?);
    assert_eq!(iri, "https://example.org/files/50%25%20off%2Fa.txt");
    let last = iri.path().segments().next_back().unwrap();
    assert_eq!(last.decode().into_utf8().unwrap(), "50% off/a.txt");
    Ok(())
}
```

### The comparison ladder

RFC 3987 section 5.3 describes rungs of comparison, and iri-rs gives three.

- `==`, `Hash` and `Ord` compare the text as written, the simple string comparison of RFC 3987 section 5.3.1. `Borrow<str>` agrees with them, so a map keyed by identifiers is searched with a `&str`. `==` takes a string on either side, so `iri == "http://a/"` and `"http://a/" == iri` both compile.
- `equivalent()` and `normalized()` are the syntax-based rung of RFC 3986 section 6.2.2. The ASCII letters of the scheme and the host are case-insensitive, escapes of unreserved characters decode, the hex digits of other escapes are case-insensitive, dot segments go as resolution removes them once those escapes are decoded, and an IPv6 address takes its RFC 5952 form. The user info, path, query and fragment keep their case, and `http://a:80/` and `http://a/` stay apart.
- `normalized_for_scheme()` adds the scheme-based steps of RFC 3986 section 6.2.3. It drops an empty port, writes a port without leading zeros, drops the default ports of `http`, `https`, `ws`, `wss` and `ftp`, which `Scheme::default_port()` gives, and writes an empty path under an authority as `/`.

Characters beyond ASCII compare as written on every rung. The Unicode normalisation (NFC) that RFC 3987 section 5.3.2.2 describes is not applied, nor is a case mapping, so `http://É.org/` and `http://é.org/` stay apart.

Only escaped unreserved ASCII decodes, so `http://a/%C3%A9` and `http://a/é` are not equivalent. RFC 3987 section 5.3.2.3 aligns them by comparing the URIs the IRIs map to, with `to_uri()`.

`==` compares a URN as it compares any text. On the two rungs above it, an identifier that RFC 8141 accepts as a URN takes the normal form of RFC 8141 section 3.1, which urn-rs gives. That form has `urn` and the NID in lowercase and the hex digits of escapes in uppercase, with nothing decoded and no dot segment removed. So `URN:EXAMPLE:a` and `urn:example:a` are equivalent, and `urn:example:a~b` and `urn:example:a%7Eb` are not. The normal form keeps the r-, q- and f-components, so two URNs that differ in one of them are not equivalent. The URN-equivalence of RFC 8141, which ignores the three, is the `equivalent()` of urn-rs. The feature `urn2` gives access to it, through `urn()`.

RFC 8141 lets a URN namespace add rules of its own, and `normalized_for_scheme()` applies those that urn-rs knows. It knows one, for `uuid`: a UUID compares without regard to case, so the UUID of a `urn:uuid:` URN is written in lowercase. `equivalent()` and `normalized()` keep its case.

Which rung to use is the application's choice (RFC 3987 section 5.1). A protocol that asks for normalised comparison calls `equivalent()`, or normalises once where values enter and compares the results with `==`.

### Normalized, resolution, relativisation and mapping

`normalized()` returns a `Normalized<T, N>`, the typed normal form, with `N` the rung, `SyntaxBased` or `SchemeBased`. Only normalisation and deserialisation make one, so `==` and `Hash` on it are equivalence on its rung, and it has no `Borrow<str>`. It borrows the text when the text is already normal, `into_owned()` gives a key that outlives the input, `as_borrowed()` gives a `Copy` view, and `into_storage()` moves it to a shared storage such as `Arc<str>`. Each is still a `Normalized`.

```rust
use std::collections::HashSet;
use iri_rs::{Iri, normalize::Normalized};

fn main() -> Result<(), iri_rs::error::SyntaxError> {
    let mut seen: HashSet<Normalized<Iri>> = HashSet::new();
    for text in ["HTTP://Example.COM/a/./b/%7e", "http://example.com/a/b/~"] {
        seen.insert(Iri::parse(text)?.normalized().into_owned());
    }
    assert_eq!(seen.len(), 1);
    Ok(())
}
```

`reference.resolve_against(&base)` resolves any form against a full base after RFC 3986 section 5.2 and returns a full identifier. A URN is its own resolution, as written, because the `.` and `..` in its name are no path segments. `resolve_against_into()` reuses a buffer. `resolve::Base` prepares a base once for the many references of one document, and `base.resolve(&reference)` gives the same results without finding the directory of the base again, which the group `resolve/prepared` of `benches/resolve.rs` measures. `relative_to()` is its inverse: resolving the reference it returns against the base gives what the target resolves to. It writes no relative path for a URN, which RFC 8141 section 4.3 advises against, and gives the URN itself.

`to_uri()` maps an IRI to a URI after RFC 3987 section 3.1, and `to_iri()` maps a URI back, decoding only escapes of characters beyond ASCII, so `iri.to_uri().normalized_for_scheme().to_iri()` is one readable normal form. With the `idna` feature, `to_uri_with_idna_host()` maps an international domain name by UTS 46 ToASCII, and `to_iri_with_idna_host()` maps it back by ToUnicode, so `https://xn--bcher-kva.example/` is `https://bücher.example/`. Whether a host is a domain name is the caller's to know. Under each scheme with a `default_port()` it is.

```rust
use iri_rs::Iri;

fn main() -> Result<(), iri_rs::error::SyntaxError> {
    let base = Iri::parse("http://a/b/c/d")?;
    let reference = Iri::parse("http://a/b/x")?.relative_to(&base);
    assert_eq!(reference, "../x");
    assert_eq!(reference.resolve_against(&base), "http://a/b/x");

    let iri = Iri::parse("https://example.org/Par\u{ed}s")?;
    let uri = iri.to_uri();
    assert_eq!(uri.as_str(), "https://example.org/Par%C3%ADs");
    assert_eq!(uri.to_iri(), iri);
    Ok(())
}
```

### Composing and editing

`Parts` holds the components of an identifier, and `compose()` writes them out. A struct literal of `Parts` is the builder, and the type of its scheme field makes a scheme required for a full identifier. `compose()` and the setters of an owned identifier take typed components and return no error. Each writes the prefix that keeps a path a path where the components around it would read it as something else, such as `./` before a first segment that holds a `:`.

```rust
use iri_rs::{IriRef, component::Path};

fn main() -> Result<(), iri_rs::error::SyntaxError> {
    let mut reference = IriRef::parse(String::from("scheme:a:b/c"))?;
    reference.set_scheme(None);
    assert_eq!(reference, "./a:b/c");
    reference.set_path(Path::parse("x/y").unwrap());
    assert_eq!(reference, "x/y");
    Ok(())
}
```

### URNs

iri-rs knows URNs through [urn-rs](https://crates.io/crates/urn-rs). The grammar, the normal form and the equivalence of RFC 8141 are its work, and iri-rs adds only what an IRI needs beyond them, the characters beyond ASCII that a URN cannot hold. Resolution, relativisation and normalisation treat a URN as one whatever the features are.

The feature `urn2` adds the conversions with the types of urn-rs 2. `urn()` on a full identifier reads it as an RFC 8141 URN, through the RFC 3987 mapping for an IRI. `Uri::from(urn)` turns a URN into a URI with no scan and no copy, and `Iri::from` widens that URI.

```rust
use iri_rs::{Iri, Uri};
use urn_rs::Urn;

fn main() -> Result<(), iri_rs::error::SyntaxError> {
    let iri = Iri::parse("URN:EXAMPLE:Par\u{ed}s")?;
    let urn = iri.urn().unwrap().unwrap();
    assert_eq!(urn.normalized().as_str(), "urn:example:Par%C3%ADs");

    let uri = Uri::from(Urn::parse("urn:example:a?=q#f").unwrap());
    assert_eq!(uri.query().unwrap().as_str(), "=q");
    let _: Iri<&str> = Iri::from(uri);
    Ok(())
}
```

### Literals

`iri!`, `iri_ref!`, `relative_iri!`, `uri!`, `uri_ref!` and `relative_uri!` check a literal at compile time and give a constant over `&'static str`. An invalid literal fails the build.

```rust
use iri_rs::{Iri, iri};

const HOME: Iri<&'static str> = iri!("https://www.rust-lang.org/");

fn main() {
    let owned: Iri = iri!("http://example.org/").into_owned();
    assert_eq!(HOME.path().as_str(), owned.path().as_str());
}
```

## Features

The default feature is `std`. With default features off, the crate builds on `core` alone, with parsing, every accessor on borrowed storage, the components, the literal macros and the errors but `ParseError`, which holds an owned text.

| Feature | Default | Enables |
|---|---|---|
| `std` | yes | Runtime detection of SSSE3, AVX2 and the bit manipulation extensions on x86-64, and `alloc` |
| `alloc` | yes | Owned storage, `compose()` and the setters, `encode()` of the components, resolution, relativisation, normalisation, `equivalent()`, the mappings and serde of owned values |
| `idna` | no | `to_uri_with_idna_host()` and `to_iri_with_idna_host()` |
| `serde` | no | `Serialize` and `Deserialize`. `Iri<Cow<'_, str>>` borrows from the input where it can, with `#[serde(borrow)]` on its field, and `Iri<&str>` borrows or fails. Deserialising a `Normalized` normalises the value. It turns on the `serde` feature of urn-rs where urn-rs is built, so the `Urn` that `urn()` gives serialises too |
| `url2` | no | `TryFrom` conversions with `url::Url` of url 2, in both directions |
| `http1` | no | `TryFrom` conversions with `http::Uri` of http 1, in both directions |
| `urn2` | no | `urn()` and the conversion of a `Urn` of urn-rs 2 into a `Uri` |
| `uuid1` | no | `urn2` and the `uuid1` feature of urn-rs, whose `to_uuid()` reads the `Urn` of a `urn:uuid:` identifier as a `Uuid` of uuid 1 |

The conversions with `http::Uri` go component by component, so a scheme, an authority and a path stay what they are, and what http has no form for, such as `tel:+1` or `../a`, is refused. The authority form of an `http::Uri`, such as `example.com:443`, converts as `//example.com:443`.

`iri-rs` needs Rust 1.89 or later. To build it without SIMD, set `RUSTFLAGS="--cfg iri_rs_scalar"`.

## Correctness

- No text makes a parse or an accessor panic. An operation panics only where its result would be 4 GiB or longer, which is more than an identifier holds.
- Outside the tests, `unsafe` has six uses. It runs vector instructions, after a check that the CPU has them where not every CPU of the target does. It loads vectors in the scan of a whole text without a bounds check, always from inside the text, which a test with unreadable memory on both sides of the text confirms. It takes a component without a test of its ends where the text is a string type of the standard library. There it trusts the ends that the scan found or that the operation wrote, and it tests them on every call where the text is of any other type. It tells those string types from others by their type ID, in which a lifetime doesn't count. It writes the results of operations into the room of a `String`, which is reserved first. And `parse_bytes()` takes bytes that the scan found to be ASCII as a `str`.
- Every kernel returns what the portable code returns. Each class skip is tested against the byte table on every character class, the scan of a whole text against the scanner of constant evaluation, and a fuzz target compares them the same way.
- Resolution is tested against a reference written from the text of RFC 3986. Each operation is compared with iri-rs 4.1.1 on generated input, and acceptance with oxiri, fluent-uri and iri-string. Each intended difference is listed with its reason, and each disagreement with another parser with the clause of the RFC that decides it.
- The test cases of three other projects check resolution, and those of the web-platform-tests check international domain names, each with the result its suite expects. CI also runs the comparisons on about 2.9 million real URLs and IRIs.
- No result depends on a feature.
- The tests run on AArch64, x86_64, i686 and big-endian s390x, and on Linux, macOS and Windows. Miri runs the library tests, and those that reach the pointers of the vector code again on the SSSE3 and AVX2 kernels.

## Scope

`iri-rs` covers the syntax of RFC 3986 and RFC 3987, resolution, the comparison rungs of RFC 3986 section 6 and the mappings between IRIs and URIs, for the identifiers of every scheme. The only code for a single scheme is the default ports of `http`, `https`, `ws`, `wss` and `ftp`, and the handling of URNs described above. It doesn't check a scheme against the IANA registry, and it doesn't apply the rules that a scheme has for its own path or query.

Where the WHATWG URL Standard disagrees with the RFCs, `iri-rs` follows the RFCs, so it rejects text that the URL Standard repairs, such as a space or a `\` in a path. The feature `url2` converts to and from `url::Url`.

`parse()` checks the grammar of RFC 3987 section 2.2 and no more. That grammar allows the bidirectional formatting characters, such as U+200E, which section 4.1 forbids in an IRI, so `parse()` accepts them. `encode()` escapes them, and `to_iri()` leaves their escapes alone.

## Upgrading from 4.x

iri-rs began as a fork of iref. 5.0 is a rewrite that carries no source over, and its API is not compatible with 4.x. Some 4.x code still compiles but gives another result, so read the [release notes](CHANGELOG.md) before you upgrade.

## Documentation

The API reference is on [docs.rs](https://docs.rs/iri-rs). The [contributing guide](CONTRIBUTING.md) covers the setup and the checks a pull request must pass.

## Community

Report bugs and suggest features in [issues](https://github.com/mskvarc/iri-rs/issues), and ask questions in [discussions](https://github.com/mskvarc/iri-rs/discussions). Report a vulnerability privately, as the [security policy](SECURITY.md) describes. Everyone who takes part follows the [Code of Conduct](CODE_OF_CONDUCT.md).

## Licence

Licensed under either of the [Apache License, Version 2.0](LICENSE-APACHE.md) or the [MIT licence](LICENSE-MIT.md), at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
