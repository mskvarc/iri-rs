//! [`PortError`], why a port is no `u16`.

use core::{error::Error, fmt};

/// Why a [`Port`](crate::component::Port) is no `u16`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PortError {
    /// The port is empty, as `http://a:/` allows.
    Empty,
    /// The port is above 65535.
    OutOfRange,
}

// By hand, because a derive would bring a proc macro into every build of this crate.
impl fmt::Display for PortError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            PortError::Empty => "the port is empty",
            PortError::OutOfRange => "the port is above 65535",
        })
    }
}

// By hand, because a derive would bring a proc macro into every build of this crate.
impl Error for PortError {}
