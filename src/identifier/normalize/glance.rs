//! [`glance`], one pass over a whole text that rules out most of what the normal form changes.

use crate::lanes::{Lanes, WIDTH, changes_an_escape};

/// What a text holds that the normal form may change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Glance {
    /// Whether it holds a `%`.
    pub(crate) escapes: bool,
    /// Whether it holds a `/` followed by a `.`, as before every dot segment but one at the start of a path.
    pub(crate) dots: bool,
    /// What its scheme and its authority hold.
    pub(crate) head: Head,
}

/// What a scheme and an authority hold that the normal form may change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Head {
    /// Nothing: a host in plain characters without an uppercase letter, a port, or neither.
    Normal,
    /// The same with an ASCII uppercase letter.
    Uppercase,
    /// User info, an escape or an IP literal, told by an `@`, a `%` or a `[`.
    Special,
}

impl Head {
    /// The head with these answers.
    #[inline]
    fn of(uppercase: Lanes, special: Lanes) -> Head {
        if special.any() {
            Head::Special
        } else if uppercase.any() {
            Head::Uppercase
        } else {
            Head::Normal
        }
    }
}

/// What `text` holds that its normal form may change. Its scheme and its authority are the first `head` bytes.
///
/// An answer of no is exact. An answer of yes can come from a component that the normal form leaves alone, as a `/.` in
/// the query does, so it only says that a closer look is needed.
#[inline]
pub(crate) fn glance(text: &str, head: usize) -> Glance {
    let bytes = text.as_bytes();
    let special = |lanes: Lanes, escapes: Lanes| escapes.or(lanes.equal(b'@')).or(lanes.equal(b'['));
    if bytes.len() < WIDTH {
        let lanes = Lanes::short(bytes);
        let (escapes, inside) = (lanes.equal(b'%'), leading(head));
        return Glance {
            escapes: escapes.any(),
            dots: lanes.slash_dot().any(),
            head: Head::of(lanes.uppercase().and(inside), special(lanes, escapes).and(inside)),
        };
    }
    let last = bytes.len() - WIDTH;
    let (mut any_escape, mut dots, mut uppercase, mut any_special) = (Lanes::none(), Lanes::none(), Lanes::none(), Lanes::none());
    // A step starts at the last byte of the one before it, so every pair of neighbours lies in one step.
    let mut at = 0;
    loop {
        let from = at.min(last);
        let lanes = Lanes::at(bytes, from);
        let escapes = lanes.equal(b'%');
        any_escape = any_escape.or(escapes);
        dots = dots.or(lanes.slash_dot());
        if from < head {
            let inside = leading(head - from);
            uppercase = uppercase.or(lanes.uppercase().and(inside));
            any_special = any_special.or(special(lanes, escapes).and(inside));
        }
        if at >= last {
            break;
        }
        at += WIDTH - 1;
    }
    Glance {
        escapes: any_escape.any(),
        dots: dots.any(),
        head: Head::of(uppercase, any_special),
    }
}

/// Whether each byte is one of the first `count`, all of them from 16 on.
#[inline]
fn leading(count: usize) -> Lanes {
    Lanes::leading(u8::try_from(count).map_or(16, |count| count.min(16)))
}

/// Whether every escape of `text` is in its normal form: in uppercase hex, and of no `unreserved` character. The hex
/// digits are not checked, because every valid text has them.
#[inline]
pub(crate) fn has_normal_escapes(text: &str) -> bool {
    !changes_an_escape(text.as_bytes())
}

#[cfg(test)]
mod tests;
