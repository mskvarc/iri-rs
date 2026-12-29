//! How do I read URLs from JSON without copying each one?
//!
//! A field of the type `Iri` owns its text, so reading it copies the text. `Iri<Cow<str>>` with `#[serde(borrow)]`
//! borrows the text from the JSON, and copies it only if the JSON has an escape in it, such as `\/` for a `/`. This
//! works with `from_str` and `from_slice`. `from_reader` always copies.
//!
//! Don't use `Iri<&str>` for JSON that others write. It can't copy, so reading fails as soon as there is an escape, and
//! some programs escape every `/`.

use iri_rs::{Iri, IriRef, normalize::Normalized};
use serde::Deserialize;
use std::{borrow::Cow, error::Error};

/// A bookmark.
#[derive(Deserialize)]
struct Bookmark<'a> {
    /// The address, borrowed from the JSON if it can be.
    #[serde(borrow)]
    url: Iri<Cow<'a, str>>,
    /// The picture, which may be relative to the address.
    #[serde(borrow)]
    icon: IriRef<Cow<'a, str>>,
}

/// An address that can't own its text.
#[derive(Deserialize)]
struct Borrowed<'a> {
    /// The address, always borrowed from the JSON.
    #[serde(borrow)]
    url: Iri<&'a str>,
}

/// An address in its normal form.
#[derive(Deserialize)]
struct Visited {
    /// The address, which is normalised while it is read.
    url: Normalized<Iri>,
}

fn main() -> Result<(), Box<dyn Error>> {
    let bookmark: Bookmark = serde_json::from_str(r#"{"url": "https://example.org/a/", "icon": "../icon.png"}"#)?;
    assert_eq!(bookmark.icon.resolve_against(&bookmark.url), "https://example.org/icon.png");
    assert!(matches!(bookmark.url.into_inner(), Cow::Borrowed(_)));

    let escaped = r#"{"url": "https:\/\/example.org\/a", "icon": ""}"#;
    let bookmark: Bookmark = serde_json::from_str(escaped)?;
    assert_eq!(bookmark.url, "https://example.org/a");
    assert!(serde_json::from_str::<Borrowed>(escaped).is_err());

    let borrowed: Borrowed = serde_json::from_str(r#"{"url": "https://example.org/a"}"#)?;
    println!("{}", borrowed.url);

    let visited: Visited = serde_json::from_str(r#"{"url": "HTTPS://Example.org/%7Euser"}"#)?;
    assert_eq!(visited.url.as_str(), "https://example.org/~user");

    // The text is checked while it is read, and the error says what is wrong.
    let error = serde_json::from_str::<Visited>(r#"{"url": "example.org/a"}"#).err().ok_or("no error")?;
    assert!(error.to_string().starts_with("invalid IRI: no scheme at byte 0"));
    Ok(())
}
