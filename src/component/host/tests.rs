use core::net::{Ipv4Addr, Ipv6Addr};

use crate::{
    charset::Unicode,
    component::{Host, HostKind, IpvFuture, RegName},
    error::{Component, Reason},
};

/// The kind of the host `text`.
fn kind(text: &str) -> HostKind<'_, Unicode> {
    Host::<Unicode>::parse(text).unwrap().kind()
}

#[test]
fn host_kind_follows_first_match_wins() {
    assert_eq!(kind("[::1]"), HostKind::Ipv6(Ipv6Addr::LOCALHOST));
    assert_eq!(kind("[::A]"), HostKind::Ipv6(Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 0xA)));
    assert_eq!(Host::<Unicode>::parse("[::A]").unwrap().as_str(), "[::A]");
    assert_eq!(kind("[::ffff:1.2.3.4]"), HostKind::Ipv6(Ipv4Addr::new(1, 2, 3, 4).to_ipv6_mapped()));
    let future = IpvFuture::parse("v7.x:y").unwrap();
    assert_eq!(kind("[v7.x:y]"), HostKind::IpvFuture(future));
    assert_eq!((future.version(), future.address()), ("7", "x:y"));
    assert_eq!(kind("1.2.3.4"), HostKind::Ipv4(Ipv4Addr::new(1, 2, 3, 4)));
    assert_eq!(kind("255.255.255.255"), HostKind::Ipv4(Ipv4Addr::BROADCAST));
    for text in ["1.2.3.04", "256.1.1.1", "1.2.3", "1.2.3.4.", "", "b\u{fc}cher.example", "%61"] {
        assert_eq!(kind(text), HostKind::RegName(RegName::parse(text).unwrap()), "{text:?}");
    }
}

#[test]
fn host_parse_validates_the_whole_text() {
    let error = |text: &str| Host::<Unicode>::parse(text).map(|_| ()).map_err(|error| (error.reason(), error.offset()));
    assert_eq!(
        error("[::1]:80"),
        Err((
            Reason::InvalidCharacter {
                character: ':',
                component: Component::Host
            },
            5
        ))
    );
    assert_eq!(error("[::1"), Err((Reason::UnclosedIpLiteral, 0)));
    assert_eq!(error("[::g]"), Err((Reason::InvalidIpv6Address, 0)));
    assert_eq!(error("[v.x]"), Err((Reason::InvalidIpvFuture, 0)));
    assert_eq!(
        error("a:b"),
        Err((
            Reason::InvalidCharacter {
                character: ':',
                component: Component::Host
            },
            1
        ))
    );
    assert_eq!(
        RegName::<Unicode>::parse("a:b").map_err(|error| (error.reason(), error.offset())),
        Err((
            Reason::InvalidCharacter {
                character: ':',
                component: Component::Host
            },
            1
        ))
    );
    assert!(IpvFuture::parse("v1.x").is_ok() && IpvFuture::parse("x").is_err());
}
