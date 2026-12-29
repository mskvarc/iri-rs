//! How do I pass a URI to a crate that wants a `url::Url` or an `http::Uri`?
//!
//! Convert it with `try_from`. The features `url2` and `http1` add the conversions, in both directions.
//!
//! Keep your own URI if you still need it as it was. `url` normalises the text while it parses, and `http` drops the
//! fragment. So a signature over the original text, or a comparison with it, can fail after a conversion and back.
//!
//! The way back can fail as well. Browsers accept some characters that the RFC doesn't allow, and so do both crates.

use iri_rs::{Uri, UriRef};
use std::error::Error;
use url::Url;

fn main() -> Result<(), Box<dyn Error>> {
    let uri = Uri::parse("HTTPS://Example.org:443/docs/../a?q=1#top")?;

    let url = Url::try_from(&uri)?;
    assert_eq!(url.as_str(), "https://example.org/a?q=1#top");
    assert_ne!(Uri::<&str>::try_from(&url)?, uri);

    let request = http::Uri::try_from(&uri)?;
    assert_eq!(request.to_string(), "https://Example.org:443/docs/../a?q=1");
    println!("{url}\n{request}");

    // A `Url` can hold a `|`, which isn't allowed in a URI without an escape.
    let error = Uri::<&str>::try_from(&Url::parse("https://example.org/a|b")?).err().ok_or("no error")?;
    assert_eq!(error.to_string(), "'|' is not allowed in the path at byte 21");

    // An `http::Uri` can't hold a scheme without a host, or a relative path.
    assert!(http::Uri::try_from(&UriRef::parse("mailto:me@example.org")?).is_err());
    assert!(http::Uri::try_from(&UriRef::parse("../a")?).is_err());

    // Most servers get only the path and the query. That is a relative reference.
    let target: http::Uri = "/a?q=1".parse()?;
    assert_eq!(UriRef::try_from(&target)?.resolve_against(&uri), "HTTPS://Example.org:443/a?q=1");
    Ok(())
}
