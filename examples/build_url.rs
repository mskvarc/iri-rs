//! How do I build a URL from text that a user typed?
//!
//! Encode each piece on its own, and join the pieces afterwards. If you join them first, no encoder can tell a `/` or a
//! `&` that the user typed from one of yours.
//!
//! Encoding doesn't help against `.` and `..`, because an escaped dot means the same as a dot. Servers read them as
//! "this folder" and "the folder above", so refuse them. Refuse an empty name too, because some servers drop it.
//!
//! Some servers also decode `%2F` before they split the path. For them `../x` leads to the folder above, also when it
//! is encoded. If your names don't need a `/`, refuse it as well.

use iri_rs::{
    Parts,
    Uri,
    charset::Ascii,
    component::{Authority, Path, Query, Scheme, Segment},
};
use std::error::Error;

/// `text` as one segment of a path, or `None` if it is empty, `.` or `..`.
fn segment(text: &str) -> Option<String> {
    (!matches!(text, "" | "." | "..")).then(|| Segment::<Ascii>::encode(text).into_owned())
}

/// `text` as a value in a query string. `Query::encode` keeps the characters that separate the values, because it is
/// for a whole query. In most queries a `+` stands for a space, so it has to be escaped too.
fn value(text: &str) -> String {
    Query::<Ascii>::encode(text).replace('&', "%26").replace('=', "%3D").replace('+', "%2B")
}

/// The address of a file, with a search in it.
fn file_url(folder: &str, name: &str, search: &str) -> Result<Uri, Box<dyn Error>> {
    let folder = segment(folder).ok_or("not a folder")?;
    let name = segment(name).ok_or("not a file")?;
    let path = format!("/files/{folder}/{name}");
    let query = format!("q={}", value(search));
    Ok(Uri::compose(Parts {
        scheme: Scheme::HTTPS,
        authority: Some(Authority::parse("example.org")?),
        path: Path::parse(&path)?,
        query: Some(Query::parse(&query)?),
        fragment: None,
    }))
}

fn main() -> Result<(), Box<dyn Error>> {
    let url = file_url("Q3/Q4", "50% off?.pdf", "R&D = 1+1")?;
    assert_eq!(url, "https://example.org/files/Q3%2FQ4/50%25%20off%3F.pdf?q=R%26D%20%3D%201%2B1");
    println!("{url}");
    assert!(file_url("..", "passwords", "").is_err());
    assert!(file_url("", "passwords", "").is_err());

    // To read a name again, split the path first and decode each segment afterwards.
    let name = url.path().segments().next_back().ok_or("no name")?;
    assert_eq!(name.decode().into_utf8()?, "50% off?.pdf");

    // Encoded as a whole, the path has a folder too many.
    let wrong = Path::<Ascii>::encode("/files/Q3/Q4/50% off?.pdf");
    assert_eq!(Path::<Ascii>::parse(&wrong)?.segments().count(), 4);
    Ok(())
}
