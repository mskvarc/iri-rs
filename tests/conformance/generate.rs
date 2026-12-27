//! The three generators of identifiers, and the pairs and setter cases built on them.
//!
//! The piece generator assembles an identifier from the pieces of the [`corpus`](crate::corpus), and with probability
//! 1/4 inserts one noise character at a random position. The second generator draws arbitrary `String`s, almost none of
//! which parse. The third draws identifiers whose components hold arbitrary characters, all of which parse. All shrink,
//! so a failing case is reported in a small form.

use std::net::{Ipv4Addr, Ipv6Addr};

use proptest::{
    collection::vec,
    option::{self, weighted},
    prelude::{Just, Strategy, any, prop_oneof},
    sample::{Index, select},
};

use crate::{
    Shape,
    corpus::{AUTHORITIES, FRAGMENTS, NOISE, QUERIES, SCHEMES, SEGMENTS},
};

/// The probability that the piece generator inserts noise.
const NOISE_PROBABILITY: f64 = 0.25;

/// The most segments a generated path holds.
const MOST_SEGMENTS: usize = 5;

/// The most characters an arbitrary string holds.
const MOST_ARBITRARY_CHARACTERS: usize = 32;

/// The pieces of one generated identifier, before they are joined.
#[derive(Clone, Debug)]
pub struct Pieces {
    /// The scheme with its `:`, or the empty string.
    pub scheme: &'static str,
    /// The authority with its `//`, or the empty string.
    pub authority: &'static str,
    /// The path segments.
    pub segments: Vec<&'static str>,
    /// Whether the path starts with `/`.
    pub rooted: bool,
    /// The query with its `?`, or the empty string.
    pub query: &'static str,
    /// The fragment with its `#`, or the empty string.
    pub fragment: &'static str,
    /// The noise to insert and where, if any.
    pub noise: Option<(&'static str, Index)>,
}

impl Pieces {
    /// The path the segments make.
    #[must_use]
    pub fn path(&self) -> String {
        join_path(&self.segments, self.rooted)
    }

    /// The identifier the pieces make, with the noise inserted.
    #[must_use]
    pub fn text(&self) -> String {
        let mut text = String::new();
        text.push_str(self.scheme);
        text.push_str(self.authority);
        text.push_str(&self.path());
        text.push_str(self.query);
        text.push_str(self.fragment);
        match self.noise {
            Some((noise, at)) => insert(&text, noise, at),
            None => text,
        }
    }

    /// The pieces with each component taken from `other` where `take` says so, in the order scheme, authority, path,
    /// query, fragment and noise.
    #[must_use]
    pub fn mix(&self, other: &Pieces, take: [bool; 6]) -> Pieces {
        let [scheme, authority, path, query, fragment, noise] = take;
        let (segments, rooted) = if path {
            (other.segments.clone(), other.rooted)
        } else {
            (self.segments.clone(), self.rooted)
        };
        Pieces {
            scheme: if scheme { other.scheme } else { self.scheme },
            authority: if authority { other.authority } else { self.authority },
            segments,
            rooted,
            query: if query { other.query } else { self.query },
            fragment: if fragment { other.fragment } else { self.fragment },
            noise: if noise { other.noise } else { self.noise },
        }
    }
}

/// The path that `segments` make, joined by `/`, with a leading `/` when `rooted`.
#[must_use]
pub fn join_path(segments: &[&str], rooted: bool) -> String {
    let mut path = String::new();
    if rooted {
        path.push('/');
    }
    path.push_str(&segments.join("/"));
    path
}

/// `text` with `noise` inserted before the character that `at` picks, or at the end.
fn insert(text: &str, noise: &str, at: Index) -> String {
    let boundaries = text.char_indices().map(|(offset, _)| offset).chain([text.len()]).collect::<Vec<_>>();
    let offset = boundaries.get(at.index(boundaries.len())).copied().unwrap_or(text.len());
    let (before, after) = text.split_at(offset);
    let mut out = String::with_capacity(text.len() + noise.len());
    out.push_str(before);
    out.push_str(noise);
    out.push_str(after);
    out
}

/// The noise of one generated value, which is one of [`NOISE`] with probability 1/4, and where to insert it.
fn noise() -> impl Strategy<Value = Option<(&'static str, Index)>> + Clone {
    weighted(NOISE_PROBABILITY, (select(NOISE), any::<Index>()))
}

/// The pieces of one identifier, with its scheme drawn from `schemes`.
fn pieces_with(schemes: &'static [&'static str]) -> impl Strategy<Value = Pieces> + Clone {
    (
        select(schemes),
        select(AUTHORITIES),
        vec(select(SEGMENTS), 0..=MOST_SEGMENTS),
        any::<bool>(),
        select(QUERIES),
        select(FRAGMENTS),
        noise(),
    )
        .prop_map(|(scheme, authority, segments, rooted, query, fragment, noise)| Pieces {
            scheme,
            authority,
            segments,
            rooted,
            query,
            fragment,
            noise,
        })
}

