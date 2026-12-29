//! How do I check that a link stays on my site?
//!
//! A login page often sends people back to the address in a parameter. If anyone can choose that address, they can send
//! your visitors to a site that looks like yours. Resolve the link first, and then compare the scheme, the host and the
//! port of the result. Browsers call that the origin, and `www.example.org` has a different one from `example.org`.
//!
//! Don't look at the beginning of the text. `https://example.org@evil.example/` starts with your address, and
//! `//evil.example/` starts with a `/`. Both lead to another host.

use iri_rs::{Uri, UriRef, uri};

/// The page that decides where to go next.
const LOGIN: Uri<&str> = uri!("https://example.org/account/login");

/// The complete address of `link`, if it is on the same site as [`LOGIN`]. It is a `Uri`, so it is safe in a `Location`
/// header.
///
/// Send people to this address, because the check is about the complete one. Don't send the link, and don't send only
/// the path. `/..//evil.example/` stays on the site, but its path is `//evil.example/`, which browsers read as another
/// host.
///
/// The authority is the host and the port, and also a user name if there is one. So a link with a user name is refused.
/// So is a link with characters beyond ASCII, such as `/café`, because a `UriRef` can't hold them.
fn on_this_site(link: &str) -> Option<Uri> {
    let target = UriRef::parse(link).ok()?.resolve_against(&LOGIN);
    let same = {
        let (there, here) = (target.normalized_for_scheme(), LOGIN.normalized_for_scheme());
        there.scheme() == here.scheme() && there.authority() == here.authority()
    };
    same.then_some(target)
}

fn main() {
    for (link, expected) in [
        ("../orders?page=2", "https://example.org/orders?page=2"),
        ("/orders", "https://example.org/orders"),
        ("https://EXAMPLE.org:443/orders", "https://EXAMPLE.org:443/orders"),
        ("/..//evil.example/", "https://example.org//evil.example/"),
    ] {
        assert!(on_this_site(link).is_some_and(|url| url == expected));
        println!("{link} stays");
    }

    for link in [
        "//evil.example/",
        "https://example.org.evil.example/",
        "https://example.org@evil.example/",
        "http://example.org/",
        "javascript:alert(1)",
        // Browsers read these as `//evil.example/`. The RFC doesn't allow the `\` or the space, so they don't parse.
        "/\\evil.example/",
        " //evil.example/",
    ] {
        assert!(on_this_site(link).is_none());
        println!("{link} leaves");
    }
}
