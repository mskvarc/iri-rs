//! Runs a property on the fixed inputs and on the generators, or on a list, and gathers what fails into one report.
//!
//! Each generator runs 2,000 cases, or the number that `PROPTEST_CASES` sets. A generator stops at its first failing
//! case and shrinks it, and the report holds the minimal case it found. Every failing fixed input is counted, and the
//! report shows the first 40.

use core::{fmt::Debug, num::NonZero};
use std::{env, thread};

use proptest::{
    strategy::{Strategy, ValueTree},
    test_runner::{Config, TestCaseError, TestError, TestRunner},
};

use crate::{
    Mismatch,
    Shape,
    generate::{self, Setter},
    inputs,
};

/// The cases per generator when `PROPTEST_CASES` is not set.
pub const DEFAULT_CASES: u32 = 2_000;

/// The most failing fixed inputs that a report shows in full.
const SHOWN_FAILURES: usize = 40;

/// The configuration of every generator. It honours `PROPTEST_CASES` and runs [`DEFAULT_CASES`] without it. It keeps no
/// regression files, because the report prints the minimal case.
#[must_use]
pub fn config() -> Config {
    let mut config = Config {
        failure_persistence: None,
        ..Config::default()
    };
    if env::var_os("PROPTEST_CASES").is_none() {
        config.cases = DEFAULT_CASES;
    }
    config
}

/// The failures of one property, gathered over the fixed inputs and the generators.
struct Report {
    /// The name of the property.
    property: &'static str,
    /// How many fixed cases ran.
    fixed_cases: usize,
    /// The mismatches on fixed cases.
    fixed: Vec<Mismatch>,
    /// The minimal failure of each generator that failed.
    generated: Vec<String>,
    /// How many generators ran.
    generators: usize,
}

impl Report {
    /// An empty report of `property`.
    fn new(property: &'static str) -> Report {
        Report {
            property,
            fixed_cases: 0,
            fixed: Vec::new(),
            generated: Vec::new(),
            generators: 0,
        }
    }

    /// Runs `check` on one fixed case.
    fn fixed(&mut self, check: Result<(), Mismatch>) {
        self.fixed_cases += 1;
        if let Err(mismatch) = check {
            self.fixed.push(mismatch);
        }
    }

    /// Runs `check` on the cases of `strategy`, named `generator`, and keeps its minimal failure.
    fn generated<S: Strategy>(&mut self, generator: &str, strategy: &S, check: impl Fn(&S::Value) -> Result<(), Mismatch>)
    where
        S::Value: Debug,
    {
        self.generators += 1;
        let mut runner = TestRunner::new(config());
        let cases = runner.config().cases;
        let outcome = runner.run(strategy, |value| check(&value).map_err(|mismatch| TestCaseError::fail(mismatch.to_string())));
        match outcome {
            Ok(()) => {}
            Err(TestError::Fail(reason, value)) => self.generated.push(format!(
                "the {generator} generator failed within {cases} cases, and shrank to the value {value:?}\n{reason}"
            )),
            Err(TestError::Abort(reason)) => {
                self.generated.push(format!("the {generator} generator stopped within {cases} cases. {reason}"));
            }
        }
    }

    /// `Ok` when nothing failed, and otherwise the report as text.
    fn finish(self) -> Result<(), String> {
        if self.fixed.is_empty() && self.generated.is_empty() {
            return Ok(());
        }
        let mut text = format!(
            "{} fails on {} of {} fixed cases and {} of {} generators",
            self.property,
            self.fixed.len(),
            self.fixed_cases,
            self.generated.len(),
            self.generators
        );
        for mismatch in self.fixed.iter().take(SHOWN_FAILURES) {
            text.push_str("\n\n");
            text.push_str(&mismatch.to_string());
        }
        if self.fixed.len() > SHOWN_FAILURES {
            text.push_str("\n\n");
            text.push_str(&(self.fixed.len() - SHOWN_FAILURES).to_string());
            text.push_str(" more fixed cases fail");
        }
        for failure in self.generated {
            text.push_str("\n\n");
            text.push_str(&failure);
        }
        Err(text)
    }
}

/// Runs `check` of `property` on each fixed input, on the piece generator, on arbitrary strings and on identifiers of
/// arbitrary components.
///
/// # Errors
///
/// The report of every failing fixed input and of each generator's minimal failure.
pub fn single(property: &'static str, check: fn(&str) -> Result<(), Mismatch>) -> Result<(), String> {
    let mut report = Report::new(property);
    for input in inputs::fixed() {
        report.fixed(check(input));
    }
    report.generated("piece", &generate::identifier(), |input| check(input));
    report.generated("arbitrary string", &generate::arbitrary(), |input| check(input));
    report.generated("arbitrary component", &generate::arbitrary_identifier(Shape::Any), |input| check(input));
    report.finish()
}

