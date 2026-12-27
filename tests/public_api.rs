//! Every name of the API is reachable at its public path, and parses as its docs say.

use std::{borrow::Cow, error::Error, rc::Rc, sync::Arc};

use iri_rs::{
    Identifier,
    Iri,
    IriRef,
    Parts,
    ReferenceKind,
    RelativeIri,
    RelativeUri,
    Uri,
    UriRef,
    charset::{Ascii, Unicode},
    component::{Authority, Decode, Fragment, Host, HostKind, IpvFuture, Path, Port, Query, RegName, Scheme, Segment, Segments, UserInfo},
    error::{Component, ParseError, PortError, Production, Reason, SyntaxError},
    form::{Full, Reference, Relative},
    normalize::{Normalized, SchemeBased, SyntaxBased},
    resolve::Base,
};

#[test]
fn the_six_aliases_name_the_productions() {
    let _: Iri = Identifier::<String, Unicode, Full>::parse(String::from("a:b")).unwrap();
    let _: IriRef = Identifier::<String, Unicode, Reference>::default();
    let _: RelativeIri = Identifier::<String, Unicode, Relative>::default();
    let _: Uri<&str> = Identifier::<&str, Ascii, Full>::parse("a:b").unwrap();
    let _: UriRef<&str> = Identifier::<&str, Ascii, Reference>::default();
    let _: RelativeUri<&str> = Identifier::<&str, Ascii, Relative>::default();
    let _: UriRef = Identifier::<String, Ascii, Reference>::default();
    let _: RelativeUri = Identifier::<String, Ascii, Relative>::default();
    for (error, production) in [
        (Iri::try_from(String::new()).unwrap_err(), Production::Iri),
        (IriRef::try_from(String::from(" ")).unwrap_err(), Production::IriReference),
        (RelativeIri::try_from(String::from("a:b")).unwrap_err(), Production::RelativeIriReference),
        (Uri::try_from(String::new()).unwrap_err(), Production::Uri),
        (UriRef::try_from(String::from(" ")).unwrap_err(), Production::UriReference),
        (RelativeUri::try_from(String::from("a:b")).unwrap_err(), Production::RelativeUriReference),
    ] {
        let error: ParseError<String> = error;
        assert_eq!(error.production(), production);
    }
}

/// References over every storage that has a default, as the fields of one struct.
#[derive(Default)]
struct References<'a> {
    /// Over a `String`.
    owned: IriRef,
    /// Over a `&str`.
    borrowed: IriRef<&'a str>,
    /// Over a `Cow<str>`.
    either: UriRef<Cow<'a, str>>,
    /// Over a `Box<str>`.
    boxed: RelativeIri<Box<str>>,
    /// Over an `Rc<str>`.
    counted: RelativeUri<Rc<str>>,
    /// Over an `Arc<str>`.
    shared: IriRef<Arc<str>>,
}

#[test]
fn references_over_every_listed_storage_derive_default() {
    let references = References::default();
    assert!(references.owned == "" && references.borrowed == "" && references.either == "");
    assert!(references.boxed == "" && references.counted == "" && references.shared == "");
}

#[test]
fn a_full_identifier_composes_with_the_default_path() {
    let iri = Iri::compose(Parts {
        scheme: Scheme::WSS,
        authority: Some(Authority::parse("a").unwrap()),
        path: Path::default(),
        query: None,
        fragment: None,
    });
    assert_eq!(iri, "wss://a");
    assert_eq!(
        [Scheme::WS, Scheme::WSS, Scheme::FTP].map(|scheme| scheme.default_port()),
        [Some(80), Some(443), Some(21)]
    );
}

#[test]
fn a_rejection_of_borrowed_text_goes_into_any_error_type() {
    fn path(text: &str) -> Result<String, Box<dyn Error + Send + Sync>> {
        Ok(Iri::parse(text)?.path().as_str().to_owned())
    }
    assert_eq!(path("http://a/b").unwrap(), "/b");
    assert_eq!(path("/b").unwrap_err().to_string(), "no scheme at byte 0");
    assert_eq!("/b".parse::<Iri>().unwrap_err(), Iri::parse("/b").unwrap_err());
}

