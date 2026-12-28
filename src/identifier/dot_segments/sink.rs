//! Where a dot-segment removal writes: a [`Sink`], which is a `String` or a [`Stack`].

use alloc::string::String;

use crate::append::append;

/// Where a dot-segment removal or a resolution writes: a buffer that grows at its end, can be cut back, and takes the
/// path guard. What it holds is always text: whole `&str` writes, cut back only to just before a `/` or to the start of
/// the path.
pub(crate) trait Sink {
    /// Appends `text`.
    fn push_str(&mut self, text: &str);

    /// The bytes written so far.
    fn as_bytes(&self) -> &[u8];

    /// Cuts the text back to its first `len` bytes, a character boundary.
    fn truncate(&mut self, len: usize);

    /// Writes `text` at `at`, a character boundary, before what follows.
    fn insert_str(&mut self, at: usize, text: &str);

    /// The length of the text written so far.
    fn len(&self) -> usize {
        self.as_bytes().len()
    }
}

impl Sink for String {
    #[inline]
    fn push_str(&mut self, text: &str) {
        append(self, text);
    }

    #[inline]
    fn as_bytes(&self) -> &[u8] {
        str::as_bytes(self)
    }

    #[inline]
    fn truncate(&mut self, len: usize) {
        // Every cut of this crate is a character boundary, but for a storage whose `deref` gives another text on each
        // call, where `String::truncate` would panic.
        if self.is_char_boundary(len) {
            String::truncate(self, len);
        }
    }

    #[inline]
    fn insert_str(&mut self, at: usize, text: &str) {
        if self.is_char_boundary(at) {
            String::insert_str(self, at, text);
        }
    }
}

/// How many bytes a [`Stack`] holds where a result is written only to be compared: the paths and the resolutions that
/// operations compare are almost all shorter.
const STACK: usize = 256;

/// A [`Sink`] over a buffer of [`STACK`] bytes on the stack, for a result that is written only to be compared, so that
/// it needs no allocation. A write that does not fit marks it overflowed, and the caller then writes into a `String`.
pub(crate) struct Stack {
    /// The buffer.
    bytes: [u8; STACK],
    /// How many bytes are written.
    len: usize,
    /// Whether a write did not fit.
    overflowed: bool,
}

impl Stack {
    /// The empty buffer.
    #[inline]
    pub(crate) const fn new() -> Stack {
        Stack {
            bytes: [0; STACK],
            len: 0,
            overflowed: false,
        }
    }

    /// The bytes written, or `None` when a write did not fit.
    #[inline]
    pub(crate) fn written(&self) -> Option<&[u8]> {
        if self.overflowed { None } else { self.bytes.get(..self.len) }
    }
}

impl Sink for Stack {
    #[inline]
    fn push_str(&mut self, text: &str) {
        let end = self.len + text.len();
        match self.bytes.get_mut(self.len..end) {
            Some(slot) if !self.overflowed => {
                slot.copy_from_slice(text.as_bytes());
                self.len = end;
            }
            Some(_) | None => self.overflowed = true,
        }
    }

    #[inline]
    fn as_bytes(&self) -> &[u8] {
        self.bytes.get(..self.len).unwrap_or_default()
    }

    #[inline]
    fn truncate(&mut self, len: usize) {
        self.len = self.len.min(len);
    }

    fn insert_str(&mut self, at: usize, text: &str) {
        // As `String`'s does, it writes nothing at an offset that is not a character boundary.
        let boundary = at == self.len || self.bytes.get(at).is_some_and(|&byte| byte & 0xC0 != 0x80);
        if at > self.len || !boundary {
            return;
        }
        let end = self.len + text.len();
        if self.overflowed || end > STACK {
            self.overflowed = true;
            return;
        }
        self.bytes.copy_within(at..self.len, at + text.len());
        if let Some(slot) = self.bytes.get_mut(at..at + text.len()) {
            slot.copy_from_slice(text.as_bytes());
        }
        self.len = end;
    }
}