/// The pieces of one identifier, with or without a scheme.
pub fn pieces() -> impl Strategy<Value = Pieces> + Clone {
    pieces_with(SCHEMES)
}

/// The pieces of one identifier that always has a scheme, as [`relativization_matches_4_1_1`] needs.
///
/// [`relativization_matches_4_1_1`]: crate::properties::relativization
pub fn full_pieces() -> impl Strategy<Value = Pieces> + Clone {
    pieces_with(SCHEMES.split_last().map_or(SCHEMES, |(_, with_scheme)| with_scheme))
}

/// The piece generator, which joins [`pieces`].
pub fn identifier() -> impl Strategy<Value = String> + Clone {
    pieces().prop_map(|pieces| pieces.text())
}

/// The second generator, which draws arbitrary `String`s of up to 32 characters. Each character comes from proptest's
/// `any::<char>()`, which covers every Unicode scalar value and favours the characters that delimit URLs. It reaches
/// the control, format, private-use and unassigned characters that `any::<String>()` leaves out, because that strategy
/// draws from the regular expression `\PC*`.
pub fn arbitrary() -> impl Strategy<Value = String> + Clone {
    vec(any::<char>(), 0..=MOST_ARBITRARY_CHARACTERS).prop_map(String::from_iter)
}

/// Two identifiers from the piece generator. Half of the pairs are drawn independently. The other half share each
/// component with probability 1/2, so that pairs with one scheme, one authority or one path, which relativisation and
/// equivalence treat apart, come up often.
pub fn identifier_pair(shape: Shape) -> impl Strategy<Value = (String, String)> + Clone {
    let one = if shape == Shape::Full { full_pieces().boxed() } else { pieces().boxed() };
    let independent = (one.clone(), one.clone()).prop_map(|(first, second)| (first.text(), second.text()));
    let shared = (one.clone(), one, any::<[bool; 6]>()).prop_map(|(first, second, take)| (first.text(), first.mix(&second, take).text()));
    prop_oneof![independent, shared]
}

/// The characters that RFC 3987 section 2.2 lets any component hold unescaped: `iunreserved` and `sub-delims`. The
/// ranges are those of its ABNF, written out here so that the generator takes nothing from the crate under test.
fn is_literal(character: char) -> bool {
    let code = u32::from(character);
    character.is_ascii_alphanumeric()
        || "-._~!$&'()*+,;=".contains(character)
        || matches!(code, 0xA0..=0xD7FF | 0xF900..=0xFDCF | 0xFDF0..=0xFFEF)
        || ((0x1_0000..=0xD_FFFF).contains(&code) || (0xE_1000..=0xE_FFFF).contains(&code)) && code & 0xFFFF <= 0xFFFD
}

/// Whether `code` is `iprivate`, which a query may hold too.
const fn is_private(code: u32) -> bool {
    matches!(code, 0xE000..=0xF8FF | 0xF_0000..=0xF_FFFD | 0x10_0000..=0x10_FFFD)
}

/// Arbitrary text of one component, up to `most` characters: each that the component may hold, which are the literal
/// ones, those in `extra` and in a query the private ones, stays, and every other is percent-encoded.
fn component(extra: &'static str, private: bool, most: usize) -> impl Strategy<Value = String> + Clone {
    vec(any::<char>(), 0..=most).prop_map(move |characters| {
        let mut text = String::new();
        for character in characters {
            if is_literal(character) || extra.contains(character) || (private && is_private(u32::from(character))) {
                text.push(character);
            } else {
                let mut utf8 = [0; 4];
                text.extend(character.encode_utf8(&mut utf8).bytes().map(|byte| format!("%{byte:02x}")));
            }
        }
        text
    })
}

/// An arbitrary scheme with its `:`.
fn scheme() -> impl Strategy<Value = String> + Clone {
    "[a-zA-Z][a-zA-Z0-9+.-]{0,6}:".prop_map(String::from)
}

