use core::net::Ipv6Addr;
use std::string::String;

use proptest::{collection::vec, sample::select};

use crate::{
    scan::ip::{ipv_future, ipv4, ipv6},
    testing,
};

/// `ipv6` over all of `text`.
fn v6(text: &str) -> Option<[u16; 8]> {
    ipv6(text.as_bytes(), 0, text.len())
}

#[test]
fn ipv6_gives_the_eight_pieces() {
    assert_eq!(v6("::"), Some([0; 8]));
    assert_eq!(v6("::1"), Some([0, 0, 0, 0, 0, 0, 0, 1]));
    assert_eq!(v6("1::"), Some([1, 0, 0, 0, 0, 0, 0, 0]));
    assert_eq!(v6("1:2:3:4:5:6:7:8"), Some([1, 2, 3, 4, 5, 6, 7, 8]));
    assert_eq!(v6("::ffff:1.2.3.4"), Some([0, 0, 0, 0, 0, 0xFFFF, 0x0102, 0x0304]));
    assert_eq!(v6("1:2:3:4:5:6:1.2.3.4"), Some([1, 2, 3, 4, 5, 6, 0x0102, 0x0304]));
    assert_eq!(v6("ABCD:ef01::"), Some([0xABCD, 0xEF01, 0, 0, 0, 0, 0, 0]));
    assert_eq!(v6("1:2:3:4:5::1.2.3.4"), Some([1, 2, 3, 4, 5, 0, 0x0102, 0x0304]));
    for text in [
        "",
        ":::",
        "1:::2",
        "1:2:3:4:5:6::1.2.3.4",
        "1:2:3:4:5:6:7:1.2.3.4",
        "::1.2.3.4.",
        "::a.1.1.1",
        "00000::",
    ] {
        assert_eq!(v6(text), None, "{text:?}");
    }
}

#[test]
fn ipv4_needs_four_dec_octets_without_leading_zeros() {
    for (text, octets) in [
        ("1.2.3.4", [1, 2, 3, 4]),
        ("255.255.255.255", [255; 4]),
        ("0.0.0.0", [0; 4]),
        ("10.199.249.250", [10, 199, 249, 250]),
    ] {
        assert_eq!(ipv4(text.as_bytes(), 0, text.len()), Some(octets), "{text:?}");
    }
    for text in ["1.2.3.04", "256.1.1.1", "1.2.3", "1.2.3.4.", "", "1..2.3", "a.b.c.d", "1.2.3.4.5", "260.1.1.1"] {
        assert_eq!(ipv4(text.as_bytes(), 0, text.len()), None, "{text:?}");
    }
}

#[test]
fn ipv_future_needs_a_version_and_an_address() {
    for text in ["v1.abc", "V7.x:y", "vF.!$&'()*+,;=:-._~"] {
        assert!(ipv_future(text.as_bytes(), 0, text.len()), "{text:?}");
    }
    for text in ["v.x", "v1.", "1.x", "v1", "vg.x", "v1.x/y", ""] {
        assert!(!ipv_future(text.as_bytes(), 0, text.len()), "{text:?}");
    }
}

/// The texts on which the IPv6 ABNF of RFC 3986 and `Ipv6Addr::from_str` disagree, with the RFC deciding. The
/// differential tests below found none.
const IPV6_DISAGREEMENTS: &[&str] = &[];

/// Whether the ABNF and `Ipv6Addr::from_str` agree on `text`, or the text is a listed disagreement.
fn agrees(text: &str) -> bool {
    let abnf = v6(text);
    let standard = text.parse::<Ipv6Addr>().ok().map(|address| address.segments());
    abnf == standard || IPV6_DISAGREEMENTS.contains(&text)
}

#[test]
fn ipv6_abnf_agrees_with_the_standard_library_on_shaped_texts() {
    let pieces = ["", "0", "1", "ab", "ffff", "FFFF", "12345", "01", "g"];
    let tails = ["", "1.2.3.4", "01.2.3.4", "1.2.3", "256.1.1.1", "1.2.3.4.5", "0.0.0.0"];
    for groups in 0..=9usize {
        for compressed in 0..=groups + 1 {
            for piece in pieces {
                for tail in tails {
                    let mut text = String::new();
                    for index in 0..groups {
                        if index == compressed {
                            text.push_str("::");
                        } else if index > 0 {
                            text.push(':');
                        }
                        text.push_str(if index % 2 == 0 { piece } else { "1" });
                    }
                    if compressed == groups {
                        text.push_str("::");
                    }
                    if !tail.is_empty() {
                        if !text.is_empty() && !text.ends_with(':') {
                            text.push(':');
                        }
                        text.push_str(tail);
                    }
                    assert!(
                        agrees(&text),
                        "{text:?}: ABNF {:?}, standard library {:?}",
                        v6(&text),
                        text.parse::<Ipv6Addr>().ok()
                    );
                }
            }
        }
    }
}

proptest::proptest! {
    #![proptest_config(testing::config(100_000))]

    #[test]
    fn ipv6_abnf_agrees_with_the_standard_library(pieces in vec(select(&["0", "1", "a", "F", "12", "abc", "ffff", "12345", ":", ":", "::", ".", "1.2", "255", "256", "01"][..]), 0..12)) {
        let text: String = pieces.concat();
        proptest::prop_assert!(agrees(&text), "{:?}: ABNF {:?}, standard library {:?}", text, v6(&text), text.parse::<Ipv6Addr>().ok());
    }
}
