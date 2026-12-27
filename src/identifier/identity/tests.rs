use core::{
    cmp::Ordering,
    fmt::Debug,
    hash::{BuildHasher, Hash},
    ops::Deref,
};
use std::{
    boxed::Box,
    collections::{BTreeMap, BTreeSet, HashMap, HashSet, hash_map::RandomState},
    format,
    string::String,
    sync::Arc,
    vec::Vec,
};

use crate::{
    charset::{Ascii, Charset, Unicode},
    form::{Form, Full, Reference, Relative},
    identifier::Identifier,
    testing::corpus::CORPUS,
};

/// Checks that the identifiers of `texts` as `C` and `F` are found by their own `&str` in every map and set.
fn found_by_str<C: Charset, F: Form>(texts: &[&str]) {
    let identifiers: Vec<Identifier<String, C, F>> = texts.iter().filter_map(|text| Identifier::parse(String::from(*text)).ok()).collect();
    assert_eq!(identifiers.len(), texts.len());
    let hash_set: HashSet<_> = identifiers.iter().cloned().collect();
    let tree_set: BTreeSet<_> = identifiers.iter().cloned().collect();
    let hash_map: HashMap<_, usize> = identifiers.iter().cloned().zip(0..).collect();
    let tree_map: BTreeMap<_, usize> = identifiers.iter().cloned().zip(0..).collect();
    for (index, text) in texts.iter().enumerate() {
        assert!(hash_set.contains(*text) && tree_set.contains(*text), "{text:?}");
        assert_eq!((hash_map.get(*text), tree_map.get(*text)), (Some(&index), Some(&index)), "{text:?}");
    }
}

#[test]
fn maps_and_sets_are_looked_up_by_str() {
    let full = ["HTTP://A/b", "http://a/%7e", "http://a/~", "foo:bar", "foo:a/../b"];
    found_by_str::<Unicode, Full>(&full);
    found_by_str::<Unicode, Reference>(&full);
    found_by_str::<Ascii, Full>(&full);
    found_by_str::<Ascii, Reference>(&full);
    let relative = ["../a", "./%7E", "?q"];
    found_by_str::<Unicode, Reference>(&relative);
    found_by_str::<Ascii, Reference>(&relative);
    let set: HashSet<Identifier<String, Unicode, Full>> = [Identifier::parse(String::from("http://a/~")).unwrap()].into_iter().collect();
    assert!(!set.contains("http://a/%7E"));
}

/// The hash of `value` under `state`.
fn hash_of<T: Hash + ?Sized>(state: &RandomState, value: &T) -> u64 {
    state.hash_one(value)
}

/// Checks that equality, order and hash of the identifiers of `CORPUS` as `C` and `F` are those of their text.
fn compare_as_str<C: Charset, F: Form>() {
    let state = RandomState::new();
    let identifiers: Vec<Identifier<&str, C, F>> = CORPUS.iter().filter_map(|text| Identifier::parse(*text).ok()).collect();
    for a in &identifiers {
        assert_eq!(hash_of(&state, a), hash_of(&state, a.as_str()));
        for b in &identifiers {
            assert_eq!(a == b, a.as_str() == b.as_str());
            assert_eq!(a.cmp(b), a.as_str().cmp(b.as_str()));
        }
    }
    let distinct: HashSet<&str> = identifiers.iter().map(Identifier::as_str).collect();
    assert_eq!(identifiers.iter().collect::<HashSet<_>>().len(), distinct.len());
    assert_eq!(identifiers.iter().collect::<BTreeSet<_>>().len(), distinct.len());
}

#[test]
fn eq_hash_and_ord_compare_as_str_on_every_alias() {
    compare_as_str::<Unicode, Full>();
    compare_as_str::<Unicode, Reference>();
    compare_as_str::<Unicode, Relative>();
    compare_as_str::<Ascii, Full>();
    compare_as_str::<Ascii, Reference>();
    compare_as_str::<Ascii, Relative>();
    let upper = Identifier::<&str, Unicode, Full>::parse("HTTP://A/b").unwrap();
    let lower = Identifier::<&str, Unicode, Full>::parse("http://a/b").unwrap();
    assert_eq!(upper.cmp(&lower), Ordering::Less);
}

