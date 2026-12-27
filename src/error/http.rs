//! [`HttpUriError`], why an identifier is no `http::Uri`.

use core::{error::Error, fmt};

/// Why an identifier converts into no `http::Uri` of http 1.
///
/// Where http refuses a component, or the components together, [`source`](Error::source) gives its error. Where http
/// would take the components and read them as another reference, there is no source.
#[derive(Debug)]
pub struct HttpUriError {
    /// The error of http, or `None` where the reference has an empty path that http would read as `/`.
    source: Option<http::Error>,
}

impl HttpUriError {
    /// The error of a reference whose empty path http has no form for.
    pub(crate) const EMPTY_PATH: HttpUriError = HttpUriError { source: None };

    /// The refusal of http.
    pub(crate) fn refused(error: impl Into<http::Error>) -> HttpUriError {
        HttpUriError { source: Some(error.into()) }
    }
}

// By hand, because a derive would bring a proc macro into every build of this crate.
impl fmt::Display for HttpUriError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.source {
            Some(_) => "http refuses the identifier",
            None => "http has no form for a reference with an empty path and no authority",
        })
    }
}

// By hand, because a derive would bring a proc macro into every build of this crate.
impl Error for HttpUriError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.source.as_ref().map(http::Error::get_ref)
    }
}
