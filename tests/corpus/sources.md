# Test corpus: sources

The cases of other projects' test suites, and lists of real-world identifiers. All of it is test data, none of it is executed, and the published crate holds none of it. Each upstream licence applies to what was taken from that project, and `licenses/` holds a copy of each notice.

## resolution.json

353 references, each with a base and what the project named in `source` expects it to resolve to. No string was changed, and a case that a project states twice is there once.

| `source` | Cases | Taken from | Commit | Licence |
| --- | --- | --- | --- | --- |
| [w3c/rdf-tests](https://github.com/w3c/rdf-tests) | 136 | `rdf/rdf11/rdf-trig/IRI-resolution-{01,02,07,08}.trig`, with the results in the `.nq` file next to each | d50a26826f57e04c356d5c30f47fc03125d2a370 | W3C 3-clause BSD, one of the two upstream offers (`licenses/w3c.txt`) |
| [apache/jena](https://github.com/apache/jena) | 116 | `TestResolve.java` and `TestRelativeVariants.java` in `jena-iri3986/src/test/java/org/apache/jena/rfc3986` | de6d04d92f8e8476eae99410237d99a77511abdc | Apache-2.0 (`LICENSE-APACHE.md` of this repository, and `licenses/jena-notice.txt`) |
| [haskell/network-uri](https://github.com/haskell/network-uri) | 101 | `tests/uri001.hs` | 58f66a92f1330cb68a4f3408a3b92e78f744e9e4 | BSD-3-Clause (`licenses/network-uri.txt`) |

A case that relativises a target, in `TestRelativeVariants.java` and `uri001.hs`, is there as the resolution of the expected reference, because the RFCs define no relativisation and each project has its own. Left out are:

- `<http:g>` of w3c/rdf-tests, for which upstream gives no result.
- The cases of Jena with a relative base, which RFC 3986 section 5.1 does not allow, those that normalise the result as well, and those that expect that no relative reference exists.
- Two cases of network-uri that expect `f://g` for `.//g` against `f:/a` and for `..//g` against `f:/a/`. There `g` would be read as the authority, and RFC 3986 section 3.3 does not let a path without an authority begin with `//`, so iri-rs writes `f:/.//g`.
- `testRelative91` of network-uri, which expects a relative reference that resolves elsewhere, as its `testRelative92` shows, and `testRFC71` and `testInfo18`, which upstream defines and does not run.

## wpt/

`wpt/IdnaTestV2.json` and `wpt/toascii.json` are the files of the same name in `url/resources` of [web-platform-tests/wpt](https://github.com/web-platform-tests/wpt) at commit 2a34bc4097b344a32dc006ce0cf3932e97ea7712, unchanged. They hold 2,763 domain names, each with what UTS 46 `ToASCII` makes of it. Licence: BSD-3-Clause (`licenses/wpt.md`). `IdnaTestV2.json` is generated from the `IdnaTestV2.txt` of Unicode, which is under the Unicode License V3 (`licenses/unicode.txt`).

## urls/

`fetch-urls.sh` downloads these lists. They stay out of the repository, because they are about 160 MB. They have no expected results, so the tests compare iri-rs with other parsers on them.

| List | Identifiers | Source |
| --- | --- | --- |
| `top100.txt`, `wikipedia_100k.txt`, `linux_files.txt`, `kasztp.txt` | about 420,000 URLs of the 100 most visited websites, of Wikipedia articles, of the files of a Linux system and of a URL shortener's tests | [ada-url/url-various-datasets](https://github.com/ada-url/url-various-datasets) at commit 96a6fdd1e36a98904025ed5d1efd5ac9375bc18c. MIT or Apache-2.0, and its README says that the copyright of each list should be checked before use |
| `relative_urls_cc_10k.csv` | 10,000 pairs of a page and a reference on it, from Common Crawl | `benches/relative_urls_cc_10k.csv` of [oxigraph/oxiri](https://github.com/oxigraph/oxiri) at commit 7c0b88d0bc380e61eb251ac8c66d085b40b8081d. MIT or Apache-2.0, and the [terms of use of Common Crawl](https://commoncrawl.org/terms-of-use) apply |
| `jawiki.txt` | the IRIs of about 2.5 million articles of the Japanese Wikipedia, most of them beyond ASCII | The [dump of all titles](https://dumps.wikimedia.org/jawiki/latest/), under the [licences of Wikimedia dumps](https://dumps.wikimedia.org/legal.html). Wikipedia replaces it in place, so it is not pinned |

## Fuzzing seeds

`fuzz/fetch-seeds.sh` downloads the public OSS-Fuzz corpus of the URL parser of [ada](https://github.com/ada-url/ada), about 20,000 inputs. OSS-Fuzz replaces it as its fuzzers run, so it is not pinned.
