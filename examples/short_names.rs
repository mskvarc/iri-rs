//! How do I expand short names such as `ex:start`?
//!
//! Many formats let you write a prefix in place of a long address. Put the address and the name together with `concat`.
//! It checks the result, and most of the time it only has to read the name for that.
//!
//! Resolving looks similar but does something else. It treats the name as a link, so the last part of the address is
//! lost if it doesn't end in a `/`. A `..` or a `//` in the name also changes where it leads.

use iri_rs::{Iri, IriRef, iri};
use std::{collections::HashMap, error::Error};

/// The complete IRI of `short`, or an error if the prefix isn't known or the result isn't an IRI.
fn expand(prefixes: &HashMap<&str, Iri<&str>>, short: &str) -> Result<Iri, Box<dyn Error>> {
    let (prefix, name) = short.split_once(':').ok_or("no prefix")?;
    let address = prefixes.get(prefix).ok_or("unknown prefix")?;
    Ok(address.concat(name)?)
}

fn main() -> Result<(), Box<dyn Error>> {
    let prefixes = HashMap::from([
        ("ex", iri!("https://example.org/terms#")),
        ("book", iri!("urn:isbn:")),
        ("site", iri!("https://example.org")),
    ]);
    assert_eq!(expand(&prefixes, "ex:start")?, "https://example.org/terms#start");
    assert_eq!(expand(&prefixes, "book:0451450523")?, "urn:isbn:0451450523");

    let error = expand(&prefixes, "ex:a b").err().ok_or("no error")?;
    assert_eq!(error.to_string(), "invalid IRI: ' ' is not allowed in the fragment at byte 27");

    // `accepts_suffix` only checks the name and allocates nothing.
    let terms = iri!("https://example.org/terms#");
    assert!(terms.accepts_suffix("start") && !terms.accepts_suffix("a#b"));

    // As a link, the name replaces the last part of the address.
    assert_eq!(IriRef::parse("start")?.resolve_against(&terms), "https://example.org/start");

    // An address that ends with its host is a trap, because the name can then become part of the host. If names come
    // from outside, end the address with a `/` or a `#`.
    let elsewhere = expand(&prefixes, "site:.evil.example/")?;
    let host = elsewhere.authority().ok_or("no host")?.host();
    assert_eq!(host, "example.org.evil.example");
    println!("{elsewhere}");
    Ok(())
}
