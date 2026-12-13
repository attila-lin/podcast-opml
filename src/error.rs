//! Error types returned by [`crate::OpmlDocument`] parsing and serialization.

/// Convenience result alias using [`Error`].
pub type Result<T> = std::result::Result<T, Error>;

/// Errors produced while parsing or writing OPML documents.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Input exceeded the configured byte limit (`ParseOptions::max_bytes`).
    #[error("input exceeds maximum allowed size of {limit} bytes")]
    InputTooLarge {
        /// Configured byte ceiling.
        limit: usize,
    },

    /// XML nesting exceeded the configured depth limit (`ParseOptions::max_depth`).
    #[error("XML nesting depth exceeds maximum of {limit}")]
    NestingTooDeep {
        /// Configured depth ceiling.
        limit: usize,
    },

    /// Outline element count exceeded `ParseOptions::max_outlines`.
    #[error("outline count exceeds maximum of {limit}")]
    TooManyOutlines {
        /// Configured outline ceiling.
        limit: usize,
    },

    /// A `<!DOCTYPE>` declaration was rejected (either disallowed or containing entity definitions).
    #[error("disallowed or unsafe DOCTYPE declaration: {reason}")]
    UnsafeDoctype {
        /// Human-readable reason the DOCTYPE was rejected.
        reason: &'static str,
    },

    /// Document did not contain a valid `<opml>` root or was truncated before EOF.
    #[error("malformed OPML document: {0}")]
    MalformedDocument(&'static str),

    /// Input bytes were not valid UTF-8.
    #[error("invalid UTF-8 input: {0}")]
    InvalidUtf8(#[from] std::str::Utf8Error),

    /// Underlying XML reader/writer error.
    #[error("XML error: {0}")]
    Xml(#[from] quick_xml::Error),

    /// Underlying XML attribute decoding error.
    #[error("XML attribute error: {0}")]
    Attr(#[from] quick_xml::events::attributes::AttrError),

    /// Underlying XML entity unescaping error.
    #[error("XML escape error: {0}")]
    Escape(#[from] quick_xml::escape::EscapeError),

    /// Underlying XML character encoding error.
    #[error("XML encoding error: {0}")]
    Encoding(#[from] quick_xml::encoding::EncodingError),

    /// Underlying I/O error while writing XML.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}
