//! The checks behind the fuzz targets of iri-rs. Each target in `fuzz_targets/` hands its input to one public function
//! here, which fails an assertion when iri-rs breaks a property that function names.
//!
//! The crate turns on the features `idna` and `urn2` of iri-rs, so the mappings, `urn()`, resolution, relativisation,
//! normalisation, `compose` and the setters are all reachable. Each check runs on the IRI productions of RFC 3987 and
//! on the URI productions of RFC 3986, because the two charsets take different paths through the scanner.

mod calls;
mod kernels;
mod operations;
mod parse;

pub use crate::{
    kernels::kernels_any,
    operations::{compose_any, normalize_any, resolve_any},
    parse::parse_any,
};
