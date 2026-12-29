#[cfg(feature = "alloc")]
use core::cell::Cell;
use core::{mem::size_of, ops::Deref, str};
use std::string::{String, ToString};
#[cfg(feature = "alloc")]
use std::{borrow::Cow, boxed::Box, rc::Rc, sync::Arc, vec::Vec};

#[cfg(feature = "alloc")]
use proptest::{collection, prelude};

use crate::{
    charset::{Ascii, Charset, Unicode},
    form::{Form, Full, Reference, Relative},
    identifier::Identifier,
    testing::components,
};
#[cfg(feature = "alloc")]
use crate::{
    error::{Reason, SyntaxError},
    testing::{self, corpus::CORPUS, generator},
};

#[cfg(target_pointer_width = "64")]
#[test]
fn identifiers_are_small() {
    assert_eq!(size_of::<Identifier<String, Unicode, Full>>(), 40);
    assert_eq!(size_of::<Identifier<&str, Unicode, Full>>(), 32);
    assert_eq!(size_of::<Option<Identifier<String, Unicode, Full>>>(), 40);
}

/// Full identifiers of every shape.
const FULL: &[&str] = &[
    "http://a/b",
    "HTTP://user@Example.COM:8042/over/there?name=ferret#nose",
    "urn:example:weather/zurich?+ttl=60?=lang=en#frag",
    "foo:a/../b",
    "http://[::1]:80/%7e",
    "s:",
];

/// Relative references of every shape.
const RELATIVE: &[&str] = &["../a", "./%7E", "?q", "#f", "", "//host/p", "a/b?c#d"];

/// Checks that `parse_unchecked` gives the components `parse` gives on `text`, as `C` and `F`.
fn agree<C: Charset, F: Form>(text: &str) {
    let checked = Identifier::<&str, C, F>::parse(text).unwrap();
    let unchecked = Identifier::<&str, C, F>::parse_unchecked(text);
    assert_eq!(components(&checked), components(&unchecked), "{text:?}");
}

#[test]
fn parse_unchecked_agrees_with_parse() {
    for text in FULL {
        agree::<Unicode, Full>(text);
        agree::<Ascii, Full>(text);
    }
    for text in FULL.iter().chain(RELATIVE) {
        agree::<Unicode, Reference>(text);
        agree::<Ascii, Reference>(text);
    }
    agree::<Unicode, Full>("https://b\u{fc}cher.example/caf\u{e9}");
    agree::<Unicode, Reference>("https://b\u{fc}cher.example/caf\u{e9}");
}

/// Calls every accessor and component method of the unchecked `text` as `C` and `F`.
fn touch<C: Charset, F: Form>(text: &str) {
    let identifier = Identifier::<&str, C, F>::parse_unchecked(text);
    let _ = components(&identifier);
    if let Some(authority) = identifier.authority() {
        let _ = (authority.user_info(), authority.host().kind());
        if let Some(port) = authority.port() {
            let _ = u16::try_from(port);
        }
    }
    let _ = identifier.path().segments().count();
    let _ = identifier.path().segments().rev().count();
    let _ = (identifier.query(), identifier.fragment(), identifier.to_string());
}

#[test]
fn parse_unchecked_is_total() {
    for text in [
        "",
        ":",
        "::",
        "//",
        "?#",
        "[",
        "http://[",
        "a:b:c",
        "\u{e9}:",
        "%",
        "#?/:@[]",
        "http://a:b:c@d:e/f",
        "////",
        "?//",
        "#//",
    ] {
        touch::<Unicode, Full>(text);
        touch::<Unicode, Reference>(text);
        touch::<Unicode, Relative>(text);
        touch::<Ascii, Full>(text);
        touch::<Ascii, Reference>(text);
        touch::<Ascii, Relative>(text);
    }
}

