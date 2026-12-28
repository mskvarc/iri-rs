//! [`Identifier::concat`], the join of a parsed identifier and a suffix, as of a namespace and a local name.

use alloc::string::String;
use core::ops::Deref;

use crate::{
    charset::Charset,
    error::{ParseError, Reason, SyntaxError},
    form::Form,
    identifier::{Identifier, production},
    layout::fits,
    scan::runtime,
    stable::is_stable,
};

impl<S: Deref<Target = str>, C: Charset, F: Form> Identifier<S, C, F> {
    /// This identifier followed by `suffix`, as a namespace is followed by a local name. It gives what
    /// [`parse`](Identifier::parse) of the joined text gives. Where the identifier ends in its query or fragment, or in
    /// a path of 2 bytes or more after a scheme, an authority or a `/`, the suffix cannot change an earlier component,
    /// so only the suffix is scanned. Otherwise the joined text is. On an identifier from `parse_unchecked` of a text
    /// that `parse` rejects, the result is unspecified, as its components are. Where only the verdict counts,
    /// [`accepts_suffix`](Identifier::accepts_suffix) gives it without an allocation.
    ///
    /// ```
    /// use iri_rs::Iri;
    ///
    /// let schema = Iri::parse("https://schema.org/").unwrap();
    /// let name = schema.concat("name").unwrap();
    /// assert_eq!(name, "https://schema.org/name");
    /// assert_eq!(name.path().as_str(), "/name");
    /// assert!(schema.concat("a b").is_err());
    /// ```
    ///
    /// # Errors
    ///
    /// A [`ParseError`] that holds the joined text, with the error that `parse` of it gives.
    ///
    /// # Panics
    ///
    /// When the joined text would be longer than `isize::MAX` bytes, as `String` does, which a 32-bit target can reach.
    pub fn concat(&self, suffix: &str) -> Result<Identifier<String, C, F>, ParseError<String>> {
        let text = self.as_str();
        let layout = self.layout;
        let from = text.len();
        let mut joined = String::with_capacity(from + suffix.len());
        joined.push_str(text);
        joined.push_str(suffix);
        let path = self.parsed().path();
        let resumable = layout.path_end() < from || (path.len() >= 2 && (layout.has_scheme() || layout.has_authority() || path.contains('/')));
        let scanned = if !fits(joined.len()) {
            Err(SyntaxError::new(0, Reason::TooLong))
        } else if resumable {
            runtime::resume::<C>(joined.as_bytes(), layout, from)
        } else {
            runtime::parse::<C, F>(joined.as_bytes())
        };
        match scanned {
            // SAFETY: over a stable storage the layout of the first text fits it. `resume` keeps the ends that lie in
            // it and puts each other one before a `?` or a `#` that it saw or at the end of the text. The layout of a
            // scan of the whole text fits it.
            #[expect(unsafe_code, reason = "the layout of a scan fits its text")]
            Ok(layout) if is_stable::<S>() => Ok(unsafe { Identifier::scanned(joined, layout) }),
            Ok(layout) => Ok(Identifier::from_raw(joined, layout)),
            Err(error) => Err(ParseError::new(joined, production::<C, F>(), error)),
        }
    }
}

#[cfg(test)]
mod tests;
