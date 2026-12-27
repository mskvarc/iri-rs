//! The disagreements on acceptance between iri-rs 5 and oxiri 0.3.1, fluent-uri 0.4.1 and iri-string 0.7.16 that
//! [`rfc_crates`](crate::properties::rfc_crates) allows. Each entry names an input, the crates on each side, and the
//! clause of RFC 3986 or RFC 3987 that decides it. The check fails on any disagreement that no entry explains, and
//! `known_differences_hold` checks that each entry's input still shows its disagreement.
//!
//! The list is empty, because the four crates agree on every input it runs, the fixed ones included. A disagreement
//! that a later version of any crate brings fails it until it gets an entry here.

use crate::{Production, others::Crate};

/// One disagreement on acceptance, with the clause that decides it.
#[derive(Clone, Copy, Debug)]
pub struct KnownDifference {
    /// A short name of the disagreement.
    pub name: &'static str,
    /// An input on which the crates disagree.
    pub input: &'static str,
    /// The productions on which they disagree.
    pub productions: &'static [Production],
    /// The crates that accept the input.
    pub accepting: &'static [Crate],
    /// The crates that reject the input.
    pub rejecting: &'static [Crate],
    /// The clause of RFC 3986 or RFC 3987 that decides the disagreement, and the side it takes.
    pub clause: &'static str,
    /// Whether a disagreement on an input is this one.
    pub matches: fn(&str) -> bool,
}

impl KnownDifference {
    /// Whether this entry explains that `krate` accepts `input` as `production` when `accepted` holds, and rejects it
    /// otherwise, while iri-rs 5 does the opposite.
    #[must_use]
    pub fn explains(&self, input: &str, production: Production, krate: Crate, accepted: bool) -> bool {
        let (with, against) = if accepted {
            (self.accepting, self.rejecting)
        } else {
            (self.rejecting, self.accepting)
        };
        self.productions.contains(&production) && with.contains(&krate) && against.contains(&Crate::IriRs5) && (self.matches)(input)
    }
}

/// Every allowed disagreement.
pub const KNOWN_DIFFERENCES: &[KnownDifference] = &[];

/// The entry that explains that `krate` accepts `input` as `production` when `accepted` holds, while iri-rs 5 does the
/// opposite, if there is one.
#[must_use]
pub fn explain(input: &str, production: Production, krate: Crate, accepted: bool) -> Option<&'static KnownDifference> {
    KNOWN_DIFFERENCES
        .iter()
        .find(|difference| difference.explains(input, production, krate, accepted))
}