/// Calls every operation on `value`, with `other` as the second operand, and drops what it gives.
#[cfg(feature = "alloc")]
fn operate<S: Deref<Target = str>, C: Charset>(value: &Identifier<S, C, Full>, other: &Identifier<S, C, Full>) {
    use crate::{identifier::resolve::Base, parts::Parts};

    let _ = value.resolve_against(other);
    let _ = value.resolve_against_into(other, String::new());
    let _ = Base::new(other.as_borrowed()).resolve(value);
    let _ = value.relative_to(other).resolve_against(other);
    let _ = value.equivalent(other);
    let _ = value.normalized().normalized();
    let _ = value.normalized_for_scheme();
    let _ = value.concat("a%/\u{e9}#");
    let _ = value.accepts_suffix("a%/\u{e9}#");
    let _ = (value.as_str() == other.as_str(), value.cmp(other), value.to_string());
    let mut owned = Identifier::compose(value.parts());
    let Parts {
        scheme,
        authority,
        path,
        query,
        fragment,
    } = other.parts();
    owned.set_fragment(fragment);
    owned.set_query(query);
    owned.set_path(path);
    owned.set_authority(authority);
    owned.set_scheme(scheme);
    let _ = owned.into_normalized_for_scheme();
}

/// [`operate`] on each of two unchecked texts, as IRIs with their mappings and as URIs.
#[cfg(feature = "alloc")]
fn operate_unchecked(a: &str, b: &str) {
    let iris = [a, b].map(Identifier::<&str, Unicode, Full>::parse_unchecked);
    let uris = [a, b].map(Identifier::<&str, Ascii, Full>::parse_unchecked);
    for (first, second) in [(0, 1), (1, 0), (0, 0)] {
        operate(&iris[first], &iris[second]);
        operate(&uris[first], &uris[second]);
    }
    let _ = (iris[0].to_uri().to_iri(), uris[0].to_iri().to_uri());
    #[cfg(feature = "idna")]
    let _ = iris[0].to_uri_with_idna_host();
    #[cfg(feature = "urn2")]
    let _ = (iris[0].urn().is_some(), uris[0].urn().is_some());
}

/// A storage whose `deref` gives one of two texts in turn, which breaks what the docs of `Identifier` ask of a storage.
#[cfg(feature = "alloc")]
struct Unstable {
    /// The two texts.
    texts: [&'static str; 2],
    /// How many times `deref` was called.
    calls: Cell<usize>,
}

#[cfg(feature = "alloc")]
impl Deref for Unstable {
    type Target = str;

