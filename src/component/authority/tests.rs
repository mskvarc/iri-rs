use crate::{
    charset::Unicode,
    component::{Authority, HostKind, UserInfo},
    error::{Component, PortError, Reason},
    form::Full,
    identifier::Identifier,
};

/// The authority of the full IRI `text`.
fn authority(text: &str) -> Authority<'_, Unicode> {
    Identifier::<&str, Unicode, Full>::parse(text).unwrap().into_parts().authority.unwrap()
}

#[test]
fn authority_splits_user_info_host_and_port() {
    let full = authority("http://user:pw@Example.COM:8042/");
    assert_eq!(full.user_info().map(|user_info| user_info.as_str()), Some("user:pw"));
    assert_eq!(full.host().as_str(), "Example.COM");
    assert!(matches!(full.host().kind(), HostKind::RegName(name) if name.as_str() == "Example.COM"));
    assert_eq!(full.port().map(u16::try_from), Some(Ok(8042)));

    let empty = authority("file:///x");
    assert_eq!((empty.as_str(), empty.user_info(), empty.host().as_str(), empty.port()), ("", None, "", None));

    assert_eq!(authority("http://a:").port().map(u16::try_from), Some(Err(PortError::Empty)));
    assert_eq!(authority("http://h:65536").port().map(u16::try_from), Some(Err(PortError::OutOfRange)));
    assert_eq!(authority("http://h:0080").port().map(u16::try_from), Some(Ok(80)));

    let empty_user = authority("http://@h");
    assert_eq!(
        (empty_user.user_info().map(|user_info| user_info.as_str()), empty_user.host().as_str()),
        (Some(""), "h")
    );

    let literal = authority("http://u@[::1]:80/");
    assert_eq!((literal.host().as_str(), literal.port().map(|port| port.as_str())), ("[::1]", Some("80")));
}

#[test]
fn authority_parse_validates_each_part() {
    let error = |text: &str| Authority::<Unicode>::parse(text).map(|_| ()).map_err(|error| (error.reason(), error.offset()));
    assert_eq!(
        error("h:x"),
        Err((
            Reason::InvalidCharacter {
                character: 'x',
                component: Component::Port
            },
            2
        ))
    );
    assert_eq!(
        error("u/x@h"),
        Err((
            Reason::InvalidCharacter {
                character: '/',
                component: Component::UserInfo
            },
            1
        ))
    );
    assert_eq!(
        error("h/x"),
        Err((
            Reason::InvalidCharacter {
                character: '/',
                component: Component::Host
            },
            1
        ))
    );
    assert_eq!(
        error("h:1?"),
        Err((
            Reason::InvalidCharacter {
                character: '?',
                component: Component::Port
            },
            3
        ))
    );
    assert_eq!(error("[::1]:80"), Ok(()));
    assert_eq!(error("u:p@h:1"), Ok(()));
    assert_eq!(error(""), Ok(()));
    let user_info = |text: &str| UserInfo::<Unicode>::parse(text).map(|_| ()).map_err(|error| (error.reason(), error.offset()));
    assert_eq!(
        user_info("a@b"),
        Err((
            Reason::InvalidCharacter {
                character: '@',
                component: Component::UserInfo
            },
            1
        ))
    );
    assert_eq!(user_info("a:b%20\u{e9}"), Ok(()));
}
