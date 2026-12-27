use crate::{
    component::Port,
    error::{Component, PortError, Reason},
};

/// The number of the port `text`.
fn number(text: &str) -> Result<u16, PortError> {
    u16::try_from(Port::parse(text).unwrap())
}

#[test]
fn a_port_reads_as_its_number() {
    for (text, expected) in [
        ("0", 0),
        ("9", 9),
        ("80", 80),
        ("0080", 80),
        ("1234", 1234),
        ("56789", 56789),
        ("65535", 65535),
        ("000000065535", 65535),
    ] {
        assert_eq!(number(text), Ok(expected), "{text:?}");
    }
    assert_eq!(number(""), Err(PortError::Empty));
    for text in ["65536", "65540", "70000", "99999", "655350", "99999999999999999999"] {
        assert_eq!(number(text), Err(PortError::OutOfRange), "{text:?}");
    }
}

#[test]
fn a_port_holds_digits_alone() {
    for (text, character, offset) in [("8x", 'x', 1), ("/", '/', 0), (":", ':', 0), ("80 ", ' ', 2), ("8\u{e9}", '\u{e9}', 1)] {
        let error = Port::parse(text).unwrap_err();
        assert_eq!(
            (error.reason(), error.offset()),
            (
                Reason::InvalidCharacter {
                    character,
                    component: Component::Port
                },
                offset
            ),
            "{text:?}"
        );
    }
}

#[test]
fn ports_compare_as_written() {
    let port = |text| Port::parse(text).unwrap();
    assert_eq!(port("80"), port("80"));
    assert_ne!(port("80"), port("080"));
}
