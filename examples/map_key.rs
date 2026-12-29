//! How do I find a URL in a map when it can be written in different ways?
//!
//! `HTTP://Example.org/%7Euser` and `http://example.org/~user` are the same address, but `==` compares the text, so a
//! map with the URLs as they are gets two entries. Use a `Normalized` as the key. Two of them are equal exactly when
//! the normal forms are the same, and you can't put a URL that isn't normalised into such a map by mistake.
//!
//! For web addresses, pick `SchemeBased`. `SyntaxBased` knows nothing about HTTP, so it keeps `http://example.org` and
//! `http://example.org:80/` apart.
//!
//! If the URLs can have characters beyond ASCII, call `to_uri_with_idna_host()` first, which needs the `idna` feature.
//! The key is then a `Normalized<Uri, SchemeBased>`. Otherwise `é` and `%C3%A9` give two keys.

use iri_rs::{
    Iri,
    error::SyntaxError,
    normalize::{Normalized, SchemeBased},
};
use std::collections::{HashMap, HashSet};

/// The key of a web address, which is the same for each spelling of it.
type Key = Normalized<Iri, SchemeBased>;

/// The key of `text`.
fn key(text: &str) -> Result<Key, SyntaxError> {
    Ok(Iri::parse(text)?.normalized_for_scheme().into_owned())
}

fn main() -> Result<(), SyntaxError> {
    let visited = [
        "http://example.org/",
        "http://example.org",
        "HTTP://EXAMPLE.org:80/",
        "http://example.org/~user",
        "http://example.org/docs/../%7Euser",
        "http://example.org/~User",
    ];

    let mut visits: HashMap<Key, u32> = HashMap::new();
    for url in visited {
        *visits.entry(key(url)?).or_default() += 1;
    }
    assert_eq!(visits.len(), 3);
    assert_eq!(visits.get(&key("http://Example.org/%7euser")?), Some(&2));

    // Compared by their text, all six are different.
    let as_written: HashSet<Iri<&str>> = visited.into_iter().map(Iri::parse).collect::<Result<_, _>>()?;
    assert_eq!(as_written.len(), 6);

    // The normal form of the syntax alone leaves the port and the empty path as they are.
    let by_syntax: HashSet<Normalized<Iri>> = visited
        .into_iter()
        .map(|url| Ok(Iri::parse(url)?.normalized().into_owned()))
        .collect::<Result<_, SyntaxError>>()?;
    assert_eq!(by_syntax.len(), 5);

    for (url, count) in &visits {
        println!("{count} {}", url.as_str());
    }
    Ok(())
}
