# How `iri-rs` follows its standards

This page shows what `iri-rs` does with unusual input, and which part of a standard it follows there. It is for people who need the same result as another program, or who wonder why a text was refused. The [overview](../README.md#standards) lists what `iri-rs` covers of each standard.

**Rules** · [Syntax](#syntax) · [Characters beyond ASCII](#characters-beyond-ascii) · [Encoding](#encoding) · [Resolving](#resolving) · [Normalising](#normalising) · [Rules of a scheme](#rules-of-a-scheme) · [IRIs and URIs](#iris-and-uris) · [Domain names](#domain-names) · [URNs](#urns)\
**Compare** · [Where other parsers differ](#where-other-parsers-differ)

## Syntax

[RFC 3986](https://www.rfc-editor.org/rfc/rfc3986) defines what a URI looks like, and [RFC 3987](https://www.rfc-editor.org/rfc/rfc3987) takes over the same rules for IRIs.

| Input | Result |
|---|---|
| `http://a/b c` | Refused, because a space has to be escaped ([§&nbsp;3.3](https://www.rfc-editor.org/rfc/rfc3986#section-3.3)) |
| `http://a/b\c` | Refused, because a `\` has to be escaped too ([§&nbsp;3.3](https://www.rfc-editor.org/rfc/rfc3986#section-3.3)) |
| `http://a/[b]` | Refused, because brackets are only allowed around an IP address ([§&nbsp;3.2.2](https://www.rfc-editor.org/rfc/rfc3986#section-3.2.2)) |
| `http://a/100%` | Refused, because two hex digits have to follow every `%` ([§&nbsp;2.1](https://www.rfc-editor.org/rfc/rfc3986#section-2.1)) |
| `http://a/%FF` | Accepted, because an escape can stand for any byte ([§&nbsp;2.1](https://www.rfc-editor.org/rfc/rfc3986#section-2.1)) |
| `example.org/a` | Accepted as a reference, and all of it is the path. `Iri` and `Uri` need a scheme ([§&nbsp;4.2](https://www.rfc-editor.org/rfc/rfc3986#section-4.2)) |
| `localhost:80` | Accepted, with the scheme `localhost` and the path `80` ([§&nbsp;3.1](https://www.rfc-editor.org/rfc/rfc3986#section-3.1)) |
| `1a:b` | Refused, because a scheme starts with a letter, and a relative reference can't have a `:` in its first segment ([§&nbsp;4.2](https://www.rfc-editor.org/rfc/rfc3986#section-4.2)) |
| `http://a@b@c/` | Refused, because a second `@` has to be escaped ([§&nbsp;3.2.1](https://www.rfc-editor.org/rfc/rfc3986#section-3.2.1)) |
| `http://a:99999/` | Accepted, because a port can have any number of digits. Turning it into a `u16` fails ([§&nbsp;3.2.3](https://www.rfc-editor.org/rfc/rfc3986#section-3.2.3)) |
| `http://1.2.3.04/` | Accepted. The host is a name and not an IP address, because of the zero in front of the 4 ([§&nbsp;3.2.2](https://www.rfc-editor.org/rfc/rfc3986#section-3.2.2)) |
| `http://[::1%25a]/` | Refused, because a URI can't name the zone of an IPv6 address. RFC 6874 allowed it, and [RFC 9844](https://www.rfc-editor.org/rfc/rfc9844) took that back |

- The whole text has to match. `iri-rs` doesn't trim it, so a space in front or a line break at the end is an error.
- The rules of a single scheme aren't checked. `http:a` and `http:///a` are accepted, although HTTP needs a host.
- Hosts such as `127.1`, `2130706433` and `0177.0.0.1` are names too. Some programs read them as IP addresses, and [section 7.4](https://www.rfc-editor.org/rfc/rfc3986#section-7.4) warns about that. If you block addresses, `HostKind` alone isn't enough.
- The scheme doesn't have to be [registered](https://www.iana.org/assignments/uri-schemes/uri-schemes.xhtml).
- A text of 4&nbsp;GiB or more is refused, and of 2&nbsp;GiB or more on a 32-bit target. That limit comes from `iri-rs` and not from an RFC.

## Characters beyond ASCII

| Input | `Iri::parse` |
|---|---|
| `http://é.org/é` | Accepted ([§&nbsp;2.2](https://www.rfc-editor.org/rfc/rfc3987#section-2.2)). `Uri::parse` refuses it |
| `http://a/` followed by U+E000 | Refused, because private-use characters are only allowed in the query ([§&nbsp;2.2](https://www.rfc-editor.org/rfc/rfc3987#section-2.2)) |
| `http://a/?` followed by U+E000 | Accepted ([§&nbsp;2.2](https://www.rfc-editor.org/rfc/rfc3987#section-2.2)) |
| `http://a/` followed by U+FFFE | Refused, because it isn't a character ([§&nbsp;2.2](https://www.rfc-editor.org/rfc/rfc3987#section-2.2)) |
| `http://a/` followed by U+200E | Accepted, although section 4.1 forbids it |

- U+200E, U+200F and U+202A to U+202E set the direction of writing. The grammar in section 2.2 allows them, and [section 4.1](https://www.rfc-editor.org/rfc/rfc3987#section-4.1) forbids them. `parse` checks only the grammar.
- `é` can be one character, or an `e` with a combining accent. The RFC says not to change one into the other when IRIs are compared ([§&nbsp;5.3.2.2](https://www.rfc-editor.org/rfc/rfc3987#section-5.3.2.2)), so they stay different.

## Encoding

The type of each component has an `encode` function for text that isn't encoded yet.

| Text | Result |
|---|---|
| `é` | `é` in an IRI, and `%C3%A9` in a URI |
| `a%20b` | `a%2520b`, because the `%` is part of the text |
| `a/b` | `a%2Fb` from `Segment::encode`, and `a/b` from `Path::encode` |
| `a&b=c+d` | `a&b=c+d` from `Query::encode`, because it is for a whole query |
| `..` | `..` from `Segment::encode`, because `%2E` means the same as a dot ([§&nbsp;2.3](https://www.rfc-editor.org/rfc/rfc3986#section-2.3)) |
| U+200E | `%E2%80%8E`, because an IRI must not have it ([§&nbsp;4.1](https://www.rfc-editor.org/rfc/rfc3987#section-4.1)) |

Some parts would be read as something else in their new place. `compose` and the setters then write a few characters in front of the path, and these don't change where it leads.

| Change | Result |
|---|---|
| Take the scheme from `s:a:b` | `./a:b`, because `a:b` would have the scheme `a` ([§&nbsp;4.2](https://www.rfc-editor.org/rfc/rfc3986#section-4.2)) |
| Take the host from `s://h//b` | `s:/.//b`, because `//b` would be a host ([§&nbsp;3.3](https://www.rfc-editor.org/rfc/rfc3986#section-3.3)) |
| Set the path `b` after `s://h` | `s://h/b`, because `s://hb` would have the host `hb` ([§&nbsp;3.3](https://www.rfc-editor.org/rfc/rfc3986#section-3.3)) |

## Resolving

`resolve_against` follows [section 5.2 of RFC 3986](https://www.rfc-editor.org/rfc/rfc3986#section-5.2). The base in this table is `http://a/b/c/d?q#f`.

| Reference | Result |
|---|---|
| Empty | `http://a/b/c/d?q`, always without the fragment of the base ([§&nbsp;5.2.2](https://www.rfc-editor.org/rfc/rfc3986#section-5.2.2)) |
| `../../../g` | `http://a/g`, because a `..` at the top is ignored ([§&nbsp;5.4.2](https://www.rfc-editor.org/rfc/rfc3986#section-5.4.2)) |
| `http:g` | `http:g`, as for strict parsers. The RFC also allows `http://a/b/c/g` for old programs ([§&nbsp;5.4.2](https://www.rfc-editor.org/rfc/rfc3986#section-5.4.2)) |
| `%2E%2E/g` | The `%2E%2E` stays, because only `.` and `..` themselves are removed ([§&nbsp;5.2.4](https://www.rfc-editor.org/rfc/rfc3986#section-5.2.4)) |
| `g//../h` | `http://a/b/c/g/h`, because the `..` removes the empty segment and not the `g` ([§&nbsp;5.2.4](https://www.rfc-editor.org/rfc/rfc3986#section-5.2.4)) |

- Resolving `..//g` against `f:/a/` gives `f:/.//g`. By the steps of the RFC it would be `f://g`, but then `g` would be the host ([§&nbsp;3.3](https://www.rfc-editor.org/rfc/rfc3986#section-3.3)).
- A base such as `mailto:me@example.org` works like any other. `a` gives `mailto:a`, although that is rarely useful.
- No RFC says how to make a reference relative. `relative_to` writes a short one that leads to the same place as the target.

## Normalising

`normalized()` follows [section 6.2.2 of RFC 3986](https://www.rfc-editor.org/rfc/rfc3986#section-6.2.2), and `equivalent()` compares two IRIs as if both were normalised in this way.

| Input | `normalized()` |
|---|---|
| `HTTP://A/B` | `http://a/B` ([§&nbsp;6.2.2.1](https://www.rfc-editor.org/rfc/rfc3986#section-6.2.2.1)) |
| `http://a/%7e%2f` | `http://a/~%2F` ([§&nbsp;6.2.2.2](https://www.rfc-editor.org/rfc/rfc3986#section-6.2.2.2)) |
| `http://a/b/../c` | `http://a/c` ([§&nbsp;6.2.2.3](https://www.rfc-editor.org/rfc/rfc3986#section-6.2.2.3)) |
| `/b/%2E%2E/c` | `/c`, because the escapes are decoded first |
| `foo:/a/../b` | `foo:/b` ([§&nbsp;6.2.2.3](https://www.rfc-editor.org/rfc/rfc3986#section-6.2.2.3)) |
| `tag:x,2026:a/../b` | No change, because `tag:y,1999:z/../b` would also become `tag:/b` ([§&nbsp;6.1](https://www.rfc-editor.org/rfc/rfc3986#section-6.1)) |
| `did:web:a.org:~b`<br>`did:web:a.org:%7eb` | `did:web:a.org:%7Eb`, because a DID can't have a `~` ([DID Core, §&nbsp;3.1](https://www.w3.org/TR/did-core/#did-syntax)) |
| `http://[0:0::1]/` | `http://[::1]/` ([RFC&nbsp;5952](https://www.rfc-editor.org/rfc/rfc5952#section-4)) |
| `http://a/%C3%A9` | No change, because only `unreserved` characters are decoded ([RFC&nbsp;3987, §&nbsp;5.3.2.3](https://www.rfc-editor.org/rfc/rfc3987#section-5.3.2.3)) |
| `http://É.org/` | No change, because the rule on upper case is only for ASCII ([RFC&nbsp;3987, §&nbsp;5.3.2.1](https://www.rfc-editor.org/rfc/rfc3987#section-5.3.2.1)) |
| `a/../../b` | `../b`, because the rest depends on the base |
| `a/..` | `./`, because an empty reference would mean the page itself |

- Section 6.2.2.3 removes `.` and `..` from every path. `iri-rs` keeps them if there is a scheme but no host, and the path doesn't start with `/`. The first part of such a path is often not a directory, and without it two different names could become the same. Resolving still removes them, so `foo:a/../b` resolves to `foo:/b`.
- By RFC 3986, `%7E` and `~` mean the same in every URI, and `~` is the normal form. In a [DID](https://www.w3.org/TR/did-core/), `iri-rs` writes `%7E` for both, so that the result is a valid DID. That is only for the DID itself. In the path, query and fragment after it, both become `~`.
- The order of the parameters in a query stays, and so does an empty query or fragment, as in `http://a/?` ([§&nbsp;6.2.3](https://www.rfc-editor.org/rfc/rfc3986#section-6.2.3)).
- RFC 3987 treats `é` and `%C3%A9` as the same, and suggests comparing the URIs for that ([§&nbsp;5.3.2.3](https://www.rfc-editor.org/rfc/rfc3987#section-5.3.2.3)). Call `equivalent()` on the results of `to_uri()`.

## Rules of a scheme

`normalized_for_scheme()` adds the steps of [section 6.2.3](https://www.rfc-editor.org/rfc/rfc3986#section-6.2.3).

| Input | Result |
|---|---|
| `http://a`<br>`http://a:`<br>`http://a:80`<br>`http://a:080/` | `http://a/` |
| `foo://a` | `foo://a/`, because the RFC asks for the `/` in general |
| `ssh://a:22/` | No change, because `iri-rs` doesn't know this port |
| `file:/a`<br>`file://localhost/a`<br>`file://LOCALHOST/a` | `file:///a`, because all of them mean a file on your own computer ([§&nbsp;3.2.2](https://www.rfc-editor.org/rfc/rfc3986#section-3.2.2)) |
| `file://localhost:80/a` | No change, because the host stays if there is a port or user information |
| `file:a` | No change, because the path of a `file` URI starts with `/` ([RFC&nbsp;8089, §&nbsp;2](https://www.rfc-editor.org/rfc/rfc8089#section-2)) |

- The known default ports are those of `http`, `https`, `ws`, `wss` and `ftp`. `Scheme::default_port()` returns them.
- RFC 8089 allows both `file:/a` and `file:///a`. `iri-rs` writes the second, because section 6.2.3 asks for the empty authority there.
- Apart from these, the rules for [URNs](#urns) and the one for [DIDs](#normalising), `iri-rs` knows no rule of a scheme. For example, it keeps the case of the host in `mailto:me@EXAMPLE.org`.

## IRIs and URIs

`to_uri()` follows [section 3.1 of RFC 3987](https://www.rfc-editor.org/rfc/rfc3987#section-3.1), and `to_iri()` follows [section 3.2](https://www.rfc-editor.org/rfc/rfc3987#section-3.2).

| In a path | Result |
|---|---|
| `é` | `to_uri` writes `%C3%A9` |
| `%C3%A9` | `to_iri` writes `é` |
| `%7E%20%2F` | `to_iri` keeps it, and decodes only characters beyond ASCII. The RFC would also decode the `%7E` |
| `%E9` | `to_iri` keeps it, because it isn't UTF-8 |
| `%E2%80%8E` | `to_iri` keeps it, because an IRI must not have U+200E ([§&nbsp;4.1](https://www.rfc-editor.org/rfc/rfc3987#section-4.1)) |

`to_uri()` escapes the host in the same way, so `http://é.org/` becomes `http://%C3%A9.org/`. The next section shows the form that browsers use.

Some characters look like others, such as a full-width `Ａ`. [Section 6.1](https://www.rfc-editor.org/rfc/rfc3987#section-6.1) says that they should be avoided, but section 3.2 lets each program decide. `to_iri` decodes them.

## Domain names

RFC 3987 allows another form for a host that is a domain name. With the `idna` feature, `to_uri_with_idna_host()` and `to_iri_with_idna_host()` use it. They follow [UTS&nbsp;46](https://www.unicode.org/reports/tr46/), as browsers do, and not the older RFC 3490 that RFC 3987 names.

| Host | Result |
|---|---|
| `bücher.test` | `xn--bcher-kva.test` |
| `BÜCHER.test` | `xn--bcher-kva.test`, because the case doesn't matter in a domain name |
| `b%C3%BCcher.test` | `xn--bcher-kva.test` |
| `faß.test` | `xn--fa-hia.test`. Older rules made `fass.test` of it |
| `xn--a.test` | No change. It isn't valid, so it can't be decoded |

- If a host isn't valid as a domain name, it is escaped as `to_uri()` does it. These calls don't return an error.
- `iri-rs` can't know whether a host is a domain name. In a URI for the web it is one, unless it is an IP address.

## URNs

[RFC 8141](https://www.rfc-editor.org/rfc/rfc8141) has rules of its own for text that starts with `urn:`. `iri-rs` follows them if the text is a valid URN, and leaves the details to [`urn-rs`](https://crates.io/crates/urn-rs).

| Input | Result |
|---|---|
| `URN:EX:a` | Normalised to `urn:ex:a` ([§&nbsp;3.1](https://www.rfc-editor.org/rfc/rfc8141#section-3.1)) |
| `urn:ex:a%7eb` | Normalised to `urn:ex:a%7Eb`, because escapes must not be decoded ([§&nbsp;3.1](https://www.rfc-editor.org/rfc/rfc8141#section-3.1)) |
| `urn:ex:a/../b` | No change when it is normalised or resolved |
| `urn:uuid:F81D…` | No change by `normalized()`. The [form for a scheme](#rules-of-a-scheme) has the UUID in lower case |
| `urn:a:b` | Accepted as a URI, although the namespace `a` is too short for a URN. The rules of RFC 3986 apply |

- By RFC 3986 alone, resolving `urn:ex:a/../b` gives `urn:/b`. [Section 4.3](https://www.rfc-editor.org/rfc/rfc8141#section-4.3) of the URN standard calls that algorithm problematic for URNs, but it also allows it. `iri-rs` leaves URNs alone, because the result would be a different name.
- `equivalent()` compares everything, also the part after `?+`, `?=` or `#`. RFC 8141 ignores that part. For its comparison, call `urn()` from the `urn2` feature and then `equivalent()` on the URNs.

## Where other parsers differ

`oxiri`, `fluent-uri` and `iri-string` accept and refuse the same text as `iri-rs`. A test compares the four on real and random input. They differ in what they make of it.

| Input | Results |
|---|---|
| `%2E%2E/c` on `http://a/b/d` | `iri-rs`, `oxiri`, Go and Python keep the `%2E%2E`. `fluent-uri`, `iri-string` and `url` read it as `..` and write `http://a/c` |
| `..//g` on `f:/a/` | `iri-rs`, `fluent-uri`, `iri-string` and `url` write `f:/.//g`. `oxiri` returns an error, and Go writes `f:///g` |
| `a` on `mailto:x@y` | `iri-rs`, `oxiri` and `iri-string` write `mailto:a`. `fluent-uri` and `url` return an error |
| `urn:ex:a/../b` on any base | `iri-rs`, `fluent-uri`, `url`, Go and Python keep it. `oxiri` and `iri-string` write `urn:/b` |
| `http:g` on `http://a/b/c` | `iri-rs`, `oxiri`, `fluent-uri`, `iri-string` and Go keep it. `url` and Python write `http://a/b/g` |
| `http://a/%C3%A9` as an IRI | `iri-rs` keeps it when it normalises. `fluent-uri` and `iri-string` write `http://a/é` |
| `http://a:80/` | `normalize()` of `fluent-uri` drops the port. `iri-rs` does that only in the [form for a scheme](#rules-of-a-scheme) |
| `http://a@b@c/` | `iri-rs` refuses it. `url`, Go and Python read the host `c` |
| `http://a/b\c` | `iri-rs` refuses it. `url` reads `http://a/b/c`, and Go escapes the `\` |
| `http://127.1/` | `iri-rs` keeps the host as a name. `url` reads `127.0.0.1` |

These are the versions [`oxiri`](https://crates.io/crates/oxiri) 0.3.1, [`fluent-uri`](https://crates.io/crates/fluent-uri) 0.4.1, [`iri-string`](https://crates.io/crates/iri-string) 0.7.16, [`url`](https://crates.io/crates/url) 2.5.9, Go 1.27.5 and Python 3.15.3.