/// An arbitrary authority with its `//`: a reg-name, an IPv4 address or an IP literal, with or without user info and a
/// port.
fn authority() -> impl Strategy<Value = String> + Clone {
    let host = prop_oneof![
        4 => component("", false, 8),
        1 => any::<Ipv4Addr>().prop_map(|address| address.to_string()),
        1 => any::<Ipv6Addr>().prop_map(|address| format!("[{address}]")),
        1 => "\\[v[0-9a-f]{1,2}\\.[a-z:!$~]{1,4}\\]".prop_map(String::from),
    ];
    (option::of(component(":", false, 6)), host, option::of("[0-9]{0,6}")).prop_map(|(user_info, host, port)| {
        let user_info = user_info.map_or(String::new(), |user_info| format!("{user_info}@"));
        let port = port.map_or(String::new(), |port| format!(":{port}"));
        format!("//{user_info}{host}{port}")
    })
}

/// The components of an arbitrary identifier, each with its delimiter and any of them but the path empty where it is
/// absent.
type Arbitrary = (String, String, String, String, String);

/// Joins the components, with the prefix that keeps the path a path where the ones before it would take it over.
fn join((scheme, authority, path, query, fragment): Arbitrary) -> String {
    let first = path.split('/').next().unwrap_or_default();
    let guard = if !authority.is_empty() {
        if path.is_empty() || path.starts_with('/') { "" } else { "/" }
    } else if path.starts_with("//") {
        "/."
    } else if scheme.is_empty() && first.contains(':') {
        "./"
    } else {
        ""
    };
    format!("{scheme}{authority}{guard}{path}{query}{fragment}")
}

/// The components of an identifier whose every component holds arbitrary characters of its grammar, with a scheme where
/// `shape` asks for one and with probability 1/2 otherwise.
fn arbitrary_components(shape: Shape) -> impl Strategy<Value = Arbitrary> + Clone {
    let absent = Just(String::new());
    let scheme = if shape == Shape::Full {
        scheme().boxed()
    } else {
        prop_oneof![absent.clone(), scheme()].boxed()
    };
    let path = vec(
        prop_oneof![3 => component(":@", false, 6), 1 => select(&["", ".", ".."][..]).prop_map(str::to_owned)],
        0..=4,
    );
    (
        scheme,
        prop_oneof![absent.clone(), authority()],
        path.prop_map(|segments| segments.join("/")),
        prop_oneof![absent.clone(), component(":@/?", true, 8).prop_map(|query| format!("?{query}"))],
        prop_oneof![absent, component(":@/?", false, 8).prop_map(|fragment| format!("#{fragment}"))],
    )
}

/// The third generator, which draws identifiers whose components hold arbitrary characters. [`arbitrary`] gives almost
/// no text that parses, so it tests rejection. Every text of this one is an IRI reference, so it tests what the
/// operations do beyond the pieces.
pub fn arbitrary_identifier(shape: Shape) -> impl Strategy<Value = String> + Clone {
    arbitrary_components(shape).prop_map(join)
}

/// Two identifiers of [`arbitrary_identifier`] that share each component with probability 1/2, so that relativisation
/// and equivalence have something in common to find.
pub fn arbitrary_pair(shape: Shape) -> impl Strategy<Value = (String, String)> + Clone {
    let one = arbitrary_components(shape);
    (one.clone(), one, any::<[bool; 5]>()).prop_map(|(first, second, take)| {
        let pick = |take: bool, first: &String, second: String| if take { first.clone() } else { second };
        let mixed = (
            pick(take[0], &first.0, second.0),
            pick(take[1], &first.1, second.1),
            pick(take[2], &first.2, second.2),
            pick(take[3], &first.3, second.3),
            pick(take[4], &first.4, second.4),
        );
        (join(first), join(mixed))
    })
}

/// A component that a setter writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setter {
    /// `set_scheme`.
    Scheme,
    /// `set_authority`.
    Authority,
    /// `set_path`.
    Path,
    /// `set_query`.
    Query,
    /// `set_fragment`.
    Fragment,
}

impl Setter {
    /// Every setter.
    pub const ALL: [Setter; 5] = [Setter::Scheme, Setter::Authority, Setter::Path, Setter::Query, Setter::Fragment];

