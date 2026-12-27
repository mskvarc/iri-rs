//! The fuzz target of [`iri_rs_fuzz::normalize_any`], which documents its checks.
#![no_main]

libfuzzer_sys::fuzz_target!(|data: &[u8]| iri_rs_fuzz::normalize_any(data));
