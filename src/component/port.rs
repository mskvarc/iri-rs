//! [`Port`], the port of an authority.

use crate::{
    charset::Unicode,
    error::{Component, PortError, SyntaxError},
    scan::{class::DIGIT, kernels::scalar::table, text::invalid},
};

/// The port of an authority, after the `:` that follows the host: `port = *DIGIT` (RFC 3986 section 3.2.3). It may be
/// empty, and it keeps its leading zeros as written.
///
/// `==` and `Hash` compare the digits as written, as those of every component but the scheme do, so `80` and `080`
/// differ. A port has no order, because the order of the digits as text would put `80` after `443`, and an order of the
/// numbers would call `80` and `080` equal where `==` does not. Convert both to `u16` to compare the numbers.
///
/// ```
/// use iri_rs::{component::Port, error::PortError};
///
/// assert_eq!(u16::try_from(Port::parse("0080").unwrap()), Ok(80));
/// assert_eq!(
///     u16::try_from(Port::parse("").unwrap()),
///     Err(PortError::Empty)
/// );
/// assert_eq!(
///     u16::try_from(Port::parse("65536").unwrap()),
///     Err(PortError::OutOfRange)
/// );
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Port<'a> {
    /// The digits as written.
    text: &'a str,
}

impl<'a> Port<'a> {
    /// The port over `text`, which this crate has checked.
    #[inline]
    pub(crate) const fn new(text: &'a str) -> Port<'a> {
        Port { text }
    }

    /// Parses `text` as a port, keeping it as written.
    ///
    /// # Errors
    ///
    /// [`InvalidCharacter`](crate::error::Reason::InvalidCharacter) at the first character that is not a digit.
    pub const fn parse(text: &'a str) -> Result<Port<'a>, SyntaxError> {
        let bytes = text.as_bytes();
        let end = table::<DIGIT>(bytes, 0);
        if end == bytes.len() {
            Ok(Port::new(text))
        } else {
            Err(invalid::<Unicode>(bytes, end, Component::Port))
        }
    }

    /// The digits as written.
    #[inline]
    #[must_use]
    pub const fn as_str(&self) -> &'a str {
        self.text
    }
}

/// The port number, leading zeros ignored.
impl TryFrom<Port<'_>> for u16 {
    type Error = PortError;

    fn try_from(port: Port<'_>) -> Result<u16, PortError> {
        if port.text.is_empty() {
            return Err(PortError::Empty);
        }
        let mut value: u16 = 0;
        for byte in port.text.bytes() {
            let digit = byte.wrapping_sub(b'0');
            if digit > 9 {
                return Err(PortError::OutOfRange);
            }
            value = value
                .checked_mul(10)
                .and_then(|value| value.checked_add(u16::from(digit)))
                .ok_or(PortError::OutOfRange)?;
        }
        Ok(value)
    }
}

#[cfg(test)]
mod tests;
