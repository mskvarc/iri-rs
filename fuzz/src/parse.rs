//! The checks of `parse_any`.

use std::{borrow::Cow, ops::Deref, str};

use iri_rs::{
    Identifier,
    charset::{Ascii, Charset, Unicode},
    component::{Authority, Fragment, Host, HostKind, IpvFuture, Path, Port, Query, RegName, Scheme, Segment, UserInfo},
    error::{Reason, SyntaxError},
    form::{Full, Reference, Relative},
};

use crate::calls::{CharsetCalls, FormCalls, texts};

/// Checks that `parse_const`, called at run time, returns what `parse` returned for `text`, which is the same
/// components or the same syntax error.
pub(crate) fn assert_const_agrees<C: Charset, F: FormCalls>(text: &str, parsed: &Result<Identifier<&str, C, F>, SyntaxError>) {
    let constant = Identifier::<&str, C, F>::parse_const(text);
    assert_eq!(parsed.as_ref().map(texts), constant.as_ref().map(texts), "{text:?}");
}

/// Calls every accessor and component method of `identifier`, and checks that they agree with each other and with its
/// parts. Every identifier answers them, one from `parse_unchecked` included.
fn exercise<S: Deref<Target = str>, C: Charset, F: FormCalls>(identifier: &Identifier<S, C, F>) {
    F::exercise(identifier);
    let whole = texts(identifier);
    let parts = identifier.parts();
    assert_eq!(parts.authority.map(|authority| authority.as_str()), whole.authority, "{identifier:?}");
    assert_eq!(parts.path.as_str(), whole.path, "{identifier:?}");
    assert_eq!(parts.query.map(|query| query.as_str()), whole.query, "{identifier:?}");
    assert_eq!(parts.fragment.map(|fragment| fragment.as_str()), whole.fragment, "{identifier:?}");
    if let Some(authority) = identifier.authority() {
        let _ = authority.user_info().map(|user_info| user_info.as_str());
        let _ = authority.port().map(u16::try_from);
        match authority.host().kind() {
            HostKind::Ipv4(_) | HostKind::Ipv6(_) => {}
            HostKind::IpvFuture(future) => {
                let _ = (future.version(), future.address());
            }
            HostKind::RegName(name) => {
                let _ = name.as_str();
            }
        }
    }
    let path = identifier.path();
    let _ = (path.is_empty(), path.is_absolute());
    let forward: Vec<&str> = path.segments().map(|segment| segment.as_str()).collect();
    let mut backward: Vec<&str> = path.segments().rev().map(|segment| segment.as_str()).collect();
    backward.reverse();
    assert_eq!(forward, backward, "{identifier:?}");
    assert_eq!(forward.join("/"), path.as_str().strip_prefix('/').unwrap_or(path.as_str()), "{identifier:?}");
    let mut segments = path.segments();
    let (mut front, mut back) = (Vec::new(), Vec::new());
    while let Some(segment) = segments.next() {
        front.push(segment.as_str());
        let Some(segment) = segments.next_back() else { break };
        back.push(segment.as_str());
    }
    front.extend(back.into_iter().rev());
    assert_eq!(front, forward, "{identifier:?}");
}

/// Checks that each part of `authority`, which a valid identifier holds, parses on its own as the type it has, and that
/// the parts make up the authority.
fn exercise_authority<C: Charset>(authority: Authority<'_, C>) {
    let text = authority.as_str();
    assert!(Authority::<C>::parse(text).is_ok(), "{text:?}");
    let (user_info, host, port) = (authority.user_info(), authority.host(), authority.port());
    let user_info_len = user_info.map_or(0, |user_info| user_info.as_str().len() + 1);
    let port_len = port.map_or(0, |port| port.as_str().len() + 1);
    assert_eq!(user_info_len + host.as_str().len() + port_len, text.len(), "{text:?}");
    if let Some(user_info) = user_info {
        assert!(UserInfo::<C>::parse(user_info.as_str()).is_ok(), "{text:?}");
    }
    if let Some(port) = port {
        assert!(Port::parse(port.as_str()).is_ok(), "{text:?}");
    }
    assert!(Host::<C>::parse(host.as_str()).is_ok(), "{text:?}");
    match host.kind() {
        HostKind::Ipv4(address) => assert_eq!(address.to_string(), host.as_str(), "{text:?}"),
        HostKind::Ipv6(_) => assert!(host.as_str().starts_with('[') && host.as_str().ends_with(']'), "{text:?}"),
        HostKind::IpvFuture(future) => {
            assert!(IpvFuture::parse(future.as_str()).is_ok(), "{text:?}");
            assert_eq!(format!("[{future}]"), host.as_str(), "{text:?}");
        }
        HostKind::RegName(name) => assert!(RegName::<C>::parse(name.as_str()).is_ok(), "{text:?}"),
    }
}

