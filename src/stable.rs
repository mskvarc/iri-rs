//! [`is_stable`], which tells the string types of the standard library from every other storage.
//!
//! An identifier holds its text in any type that derefs to `str`, and such a type may give another text on every call.
//! So a slice of it at a stored offset needs a test each time. The string types of the standard library give the same
//! text until somebody changes them, and an identifier lends its storage to nobody who could. There a layout that fits
//! the text once fits it for good, and the components take no test.
#![expect(unsafe_code, reason = "a `TypeId` of a type with lifetimes")]

#[cfg(all(feature = "alloc", target_has_atomic = "ptr"))]
use alloc::sync::Arc;
#[cfg(feature = "alloc")]
use alloc::{borrow::Cow, boxed::Box, rc::Rc, string::String};
use core::{any::TypeId, marker::PhantomData, mem};

/// Whether `S` is `&str`, `String`, `Cow<str>`, `Box<str>`, `Rc<str>` or `Arc<str>`. The conversions between two of
/// these types keep the text too, because only the standard library can write them.
///
/// The compiler knows the answer for each type, so no code is left of it in an optimised build.
#[inline]
pub(crate) fn is_stable<S>() -> bool {
    let storage = type_id::<S>();
    #[cfg(feature = "alloc")]
    if [
        TypeId::of::<String>(),
        TypeId::of::<Cow<'static, str>>(),
        TypeId::of::<Box<str>>(),
        TypeId::of::<Rc<str>>(),
    ]
    .contains(&storage)
    {
        return true;
    }
    #[cfg(all(feature = "alloc", target_has_atomic = "ptr"))]
    if storage == TypeId::of::<Arc<str>>() {
        return true;
    }
    storage == TypeId::of::<&'static str>()
}

/// The `TypeId` that `T` has with each of its lifetimes made `'static`. `TypeId::of` takes only types without other
/// lifetimes, and the identifiers of most texts borrow them.
#[inline]
fn type_id<T>() -> TypeId {
    /// A type whose `TypeId` can be asked for through a trait object.
    trait Typed {
        /// The `TypeId` of the type.
        fn type_id(&self) -> TypeId
        where
            Self: 'static;
    }

    impl<T> Typed for PhantomData<T> {
        #[inline]
        fn type_id(&self) -> TypeId
        where
            Self: 'static,
        {
            TypeId::of::<T>()
        }
    }

    let marker = PhantomData::<T>;
    let typed: &dyn Typed = &marker;
    // SAFETY: only the lifetime bound of the trait object changes. The object is a `PhantomData`, which holds no
    // reference that could dangle, and its one method reads none. The compiler gives types that differ in their
    // lifetimes alone the same `TypeId`, so the answer says nothing about a lifetime, and no caller draws a conclusion
    // about one.
    let typed = unsafe { mem::transmute::<&dyn Typed, &(dyn Typed + 'static)>(typed) };
    typed.type_id()
}

#[cfg(test)]
mod tests;
