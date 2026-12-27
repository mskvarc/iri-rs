//! The identity of an identifier: equality, order and hash of its text, which is the simple string comparison of RFC
//! 3987 section 5.3.1, and its formatting and comparison with strings, from [`reads_as_text`](crate::reads_as_text).
//! `Borrow<str>` rests on the three.

#[cfg(feature = "alloc")]
use alloc::{borrow::Cow, string::String};
use core::{
    borrow::Borrow,
    cmp::Ordering,
    fmt,
    hash::{Hash, Hasher},
    ops::Deref,
};

use crate::{charset::Charset, form::Form, identifier::Identifier, reads_as_text::reads_as_text};

reads_as_text! {
    [S: Deref<Target = str>, C: Charset, F: Form] Identifier<S, C, F>, str::eq;
}

// By hand, because equality crosses storage, charset and form, which a derive cannot express. It compares the text, the
// simple string comparison of RFC 3987 section 5.3.1.
impl<S, S2, C, C2, F, F2> PartialEq<Identifier<S2, C2, F2>> for Identifier<S, C, F>
where
    S: Deref<Target = str>,
    S2: Deref<Target = str>,
    C: Charset,
    C2: Charset,
    F: Form,
    F2: Form,
{
    #[inline]
    fn eq(&self, other: &Identifier<S2, C2, F2>) -> bool {
        self.as_str() == other.as_str()
    }
}

// By hand, because `PartialEq` above is by hand.
impl<S: Deref<Target = str>, C: Charset, F: Form> Eq for Identifier<S, C, F> {}

// By hand, because the order crosses storage, charset and form, which a derive cannot express. It is the byte order of
// the text.
impl<S, S2, C, C2, F, F2> PartialOrd<Identifier<S2, C2, F2>> for Identifier<S, C, F>
where
    S: Deref<Target = str>,
    S2: Deref<Target = str>,
    C: Charset,
    C2: Charset,
    F: Form,
    F2: Form,
{
    #[inline]
    fn partial_cmp(&self, other: &Identifier<S2, C2, F2>) -> Option<Ordering> {
        Some(self.as_str().cmp(other.as_str()))
    }
}

// By hand, because a derive would order the layout too. It is the byte order of the text.
impl<S: Deref<Target = str>, C: Charset, F: Form> Ord for Identifier<S, C, F> {
    #[inline]
    fn cmp(&self, other: &Identifier<S, C, F>) -> Ordering {
        self.as_str().cmp(other.as_str())
    }
}

// By hand, because `Borrow<str>` requires the hash of the text exactly, which a derive over the fields would not give.
impl<S: Deref<Target = str>, C: Charset, F: Form> Hash for Identifier<S, C, F> {
    #[inline]
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.as_str().hash(state);
    }
}

// Equality, order and hash are those of the text, so a map keyed by identifiers can be searched with a `&str`.
impl<S: Deref<Target = str>, C: Charset, F: Form> Borrow<str> for Identifier<S, C, F> {
    #[inline]
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

#[cfg(test)]
mod tests;
