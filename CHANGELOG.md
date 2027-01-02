# Changelog

## [5.3.0](https://github.com/mskvarc/iri-rs/compare/v5.2.0...v5.3.0) - 2027-01-02

### Highlights

`iri-rs` already follows the rules of `http`, `https`, `ws`, `wss`, `ftp` and `urn`. This release adds rules for more schemes.

- **`file`:** `file:/a`, `file:///a` and `file://localhost/a` all name the same local file (RFC 8089). `normalized_for_scheme()` gives each of them as `file:///a`, the form that RFC 3986 asks for.
- **`did`:** a valid DID stays valid. The W3C grammar for DIDs has no `~`, so `did:web:example.com:~alice` and `did:web:example.com:%7Ealice` both become the second one, with `%7E`.
- **`tag`, `mailto` and other schemes without a host:** if the path doesn't start with `/`, it is a name and not a directory, so `.` and `..` stay in it. `tag:x,2026:a/../b` and `tag:y,1999:z/../b` are two different tags, and no longer both become `tag:/b`.

If you store normal forms of such identifiers, make them again.

### Changes

#### 🚀 Features

- **normalize:** write local files as `file:///`

#### 🐛 Bug Fixes

- **normalize:** write `~` in DIDs as `%7E`
- **normalize:** keep an escaped `~` in DIDs
- **normalize:** keep dot segments in rootless paths

#### 👷 CI

- **tests:** speed up the s390x tests
- bump taiki-e/install-action from 2.91.9 to 2.91.12

#### 🧹 Chores

- update dependencies

## [5.2.0](https://github.com/mskvarc/iri-rs/compare/v5.1.0...v5.2.0) - 2026-12-29

### Changes

#### 🚀 Features

- **normalize:** add `into_normalized_cow`

#### ⚡ Performance

- **mapping:** test short texts for ASCII at once
- **normalize:** check escapes at ssse3
- **relativize:** watch for dots while comparing
- **mapping:** test for ASCII 64 bytes at once
- **normalize:** check escapes with vectors
- **parse:** refuse references after one scan
- **scan:** settle references with an early `?`
- **scan:** keep what the first pass found
- **resolve:** merge a relative path in one call
- **scan:** drop a branch that nothing reaches
- **scan:** scan whole texts at ssse3
- **parse:** scan bytes once at every level
- **scan:** read IRIs beyond ASCII in one pass
- **mapping:** count bytes beyond ASCII in words
- **relativize:** compare merged paths alone
- **edit:** replace a fragment in one step
- keep a layout that is known to fit
- **scan:** settle short texts and ports faster
- **normalize:** settle most texts in one pass
- read components without a bounds test
- **resolve:** write each result in one pass
- **layout:** test the ends of a component once
- **scan:** find components with bitmaps

#### 📚 Documentation

- rewrite the README, add guides and examples
- correct the uses of `unsafe` and a base
- bring comments and the README up to date

#### 👷 CI

- run Miri on every core
- bump taiki-e/install-action from 2.91.6 to 2.91.9

#### 🧪 Tests

- **normalize:** see a difference at every place
- **lanes:** try fewer escapes under miri
- **scan:** fix the longest text of the scan
- **search:** watch a text longer than its prefix
- cover urn directories and kept buffers
- close gaps that mutants showed
- **scan:** check escapes that a step cuts
- **scan:** run miri on the x86 kernels
- **concat:** compare the components with a parse
- **append:** finish every writer
- **scan:** try every sequence of grammar pieces

#### 🧹 Chores

- update dependencies

## [5.1.0](https://github.com/mskvarc/iri-rs/compare/v5.0.0...v5.1.0) - 2026-12-27

### Highlights

- `accepts_suffix()` tells whether an identifier followed by a suffix is an identifier too, as a namespace followed by a local name often is. It gives the verdict of `concat()` without writing the joined text, so it doesn't allocate, and it works without the `alloc` feature.

### Changes

#### 🚀 Features

- add `accepts_suffix`

## [5.0.0](https://github.com/mskvarc/iri-rs/releases/tag/v5.0.0) - 2026-12-27

### Highlights

`iri-rs` 5.0 is written from scratch, with a new API, and it is a single crate.

- `Identifier<S, C, F>` is one type for the six productions of RFC 3986 and RFC 3987, which the crate root names `Iri`, `IriRef`, `RelativeIri`, `Uri`, `UriRef` and `RelativeUri`. It works over any string storage. `Iri<&str>` borrows, plain `Iri` owns a `String`, and `Iri<Arc<str>>` or `Iri<Cow<str>>` work the same way. Parsing doesn't allocate, and it keeps the text as written.
- The scheme, the authority, the path, the query and the fragment have their own types, and so do the user info, the host, the port and a segment of the path. You can compare each with a string. `compose()` and the setters take components that are already checked, so they return no error.
- If a text isn't an identifier, the `SyntaxError` has the reason and the byte offset. `?` turns it into any error type.
- `normalized()` returns a `Normalized`, the normal form as a type of its own, so a map keyed by it compares by equivalence. `normalized_for_scheme()` adds the scheme-based steps of RFC 3986 section 6.2.3.
- `resolve_against()` returns a full identifier and no error, and `resolve::Base` prepares a base once for many references.
- `to_iri()` maps a URI back to an IRI. With the `idna` feature, `to_iri_with_idna_host()` maps a domain name back by UTS 46 ToUnicode.
- A URN follows RFC 8141, through `urn-rs`. It takes the normal form of RFC 8141 and is its own resolution. The `urn2` feature reads an identifier as a `Urn`, and `uuid1` adds its `to_uuid()`.
- The six literal macros check a literal at compile time. They don't need a feature or a proc macro.
- The `url2` and `http1` features convert to and from `url::Url` and `http::Uri`.
- `parse_bytes()` parses bytes as UTF-8 and as an identifier at once, and `concat()` appends a local name to a parsed namespace.
- Parsing and every accessor work without an allocator. The scanner uses SIMD on AArch64 and x86-64, on stable Rust and without a feature.

