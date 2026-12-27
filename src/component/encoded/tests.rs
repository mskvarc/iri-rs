use std::{borrow::Cow, string::String, vec::Vec};

use proptest::{prelude::any, prop_assert, prop_assert_eq, proptest};

use crate::{
    charset::{Ascii, Unicode},
    component::{Fragment, Path, Query, RegName, Segment, UserInfo},
    testing::config,
};

/// Checks that `encode` of each component type in the charset gives text that its `parse` takes and that decodes to
/// `text`, and that it borrows exactly the text that needs no escape.
macro_rules! assert_round_trips {
    ($text:expr, $charset:ty, [$($name:ident),*]) => {
        $(
            let encoded = $name::<$charset>::encode($text);
            let component = $name::<$charset>::parse(&encoded);
            prop_assert!(component.is_ok(), "{encoded:?} of {:?}: {component:?}", $text);
            let decoded = component.unwrap().decode();
            let (bytes, utf8) = (decoded.clone().collect::<Vec<u8>>(), decoded.into_utf8().unwrap());
            prop_assert_eq!((bytes.as_slice(), &*utf8), ($text.as_bytes(), $text));
            prop_assert_eq!(matches!(encoded, Cow::Borrowed(_)), encoded == $text);
        )*
    };
}

proptest! {
    #![proptest_config(config(4_000))]

    #[test]
    fn any_text_encodes_to_a_component_that_decodes_to_it(text in any::<String>()) {
        assert_round_trips!(text.as_str(), Unicode, [UserInfo, RegName, Path, Segment, Query, Fragment]);
        assert_round_trips!(text.as_str(), Ascii, [UserInfo, RegName, Path, Segment, Query, Fragment]);
    }
}

#[test]
fn encode_escapes_what_each_component_may_not_hold() {
    let text = "a/b:c?d#e@f&g=h+i%20\u{e9}\u{e000}\u{200f}[";
    assert_eq!(UserInfo::<Unicode>::encode(text), "a%2Fb:c%3Fd%23e%40f&g=h+i%2520\u{e9}%EE%80%80%E2%80%8F%5B");
    assert_eq!(RegName::<Unicode>::encode(text), "a%2Fb%3Ac%3Fd%23e%40f&g=h+i%2520\u{e9}%EE%80%80%E2%80%8F%5B");
    assert_eq!(Path::<Unicode>::encode(text), "a/b:c%3Fd%23e@f&g=h+i%2520\u{e9}%EE%80%80%E2%80%8F%5B");
    assert_eq!(Segment::<Unicode>::encode(text), "a%2Fb:c%3Fd%23e@f&g=h+i%2520\u{e9}%EE%80%80%E2%80%8F%5B");
    assert_eq!(Query::<Unicode>::encode(text), "a/b:c?d%23e@f&g=h+i%2520\u{e9}\u{e000}%E2%80%8F%5B");
    assert_eq!(Fragment::<Unicode>::encode(text), "a/b:c?d%23e@f&g=h+i%2520\u{e9}%EE%80%80%E2%80%8F%5B");
    assert_eq!(Query::<Ascii>::encode(text), "a/b:c?d%23e@f&g=h+i%2520%C3%A9%EE%80%80%E2%80%8F%5B");
    assert_eq!(Segment::<Ascii>::encode(".."), "..");
}

#[test]
fn decode_borrows_and_reports_bytes_that_are_not_utf8() {
    let segment = |text| Segment::<Ascii>::parse(text).unwrap().decode();
    assert!(matches!(segment("a-b").into_utf8(), Ok(Cow::Borrowed("a-b"))));
    assert!(matches!(segment("a-b").into_bytes(), Cow::Borrowed(b"a-b")));
    assert_eq!(&*segment("%ff%41").into_bytes(), b"\xFFA");
    assert!(segment("%ff").into_utf8().is_err());
}
