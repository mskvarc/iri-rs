//! `Serialize` and `Deserialize` for identifiers and their normal forms: an identifier is its text.
//!
//! An identifier over `&'de str` borrows from the input, and fails on a string that the deserialiser cannot lend, such
//! as JSON with an escape. One over `Cow<'de, str>` borrows when it can and owns otherwise, and in a derived struct its
//! field needs `#[serde(borrow)]`. An input that is read and not lent, as by `serde_json::from_reader`, takes an owned
//! storage.
//!
//! A normal form deserialises over every storage but `&str`, which cannot hold a text that normalising changes.

#[cfg(all(feature = "alloc", target_has_atomic = "ptr"))]
use alloc::sync::Arc;
#[cfg(feature = "alloc")]
use alloc::{borrow::Cow, boxed::Box, rc::Rc, string::String, vec::Vec};
use core::ops::Deref;
#[cfg(feature = "alloc")]
use core::{fmt, marker::PhantomData, str};

#[cfg(feature = "alloc")]
use serde::de::{Unexpected, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

#[cfg(feature = "alloc")]
use crate::identifier::normalize::{Normalized, Rung, into_rung, to_rung};
use crate::{
    charset::Charset,
    form::Form,
    identifier::{Identifier, production},
};

/// Writes the text as written.
impl<S: Deref<Target = str>, C: Charset, F: Form> Serialize for Identifier<S, C, F> {
    fn serialize<Z: Serializer>(&self, serializer: Z) -> Result<Z::Ok, Z::Error> {
        serializer.serialize_str(self.as_str())
    }
}

/// Parses deserialised text. A rejection is a custom error that names the production.
fn parse<S: Deref<Target = str>, C: Charset, F: Form, E: Error>(text: S) -> Result<Identifier<S, C, F>, E> {
    Identifier::parse(text).map_err(|error| E::custom(format_args!("invalid {}: {error}", production::<C, F>())))
}

/// Borrows from the input.
impl<'de: 'a, 'a, C: Charset, F: Form> Deserialize<'de> for Identifier<&'a str, C, F> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Identifier<&'a str, C, F>, D::Error> {
        parse(<&'a str>::deserialize(deserializer)?)
    }
}

/// The visitor of a string that borrows from the input when the deserialiser lends it. Like the visitors of `&str` and
/// `String`, it takes UTF-8 bytes too, which is how some deserialisers give a string.
#[cfg(feature = "alloc")]
struct CowVisitor<'a>(PhantomData<&'a str>);

#[cfg(feature = "alloc")]
impl<'de: 'a, 'a> Visitor<'de> for CowVisitor<'a> {
    type Value = Cow<'a, str>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a string")
    }

    fn visit_borrowed_str<E: Error>(self, text: &'de str) -> Result<Cow<'a, str>, E> {
        Ok(Cow::Borrowed(text))
    }

    fn visit_str<E: Error>(self, text: &str) -> Result<Cow<'a, str>, E> {
        Ok(Cow::Owned(String::from(text)))
    }

    fn visit_string<E: Error>(self, text: String) -> Result<Cow<'a, str>, E> {
        Ok(Cow::Owned(text))
    }

    fn visit_borrowed_bytes<E: Error>(self, bytes: &'de [u8]) -> Result<Cow<'a, str>, E> {
        match str::from_utf8(bytes) {
            Ok(text) => Ok(Cow::Borrowed(text)),
            Err(_) => Err(E::invalid_value(Unexpected::Bytes(bytes), &self)),
        }
    }

    fn visit_bytes<E: Error>(self, bytes: &[u8]) -> Result<Cow<'a, str>, E> {
        match str::from_utf8(bytes) {
            Ok(text) => Ok(Cow::Owned(String::from(text))),
            Err(_) => Err(E::invalid_value(Unexpected::Bytes(bytes), &self)),
        }
    }

    fn visit_byte_buf<E: Error>(self, bytes: Vec<u8>) -> Result<Cow<'a, str>, E> {
        match String::from_utf8(bytes) {
            Ok(text) => Ok(Cow::Owned(text)),
            Err(error) => Err(E::invalid_value(Unexpected::Bytes(error.as_bytes()), &self)),
        }
    }
}

/// Borrows when the deserialiser lends the string, unlike the `Deserialize` of `Cow<str>`, which always owns.
#[cfg(feature = "alloc")]
impl<'de: 'a, 'a, C: Charset, F: Form> Deserialize<'de> for Identifier<Cow<'a, str>, C, F> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Identifier<Cow<'a, str>, C, F>, D::Error> {
        parse(deserializer.deserialize_str(CowVisitor(PhantomData))?)
    }
}

/// Writes `Deserialize` for an identifier and for its normal form over owned storages, through `String`. The storages
/// are listed, because an impl for every storage that deserialises would take in `Cow<str>`, which always owns.
macro_rules! owned {
    ($($(#[$attribute:meta])* $storage:ty),*) => {
        $(
            #[cfg(feature = "alloc")]
            $(#[$attribute])*
            impl<'de, C: Charset, F: Form> Deserialize<'de> for Identifier<$storage, C, F> {
                fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                    let identifier: Identifier<String, C, F> = parse(String::deserialize(deserializer)?)?;
                    Ok(identifier.into_storage())
                }
            }

            /// Parses the text and normalises it into the rung `N`, so a value read back is in normal form whatever
            /// was written.
            #[cfg(feature = "alloc")]
            $(#[$attribute])*
            impl<'de, C: Charset, F: Form, N: Rung> Deserialize<'de> for Normalized<Identifier<$storage, C, F>, N> {
                fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                    let identifier: Identifier<String, C, F> = parse(String::deserialize(deserializer)?)?;
                    Ok(into_rung(identifier).into_storage())
                }
            }
        )*
    };
}

owned!(String, Box<str>, Rc<str>, #[cfg(target_has_atomic = "ptr")] Arc<str>);

/// Writes the normal form's text.
#[cfg(feature = "alloc")]
impl<T: Serialize, N: Rung> Serialize for Normalized<T, N> {
    fn serialize<Z: Serializer>(&self, serializer: Z) -> Result<Z::Ok, Z::Error> {
        self.as_inner().serialize(serializer)
    }
}

/// Parses the text and normalises it into the rung `N`, so a value read back is in normal form whatever was written. It
/// borrows when the deserialiser lends the string and the string is already in normal form, and owns otherwise.
#[cfg(feature = "alloc")]
impl<'de: 'a, 'a, C: Charset, F: Form, N: Rung> Deserialize<'de> for Normalized<Identifier<Cow<'a, str>, C, F>, N> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Normalized<Identifier<Cow<'a, str>, C, F>, N>, D::Error> {
        let (text, layout) = Identifier::<Cow<'a, str>, C, F>::deserialize(deserializer)?.into_raw();
        Ok(match text {
            Cow::Borrowed(text) => to_rung(Identifier::carried::<Cow<'a, str>>(text, layout)),
            Cow::Owned(text) => into_rung(Identifier::carried::<Cow<'a, str>>(text, layout)).into_storage(),
        })
    }
}
