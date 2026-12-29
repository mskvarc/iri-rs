# Benchmarks

These are the times that `iri-rs` and other libraries take to parse, resolve, normalise and compare URIs and IRIs. They are nanoseconds per item, and lower is better. The lowest time for each input is bold, together with every time within 5% of it.

**Results** · [Parse](#parse) · [Read the components](#read-the-components) · [Resolve](#resolve) · [Normalise](#normalise) · [Compare](#compare) · [Convert to a URI](#convert-to-a-uri) · [Make a link relative](#make-a-link-relative) · [Refuse a mistake](#refuse-a-mistake) · [URLs that I never tuned for](#urls-that-i-never-tuned-for) · [Where other libraries are faster](#where-other-libraries-are-faster) · [Older x86 CPUs](#older-x86-cpus)\
**Method** · [Inputs](#inputs) · [Computers](#computers) · [How I measured](#how-i-measured) · [Libraries](#libraries) · [Run it yourself](#run-it-yourself)

## In short

`iri-rs` has the lowest time in most tables, on both computers. Ada is faster when it parses and normalises URLs with escapes, and `iri-rfc3987` is faster at refusing a URL with a mistake near its start. [These cases](#where-other-libraries-are-faster) have their own section.

All of these libraries are quick. The slowest one here parses a thousand URLs in about a millisecond, so the difference matters only if you process a lot of them.

## Inputs

| Input | What it is |
|---|---|
| URL<br>86&nbsp;bytes | A URL of one of the 100 most visited websites |
| Escaped<br>218&nbsp;bytes | A URL from the same list that contains a `%` |
| Article<br>51&nbsp;bytes | The URL of an article in the English Wikipedia |
| Japanese<br>52&nbsp;bytes | The IRI of an article in the Japanese Wikipedia |
| Russian<br>61&nbsp;bytes | The IRI of an article in the Russian or Arabic Wikipedia |
| Link<br>17&nbsp;bytes | A generated link, such as `../map` or `?page=2` |
| Path<br>63&nbsp;bytes | Everything after the host of a URL |

The lengths are averages. The first three come from the [datasets of the Ada URL parser](https://github.com/ada-url/url-various-datasets), and the titles in other languages from the [dumps of Wikipedia](https://dumps.wikimedia.org/). The links come from a random generator with a fixed seed, so every run has the same ones.

## Computers

The tables show an Intel Core i9-9980HK. It does nothing but benchmarks, and its clock is fixed at 2.4&nbsp;GHz. That keeps the times steady, but they are longer than in normal use.

Below most tables you can open the same one for an Apple M3 Max. Compare the libraries with each other and not the two CPUs.

## Parse

The libraries don't all do the same work here. `iri-string` and `iref` only check the text, and look for a component when you ask for it. curl copies every component. `uriparse` and uriparser also split the path, which `iri-rs` leaves to a later call.

### An IRI

`Iri::parse(text)`

<!-- table: times parse_iri url japanese -->

| Library | URL | Japanese |
|---|--:|--:|
| **`iri-rs`** | **39** | **22** |
| `oxiri` | 167 | 140 |
| `iri-rfc3987` | 177 | 126 |
| `sophia_iri` | 234 | 147 |
| `iri-string` | 281 | 140 |
| `oxixml-iri` | 290 | 184 |
| `fluent-uri` | 317 | 187 |
| `iref` | 950 | 382 |

<details>
<summary>On the Apple M3 Max</summary>

| Library | URL | Japanese |
|---|--:|--:|
| **`iri-rs`** | **8.1** | **7.1** |
| `oxiri` | 51 | 50 |
| `iri-rfc3987` | 62 | 40 |
| `oxixml-iri` | 68 | 50 |
| `iri-string` | 80 | 44 |
| `sophia_iri` | 100 | 55 |
| `fluent-uri` | 128 | 72 |
| `iref` | 315 | 138 |

</details>

<!-- /table -->

### A URI

`Uri::parse(text)`

<!-- table: times parse_uri url article -->

| Library | URL | Article |
|---|--:|--:|
| **`iri-rs`** | **39** | **20** |
| `fluent-uri` | 188 | 121 |
| `iri-string` | 311 | 163 |
| `uriparse` | 322 | 195 |
| curl (C) | 337 | 287 |
| Boost.URL (C++) | 403 | 297 |
| uriparser (C) | 559 | 327 |
| `iref` | 825 | 444 |

<details>
<summary>On the Apple M3 Max</summary>

| Library | URL | Article |
|---|--:|--:|
| **`iri-rs`** | **8.1** | **5.8** |
| `iri-string` | 85 | 50 |
| `fluent-uri` | 86 | 62 |
| Boost.URL (C++) | 99 | 67 |
| `uriparse` | 108 | 80 |
| curl (C) | 152 | 132 |
| uriparser (C) | 218 | 129 |
| `iref` | 279 | 160 |

</details>

<!-- /table -->

### A reference

`IriRef::parse(text)`

<!-- table: times parse_iri_ref reference paths -->

| Library | Link | Path |
|---|--:|--:|
| **`iri-rs`** | **32** | **39** |
| `sophia_iri` | 83 | 192 |
| `iri-rfc3987` | 85 | 125 |
| `oxiri` | 88 | 124 |
| `oxixml-iri` | 98 | 165 |
| `iri-string` | 116 | 221 |
| `fluent-uri` | 134 | 232 |
| `iref` | 243 | 778 |

<details>
<summary>On the Apple M3 Max</summary>

| Library | Link | Path |
|---|--:|--:|
| **`iri-rs`** | **6.7** | **10** |
| `oxiri` | 18 | 35 |
| `oxixml-iri` | 21 | 48 |
| `iri-rfc3987` | 21 | 46 |
| `sophia_iri` | 25 | 77 |
| `iri-string` | 26 | 56 |
| `fluent-uri` | 46 | 101 |
| `iref` | 74 | 244 |

</details>

<!-- /table -->

## Read the components

These are the times to read the scheme, the authority, the path, the query and the fragment of a parsed IRI, all five together.

<!-- table: times accessors url article -->

| Library | URL | Article |
|---|--:|--:|
| **`iri-rs`** | **8.0** | **7.8** |
| `oxiri` | 14 | 11 |
| `fluent-uri` | 15 | 12 |
| `oxixml-iri` | 15 | 12 |
| `iri-string` | 92 | 77 |
| `iref` | 110 | 65 |

<details>
<summary>On the Apple M3 Max</summary>

| Library | URL | Article |
|---|--:|--:|
| **`iri-rs`** | **2.0** | **2.0** |
| `oxiri` | 3.4 | 2.9 |
| `oxixml-iri` | 3.4 | 2.9 |
| `fluent-uri` | 3.6 | 2.9 |
| `iri-string` | 21 | 25 |
| `iref` | 41 | 27 |

</details>

<!-- /table -->

## Resolve

The first column has generated links on pages of popular websites. The second has the [examples of RFC 3986](https://www.rfc-editor.org/rfc/rfc3986#section-5.4), which often have a `.` or `..`.

### Into a new `String`

`Base::resolve(&link)`

The page and the link are already parsed.

<!-- table: times resolve link examples -->

| Library | Link | RFC |
|---|--:|--:|
| **`iri-rs`** | **80** | **59** |
| `oxiri` | 128 | 88 |
| `oxixml-iri` | 137 | 85 |
| `iri-rfc3987` | 194 | 113 |
| `fluent-uri` | 289 | 207 |
| `iri-string` | 671 | 406 |
| `iref` | 1,160 | 505 |

<details>
<summary>On the Apple M3 Max</summary>

| Library | Link | RFC |
|---|--:|--:|
| **`iri-rs`** | **30** | **25** |
| `oxiri` | 53 | 45 |
| `oxixml-iri` | 57 | 38 |
| `iri-rfc3987` | 79 | 49 |
| `fluent-uri` | 101 | 76 |
| `iri-string` | 239 | 140 |
| `iref` | 406 | 248 |

</details>

<!-- /table -->

### Into a buffer

`Base::resolve_into(&link, buffer)`

<!-- table: times resolve_into link examples -->

| Library | Link | RFC |
|---|--:|--:|
| **`iri-rs`** | **70** | **48** |
| `oxiri` | 103 | 66 |
| `oxixml-iri` | 114 | 61 |
| `iri-string` | 428 | 318 |
| Boost.URL (C++) | 783 | 398 |

<details>
<summary>On the Apple M3 Max</summary>

| Library | Link | RFC |
|---|--:|--:|
| **`iri-rs`** | **10** | **13** |
| `oxixml-iri` | 27 | 23 |
| `oxiri` | 28 | 22 |
| `iri-string` | 120 | 86 |
| Boost.URL (C++) | 239 | 118 |

</details>

<!-- /table -->

### Together with parsing

`Base::resolve(&IriRef::parse(link)?)`

Ada, `url` and `sorug` follow the URL Standard. They also normalise the result, and they do it while they parse the link.

<!-- table: times parse_resolve link examples -->

| Library | Link | RFC |
|---|--:|--:|
| **`iri-rs`** | **103** | **75** |
| `oxiri` | 211 | 126 |
| `oxixml-iri` | 243 | 124 |
| `iri-rfc3987` | 272 | 144 |
| Ada (C++) | 358 | 248 |
| `fluent-uri` | 427 | 272 |
| `url` | 515 | 226 |
| `sorug` | 546 | 272 |

<details>
<summary>On the Apple M3 Max</summary>

| Library | Link | RFC |
|---|--:|--:|
| **`iri-rs`** | **36** | **29** |
| `oxixml-iri` | 78 | 51 |
| `oxiri` | 80 | 50 |
| `iri-rfc3987` | 98 | 58 |
| `fluent-uri` | 147 | 96 |
| Ada (C++) | 148 | 80 |
| `url` | 161 | 92 |
| `sorug` | 187 | 110 |

</details>

<!-- /table -->

## Normalise

### An IRI that is already parsed

`iri.normalized().into_owned()`

<!-- table: times normalize_owned url escaped -->

| Library | URL | Escaped |
|---|--:|--:|
| **`iri-rs`** | **69** | **136** |
| `fluent-uri` | 349 | 869 |
| Boost.URL (C++) | 448 | – |
| `iri-string` | 1,092 | 1,712 |

<details>
<summary>On the Apple M3 Max</summary>

| Library | URL | Escaped |
|---|--:|--:|
| **`iri-rs`** | **30** | **60** |
| `fluent-uri` | 154 | 368 |
| Boost.URL (C++) | 175 | – |
| `iri-string` | 375 | 666 |

</details>

<!-- /table -->

Without `into_owned()`, the result borrows the text if it is already normal. With popular URLs, that takes 54&nbsp;ns on the i9 and 12&nbsp;ns on the M3 Max.

### Together with parsing

`Iri::parse(text)?` and then `normalized_for_scheme().into_owned()`

Ada and `url` always do both. The URLs here are those for which their result is the same as that of `iri-rs` and `fluent-uri`.

<!-- table: times parse_normalize url escaped -->

| Library | URL | Escaped |
|---|--:|--:|
| **`iri-rs`** | **115** | 230 |
| Ada (C++) | 151 | **191** |
| `fluent-uri` | 760 | 1,744 |
| `url` | 796 | 1,151 |

<details>
<summary>On the Apple M3 Max</summary>

| Library | URL | Escaped |
|---|--:|--:|
| **`iri-rs`** | **48** | 91 |
| Ada (C++) | 51 | **67** |
| `url` | 271 | 429 |
| `fluent-uri` | 298 | 696 |

</details>

<!-- /table -->

## Compare

`first.equivalent(&second)`

These are the times to find out that two parsed IRIs are equivalent. `fluent-uri` has no call for that, so I normalised both and compared the results. With the other spelling, the scheme and the hex digits of the escapes are in the other case.

<!-- table: next pairs -->

|  | `iri-rs` | `fluent-uri` |
|---|--:|--:|
| URL, same spelling | **19** | 746 |
| URL, other spelling | **85** | 747 |
| Escaped, same spelling | **33** | 1,731 |
| Escaped, other spelling | **280** | 1,730 |

<details>
<summary>On the Apple M3 Max</summary>

|  | `iri-rs` | `fluent-uri` |
|---|--:|--:|
| URL, same spelling | **3.5** | 316 |
| URL, other spelling | **20** | 321 |
| Escaped, same spelling | **8.2** | 739 |
| Escaped, other spelling | **89** | 748 |

</details>

<!-- /table -->

## Convert to a URI

`iri.to_uri()`

Popular URLs are ASCII already, so `iri-rs` borrows them.

<!-- table: times to_uri url titles -->

| Library | URL | Russian |
|---|--:|--:|
| **`iri-rs`** | **14** | **119** |
| `iri-string` | 112 | 360 |
| `fluent-uri` | 257 | 351 |
| `iri-rfc3987` | 383 | 358 |

<details>
<summary>On the Apple M3 Max</summary>

| Library | URL | Russian |
|---|--:|--:|
| **`iri-rs`** | **4.1** | **44** |
| `iri-string` | 57 | 151 |
| `fluent-uri` | 102 | 114 |
| `iri-rfc3987` | 144 | 122 |

</details>

<!-- /table -->

## Make a link relative

`target.relative_to(&page)`

The page and the target are generated. They are in the same folder, or on two different hosts.

<!-- table: times relative_to siblings others -->

| Library | Same folder | Other host |
|---|--:|--:|
| **`iri-rs`** | **148** | **47** |
| `oxiri` | 180 | 103 |
| `oxixml-iri` | 185 | 99 |
| `iref` | 1,558 | – |

<details>
<summary>On the Apple M3 Max</summary>

| Library | Same folder | Other host |
|---|--:|--:|
| **`iri-rs`** | **52** | **31** |
| `oxiri` | 58 | 42 |
| `oxixml-iri` | 60 | 45 |
| `iref` | 515 | – |

</details>

<!-- /table -->

## Refuse a mistake

`Iri::parse(text)`

These are popular URLs with one wrong character or escape put in. The last column has the fastest other library.

<!-- table: next faults -->

|  | `iri-rs` | Fastest other |
|---|--:|:--|
| At byte 9 | 58 | **43**<br>`iri-rfc3987` |
| In the middle | **62** | 125<br>`iri-rfc3987` |
| At the end | **66** | 175<br>`oxiri` |

<details>
<summary>On the Apple M3 Max</summary>

|  | `iri-rs` | Fastest other |
|---|--:|:--|
| At byte 9 | 18 | **13**<br>`iri-rfc3987` |
| In the middle | **16** | 36<br>`oxiri` |
| At the end | **17** | 55<br>`oxiri` |

</details>

<!-- /table -->

## URLs that I never tuned for

I used the first four inputs while I worked on the speed of `iri-rs`, so they could favour it. These are the times for URLs from Common Crawl, which I kept apart until the end. They have 65 bytes on average.

<!-- table: next crawl -->

|  | `iri-rs` | Fastest other |
|---|--:|:--|
| Parse an IRI | **33** | 140<br>`oxiri` |
| Parse a URI | **32** | 160<br>`fluent-uri` |
| Read the components | **7.8** | 13<br>`oxiri` |
| Normalise | **67** | 350<br>`fluent-uri` |
| Parse and normalise | **106** | 158<br>Ada (C++) |
| Convert to a URI | **14** | 97<br>`iri-string` |

<details>
<summary>On the Apple M3 Max</summary>

|  | `iri-rs` | Fastest other |
|---|--:|:--|
| Parse an IRI | **6.5** | 43<br>`oxiri` |
| Parse a URI | **6.7** | 71<br>`iri-string` |
| Read the components | **2.0** | 3.7<br>`oxiri` |
| Normalise | **31** | 143<br>`fluent-uri` |
| Parse and normalise | **47** | 54<br>Ada (C++) |
| Convert to a URI | **3.8** | 53<br>`iri-string` |

</details>

<!-- /table -->

## Where other libraries are faster

I timed 220 pairs of an operation and an input. Another library was more than 5% faster in three of them on the i9 and in two on the M3 Max.

<!-- table: lost faster -->

|  | `iri-rs` | Fastest other |
|---|--:|:--|
| Parse and normalise an escaped URL | 230 | **191**<br>Ada (C++) |
| The same, borrowed where possible | 206 | **191**<br>Ada (C++) |
| Refuse a URL with a mistake at byte 9 | 58 | **43**<br>`iri-rfc3987` |

<details>
<summary>On the Apple M3 Max</summary>

|  | `iri-rs` | Fastest other |
|---|--:|:--|
| Parse and normalise an escaped URL | 91 | **67**<br>Ada (C++) |
| Refuse a URL with a mistake at byte 9 | 18 | **13**<br>`iri-rfc3987` |

</details>

<!-- /table -->

The URL Standard keeps most escapes as they are, so Ada has less to do there. `iri-rs` checks every escape, because the normal form of the RFC has none that isn't needed.

I didn't compare how long it takes to read the segments of a path or to change a component, although other libraries can do both.

## Older x86 CPUs

With `std`, `iri-rs` picks the instructions when your program runs. These are the times on the i9 with `iri-rs` limited to older ones. [What makes it fast](../README.md#what-makes-it-fast) explains the difference.

<!-- table: own levels -->

|  | AVX2 | SSSE3 | SSE2 |
|---|--:|--:|--:|
| Parse a URL | 39 | 46 | 101 |
| Parse a Japanese IRI | 22 | 32 | 106 |
| Resolve a link | 80 | 80 | 80 |
| Normalise a URL | 69 | 70 | 69 |
| Normalise an escaped URL | 136 | 164 | 287 |

<!-- /table -->

With SSE2, parsing a Japanese IRI still takes less time than with the other libraries under [Parse](#an-iri), and so does parsing a URL.

## How I measured

- I compared all results, and left out a text for everyone if one library refuses it or answers differently. For all libraries together, that was at most 21% of an input, for parsing and normalising escaped URLs. If one library alone differs on more than 20% of an input, it isn't in that column.
- For each library I timed the fastest public call that does the job. For `oxiri` and `oxixml-iri`, that means the variants for resolving that skip a check, because they give the same result here.
- Everything is built with Rust 1.101.0 in release mode, with fat LTO and one codegen unit, and without flags for a specific CPU. The C and C++ libraries are built with `-O3`, and on Intel also with `-march=x86-64-v3`.
- The times of the C and C++ libraries include the call from Rust, which takes 2.5&nbsp;ns on the i9 and 0.8&nbsp;ns on the M3 Max.
- A time is the median of five runs on the i9 and six on the M3 Max. Each run goes through up to 4,096 different texts, so the CPU can't learn a single one.
- On the i9, every run has the functions of the program in another order. The order alone can change a time, and the median evens that out. The M3 Max runs all have the same order.
- Two builds of the same code differ by less than 5% in most cases, so I treat smaller differences as a tie.

## Libraries

I measured `iri-rs` 5.2.0 with `pct` 5.1.1 and `urn-rs` 2.1.1 on 29 December 2026 against these versions.

| Library | What it is |
|---|---|
| [`oxiri`](https://crates.io/crates/oxiri) 0.3.1 | A parser for IRIs |
| [`fluent-uri`](https://crates.io/crates/fluent-uri) 0.4.1 | A library for URIs and IRIs |
| [`iri-string`](https://crates.io/crates/iri-string) 0.7.16 | String types for URIs and IRIs |
| [`iref`](https://crates.io/crates/iref) 5.0.0 | A library for URIs and IRIs |
| [`iri-rfc3987`](https://crates.io/crates/iri-rfc3987) 0.3.31 | A library for IRIs |
| [`oxixml-iri`](https://crates.io/crates/oxixml-iri) 0.1.3 | A parser for URIs and IRIs |
| [`sophia_iri`](https://crates.io/crates/sophia_iri) 0.10.0 | The IRI types of the `sophia` crates |
| [`uriparse`](https://crates.io/crates/uriparse) 0.6.4 | A parser for URIs |
| [`url`](https://crates.io/crates/url) 2.5.9 | A URL parser by the URL Standard |
| [`sorug`](https://crates.io/crates/sorug) 0.6.7 | A URL parser by the URL Standard |
| [Ada](https://github.com/ada-url/ada) 4.1.1 | A URL parser for C++ by the URL Standard |
| [Boost.URL](https://github.com/boostorg/url) 1.93.0 | A URL library for C++ |
| [curl](https://curl.se/libcurl/) 8.24.0 | A library for network transfers in C |
| [uriparser](https://uriparser.github.io/) 1.0.3 | A URI parser in C |

## Run it yourself

This runs in a clone of the repository.

```sh
cargo bench --all-features \
  --bench compare -- parse_iri/
```

This compares `iri-rs` with `oxiri`, `fluent-uri` and `iri-string`. In the output, `v5` is `iri-rs` and `v4` is its version 4.1.1. Each case parses one text again and again, so the CPU learns its branches. Don't compare those times with the ones on this page.

The tables come from a larger program with all of the libraries. It isn't published yet.
