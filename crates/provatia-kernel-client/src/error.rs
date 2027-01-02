//! What a request can fail with, and the problem details document of a
//! refusal.

use std::fmt;

use reqwest::StatusCode;
use serde::{Deserialize, Deserializer};
use thiserror::Error;

use crate::identifiers::EventPosition;
use crate::messages::{IdentifiersInUse, Invalid, ProblemCode, ReferencedBy};

/// An RFC 9457 problem details document, with the kernel's stable code.
#[derive(Debug, Deserialize)]
pub struct Problem {
    /// The HTTP status, a 4xx or 5xx.
    #[serde(deserialize_with = "status_code")]
    pub status: StatusCode,
    /// The condition, the same wherever it occurs.
    pub code: ProblemCode,
    /// What went wrong with this request.
    pub detail: String,
    /// Each invalid field, or each diagnostic of submitted content, when
    /// the kernel lists them.
    #[serde(default)]
    pub errors: Vec<Invalid>,
    /// With `position_expired`: the position of the event log to read after
    /// once the resources are read again.
    pub position: Option<EventPosition>,
    /// With `content_in_use`: what references the content a deletion would
    /// remove, boxed so that every other problem, which names none, stays
    /// small.
    pub referenced_by: Option<Box<ReferencedBy>>,
    /// With `qti_identifier_in_use` of a package: its documents that differ
    /// from the content with their QTI identifiers, boxed likewise.
    pub identifiers_in_use: Option<Box<IdentifiersInUse>>,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({}): {}", self.code, self.status, self.detail)
    }
}

/// A request that did not succeed: refused by the kernel, or failed on the
/// way to it or back.
#[derive(Debug, Error)]
pub enum RequestError {
    /// The kernel refused the request with a problem details document.
    #[error("{0}")]
    Problem(Problem),
    /// The kernel answered with a status and media type the API does not
    /// describe.
    #[error("unexpected response with status {status}: {excerpt}")]
    UnexpectedResponse {
        /// The HTTP status; the API describes no response with this status
        /// and media type.
        status: StatusCode,
        /// The body's first kibibyte, with invalid UTF-8 replaced and `…`
        /// added when it was cut.
        excerpt: String,
    },
    /// The body of a success or of a problem details document is longer
    /// than the client reads of it.
    #[error("the body of the response with status {status} is too large")]
    OversizedBody {
        /// The HTTP status of the oversized response.
        status: StatusCode,
    },
    /// The body of a success or of a problem details document is not the
    /// representation the API describes.
    #[error("the body of the response with status {status} is not what was asked for")]
    MalformedBody {
        /// The HTTP status of the malformed response.
        status: StatusCode,
        /// Why the body cannot be read.
        #[source]
        error: serde_json::Error,
    },
    /// The request could not be sent or its response read.
    #[error("the request failed")]
    Transport(#[source] reqwest::Error),
}

impl RequestError {
    /// Whether the kernel refused the request, and so did not carry it out,
    /// unlike a failure of its own or no answer.
    #[must_use]
    pub fn is_refusal(&self) -> bool {
        self.problem()
            .is_some_and(|problem| problem.status.is_client_error())
    }

    /// Whether the kernel did not carry the request out: it refused it, or no
    /// connection to it came about. After any other failure it may have.
    #[must_use]
    pub fn is_not_carried_out(&self) -> bool {
        self.is_refusal() || self.is_unsent()
    }

    /// Whether no connection came about to send the request through.
    pub(crate) fn is_unsent(&self) -> bool {
        matches!(self, Self::Transport(error) if error.is_connect())
    }

    /// Whether the kernel's answer was lost on its way: the connection broke,
    /// or a proxy answered in the kernel's place that it got none, with the
    /// status 502 or 504 and no problem of the kernel's.
    pub(crate) fn is_lost(&self) -> bool {
        match self {
            Self::Transport(_) => !self.is_unsent(),
            Self::Problem(_) => false,
            Self::UnexpectedResponse { status, .. }
            | Self::OversizedBody { status }
            | Self::MalformedBody { status, .. } => {
                matches!(
                    *status,
                    StatusCode::BAD_GATEWAY | StatusCode::GATEWAY_TIMEOUT
                )
            }
        }
    }

    /// Whether the failure is of this request alone, so that another may
    /// succeed: the kernel refused it, failed on it with the status 500, or
    /// answered what cannot be read. No other succeeds where nothing answers,
    /// where the kernel refuses the credential, with the status 401, or where
    /// it, or a proxy before it, answers that it cannot be served now, with the
    /// status 502, 503, or 504.
    #[must_use]
    pub fn is_of_one_request(&self) -> bool {
        match self {
            Self::Problem(Problem { status, .. }) | Self::UnexpectedResponse { status, .. } => {
                *status == StatusCode::INTERNAL_SERVER_ERROR
                    || (status.is_client_error() && *status != StatusCode::UNAUTHORIZED)
            }
            Self::OversizedBody { .. } | Self::MalformedBody { .. } => true,
            Self::Transport(_) => false,
        }
    }

    /// Whether the kernel refused the request whatever it asked, since the
    /// operator has suspended the tenant.
    #[must_use]
    pub fn is_suspension(&self) -> bool {
        self.is_refused_with(&ProblemCode::TenantSuspended)
    }

    /// Whether the kernel refused the request with the code `code`.
    #[must_use]
    pub fn is_refused_with(&self, code: &ProblemCode) -> bool {
        self.problem().is_some_and(|problem| problem.code == *code)
    }

    /// The position to read the event log after once the resources are read
    /// again, when the kernel refused the position given since events after it
    /// are deleted.
    #[must_use]
    pub fn position_to_go_on_after(&self) -> Option<&EventPosition> {
        self.problem()?.position.as_ref()
    }

    /// The problem the kernel answered with, if it answered with one.
    #[must_use]
    pub fn problem(&self) -> Option<&Problem> {
        match self {
            Self::Problem(problem) => Some(problem),
            _ => None,
        }
    }
}

fn status_code<'de, D: Deserializer<'de>>(deserializer: D) -> Result<StatusCode, D::Error> {
    StatusCode::from_u16(u16::deserialize(deserializer)?).map_err(serde::de::Error::custom)
}