### Upgrade notes

These changes compile and give another result, so check your code for them first.

- A URN takes the normal form of RFC 8141 in `normalized()`, `normalized_for_scheme()` and `equivalent()`. `URN:EXAMPLE:a%7e` became `urn:EXAMPLE:a~` and becomes `urn:example:a%7E`. `normalized_for_scheme()` also writes the UUID of a `urn:uuid:` URN in lowercase. Stored normal forms of URNs change.
- A URN is its own resolution, and `relative_to()` gives a URN itself where it would write a path. Against `http://a/b`, `urn:example:a/../b` resolved to `urn:/b`.
- `normalized_for_scheme()` drops the default ports of `ws`, `wss` and `ftp` too, writes a port without leading zeros, and writes an empty path under an authority as `/` in every scheme, so `foo://h` becomes `foo://h/`.
- The normal forms write an IPv6 address in its RFC 5952 form, so `http://[0:0::1]/` becomes `http://[::1]/`.
- The normal form of a relative reference keeps an empty segment that comes first. `.//a` became `a`, which resolves to another identifier, and stays `.//a`.
- `to_uri_with_idna_host()` keeps a host percent-encoded that UTS 46 ToASCII empties or writes with a character no host may hold.
- `path().segments()` of `/` yields one empty segment, where `path_segments()` yielded none.
- `as_ref()` gives a `&str`, where it gave the identifier over borrowed text. `as_borrowed()` gives that.
- Input of 4 GiB or more is rejected.

The compiler finds the rest.

- The default features are `["std"]`, where 4.1.1 had none. For a `no_std` build set `default-features = false`.
- The minimum supported Rust version is 1.89.0, up from 1.85.1.
- Depend on `iri-rs` alone. 5.0 has no `iri-rs-core`, `iri-rs-enum` or `iri-rs-static`.

This resolves a reference in each version.

```rust
// 4.1.1
let base = IriBuf::new("https://example.org/a/b")?;
let resolved = IriRefBuf::new("../c")?.resolved(&base)?;

// 5.0
let base = Iri::parse("https://example.org/a/b")?;
let resolved = IriRef::parse("../c")?.resolve_against(&base);
```

The table has the other names that changed.

| 4.1.1 | 5.0 |
|---|---|
| `IriBuf`, `IriRefBuf`, `UriBuf`, `UriRefBuf` | `Iri`, `IriRef`, `Uri`, `UriRef` |
| `IriBuf::new(s)` | `Iri::parse(s)` for a `String`, `s.parse::<Iri>()` for a `&str` |
| `IriBuf::from(iri!("…"))` | `iri!("…").into_owned()`, or `.into()` where the type is known |
| feature `static` | none; the literal macros need no feature |
| `InvalidIri<T>` and its siblings, `IriParseError` | `error::SyntaxError`, or `error::ParseError<String>` from `Iri::try_from(string)` |
| `r.resolved(&base)?` | `r.resolve_against(&base)`, which returns an `Iri` |
| `r.resolve(&base)?` in place | `let r = r.resolve_against(&base);` |
| `resolve_into(&base, &mut s)` | `resolve_against_into(&base, s)` |
| `as_iri()`, `try_into_iri()`, `Iri::try_from(iri_ref)` | `as_full()`, `classify()` |
| `as_iri_ref()`, `to_uri_ref()` | `IriRef::from(…)`, `to_uri()` |
| components as `&str` | typed components, with `.as_str()` where a string is needed |
| `scheme() == "urn"` and other scheme tests | `scheme() == Scheme::URN` and the other `Scheme` constants |
| string methods through `Deref<Target = str>` | `.as_str()` |
| `path_segments()`, `authority_parts()` | `path().segments()`, `authority()` and its methods |
| `normalized()` returning an identifier | `normalized()` returning `Normalized`, with `.into_owned()` or `.into_inner()`, and `into_normalized()` on an owned identifier |
| `new_unchecked`, `from_raw_parts`, `Positions` | `parse` or `parse_unchecked` |
| `parse_unchecked(urn.as_str().to_owned())` | `Iri::from(Uri::from(urn))` with the feature `urn2`, and `urn.as_borrowed()` first where the URN is still needed |
| a URN found by parsing an identifier's text again with urn-rs | `urn()`, with the feature `urn2` |
| `from_vec(v)` | `Iri::parse(String::from_utf8(v)?)`, or `Iri::parse_bytes(&v)?` where the bytes are borrowed |
| feature `enum` and `#[derive(IriEnum)]` | none; compare with the literal macros, as in `if iri == iri!("…")`, or match on `iri.as_str()` |

The setters take typed components, so text that a 4.1.1 setter rejected is rejected by the component's `parse`.

### Changes

#### 🚀 Features

- add uris and iris over any string storage

#### 🧹 Chores

- init

<!-- generated by git-cliff -->
