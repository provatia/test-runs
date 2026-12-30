//! The refusals of a request that the kernel's API and the assessment
//! platform's answer alike, each of which a service answers with the problem
//! of its own code for the condition.

use std::str::FromStr;
use std::time::Duration;

use axum::http::Method;
use serde::Serialize;
use thiserror::Error;
use utoipa::ToSchema;

use crate::identifier::ResourceIdError;

/// A request refused for a condition both APIs share.
#[derive(Debug, Error)]
pub enum RequestError {
    /// The path, the query, or the body cannot be decoded, as the text
    /// says: `malformed_request`.
    #[error("{0}")]
    Malformed(String),
    /// The body cannot be read, as when the client stops sending it:
    /// `malformed_request`.
    #[error("the body cannot be read")]
    Unreadable(#[source] axum::Error),
    /// Nothing of the body arrived for the time given: `request_timeout`.
    #[error("nothing of the body arrived for {} s; the request may be sent again", .0.as_secs())]
    Silent(Duration),
    /// A JSON body or a QTI document did not arrive within the time given:
    /// `request_timeout`.
    #[error("the body was not received within {} s; the request may be sent again", .0.as_secs())]
    Late(Duration),
    /// A package or a file did not arrive within the time given:
    /// `body_too_slow`.
    #[error("the body was not received within {} s: it is too long for this connection", .0.as_secs())]
    Slow(Duration),
    /// The body is not JSON: `malformed_request`.
    #[error("the body is not JSON")]
    NotJson(#[source] serde_json::Error),
    /// The body nests arrays and objects deeper than
    /// [`MAX_NESTING_LEVELS`](crate::MAX_NESTING_LEVELS):
    /// `malformed_request`.
    #[error(
        "the body nests arrays and objects deeper than {} levels",
        crate::MAX_NESTING_LEVELS
    )]
    TooDeep,
    /// The body holds more than [`MAX_VALUES`](crate::MAX_VALUES):
    /// `malformed_request`.
    #[error("the body holds more than {} values", crate::MAX_VALUES)]
    TooManyValues,
    /// The path names no resource of the API, saying why: `not_found`.
    #[error("{0}")]
    NotFound(ResourceIdError),
    /// No endpoint at the path takes the method: `method_not_allowed`.
    #[error("no endpoint of the API at {path} takes {method}")]
    MethodNotAllowed {
        /// The method of the request.
        method: Method,
        /// The path of the request.
        path: String,
    },
    /// The body is longer than the endpoint takes: `body_too_large`.
    #[error("the body is longer than this endpoint takes")]
    TooLarge,
    /// The body is not declared in the media type the endpoint takes, which
    /// `expected` describes; a `PATCH` endpoint names the patch format it
    /// takes in `accept_patch`: `unsupported_media_type`.
    #[error("{expected}")]
    UnsupportedMediaType {
        /// What the endpoint takes, as the problem's detail says it.
        expected: &'static str,
        /// The media type of the patch format a `PATCH` endpoint takes,
        /// which its refusal names in the header `Accept-Patch` (RFC 5789,
        /// section 2.2).
        accept_patch: Option<&'static str>,
    },
    /// A change carries no `If-Match`, which every change by merge patch
    /// needs: `precondition_required`.
    #[error("a change needs If-Match, naming the ETag of the resource as it was read")]
    PreconditionRequired,
    /// The resource was changed since the client read it: its entity tag is
    /// none the request's `If-Match` names: `precondition_failed`.
    #[error("the resource was changed since it was read; read it again")]
    PreconditionFailed,
    /// Fields of the request are missing or invalid, each listed:
    /// `invalid_request`.
    #[error("the request has invalid fields, which errors lists")]
    Invalid(Vec<InvalidField>),
    /// Work run off the asynchronous workers did not complete, as when it
    /// panicked: the service failed.
    #[error("work run off the asynchronous workers did not complete")]
    Interrupted(#[source] tokio::task::JoinError),
}

impl RequestError {
    /// The code the condition is answered with, or `None` for work that did
    /// not complete, which is the service's own failure.
    #[must_use]
    pub const fn code(&self) -> Option<RequestCode> {
        Some(match self {
            Self::Malformed(_)
            | Self::Unreadable(_)
            | Self::NotJson(_)
            | Self::TooDeep
            | Self::TooManyValues => RequestCode::MalformedRequest,
            Self::NotFound(_) => RequestCode::NotFound,
            Self::MethodNotAllowed { .. } => RequestCode::MethodNotAllowed,
            Self::Silent(_) | Self::Late(_) => RequestCode::RequestTimeout,
            Self::TooLarge => RequestCode::BodyTooLarge,
            Self::Slow(_) => RequestCode::BodyTooSlow,
            Self::UnsupportedMediaType { .. } => RequestCode::UnsupportedMediaType,
            Self::PreconditionRequired => RequestCode::PreconditionRequired,
            Self::PreconditionFailed => RequestCode::PreconditionFailed,
            Self::Invalid(_) => RequestCode::InvalidRequest,
            Self::Interrupted(_) => return None,
        })
    }
}

/// The code of a condition both APIs share, which each service answers
/// with the variant of the same name among its own codes, and the same
/// status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestCode {
    /// `malformed_request`, answered with 400.
    MalformedRequest,
    /// `not_found`, answered with 404.
    NotFound,
    /// `method_not_allowed`, answered with 405.
    MethodNotAllowed,
    /// `request_timeout`, answered with 408.
    RequestTimeout,
    /// `precondition_failed`, answered with 412.
    PreconditionFailed,
    /// `body_too_large`, answered with 413.
    BodyTooLarge,
    /// `body_too_slow`, answered with 413.
    BodyTooSlow,
    /// `unsupported_media_type`, answered with 415.
    UnsupportedMediaType,
    /// `invalid_request`, answered with 422.
    InvalidRequest,
    /// `precondition_required`, answered with 428.
    PreconditionRequired,
}

/// One invalid field of a request: a query parameter by its name, or a
/// member of the body by its JSON pointer. It is serialised as an entry of
/// a problem document's `errors`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct InvalidField {
    /// The parameter's name, or a JSON pointer to the member.
    pub field: String,
    /// What is wrong with it.
    pub detail: String,
}

impl InvalidField {
    /// The entry of the field `field`, with what is wrong with it.
    #[must_use]
    pub fn new(field: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            detail: detail.into(),
        }
    }
}

/// The identifier written as `text` in a request's path. One of another
/// type, or one that is malformed, names no resource: it is refused as not
/// found, saying which type was expected.
///
/// # Errors
///
/// Refuses `text` as [`RequestError::NotFound`].
pub fn from_path<T: FromStr<Err = ResourceIdError>>(text: &str) -> Result<T, RequestError> {
    text.parse().map_err(RequestError::NotFound)
}
