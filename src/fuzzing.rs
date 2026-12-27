//! Not part of the API: the checks that the fuzz targets run on the private class-skip kernels, for the crate in
//! `fuzz/`. Only `--cfg iri_rs_fuzzing` compiles it.

use crate::scan::{
    class::{DIGIT, HEX, PATH, QUERY, REG_NAME, SCHEME, SEGMENT, USER_INFO},
    kernels::{
        assert_agree,
        runtime,
        scalar::{swar, table},
    },
};

/// Checks every kernel over the class `K` from `start` against the table.
fn check<const K: u8>(bytes: &[u8], start: usize) {
    let expected = table::<K>(bytes, start);
    assert_eq!(swar::<K>(bytes, start), expected, "SWAR from {start}");
    assert_eq!(runtime::<K>(bytes, start), expected, "the run-time kernel from {start}");
    assert_agree::<K>(bytes, start);
}

/// Checks that every class-skip kernel the host supports, SWAR, the run-time dispatch and each SIMD kernel, returns
/// what the table kernel returns over the class that `selector` picks, from every start in `bytes`, and that the kernel
/// onward keeps its contract there, in a run of a URI and of an IRI.
///
/// # Panics
///
/// When a kernel disagrees with the table.
pub fn kernels_agree(selector: u8, bytes: &[u8]) {
    for start in 0..=bytes.len() {
        match selector % 8 {
            0 => check::<SCHEME>(bytes, start),
            1 => check::<REG_NAME>(bytes, start),
            2 => check::<USER_INFO>(bytes, start),
            3 => check::<PATH>(bytes, start),
            4 => check::<QUERY>(bytes, start),
            5 => check::<SEGMENT>(bytes, start),
            6 => check::<HEX>(bytes, start),
            _ => check::<DIGIT>(bytes, start),
        }
    }
}