    fn deref(&self) -> &str {
        let call = self.calls.replace(self.calls.get() + 1);
        self.texts[call % 2]
    }
}

/// No operation panics where the storage changes its text between two calls, so that a layout meets a text it does not
/// belong to.
#[cfg(feature = "alloc")]
#[test]
fn an_unstable_storage_makes_no_operation_panic() {
    const TEXTS: &[&str] = &[
        "http://a/b/c/../d?q#f",
        "x:\u{e9}\u{e9}\u{e9}/../\u{e9}/./\u{4e2d}",
        "http://\u{4e2d}\u{4e2d}\u{4e2d}/../\u{4e2d}",
        "s:",
        "foo:/a/./b/../../\u{1f600}\u{1f600}",
        "http://h/%C3%A9/\u{e9}?%zz",
        "urn:ex:a/../\u{ed}",
        "a:..//..//\u{e9}/..",
    ];
    let unstable = |first: &'static str, second: &'static str, calls: usize| {
        let texts = if calls == 0 { [first, second] } else { [second, first] };
        Identifier::<Unstable, Unicode, Full>::parse_unchecked(Unstable {
            texts,
            calls: Cell::new(calls),
        })
    };
    for a in TEXTS {
        for b in TEXTS.iter().step_by(if cfg!(miri) { 3 } else { 1 }) {
            for calls in 0..2 {
                operate(&unstable(a, b, calls), &unstable(b, a, calls));
                operate(&unstable(a, b, calls), &unstable("http://h/x/./y", "http://h/x/./y", 0));
                operate(&unstable("../\u{e9}/..", "../\u{e9}/..", 0), &unstable(a, b, calls));
            }
        }
    }
}

/// The base is read with the layout of `http://abc/x`, whose authority ends at byte 10, inside a character of the text
/// that the storage gives next. The `..` of the reference then cuts the result back to that byte, inside a character of
/// it.
#[cfg(feature = "alloc")]
#[test]
fn an_unstable_base_makes_no_cut_inside_a_character() {
    let base = Identifier::<Unstable, Unicode, Full>::parse_unchecked(Unstable {
        texts: ["http://abc/x", "http://ab\u{e9}/x"],
        calls: Cell::new(0),
    });
    let reference = Identifier::<&str, Unicode, Reference>::parse("\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}/../x").unwrap();
    assert!(reference.resolve_against(&base).as_str().ends_with("/x"));
}

#[cfg(feature = "alloc")]
proptest::proptest! {
    #![proptest_config(testing::config(5000))]

    /// An operation on a text that `parse` rejects gives something, and never panics.
    #[test]
    fn operations_on_unchecked_identifiers_never_panic(
        a in prelude::prop_oneof![generator::identifiers(), prelude::any::<String>()],
        b in prelude::prop_oneof![generator::identifiers(), prelude::any::<String>()],
    ) {
        operate_unchecked(&a, &b);
    }
}

#[cfg(feature = "alloc")]
#[test]
fn storage_conversions_keep_text_and_components() {
    use crate::Iri;

    let borrowed = Iri::parse("http://a/b?c#d").unwrap();
    let expected = components(&borrowed);
    let owned: Iri<String> = borrowed.into_storage();
    assert_eq!(components(&owned), expected);
    let shared: Iri<Arc<str>> = borrowed.into_storage();
    assert_eq!(components(&shared), expected);
    let cow: Iri<Cow<'_, str>> = borrowed.into_storage();
    assert_eq!(components(&cow), expected);
    let boxed: Iri<Box<str>> = owned.clone().into_storage();
    assert_eq!(components(&boxed), expected);
    let pointer = owned.as_str().as_ptr();
    let owned = owned.into_owned();
    assert_eq!(owned.as_str().as_ptr(), pointer, "an owned buffer moves");
    let mapped = Iri::parse("http://a/\u{e9}").unwrap();
    let uri = mapped.to_uri();
    let pointer = uri.as_str().as_ptr();
    assert_eq!(uri.into_owned().as_str().as_ptr(), pointer, "an owned Cow moves");
    let literal: Iri = crate::iri!("http://a/b").into_owned();
    assert_eq!(literal, "http://a/b");
    let into: Iri = crate::iri!("http://a/b").into();
    assert_eq!(components(&into), components(&literal));
    assert_eq!(components(&owned.as_borrowed()), expected);
}

#[test]
fn uri_converts_to_the_iri_parsing_gives() {
    let full = [
        "http://a/b",
        "HTTP://user@Example.COM:8042/over/there?name=ferret#nose",
        "urn:example:weather/zurich?+ttl=60?=lang=en#frag",
        "foo:a/../b",
        "mailto:a@b.example",
        "file:///etc/hosts",
        "http://[::1]:80/%7e",
        "s:",
    ];
    for text in full {
        let parsed = Identifier::<&str, Unicode, Full>::parse(text).unwrap();
        let iri = Identifier::<&str, Unicode, Full>::from(Identifier::<&str, Ascii, Full>::parse(text).unwrap());
        assert_eq!(components(&iri), components(&parsed), "{text:?}");
        let owned = Identifier::<String, Unicode, Full>::from(Identifier::<String, Ascii, Full>::parse(text.to_string()).unwrap());
        assert_eq!((owned.as_str(), components(&owned)), (text, components(&parsed)), "{text:?} owned");
    }
    for text in RELATIVE {
        let parsed = Identifier::<&str, Unicode, Reference>::parse(text).unwrap();
        let iri = Identifier::<&str, Unicode, Reference>::from(Identifier::<&str, Ascii, Reference>::parse(text).unwrap());
        assert_eq!(components(&iri), components(&parsed), "{text:?}");
        let owned = Identifier::<String, Unicode, Reference>::from(Identifier::<String, Ascii, Reference>::parse(text.to_string()).unwrap());
        assert_eq!((owned.as_str(), components(&owned)), (*text, components(&parsed)), "{text:?} owned");
    }
}

/// Whether the defaults over the storage `S` are what `parse` of the empty text gives.
fn defaults_are_the_empty_reference<S: Deref<Target = str>>() -> bool
where
    Identifier<S, Unicode, Reference>: Default,
    Identifier<S, Ascii, Relative>: Default,
{
    let reference = Identifier::<S, Unicode, Reference>::default();
    let relative = Identifier::<S, Ascii, Relative>::default();
    reference.as_str().is_empty()
        && relative.as_str().is_empty()
        && components(&reference) == components(&Identifier::<&str, Unicode, Reference>::parse("").unwrap())
        && components(&relative) == components(&Identifier::<&str, Ascii, Relative>::parse("").unwrap())
}

#[test]
fn borrowed_defaults_are_the_empty_reference() {
    assert!(defaults_are_the_empty_reference::<&str>());
}

#[cfg(feature = "alloc")]
#[test]
fn owned_and_shared_defaults_are_the_empty_reference() {
    assert!(defaults_are_the_empty_reference::<String>());
    assert!(defaults_are_the_empty_reference::<Cow<'_, str>>());
    assert!(defaults_are_the_empty_reference::<Box<str>>());
    assert!(defaults_are_the_empty_reference::<Rc<str>>());
    assert!(defaults_are_the_empty_reference::<Arc<str>>());
}

#[cfg(feature = "alloc")]
#[test]
fn defaults_and_from_str() {
    use crate::Iri;

    assert_eq!(Identifier::<String, Unicode, Reference>::default(), "");
    assert_eq!(Identifier::<String, Ascii, Relative>::default(), "");
    let parsed: Iri = "http://a".parse().unwrap();
    assert_eq!(parsed, "http://a");
    assert!("/a".parse::<Iri>().is_err());
}

/// The outcome of a parse: the text and the four ends, or the reason and the offset.
#[cfg(feature = "alloc")]
fn outcome<S: Deref<Target = str>, C: Charset, F: Form>(result: Result<Identifier<S, C, F>, SyntaxError>) -> Result<(String, [usize; 4]), (Reason, usize)> {
    match result {
        Ok(identifier) => {
            let layout = identifier.layout;
            Ok((
                String::from(identifier.as_str()),
                [layout.scheme_end(), layout.authority_end(), layout.path_end(), layout.query_end()],
            ))
        }
        Err(error) => Err((error.reason(), error.offset())),
    }
}

/// `concat` of each valid prefix of `text` and `suffix` joined, with the rest, gives what `parse` of the joined text
/// gives, and `accepts_suffix` whether it succeeds.
#[cfg(feature = "alloc")]
fn concat_agrees<C: Charset, F: Form>(text: &str, suffix: &str) {
    let mut whole = String::from(text);
    whole.push_str(suffix);
    for cut in (0..=whole.len()).filter(|&cut| whole.is_char_boundary(cut)) {
        let (head, tail) = whole.split_at(cut);
        if let Ok(prefix) = Identifier::<&str, C, F>::parse(head) {
            let concatenated = outcome(prefix.concat(tail).map_err(|error| error.syntax_error()));
            assert_eq!(concatenated, outcome(Identifier::<&str, C, F>::parse(whole.as_str())), "{head:?} + {tail:?}");
            assert_eq!(prefix.accepts_suffix(tail), concatenated.is_ok(), "{head:?} + {tail:?}");
            if let Ok(concatenated) = prefix.concat(tail) {
                assert_eq!(components(&concatenated), components(&Identifier::<&str, C, F>::parse(whole.as_str()).unwrap()));
            }
        }
    }
}

#[cfg(feature = "alloc")]
fn every_concat(text: &str, suffix: &str) {
    concat_agrees::<Unicode, Full>(text, suffix);
    concat_agrees::<Unicode, Reference>(text, suffix);
    concat_agrees::<Unicode, Relative>(text, suffix);
    concat_agrees::<Ascii, Full>(text, suffix);
    concat_agrees::<Ascii, Reference>(text, suffix);
    concat_agrees::<Ascii, Relative>(text, suffix);
}

/// `parse_bytes` gives what `str::from_utf8` and `parse` give, and `InvalidUtf8` where the bytes are not UTF-8.
#[cfg(feature = "alloc")]
fn bytes_agree<C: Charset, F: Form>(bytes: &[u8]) {
    let direct = Identifier::<&str, C, F>::parse_bytes(bytes);
    match str::from_utf8(bytes) {
        Ok(text) => assert_eq!(outcome(direct), outcome(Identifier::<&str, C, F>::parse(text)), "{bytes:?}"),
        Err(error) => {
            assert_eq!(outcome(direct), Err((Reason::InvalidUtf8, error.valid_up_to())), "{bytes:?}");
        }
    }
}

#[cfg(feature = "alloc")]
fn every_bytes(bytes: &[u8]) {
    bytes_agree::<Unicode, Full>(bytes);
    bytes_agree::<Unicode, Reference>(bytes);
    bytes_agree::<Unicode, Relative>(bytes);
    bytes_agree::<Ascii, Full>(bytes);
    bytes_agree::<Ascii, Reference>(bytes);
    bytes_agree::<Ascii, Relative>(bytes);
}

#[cfg(feature = "alloc")]
#[test]
fn concat_agrees_on_the_corpus() {
    for text in CORPUS.iter().step_by(if cfg!(miri) { 7 } else { 1 }) {
        for suffix in [
            "", "a", "/b", "?q", "#f", ":x", "//h", "%41", "%zz", " ", "\u{e9}", "a#b#c", "[", "/./x", "\u{e000}",
        ] {
            every_concat(text, suffix);
        }
    }
}

/// Every authority and every end of a text that a suffix can still change, each cut at every place, with suffixes that
/// continue it well and badly.
#[cfg(feature = "alloc")]
#[test]
fn accepts_suffix_agrees_with_parse_where_a_suffix_changes_what_is_there() {
    let texts = "a a1+ 1a a%41 \u{e9} . / // s: s:/ s:// s:a s:%41 ? # a? a# s://h s://h: s://h:8 s://u@ s://u@h:80 s://u:p@h s://%41 \
        s://\u{e9} s://[::1] s://[::1]: s://[::1]:8 s://u@[v1.a:b] s://1.2.3.4 //h //h:1 //u:p@[::1]:1";
    let suffixes = "a 1 : :: :a :1 :1a a:b 1:b %41:b \u{e9}:b a/b:c a?b:c a:b:c / // //h //h:a /h:1/p /// @ a@ a@h a:b@h:1 a@b@c @[::1] \
        @[::1]:1x [::1] [::1]@h [::1 ] ]:1 %4 %zz@h \u{e9}@h \u{e000}@h \u{e000} ?\u{e000} #\u{e000} #a# ?a?b#c?d /% a: a://u@h:1/p?q#f \
        a://h:x";
    for text in texts.split(' ') {
        for suffix in suffixes.split(' ').step_by(if cfg!(miri) { 5 } else { 1 }) {
            every_concat(text, suffix);
        }
    }
}

#[cfg(feature = "alloc")]
#[test]
fn concat_keeps_the_given_text_in_errors() {
    let error = Identifier::<&str, Unicode, Full>::parse("https://schema.org/")
        .unwrap()
        .concat("a b")
        .unwrap_err();
    assert_eq!(error.input(), "https://schema.org/a b");
    assert_eq!(error.syntax_error().offset(), 20);
}

#[cfg(feature = "alloc")]
#[test]
fn parse_bytes_agrees_on_the_corpus() {
    for text in CORPUS.iter().step_by(if cfg!(miri) { 7 } else { 1 }) {
        every_bytes(text.as_bytes());
        let mut bytes = Vec::from(text.as_bytes());
        for noise in [0x80_u8, 0xC3, 0xFF] {
            bytes.push(noise);
            every_bytes(&bytes);
        }
    }
}

#[cfg(feature = "alloc")]
proptest::proptest! {
    #![proptest_config(testing::config(3000))]

    #[test]
    fn concat_agrees_with_parse(text in generator::identifiers(), suffix in generator::identifiers()) {
        every_concat(&text, "");
        every_concat(&text, &suffix);
    }

    #[test]
    fn accepts_suffix_agrees_with_parse_on_delimiters(text in "[a1:/?#@%\\[\\]]{0,12}", suffix in "[a1:/?#@%\\[\\]]{0,12}") {
        every_concat(&text, &suffix);
    }

    #[test]
    fn concat_agrees_on_any_suffix(text in generator::identifiers(), suffix in prelude::any::<String>()) {
        every_concat(&text, &suffix);
    }

    #[test]
    fn parse_bytes_agrees_with_parse(
        text in generator::identifiers(),
        noise in collection::vec(prelude::any::<u8>(), 0..4),
        at in 0..64_usize,
    ) {
        every_bytes(text.as_bytes());
        let mut bytes = text.into_bytes();
        let at = at.min(bytes.len());
        bytes.splice(at..at, noise);
        every_bytes(&bytes);
    }
}

/// The layout that `parse_unchecked` finds fits any text, over every string of up to 5 of these characters: each
/// delimiter, a letter, and a character of each length.
#[test]
fn an_unchecked_layout_fits_every_text() {
    const CHARACTERS: [char; 8] = [':', '/', '?', '#', 'a', '\u{e9}', '\u{4e2d}', '\u{1f600}'];
    for len in 0..=if cfg!(miri) { 2 } else { 5 } {
        for number in 0..CHARACTERS.len().pow(len) {
            let text: String = (0..len).map(|place| CHARACTERS[number / 8_usize.pow(place) % 8]).collect();
            let full = Identifier::<&str, Unicode, Full>::parse_unchecked(&text);
            let reference = Identifier::<&str, Unicode, Reference>::parse_unchecked(&text);
            let relative = Identifier::<&str, Unicode, Relative>::parse_unchecked(&text);
            for layout in [full.layout, reference.layout, relative.layout] {
                assert!(layout.fits_text(&text), "{layout:?} on {text:?}");
            }
            assert_eq!(full.layout, reference.layout, "{text:?}");
        }
    }
}

/// A storage that converts into another text than the one it derefs to.
#[cfg(feature = "alloc")]
struct Changing {
    /// What `deref` gives.
    text: &'static str,
    /// What the conversions give.
    converted: &'static str,
}

#[cfg(feature = "alloc")]
impl Deref for Changing {
    type Target = str;

    fn deref(&self) -> &str {
        self.text
    }
}

#[cfg(feature = "alloc")]
impl From<Changing> for String {
    fn from(storage: Changing) -> String {
        String::from(storage.converted)
    }
}

#[cfg(feature = "alloc")]
impl From<Changing> for &'static str {
    fn from(storage: Changing) -> &'static str {
        storage.converted
    }
}

