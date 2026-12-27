//! Helpers of the unit tests.

pub(crate) mod corpus;
#[cfg(feature = "alloc")]
pub(crate) mod rfc3986;

use core::ops::Deref;

use proptest::prelude::ProptestConfig;

use crate::{
    charset::{Ascii, Charset, Unicode},
    error::Reason,
    form::{Form, Full, Reference, Relative},
    identifier::Identifier,
    parts::Parts,
    scan::class,
};

/// The scheme, authority, path, query and fragment of an identifier, as strings.
pub(crate) type Components<'a> = (Option<&'a str>, Option<&'a str>, &'a str, Option<&'a str>, Option<&'a str>);

/// The components of `identifier`.
pub(crate) fn components<S: Deref<Target = str>, C: Charset, F: Form>(identifier: &Identifier<S, C, F>) -> Components<'_> {
    of_parts(identifier.parts())
}

/// The components in `parts`.
fn of_parts<C: Charset, F: Form>(parts: Parts<'_, C, F>) -> Components<'_> {
    (
        F::scheme_into_option(parts.scheme).map(|scheme| scheme.as_str()),
        parts.authority.map(|authority| authority.as_str()),
        parts.path.as_str(),
        parts.query.map(|query| query.as_str()),
        parts.fragment.map(|fragment| fragment.as_str()),
    )
}

/// What parsing `text` as the production of `C` and `F` gives: its components, or the reason and offset of the
/// rejection. It also checks that `parse_const` and `parse_unchecked` agree with `parse`.
pub(crate) fn outcome<C: Charset, F: Form>(text: &str) -> Result<Components<'_>, (Reason, usize)> {
    let runtime = Identifier::<&str, C, F>::parse(text);
    let constant = Identifier::<&str, C, F>::parse_const(text);
    match (&runtime, &constant) {
        (Ok(runtime), Ok(constant)) => {
            assert_eq!(components(runtime), components(constant), "{text:?}: the scanner instances disagree");
            let unchecked = Identifier::<&str, C, F>::parse_unchecked(text);
            assert_eq!(components(runtime), components(&unchecked), "{text:?}: parse_unchecked disagrees");
        }
        (Err(runtime), Err(constant)) => {
            assert_eq!(runtime, constant, "{text:?}: the scanner instances disagree");
        }
        (runtime, constant) => panic!("{text:?}: runtime {runtime:?}, const {constant:?}"),
    }
    match runtime {
        Ok(identifier) => Ok(of_parts(identifier.into_parts())),
        Err(error) => Err((error.reason(), error.offset())),
    }
}

/// The outcomes of `text` as the six productions, in the order I, IR, RI, U, UR, RU.
pub(crate) type Outcomes<'a> = [Result<Components<'a>, (Reason, usize)>; 6];

/// The outcomes of `text` as the six productions.
pub(crate) fn outcomes(text: &str) -> Outcomes<'_> {
    [
        outcome::<Unicode, Full>(text),
        outcome::<Unicode, Reference>(text),
        outcome::<Unicode, Relative>(text),
        outcome::<Ascii, Full>(text),
        outcome::<Ascii, Reference>(text),
        outcome::<Ascii, Relative>(text),
    ]
}

/// The pieces the generator assembles identifiers from.
pub(crate) mod generator {
    use std::{string::String, vec::Vec};

    use proptest::{
        bool::ANY,
        collection,
        prelude::{Just, Strategy, prop_oneof},
        sample::select,
    };

    use crate::testing::corpus::{AUTHORITIES, FRAGMENTS, NOISE, QUERIES, SCHEMES, SEGMENTS};

    /// Identifiers assembled from the pieces, with one noise character inserted with probability 1/4.
    pub(crate) fn identifiers() -> impl Strategy<Value = String> {
        (
            select(SCHEMES),
            select(AUTHORITIES),
            collection::vec(select(SEGMENTS), 0..=5),
            ANY,
            select(QUERIES),
            select(FRAGMENTS),
            prop_oneof![3 => Just(None), 1 => (select(NOISE), 0..64usize).prop_map(Some)],
        )
            .prop_map(|(scheme, authority, segments, rooted, query, fragment, noise)| {
                let mut text = String::from(scheme);
                text.push_str(authority);
                let path: Vec<&str> = segments;
                if (rooted || !authority.is_empty()) && !path.is_empty() {
                    text.push('/');
                }
                text.push_str(&path.join("/"));
                text.push_str(query);
                text.push_str(fragment);
                if let Some((noise, at)) = noise {
                    let mut at = at % (text.len() + 1);
                    while !text.is_char_boundary(at) {
                        at -= 1;
                    }
                    text.insert_str(at, noise);
                }
                text
            })
    }
}

/// `cases` under a normal run, and a handful under Miri, which runs each case thousands of times slower.
pub(crate) const fn scaled(cases: u32) -> u32 {
    if cfg!(miri) { if cases < 4 { cases } else { 4 } } else { cases }
}

/// The proptest configuration of `cases` cases, scaled for Miri, where failures are not written to disk either.
pub(crate) fn config(cases: u32) -> ProptestConfig {
    let mut config = ProptestConfig::with_cases(scaled(cases));
    if cfg!(miri) {
        config.failure_persistence = None;
    }
    config
}

/// Every class with a byte it holds, to fill the input with.
pub(crate) const CLASSES: [(u8, u8); 8] = [
    (class::SCHEME, b'a'),
    (class::REG_NAME, b'a'),
    (class::USER_INFO, b':'),
    (class::PATH, b'/'),
    (class::QUERY, b'?'),
    (class::SEGMENT, b'@'),
    (class::HEX, b'f'),
    (class::DIGIT, b'7'),
];

/// Calls `check` with every class, every length from 0 to 64, every stop byte and every stop position, the input filled
/// with a byte of the class elsewhere. Under Miri it takes lengths up to 20 and every 17th stop byte.
pub(crate) fn every_combination(mut check: impl FnMut(u8, &[u8])) {
    let (longest, step) = if cfg!(miri) { (20, 17) } else { (64, 1) };
    for (class, filler) in CLASSES {
        for len in 0..=longest {
            let mut bytes = std::vec![filler; len];
            check(class, &bytes);
            for position in 0..len {
                for stop in (0..=255u8).step_by(step) {
                    bytes[position] = stop;
                    check(class, &bytes);
                }
                bytes[position] = filler;
            }
        }
    }
}