#[test]
fn equality_crosses_storage_form_and_charset() {
    let borrowed = Identifier::<&str, Unicode, Full>::parse("http://a").unwrap();
    let owned = Identifier::<String, Unicode, Full>::parse(String::from("http://a")).unwrap();
    assert_eq!(borrowed, owned);
    assert_eq!(owned, Identifier::<&str, Unicode, Reference>::parse("http://a").unwrap());
    assert_eq!(Identifier::<&str, Ascii, Full>::parse("http://a").unwrap(), owned);
    assert_eq!(owned, "http://a");
    assert_eq!(owned, *"http://a");
    #[cfg(feature = "alloc")]
    assert_eq!(owned, String::from("http://a"));
    assert!(owned != "http://A");
    assert_eq!(
        borrowed.partial_cmp(&Identifier::<&str, Ascii, Reference>::parse("http://b").unwrap()),
        Some(Ordering::Less)
    );
}

/// Checks that `identifier` equals `same` and differs from `other`, with the string on either side of `==`.
fn compares<S, C, F, T>(identifier: &Identifier<S, C, F>, same: &T, other: &T)
where
    S: Deref<Target = str>,
    C: Charset,
    F: Form,
    Identifier<S, C, F>: PartialEq<T>,
    T: ?Sized + PartialEq<Identifier<S, C, F>> + Debug,
{
    assert!(identifier == same, "{identifier:?} == {same:?}");
    assert!(same == identifier, "{same:?} == {identifier:?}");
    assert!(identifier != other, "{identifier:?} != {other:?}");
    assert!(other != identifier, "{other:?} != {identifier:?}");
}

#[test]
fn a_string_compares_with_every_storage_on_either_side() {
    let (same, other) = ("http://a/b", "http://A/b");
    let borrowed = Identifier::<&str, Unicode, Full>::parse(same).unwrap();
    let owned = Identifier::<String, Ascii, Reference>::parse(String::from(same)).unwrap();
    let shared = Identifier::<Arc<str>, Unicode, Reference>::parse(Arc::from(same)).unwrap();
    let boxed = Identifier::<Box<str>, Ascii, Full>::parse(Box::from(same)).unwrap();
    compares(&borrowed, same, other);
    compares(&owned, same, other);
    compares(&shared, &same, &other);
    compares(&boxed, &same, &other);
    #[cfg(feature = "alloc")]
    {
        use std::borrow::Cow;

        compares(&borrowed, &String::from(same), &String::from(other));
        compares(&shared, &String::from(same), &String::from(other));
        compares(&owned, &Cow::Borrowed(same), &Cow::<str>::Owned(String::from(other)));
        compares(&boxed, &Cow::Borrowed(same), &Cow::<str>::Owned(String::from(other)));
    }
}

#[test]
fn display_and_debug_show_the_string() {
    let identifier = Identifier::<&str, Unicode, Full>::parse("http://a/b").unwrap();
    assert_eq!(format!("{identifier}"), "http://a/b");
    assert_eq!(format!("{identifier:?}"), "\"http://a/b\"");
    assert_eq!(identifier.as_ref() as &str, "http://a/b");
}

/// The text of any identifier that borrows as an `Iri<&'a str>`.
fn text<'a>(identifier: impl Into<Identifier<&'a str, Unicode, Full>>) -> &'a str {
    identifier.into().into_inner()
}

#[test]
fn borrowed_conversion_accepts_every_storage() {
    let owned = Identifier::<String, Unicode, Full>::parse(String::from("http://a")).unwrap();
    let shared = Identifier::<Arc<str>, Unicode, Full>::parse(Arc::from("http://b")).unwrap();
    let borrowed = Identifier::<&str, Unicode, Full>::parse("http://c").unwrap();
    assert_eq!(text(&owned), "http://a");
    assert_eq!(text(&shared), "http://b");
    let reference: &Identifier<&str, Unicode, Full> = &borrowed;
    assert_eq!(text(reference), "http://c");
    assert_eq!(text(borrowed), "http://c");
}
