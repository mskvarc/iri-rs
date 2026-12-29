//! How do I show an address to people, and still send it to a server?
//!
//! Servers want `https://xn--bcher-kva.example/caf%C3%A9`, and people want to read `https://bücher.example/café`. An
//! `Iri` can hold both, so keep the readable one and convert it when you send it.
//!
//! Never decide anything by the text you show. Some letters look the same in two alphabets, and then the address of
//! somebody else looks like one that people trust. Compare the form for servers.

use iri_rs::{Iri, Uri, error::SyntaxError};

fn main() -> Result<(), SyntaxError> {
    // Someone typed this address.
    let typed = Iri::parse("https://bücher.example/café?q=für")?;
    let sent = typed.to_uri_with_idna_host();
    assert_eq!(sent, "https://xn--bcher-kva.example/caf%C3%A9?q=f%C3%BCr");

    // This is how a server sends it back.
    let received = Uri::parse("https://xn--bcher-kva.example/caf%C3%A9?q=f%C3%BCr")?;
    let shown = received.to_iri_with_idna_host();
    assert_eq!(shown, typed);
    println!("{shown}");

    // `to_uri()` escapes the host like the rest. That is right if the scheme doesn't use domain names.
    assert_eq!(typed.to_uri(), "https://b%C3%BCcher.example/caf%C3%A9?q=f%C3%BCr");

    // Escapes that aren't UTF-8 stay, and so does an escaped `/`, because it isn't the same as a `/`.
    let old = Uri::parse("https://example.org/caf%E9/a%2Fb")?;
    assert_eq!(old.to_iri_with_idna_host(), old);

    // The first letter of this name is Cyrillic. It only looks like `apple.com`.
    let lookalike = Uri::parse("https://xn--pple-43d.com/")?;
    let shown = lookalike.to_iri_with_idna_host();
    assert_eq!(shown, "https://\u{430}pple.com/");
    assert_ne!(shown, "https://apple.com/");
    Ok(())
}