/// Runs `check` of `property` on each ordered pair of fixed inputs and [`RESOLUTION_BASES`](inputs::RESOLUTION_BASES),
/// on pairs from the piece generator, and on pairs of identifiers of arbitrary components. With `Shape::Full`, both
/// generators give identifiers with a scheme. Arbitrary strings are left out, because no two of them parse.
///
/// # Errors
///
/// The report of every failing fixed pair and of each generator's minimal failure.
pub fn pairs(property: &'static str, shape: Shape, check: fn(&str, &str) -> Result<(), Mismatch>) -> Result<(), String> {
    let mut report = Report::new(property);
    let fixed = inputs::fixed_with_bases();
    for first in &fixed {
        for second in &fixed {
            report.fixed(check(first, second));
        }
    }
    report.generated("piece", &generate::identifier_pair(shape), |(first, second)| check(first, second));
    report.generated("arbitrary component", &generate::arbitrary_pair(shape), |(first, second)| check(first, second));
    report.finish()
}

/// Runs `check` of `property` on each fixed input with each setter and each value of [`Setter::values`], on setter
/// cases from the piece generator, on identifiers from the pieces with arbitrary values, and on identifiers of
/// arbitrary components with a value that the component may hold.
///
/// # Errors
///
/// The report of every failing fixed case and of each generator's minimal failure.
pub fn setters(property: &'static str, check: fn(&str, Setter, Option<&str>) -> Result<(), Mismatch>) -> Result<(), String> {
    let mut report = Report::new(property);
    for input in inputs::fixed() {
        for setter in Setter::ALL {
            for value in setter.values() {
                report.fixed(check(input, setter, value.as_deref()));
            }
        }
    }
    let run = |(input, setter, value): &(String, Setter, Option<String>)| check(input, *setter, value.as_deref());
    report.generated("piece", &generate::setter_case(), run);
    report.generated("arbitrary string", &generate::arbitrary_setter_case(), run);
    report.generated("arbitrary component", &generate::arbitrary_component_setter_case(), run);
    report.finish()
}

/// Runs `check` of `property` on each of `inputs`, spread over the threads that the machine runs at once.
///
/// # Errors
///
/// The report of every failing input.
///
/// # Panics
///
/// When `check` panics.
pub fn list<T: Sync>(property: &'static str, inputs: &[T], check: impl Fn(&T) -> Result<(), Mismatch> + Sync) -> Result<(), String> {
    let mut report = Report::new(property);
    report.fixed_cases = inputs.len();
    let share = inputs.len().div_ceil(thread::available_parallelism().map_or(1, NonZero::get)).max(1);
    let failures = |inputs: &[T]| inputs.iter().filter_map(|input| check(input).err()).collect::<Vec<Mismatch>>();
    thread::scope(|scope| {
        let workers: Vec<_> = inputs.chunks(share).map(|inputs| scope.spawn(|| failures(inputs))).collect();
        for worker in workers {
            report.fixed.extend(worker.join().unwrap());
        }
    });
    report.finish()
}

/// How many of 100 values that `strategy` gives `accept` holds for, from a fixed seed.
#[must_use]
pub fn accepted_share<S: Strategy>(strategy: &S, accept: impl Fn(&S::Value) -> bool) -> usize {
    let mut runner = TestRunner::deterministic();
    let mut accepted = || strategy.new_tree(&mut runner).is_ok_and(|tree| accept(&tree.current()));
    (0..100).filter(|_| accepted()).count()
}

#[cfg(test)]
mod tests {
    use std::env;

    use crate::{
        Mismatch,
        run::{DEFAULT_CASES, config, list},
    };

    /// The generators run the number of cases that `PROPTEST_CASES` sets, and [`DEFAULT_CASES`] without it.
    #[test]
    fn cases_follow_proptest_cases() {
        let expected = env::var("PROPTEST_CASES").ok().and_then(|cases| cases.parse().ok()).unwrap_or(DEFAULT_CASES);
        assert_eq!(config().cases, expected);
    }

    /// A list reports each of its failing inputs, whichever thread runs it.
    #[test]
    fn a_list_reports_every_failing_input() {
        let inputs: Vec<u32> = (0..1_000).collect();
        let check = |input: &u32| {
            if input % 100 == 99 {
                Err(Mismatch::versions("parity", format!("input {input}."), "a", "b"))
            } else {
                Ok(())
            }
        };
        let report = list("parity", &inputs, check).unwrap_err();
        assert!(report.starts_with("parity fails on 10 of 1000 fixed cases"), "{report}");
        assert!((0..10).all(|hundred| report.contains(&format!("input {}.", hundred * 100 + 99))), "{report}");
        assert_eq!(list("parity", &inputs[..99], check), Ok(()));
        assert_eq!(list("parity", &[], check), Ok(()));
    }
}
