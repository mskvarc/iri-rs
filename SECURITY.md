# Security Policy

## Reporting a Vulnerability

Do not report security issues through public issues, pull requests or discussions.

Report them privately through GitHub, using [Report a vulnerability](https://github.com/mskvarc/iri-rs/security/advisories/new).

The crate parses untrusted input, so this covers memory unsafety, any text up to 4 GiB that makes a parse or an accessor panic, loop without end or allocate without bound, and any text that iri-rs splits into other components than RFC 3986 and RFC 3987 do.

Include the crate version, the enabled Cargo features, the target and any `RUSTFLAGS` (the SIMD kernels differ by CPU), a description of the issue and its impact, and steps or a minimal code sample that reproduce it.

Once a fix is published to crates.io, the advisory is made public and a [RustSec](https://rustsec.org) advisory is filed.
