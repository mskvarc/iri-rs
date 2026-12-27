//! What every type that reads as its text shares: its formatting, `AsRef<str>`, and its comparison with strings on
//! either side of `==`. The `identity` modules of the components and of the identifier apply it to their types, so one
//! list of string types serves the crate.

/// Writes `Display`, `Debug`, `AsRef<str>` and the equality with strings of each `[generics] Type, equal;`, from its
/// `as_str()`.
///
/// `Display` and `Debug` are those of the string, so a width, a fill and an alignment apply. The equality is
/// `PartialEq` between the type and each of `str`, `&str`, `String` and `Cow<str>`, in both directions, by `equal` of
/// the two texts.
macro_rules! reads_as_text {
    ($([$($generics:tt)*] $type:ty, $equal:expr;)*) => {
        $(
            // By hand, because no derive gives `Display`.
            impl<$($generics)*> fmt::Display for $type {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    fmt::Display::fmt(self.as_str(), f)
                }
            }

            // By hand, because the type reads as its text, as the string's `Debug` shows it.
            impl<$($generics)*> fmt::Debug for $type {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    fmt::Debug::fmt(self.as_str(), f)
                }
            }

            // By hand, because no derive gives `AsRef`.
            impl<$($generics)*> AsRef<str> for $type {
                #[inline]
                fn as_ref(&self) -> &str {
                    self.as_str()
                }
            }

            reads_as_text!(@string [$($generics)*] $type, $equal, str);
            reads_as_text!(@string [$($generics)*] $type, $equal, &str);
            reads_as_text!(@string [$($generics)*] $type, $equal, #[cfg(feature = "alloc")] String);
            reads_as_text!(@string [$($generics)*] $type, $equal, #[cfg(feature = "alloc")] Cow<'_, str>);
        )*
    };
    (@string [$($generics:tt)*] $type:ty, $equal:expr, $(#[$attribute:meta])* $string:ty) => {
        $(#[$attribute])*
        impl<$($generics)*> PartialEq<$string> for $type {
            #[inline]
            fn eq(&self, other: &$string) -> bool {
                let other: &str = other;
                $equal(self.as_str(), other)
            }
        }

        $(#[$attribute])*
        impl<$($generics)*> PartialEq<$type> for $string {
            #[inline]
            fn eq(&self, other: &$type) -> bool {
                other == self
            }
        }
    };
}

pub(crate) use reads_as_text;

#[cfg(test)]
mod tests;
