<!-- Do not open a pull request for a security vulnerability. Report it privately, as SECURITY.md describes. -->

## Summary

<!-- What the change does and why. For the behaviour of an identifier, cite the RFC section that requires it. Link the issue it resolves, for example "Closes #12". A new public item, a new dependency or a breaking change needs an agreed issue first. -->

## Checklist

- [ ] The commit messages follow Conventional Commits, in lowercase, with `!` on a breaking change.
- [ ] Every check in CONTRIBUTING.md passes with no warnings.
- [ ] New behaviour has tests, and an intended difference from iri-rs 4.1.1 has a predicate in `tests/conformance/changes.rs`.
- [ ] A change to the public API updates every caller, test, doc example and the README in this pull request.
- [ ] `iri-rs` still builds without `std`, and without `alloc`.
- [ ] A change meant to make something faster shows the benchmark before and after it.
