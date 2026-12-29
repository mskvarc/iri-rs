# Security Policy

## Supported Versions

Only the latest version gets security fixes. Fixes are not backported, so update to the latest version to get them.

## Reporting a Vulnerability

Do not report security issues through public issues, pull requests or discussions.

Report them privately through GitHub, using [Report a vulnerability](https://github.com/mskvarc/iri-rs/security/advisories/new).

The crate reads untrusted input. Memory unsafety is a vulnerability, and so is any text that makes a parse or an accessor panic, loop without end or allocate without bound. If `iri-rs` splits a text in a different way from RFC 3986 and RFC 3987, that is one too. Your program and the next one could then see different hosts. A difference from the URL Standard of browsers isn't, because `iri-rs` follows the RFCs. An `encode` function that doesn't escape a character it has to escape is a vulnerability as well.

Include the crate version, the enabled Cargo features, the target and any `RUSTFLAGS` (the SIMD kernels differ by CPU), a description of the issue and its impact, and steps or a minimal code sample that reproduce it.

Once a fix is published to crates.io, the advisory is made public and a [RustSec](https://rustsec.org) advisory is filed.