#[test]
fn every_component_type_is_reachable() {
    let iri = Iri::parse("http://u@[v7.x:y]:80/a/b?q#f").unwrap();
    let parts: Parts<'_, Unicode, Full> = iri.parts();
    let scheme: Scheme<'_> = parts.scheme;
    let authority: Authority<'_, Unicode> = parts.authority.unwrap();
    let user_info: UserInfo<'_, Unicode> = authority.user_info().unwrap();
    let host: Host<'_, Unicode> = authority.host();
    let port: Port<'_> = authority.port().unwrap();
    let path: Path<'_, Unicode> = parts.path;
    let mut segments: Segments<'_, Unicode> = path.segments();
    let segment: Segment<'_, Unicode> = segments.next().unwrap();
    let query: Query<'_, Unicode> = parts.query.unwrap();
    let fragment: Fragment<'_, Unicode> = parts.fragment.unwrap();
    assert_eq!(
        (
            scheme.as_str(),
            user_info.as_str(),
            host.as_str(),
            port.as_str(),
            segment.as_str(),
            query.as_str(),
            fragment.as_str()
        ),
        ("http", "u", "[v7.x:y]", "80", "a", "q", "f")
    );
    let HostKind::IpvFuture(future) = host.kind() else { panic!("{host}") };
    let _: IpvFuture<'_> = future;
    let name: RegName<'_, Unicode> = RegName::parse("example.org").unwrap();
    assert_eq!(name.as_str(), "example.org");
    assert_eq!(u16::try_from(Port::parse("").unwrap()), Err(PortError::Empty));
    let error: SyntaxError = Scheme::parse("").unwrap_err();
    assert_eq!(error.reason(), Reason::EmptyScheme);
    let _ = Component::Scheme;
    let normal: Normalized<Iri<Cow<'_, str>>, SyntaxBased> = iri.normalized();
    let scheme_based: Normalized<Iri<Cow<'_, str>>, SchemeBased> = iri.normalized_for_scheme();
    assert_eq!(
        (normal.as_str(), scheme_based.as_str()),
        ("http://u@[v7.x:y]:80/a/b?q#f", "http://u@[v7.x:y]/a/b?q#f")
    );
    assert!(matches!(IriRef::parse("x:y").unwrap().classify(), ReferenceKind::Full(_)));
    assert_eq!(IriRef::parse("x:y").unwrap().classify(), ReferenceKind::Full(Iri::parse("x:y").unwrap()));
}

#[test]
fn conversions_with_strings_go_both_ways() {
    let borrowed: Iri<&str> = "http://a/b%20c".try_into().unwrap();
    assert_eq!(IriRef::try_from(" ").map_err(|error| error.offset()), Err(0));
    assert_eq!(String::from(borrowed), "http://a/b%20c");
    let owned = String::from(borrowed);
    let at = owned.as_ptr();
    let back = String::from(Iri::try_from(owned).unwrap());
    assert_eq!(back.as_ptr(), at);
    let decoded: Decode<'_> = borrowed.path().decode();
    assert_eq!(decoded.into_utf8().unwrap(), "/b c");
    assert_eq!(borrowed.path(), Uri::parse("x:/b%20c").unwrap().path());
    let error = SyntaxError::from(Iri::try_from(String::from("http://a b")).unwrap_err());
    assert_eq!(error, Iri::parse("http://a b").unwrap_err());
}

#[test]
fn the_loader_entry_points_are_reachable() {
    let namespace: Iri<&str> = Iri::parse_bytes(b"https://schema.org/").unwrap();
    let name: Iri<String> = namespace.concat("name").unwrap();
    let base: Base<String, Unicode> = Base::new(name);
    let resolved: Iri<String> = base.resolve(&IriRef::parse("knows").unwrap());
    assert_eq!(resolved, "https://schema.org/knows");
    let error: SyntaxError = Uri::parse_bytes(b"http://a/\xC3").unwrap_err();
    assert_eq!((error.reason(), error.offset()), (Reason::InvalidUtf8, 9));
}

#[test]
fn parse_rejects_at_the_first_offending_character() {
    for (text, reason, offset) in [
        (
            "http://host name",
            Reason::InvalidCharacter {
                character: ' ',
                component: Component::Host,
            },
            11,
        ),
        ("http://[::1", Reason::UnclosedIpLiteral, 7),
        ("/rel", Reason::MissingScheme, 0),
        (":foo", Reason::EmptyScheme, 0),
    ] {
        let error = Iri::parse(text).unwrap_err();
        assert_eq!((error.reason(), error.offset()), (reason, offset), "{text:?}");
    }
}

/// The text and the components of a borrowed identifier live as long as the text, and constant evaluation reaches both.
#[test]
fn a_borrowed_text_outlives_its_identifier() {
    const TEXT: &str = iri_rs::iri!("http://a/b").text();
    fn host(text: &str) -> &str {
        Iri::parse(text).unwrap().into_parts().authority.unwrap().host().as_str()
    }
    fn whole(text: &str) -> &str {
        Iri::parse(text).unwrap().text()
    }
    assert_eq!((TEXT, host(TEXT), whole(TEXT)), ("http://a/b", "a", "http://a/b"));
}
