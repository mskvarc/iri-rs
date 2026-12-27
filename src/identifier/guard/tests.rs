use crate::identifier::guard::{Context, bare_is_plain, guard};

#[test]
fn guards_keep_a_path_a_path() {
    for (context, path, prefix) in [
        (Context::Authority, "b", "/"),
        (Context::Authority, "", ""),
        (Context::Authority, "/b", ""),
        (Context::Authority, "//b", ""),
        (Context::Scheme, "//p", "/."),
        (Context::Scheme, "a:b", ""),
        (Context::Scheme, "/p", ""),
        (Context::Bare, "//p", "/."),
        (Context::Bare, "a:b/c", "./"),
        (Context::Bare, "a/b:c", ""),
        (Context::Bare, "/a:b", ""),
        (Context::Bare, "", ""),
    ] {
        assert_eq!(guard(context, path), prefix, "{context:?} {path:?}");
    }
}

#[test]
fn the_word_search_agrees_with_the_bare_guard() {
    for path in [
        "",
        "a",
        "//p",
        "/a:b",
        "a:b/c",
        "a/b:c",
        "abcdefgh:",
        "abcdefgh/:",
        "abcdefghijklmnop:q",
        "abcdefghijklmnop/q:",
        "/",
        "//",
    ] {
        assert_eq!(bare_is_plain(path), guard(Context::Bare, path).is_empty(), "{path:?}");
    }
}
