use std::string::ToString;

use crate::error::{Component, Production, Reason, SyntaxError};

#[test]
fn reasons_display_as_designed() {
    let host = Component::Host;
    for (reason, text) in [
        (Reason::MissingScheme, "no scheme"),
        (Reason::EmptyScheme, "empty scheme"),
        (Reason::UnexpectedScheme, "a relative reference has no scheme"),
        (Reason::ColonInFirstSegment, "the first segment of a relative path holds a colon"),
        (
            Reason::InvalidCharacter {
                character: ' ',
                component: host,
            },
            "' ' is not allowed in the host",
        ),
        (
            Reason::NotAscii {
                character: '\u{e9}',
                component: Component::UserInfo,
            },
            "non-ASCII character '\u{e9}' in the user info",
        ),
        (
            Reason::InvalidPercentEncoding { component: Component::Path },
            "malformed percent-encoding in the path",
        ),
        (Reason::UnclosedIpLiteral, "unclosed IP literal in the host"),
        (Reason::InvalidIpv6Address, "malformed IPv6 address in the host"),
        (Reason::InvalidIpvFuture, "malformed IPvFuture address in the host"),
        (Reason::TooLong, "longer than 4 GiB"),
        (Reason::InvalidUtf8, "invalid UTF-8"),
    ] {
        assert_eq!(reason.to_string(), text);
    }
    assert_eq!(SyntaxError::new(11, Reason::MissingScheme).to_string(), "no scheme at byte 11");
}

#[test]
fn productions_and_components_display_in_words() {
    let productions = [
        (Production::Iri, "IRI"),
        (Production::IriReference, "IRI reference"),
        (Production::RelativeIriReference, "relative IRI reference"),
        (Production::Uri, "URI"),
        (Production::UriReference, "URI reference"),
        (Production::RelativeUriReference, "relative URI reference"),
    ];
    for (production, text) in productions {
        assert_eq!(production.to_string(), text);
    }
    let components = [
        (Component::Scheme, "scheme"),
        (Component::UserInfo, "user info"),
        (Component::Host, "host"),
        (Component::Port, "port"),
        (Component::Path, "path"),
        (Component::Query, "query"),
        (Component::Fragment, "fragment"),
    ];
    for (component, text) in components {
        assert_eq!(component.to_string(), text);
    }
}
