use proptest::prelude::{any, prop};

use crate::{
    scan::{
        class::{DIGIT, HEX, PATH, QUERY, REG_NAME, SCHEME, SEGMENT, USER_INFO},
        kernels::{
            Ends,
            assert_agree,
            assert_whole_agrees,
            runtime,
            scalar::{swar, table},
        },
    },
    testing::{
        corpus::{CORPUS, FULL_INPUTS},
        every_combination,
    },
};

/// The accessors slice at the ends that a scan gives, so none may reach the bit that says there are none.
#[test]
fn no_end_of_the_longest_text_reaches_the_open_bit() {
    assert_eq!(Ends::LONGEST, 0x7FFF_FFFF);
    assert_eq!(Ends::OPEN, 1 << 63);
}

/// Every kernel over the class `K` from `start` of `bytes`, SWAR, the dispatched one and each of the target's own,
/// which must all agree with the table, and the kernels onward, which must keep their contract.
fn check<const K: u8>(bytes: &[u8], start: usize) {
    assert_agree::<K>(bytes, start);
    let expected = table::<K>(bytes, start);
    assert_eq!(swar::<K>(bytes, start), expected, "SWAR on {bytes:?} from {start} over {K:#x}");
    assert_eq!(
        runtime::<K>(bytes, start),
        expected,
        "the run-time kernel on {bytes:?} from {start} over {K:#x}"
    );
}

/// [`check`] for every class.
fn check_every_class(bytes: &[u8], start: usize) {
    check::<SCHEME>(bytes, start);
    check::<REG_NAME>(bytes, start);
    check::<USER_INFO>(bytes, start);
    check::<PATH>(bytes, start);
    check::<QUERY>(bytes, start);
    check::<SEGMENT>(bytes, start);
    check::<HEX>(bytes, start);
    check::<DIGIT>(bytes, start);
}

#[test]
fn kernels_agree_with_the_table() {
    every_combination(|class, bytes| match class {
        SCHEME => check::<SCHEME>(bytes, 0),
        REG_NAME => check::<REG_NAME>(bytes, 0),
        USER_INFO => check::<USER_INFO>(bytes, 0),
        PATH => check::<PATH>(bytes, 0),
        QUERY => check::<QUERY>(bytes, 0),
        SEGMENT => check::<SEGMENT>(bytes, 0),
        HEX => check::<HEX>(bytes, 0),
        _ => check::<DIGIT>(bytes, 0),
    });
}

/// The whole-text scan answers for the inputs that every test shares as the scanner does, on each target.
#[test]
fn the_whole_text_scan_agrees_on_the_corpus() {
    for text in CORPUS.iter().chain(FULL_INPUTS) {
        assert_whole_agrees(text);
    }
}

/// Writes proptests of 50,000 cases each, 200,000 in all, so that they run in parallel. Each case checks every class,
/// because generating the bytes costs more than checking them. Under Miri each runs one case.
macro_rules! on_random_bytes {
    ($($name:ident),* $(,)?) => {
        proptest::proptest! {
            #![proptest_config(crate::testing::config(if cfg!(miri) { 1 } else { 50_000 }))]

            $(
                #[test]
                fn $name(bytes in prop::collection::vec(any::<u8>(), 0..2048), start in 0usize..2048) {
                    check_every_class(&bytes, start.min(bytes.len()));
                }
            )*
        }
    };
}

on_random_bytes!(
    kernels_agree_on_random_bytes_1,
    kernels_agree_on_random_bytes_2,
    kernels_agree_on_random_bytes_3,
    kernels_agree_on_random_bytes_4,
);
