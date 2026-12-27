//! An identifier serialises as its text, and a normal form deserialises by normalising.

use core::ptr;
use std::{borrow::Cow, rc::Rc, sync::Arc};

use iri_rs::{
    Iri,
    RelativeIri,
    normalize::{Normalized, SchemeBased},
};
use serde::Deserialize;

#[test]
fn iri_buf_round_trips_through_json() {
    let iri: Iri = serde_json::from_str("\"http://a/b\"").unwrap();
    assert_eq!(iri, "http://a/b");
    assert_eq!(serde_json::to_string(&iri).unwrap(), "\"http://a/b\"");
}

#[test]
fn borrowed_iri_deserializes_without_copying() {
    let json = String::from("\"http://a/b\"");
    let iri: Iri<&str> = serde_json::from_str(&json).unwrap();
    assert!(ptr::eq(iri.as_str(), json.get(1..json.len() - 1).unwrap()));
}

/// A field whose type hides its borrow, so that serde needs the attribute.
#[derive(Deserialize)]
struct Node<'a> {
    /// The identifier of the node.
    #[serde(borrow)]
    id: Iri<Cow<'a, str>>,
}

#[test]
fn a_cow_borrows_where_the_input_lends_the_text() {
    let json = String::from("{\"id\": \"http://a/b\"}");
    let node: Node<'_> = serde_json::from_str(&json).unwrap();
    assert!(matches!(node.id.into_inner(), Cow::Borrowed("http://a/b")));
    let escaped: Node<'_> = serde_json::from_str("{\"id\": \"http:\\/\\/a\\/b\"}").unwrap();
    assert!(matches!(escaped.id.into_inner(), Cow::Owned(text) if text == "http://a/b"));
    assert!(
        serde_json::from_str::<Iri<Cow<'_, str>>>("1")
            .unwrap_err()
            .to_string()
            .contains("expected a string")
    );
}

#[test]
fn shared_storages_deserialize() {
    let json = "\"http://a/b\"";
    assert_eq!(serde_json::from_str::<Iri<Box<str>>>(json).unwrap(), "http://a/b");
    assert_eq!(serde_json::from_str::<Iri<Rc<str>>>(json).unwrap(), "http://a/b");
    assert_eq!(serde_json::from_str::<Iri<Arc<str>>>(json).unwrap().path(), "/b");
}

#[test]
fn invalid_input_reports_the_reason() {
    let error = serde_json::from_str::<Iri>("\"http://a b\"").unwrap_err();
    assert!(error.to_string().contains("invalid IRI: ' ' is not allowed in the host at byte 8"), "{error}");
}

#[test]
fn relative_rejects_a_full_identifier() {
    let error = serde_json::from_str::<RelativeIri>("\"http://a\"").unwrap_err();
    assert!(error.to_string().contains("a relative reference has no scheme"), "{error}");
}

#[test]
fn normalized_deserializes_by_normalising() {
    let normal: Normalized<Iri> = serde_json::from_str("\"HTTP://A/%7e\"").unwrap();
    assert_eq!(normal.as_str(), "http://a/~");
    assert_eq!(serde_json::to_string(&normal).unwrap(), "\"http://a/~\"");
}

#[test]
fn normalized_deserializes_over_owned_and_shared_storages() {
    let json = "\"HTTP://A/%7e\"";
    assert_eq!(serde_json::from_str::<Normalized<Iri<Box<str>>>>(json).unwrap().as_str(), "http://a/~");
    assert_eq!(serde_json::from_str::<Normalized<Iri<Rc<str>>>>(json).unwrap().as_str(), "http://a/~");
    assert_eq!(
        serde_json::from_str::<Normalized<Iri<Arc<str>>, SchemeBased>>(json).unwrap().as_str(),
        "http://a/~"
    );
}

#[test]
fn a_normalized_cow_borrows_a_lent_text_that_is_already_normal() {
    let normal: Normalized<Iri<Cow<'_, str>>> = serde_json::from_str("\"http://a/~\"").unwrap();
    assert!(matches!(normal.into_inner().into_inner(), Cow::Borrowed("http://a/~")));
    let changed: Normalized<Iri<Cow<'_, str>>> = serde_json::from_str("\"HTTP://A/%7e\"").unwrap();
    assert!(matches!(changed.into_inner().into_inner(), Cow::Owned(text) if text == "http://a/~"));
    let unlent: Normalized<Iri<Cow<'_, str>>, SchemeBased> = serde_json::from_str("\"http:\\/\\/a:80\"").unwrap();
    assert!(matches!(unlent.into_inner().into_inner(), Cow::Owned(text) if text == "http://a/"));
}

/// With `urn2`, the `serde` feature turns on that of urn-rs, so the `Urn` that `urn()` gives serialises as its text.
#[cfg(feature = "urn2")]
#[test]
fn a_urn_of_an_identifier_serialises() {
    let iri = Iri::parse("urn:example:a").unwrap();
    let urn = iri.urn().unwrap().unwrap();
    assert_eq!(serde_json::to_string(&urn).unwrap(), "\"urn:example:a\"");
}
