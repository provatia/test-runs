//! The answer to a request of a test, as the test read it.

use reqwest::header::{CONTENT_TYPE, HeaderMap};
use reqwest::{Method, StatusCode};

/// What was asked for, and the answer, read whole.
#[derive(Debug, Clone, Copy)]
pub struct Exchange<'a> {
    /// The method of the request.
    pub method: &'a Method,
    /// The path of the request, without its query.
    pub path: &'a str,
    /// The status of the answer.
    pub status: StatusCode,
    /// The header fields of the answer.
    pub headers: &'a HeaderMap,
    /// The body of the answer.
    pub body: &'a [u8],
}

impl Exchange<'_> {
    /// The media type of the answer, without parameters; empty when it names
    /// none, or one that is not visible ASCII.
    #[must_use]
    pub fn content_type(&self) -> &str {
        self.headers
            .get(CONTENT_TYPE)
            // A value that is not visible ASCII is no media type a
            // description names, so it is reported as undescribed.
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.split(';').next())
            .unwrap_or_default()
            .trim()
    }
}