/// The accessors over a string type of the standard library take their slices without a test. So a layout that comes
/// from a storage of another kind is tested when it enters one, here against a text that it was not found in.
#[cfg(feature = "alloc")]
#[test]
fn a_layout_is_tested_on_the_way_into_a_standard_string_type() {
    const TEXTS: [&str; 7] = [
        "http://a/b?q#f",
        "",
        "a:\u{e9}",
        "\u{1f600}\u{1f600}\u{1f600}\u{1f600}",
        "s://\u{4e2d}\u{4e2d}/\u{4e2d}?\u{4e2d}#",
        "abcdefghijklmnop",
        "x:\u{e9}\u{e9}\u{e9}/?#",
    ];
    for text in TEXTS {
        for converted in TEXTS {
            let changing = || Identifier::<Changing, Unicode, Full>::parse_unchecked(Changing { text, converted });
            let owned = changing().into_owned();
            let stored = changing().into_storage::<String>();
            let borrowed = changing().into_storage::<&'static str>();
            assert_eq!((owned.as_str(), stored.as_str(), borrowed.as_str()), (converted, converted, converted));
            for layout in [owned.layout, stored.layout, borrowed.layout] {
                assert!(layout.fits_text(converted), "{layout:?} of {text:?} on {converted:?}");
            }
            assert_eq!(components(&owned), components(&borrowed));
            assert_eq!(components(&stored), components(&borrowed));
        }
    }
}