/// Calls the methods a valid identifier answers beyond the accessors, and checks that each component parses on its own
/// as the type it has.
fn exercise_valid<S: Deref<Target = str>, C: CharsetCalls, F: FormCalls>(identifier: &Identifier<S, C, F>) {
    let whole = texts(identifier);
    if let Some(scheme) = whole.scheme {
        assert!(Scheme::parse(scheme).is_ok(), "{identifier:?}");
    }
    if let Some(authority) = identifier.authority() {
        exercise_authority(authority);
    }
    let path = identifier.path();
    assert!(Path::<C>::parse(path.as_str()).is_ok(), "{identifier:?}");
    for segment in path.segments() {
        assert!(Segment::<C>::parse(segment.as_str()).is_ok(), "{identifier:?}");
    }
    if let Some(query) = whole.query {
        assert!(Query::<C>::parse(query).is_ok(), "{identifier:?}");
    }
    if let Some(fragment) = whole.fragment {
        assert!(Fragment::<C>::parse(fragment).is_ok(), "{identifier:?}");
    }
    F::exercise_valid(identifier);
    C::map(identifier);
}

/// Parses `text` as the production of `C` and `F` with `parse`, `parse_unchecked` and `parse_const`, and runs the
/// checks of [`parse_any`] on what they give.
fn parse_as<C: CharsetCalls, F: FormCalls>(text: &str) {
    let checked = Identifier::<&str, C, F>::parse(text);
    let unchecked = Identifier::<&str, C, F>::parse_unchecked(text);
    exercise(&unchecked);
    assert_const_agrees(text, &checked);
    match &checked {
        Ok(checked) => {
            assert_eq!(checked.as_str(), text);
            exercise(checked);
            exercise_valid(checked);
            assert_eq!(texts(&unchecked), texts(checked), "{text:?}");
        }
        Err(error) => {
            let offset = error.offset();
            assert!(offset <= text.len() && text.is_char_boundary(offset), "{text:?}: {error}");
        }
    }
}

/// Checks that `parse_bytes` of `data` gives what `str::from_utf8` and `parse` give, and `InvalidUtf8` at the first
/// byte that `from_utf8` rejects where `data` is not UTF-8.
fn bytes_as<C: Charset, F: FormCalls>(data: &[u8]) {
    let direct = Identifier::<&str, C, F>::parse_bytes(data);
    match str::from_utf8(data) {
        Ok(text) => {
            let parsed = Identifier::<&str, C, F>::parse(text);
            assert_eq!(direct.as_ref().map(texts), parsed.as_ref().map(texts), "{text:?}");
        }
        Err(error) => assert_eq!(
            direct.err().map(|direct| (direct.reason(), direct.offset())),
            Some((Reason::InvalidUtf8, error.valid_up_to())),
            "{data:?}"
        ),
    }
}

/// Checks that `encode` of `text` in the charset `C` gives each percent-encoded component a text that its `parse`
/// takes, and that decodes to `text`.
fn encode_as<C: Charset>(text: &str) {
    /// The checks for each component type named.
    macro_rules! assert_round_trips {
        ($($name:ident),*) => {
            $(
                let encoded = $name::<C>::encode(text);
                let decoded = $name::<C>::parse(&encoded).map(|component| component.decode().into_utf8());
                assert_eq!(decoded, Ok(Ok(Cow::Borrowed(text))), "{encoded:?}");
            )*
        };
    }
    assert_round_trips!(UserInfo, RegName, Path, Segment, Query, Fragment);
}

/// Parses arbitrary bytes as each of the six productions, with `parse_bytes`, and as text where they are UTF-8.
///
/// - Every accessor and component method runs on what `parse_unchecked` gives, and on what `parse` gives where it
///   succeeds. The segments of the path are the same read from the front, from the back, and from both ends at once.
/// - Where `parse` succeeds, `parse_unchecked` finds the same components, and each component parses on its own as the
///   type it has. The mappings to the other charset and `urn()` run, and the mappings give valid identifiers.
/// - Where `parse` fails, its error points at a character of the text.
/// - `parse_const`, called at run time, returns what `parse` returns, so the same components or the same error.
/// - `parse_bytes` returns what `str::from_utf8` and `parse` return, and `InvalidUtf8` where the bytes are not UTF-8.
/// - The text encodes to a valid component of each percent-encoded type, which decodes to the text.
///
/// # Panics
///
/// When iri-rs breaks one of these properties.
pub fn parse_any(data: &[u8]) {
    bytes_as::<Unicode, Full>(data);
    bytes_as::<Unicode, Reference>(data);
    bytes_as::<Unicode, Relative>(data);
    bytes_as::<Ascii, Full>(data);
    bytes_as::<Ascii, Reference>(data);
    bytes_as::<Ascii, Relative>(data);
    let Ok(text) = str::from_utf8(data) else { return };
    encode_as::<Unicode>(text);
    encode_as::<Ascii>(text);
    parse_as::<Unicode, Full>(text);
    parse_as::<Unicode, Reference>(text);
    parse_as::<Unicode, Relative>(text);
    parse_as::<Ascii, Full>(text);
    parse_as::<Ascii, Reference>(text);
    parse_as::<Ascii, Relative>(text);
}
