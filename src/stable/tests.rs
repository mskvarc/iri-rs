use core::ops::Deref;
use std::string::String;

use crate::stable::is_stable;

/// A storage of another crate, which may give another text on every call.
struct Other<'a>(&'a str);

impl Deref for Other<'_> {
    type Target = str;

    fn deref(&self) -> &str {
        self.0
    }
}

/// Whether the storage `S` of `_storage` is stable, for a type with a lifetime that has no name.
fn stable<S>(_storage: &S) -> bool {
    is_stable::<S>()
}

#[test]
fn only_the_standard_string_types_are_stable() {
    let text = String::from("a");
    assert!(stable(&text.as_str()));
    assert!(is_stable::<&'static str>());
    assert!(!stable(&Other(&text)));
    assert!(!stable(&&Other(&text)));
    assert!(!is_stable::<&&str>());
    assert!(!is_stable::<&mut str>());
    assert!(!is_stable::<&[u8]>());
}

#[cfg(feature = "alloc")]
#[test]
fn the_owned_and_shared_string_types_are_stable() {
    use alloc::{borrow::Cow, boxed::Box, rc::Rc, sync::Arc};

    let text = String::from("a");
    assert!(stable(&text));
    assert!(stable(&Cow::Borrowed(text.as_str())));
    assert!(is_stable::<Box<str>>() && is_stable::<Rc<str>>() && is_stable::<Arc<str>>());
    assert!(!is_stable::<&String>() && !is_stable::<Box<String>>() && !is_stable::<Cow<'_, [u8]>>());
}
