//! The identity of the components: their formatting and their comparison with strings, from
//! [`reads_as_text`](crate::reads_as_text), and for each component that carries a charset its equality, order and hash,
//! which cross charsets.
//!
//! `Port` has no order here or in its own module: the order of its text would put `80` after `443`.

#[cfg(feature = "alloc")]
use alloc::{borrow::Cow, string::String};
use core::{
    cmp::Ordering,
    fmt,
    hash::{Hash, Hasher},
};

use crate::{
    charset::Charset,
    component::{Authority, Fragment, Host, IpvFuture, Path, Port, Query, RegName, Scheme, Segment, UserInfo},
    reads_as_text::reads_as_text,
};

reads_as_text! {
    [] Scheme<'_>, str::eq_ignore_ascii_case;
    [C: Charset] Authority<'_, C>, str::eq;
    [C: Charset] UserInfo<'_, C>, str::eq;
    [C: Charset] Host<'_, C>, str::eq;
    [C: Charset] RegName<'_, C>, str::eq;
    [] IpvFuture<'_>, str::eq;
    [] Port<'_>, str::eq;
    [C: Charset] Path<'_, C>, str::eq;
    [C: Charset] Segment<'_, C>, str::eq;
    [C: Charset] Query<'_, C>, str::eq;
    [C: Charset] Fragment<'_, C>, str::eq;
}

/// Writes the identity of each component type `Name<'_, C>`: equality, order and hash of its text. Equality and order
/// cross charsets, as those of an identifier do, so `iri.path() == uri.path()` compiles.
macro_rules! compares_across_charsets {
    ($($name:ident),*) => {
        $(
            // By hand, because equality crosses charsets, which a derive cannot express.
            impl<C: Charset, C2: Charset> PartialEq<$name<'_, C2>> for $name<'_, C> {
                #[inline]
                fn eq(&self, other: &$name<'_, C2>) -> bool {
                    self.as_str() == other.as_str()
                }
            }

            // By hand, because `PartialEq` above is by hand.
            impl<C: Charset> Eq for $name<'_, C> {}

            // By hand, because the order crosses charsets, which a derive cannot express.
            impl<C: Charset, C2: Charset> PartialOrd<$name<'_, C2>> for $name<'_, C> {
                #[inline]
                fn partial_cmp(&self, other: &$name<'_, C2>) -> Option<Ordering> {
                    Some(self.as_str().cmp(other.as_str()))
                }
            }

            // By hand, because `PartialOrd` above is by hand.
            impl<C: Charset> Ord for $name<'_, C> {
                #[inline]
                fn cmp(&self, other: &Self) -> Ordering {
                    self.as_str().cmp(other.as_str())
                }
            }

            // By hand, so that it agrees with the equality above.
            impl<C: Charset> Hash for $name<'_, C> {
                #[inline]
                fn hash<H: Hasher>(&self, state: &mut H) {
                    self.as_str().hash(state);
                }
            }
        )*
    };
}

compares_across_charsets!(Authority, UserInfo, Host, RegName, Path, Segment, Query, Fragment);
