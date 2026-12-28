//! The properties on real-world identifiers, which `tests/corpus/fetch-urls.sh` downloads. The tests are ignored,
//! because the lists are not in the repository. `tests/corpus/sources.md` says what each list is.

use std::fs;

use crate::{
    Mismatch,
    others::{self, Crate},
    properties,
    run,
};

/// A property of one identifier.
type Check = fn(&str) -> Result<(), Mismatch>;

/// The properties of one identifier, with their names. Resolution is left out, because it is compared on pairs that
/// belong together.
const PROPERTIES: [(&str, Check); 5] = [
    (properties::ACCEPTANCE, properties::acceptance),
    (properties::COMPONENTS, properties::components),
    (properties::NORMAL_FORMS, properties::normal_forms),
    (properties::MAPPING, properties::mapping),
    (properties::RFC_CRATES, properties::rfc_crates),
];

/// The content of the list `name`, without a byte order mark.
fn read(name: &str) -> String {
    let path = format!("{}/tests/corpus/urls/{name}", env!("CARGO_MANIFEST_DIR"));
    let text = fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}; run tests/corpus/fetch-urls.sh"));
    match text.strip_prefix('\u{FEFF}') {
        Some(rest) => rest.to_owned(),
        None => text,
    }
}

/// Runs each of [`PROPERTIES`] on `inputs`, which are more than `least`.
fn assert_properties(inputs: &[&str], least: usize) {
    assert!(inputs.len() > least, "{} inputs", inputs.len());
    for (property, check) in PROPERTIES {
        if let Err(report) = run::list(property, inputs, |input| check(input)) {
            panic!("{report}");
        }
    }
}

#[test]
#[ignore = "needs the lists of tests/corpus/fetch-urls.sh"]
fn real_urls_hold_every_property() {
    let lists = ["top100.txt", "wikipedia_100k.txt", "linux_files.txt", "kasztp.txt"].map(read);
    assert_properties(&lists.iter().flat_map(|list| list.lines()).collect::<Vec<_>>(), 400_000);
}

#[test]
#[ignore = "needs the lists of tests/corpus/fetch-urls.sh"]
fn real_iris_hold_every_property() {
    assert_properties(&read("jawiki.txt").lines().collect::<Vec<_>>(), 2_000_000);
}

/// The references of real pages resolve against the page as they do in the other crates, and what they resolve to
/// relativises as 4.1.1 does.
#[test]
#[ignore = "needs the lists of tests/corpus/fetch-urls.sh"]
fn real_references_resolve_and_relativise() {
    let list = read("relative_urls_cc_10k.csv");
    let pairs: Vec<(&str, &str)> = list.lines().skip(1).map(|line| line.split_once(',').unwrap()).collect();
    assert_properties(&pairs.iter().flat_map(|&(base, reference)| [base, reference]).collect::<Vec<_>>(), 19_000);
    if let Err(report) = run::list(properties::RFC_RESOLUTION, &pairs, |(base, reference)| {
        properties::rfc_resolution(base, reference)
    }) {
        panic!("{report}");
    }
    let relativises = |&(base, reference): &(&str, &str)| {
        let target = others::resolve(Crate::IriRs5, reference, base).unwrap();
        properties::relativization(base, &target)
    };
    if let Err(report) = run::list(properties::RELATIVIZATION, &pairs, relativises) {
        panic!("{report}");
    }
}