    /// The name of the setter's method.
    #[must_use]
    pub const fn method(self) -> &'static str {
        match self {
            Setter::Scheme => "set_scheme",
            Setter::Authority => "set_authority",
            Setter::Path => "set_path",
            Setter::Query => "set_query",
            Setter::Fragment => "set_fragment",
        }
    }

    /// The values of the setter's component that the pieces give, without their delimiters. `None` removes the
    /// component, and only the setters of an optional component take it. The paths are every segment, alone and rooted,
    /// and the empty path.
    #[must_use]
    pub fn values(self) -> Vec<Option<String>> {
        match self {
            Setter::Scheme => without(SCHEMES, |scheme| scheme.strip_suffix(':')),
            Setter::Authority => without(AUTHORITIES, |authority| authority.strip_prefix("//")),
            Setter::Path => {
                let mut paths = vec![Some(String::new())];
                for segment in SEGMENTS {
                    for rooted in [false, true] {
                        let path = Some(join_path(&[segment], rooted));
                        if !paths.contains(&path) {
                            paths.push(path);
                        }
                    }
                }
                paths
            }
            Setter::Query => without(QUERIES, |query| query.strip_prefix('?')),
            Setter::Fragment => without(FRAGMENTS, |fragment| fragment.strip_prefix('#')),
        }
    }
}

/// The pieces with their delimiter taken off by `strip`, where the empty piece, which stands for none, gives `None`.
fn without(pieces: &[&str], strip: impl Fn(&str) -> Option<&str>) -> Vec<Option<String>> {
    pieces.iter().map(|piece| strip(piece).map(str::to_owned)).collect()
}

/// A value for `setter` built from the pieces, with noise inserted with probability 1/4.
fn setter_value(setter: Setter) -> impl Strategy<Value = Option<String>> + Clone {
    let value = match setter {
        Setter::Path => (vec(select(SEGMENTS), 0..=MOST_SEGMENTS), any::<bool>())
            .prop_map(|(segments, rooted)| Some(join_path(&segments, rooted)))
            .boxed(),
        Setter::Scheme | Setter::Authority | Setter::Query | Setter::Fragment => select(setter.values()).boxed(),
    };
    (value, noise()).prop_map(|(value, noise)| match (value, noise) {
        (Some(value), Some((noise, at))) => Some(insert(&value, noise, at)),
        (value, _) => value,
    })
}

/// A setter case from the piece generator, with an identifier, a setter and a value built from the pieces.
pub fn setter_case() -> impl Strategy<Value = (String, Setter, Option<String>)> + Clone {
    (identifier(), select(Setter::ALL.to_vec())).prop_flat_map(|(identifier, setter)| (Just(identifier), Just(setter), setter_value(setter)))
}

/// A setter case from the second generator, with an identifier from the pieces, a setter and an arbitrary value.
pub fn arbitrary_setter_case() -> impl Strategy<Value = (String, Setter, Option<String>)> + Clone {
    (identifier(), select(Setter::ALL.to_vec()), arbitrary().prop_map(Some))
}

/// A setter case from the third generator, with an identifier, a setter and a value that its component may hold.
pub fn arbitrary_component_setter_case() -> impl Strategy<Value = (String, Setter, Option<String>)> + Clone {
    (arbitrary_identifier(Shape::Any), select(Setter::ALL.to_vec())).prop_flat_map(|(identifier, setter)| {
        let value = match setter {
            Setter::Scheme => scheme().prop_map(|scheme| scheme.trim_end_matches(':').to_owned()).boxed(),
            Setter::Authority => authority().prop_map(|authority| authority.trim_start_matches('/').to_owned()).boxed(),
            Setter::Path => component(":@/", false, 12).boxed(),
            Setter::Query => component(":@/?", true, 8).boxed(),
            Setter::Fragment => component(":@/?", false, 8).boxed(),
        };
        (Just(identifier), Just(setter), value.prop_map(Some))
    })
}

#[cfg(test)]
mod tests {
    use crate::{
        Production,
        Shape,
        generate::{arbitrary, arbitrary_identifier, arbitrary_pair, identifier_pair},
        run::accepted_share,
        v5,
    };

    /// Every text of the third generator parses, and so does every pair, so the properties that need identifiers get
    /// some. The first generator gives them too, and the second is known to give hardly any.
    #[test]
    fn the_generators_give_identifiers() {
        let reference = |text: &String| v5::accepts(Production::IriRef, text);
        let full = |(first, second): &(String, String)| v5::accepts(Production::Iri, first) && v5::accepts(Production::Iri, second);
        assert_eq!(accepted_share(&arbitrary_identifier(Shape::Any), reference), 100);
        assert_eq!(accepted_share(&arbitrary_pair(Shape::Full), full), 100);
        assert!(accepted_share(&identifier_pair(Shape::Full), full) >= 40);
        assert!(accepted_share(&arbitrary(), reference) < 20, "the second generator tests rejection");
    }
}
