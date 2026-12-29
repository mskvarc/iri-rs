//! How do I turn the links of a page into complete URLs?
//!
//! Resolve each link against the address of the page, or against the one in its `<base>` element if it has one. Joining
//! the two texts doesn't work, because `map.png`, `/map.png`, `?page=2` and `//example.com/` each start from a
//! different place.
//!
//! The last part of a base counts as a file, and a link replaces it. So `map.png` on the page `/guide` leads to
//! `/map.png`, and only on `/guide/` does it lead to `/guide/map.png`. Don't add or remove a `/` at the end of the
//! address.

use iri_rs::{Iri, IriRef, error::SyntaxError, resolve::Base};

fn main() -> Result<(), SyntaxError> {
    // `Base` prepares the address once, for all links of the page.
    let page = Base::new(Iri::parse("https://example.org/guide/start?lang=en#top")?);
    let links = [
        ("map.png", "https://example.org/guide/map.png"),
        ("../map.png", "https://example.org/map.png"),
        ("/map.png", "https://example.org/map.png"),
        ("?lang=sl", "https://example.org/guide/start?lang=sl"),
        ("#end", "https://example.org/guide/start?lang=en#end"),
        ("//example.com/", "https://example.com/"),
        ("mailto:me@example.org", "mailto:me@example.org"),
    ];

    // Each result is written into the same buffer, so the loop allocates only while the buffer grows.
    let mut buffer = String::new();
    for (link, expected) in links {
        let url = page.resolve_into(&IriRef::parse(link)?, buffer);
        assert_eq!(url, expected);
        println!("{link} leads to {url}");
        buffer = url.into_inner();
    }

    // With and without a `/` at the end, the same link leads to two different places.
    let link = IriRef::parse("map.png")?;
    let folder = Iri::parse("https://example.org/guide/")?;
    let file = Iri::parse("https://example.org/guide")?;
    assert_eq!(link.resolve_against(&folder), "https://example.org/guide/map.png");
    assert_eq!(link.resolve_against(&file), "https://example.org/map.png");

    // Browsers accept a space in a link and escape it. By the RFC, it is an error.
    assert!(IriRef::parse("city map.png").is_err());
    Ok(())
}
