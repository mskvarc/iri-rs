use core::{cmp::Ordering, hash::BuildHasher};
use std::collections::hash_map::RandomState;

use crate::{
    charset::Unicode,
    component::Scheme,
    error::{Component, Reason},
    form::Full,
    identifier::Identifier,
};

#[test]
fn scheme_compares_without_case() {
    let iri = Identifier::<&str, Unicode, Full>::parse("HTTP://a").unwrap();
    assert_eq!(iri.scheme(), Scheme::HTTP);
    assert_eq!(iri.scheme().as_str(), "HTTP");
    let hasher = RandomState::new();
    assert_eq!(hasher.hash_one(iri.scheme()), hasher.hash_one(Scheme::HTTP));
    assert_ne!(Scheme::HTTP, Scheme::HTTPS);
}

#[test]
fn scheme_parse_follows_the_rule() {
    assert_eq!(
        Scheme::parse("1x").map_err(|error| (error.reason(), error.offset())),
        Err((
            Reason::InvalidCharacter {
                character: '1',
                component: Component::Scheme
            },
            0
        ))
    );
    assert_eq!(
        Scheme::parse("").map_err(|error| (error.reason(), error.offset())),
        Err((Reason::EmptyScheme, 0))
    );
    assert_eq!(Scheme::parse("a+b-c.d").unwrap().as_str(), "a+b-c.d");
    assert_eq!(Scheme::parse("a/b").map_err(|error| error.offset()), Err(1));
    for (constant, text) in [
        (Scheme::HTTP, "http"),
        (Scheme::HTTPS, "https"),
        (Scheme::WS, "ws"),
        (Scheme::WSS, "wss"),
        (Scheme::FTP, "ftp"),
        (Scheme::URN, "urn"),
        (Scheme::FILE, "file"),
    ] {
        assert_eq!(constant.as_str(), text);
    }
}

#[test]
fn default_ports_are_those_of_the_five_schemes_in_any_case() {
    for (text, port) in [
        ("http", Some(80)),
        ("https", Some(443)),
        ("ws", Some(80)),
        ("wss", Some(443)),
        ("ftp", Some(21)),
        ("HTTPS", Some(443)),
        ("Ws", Some(80)),
        ("urn", None),
        ("file", None),
        ("ssh", None),
        ("httpx", None),
        ("htt", None),
    ] {
        assert_eq!(Scheme::parse(text).unwrap().default_port(), port, "{text}");
    }
    assert_eq!(Scheme::EMPTY.default_port(), None);
}

#[test]
fn schemes_order_without_case() {
    let scheme = |text| Scheme::parse(text).unwrap();
    assert_eq!(scheme("HTTP").cmp(&Scheme::HTTP), Ordering::Equal);
    assert!(scheme("FTP") < scheme("http") && scheme("a") < scheme("B") && scheme("http") < scheme("HTTPS"));
}
