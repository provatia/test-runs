//! What a request can fail with, and the problem details document of a
//! refusal.

use std::fmt;

use reqwest::StatusCode;
use serde::{Deserialize, Deserializer};
use thiserror::Error;

use crate::identifiers::{DeliveryId, EventPosition, TestId};

/// Defines [`ProblemCode`] with the code of each variant.
macro_rules! problem_codes {
    ($($(#[$attribute:meta])* $variant:ident = $code:literal,)*) => {
        /// The condition of a problem, whose meaning
        /// `docs/kernel-api/conventions.md` gives: one that a user of this
        /// client tells apart, or any other as [`ProblemCode::Other`], so
        /// that a refusal is read whatever its code.
        ///
        /// # Examples
        ///
        /// ```
        /// use provatia_kernel_client::ProblemCode;
        ///
        /// let known: ProblemCode = serde_json::from_str(r#""not_found""#)?;
        /// assert_eq!(known, ProblemCode::NotFound);
        /// let added: ProblemCode = serde_json::from_str(r#""code_added_later""#)?;
        /// assert_eq!(added.as_str(), "code_added_later");
        /// # Ok::<(), serde_json::Error>(())
        /// ```
        #[derive(Debug, Clone, PartialEq, Eq)]
        #[non_exhaustive]
        pub enum ProblemCode {
            $($(#[$attribute])* $variant,)*
            /// Any other code.
            Other(String),
        }

        impl ProblemCode {
            /// The code's text in a problem details document.
            #[must_use]
            pub fn as_str(&self) -> &str {
                match self {
                    $(Self::$variant => $code,)*
                    Self::Other(code) => code,
                }
            }
        }

        impl From<String> for ProblemCode {
            fn from(code: String) -> Self {
                match code.as_str() {
                    $($code => Self::$variant,)*
                    _ => Self::Other(code),
                }
            }
        }

        /// The code of each variant but [`ProblemCode::Other`].
        #[cfg(test)]
        const KNOWN_CODES: &[&str] = &[$($code,)*];
    };
}

problem_codes! {
    /// No credential, or one that is unknown, revoked, or expired;
    /// `WWW-Authenticate` holds the challenge.
    Unauthenticated = "unauthenticated",
    /// The operator has suspended the tenant, or is deleting it: every request
    /// with its credential is refused, whatever it asks.
    TenantSuspended = "tenant_suspended",
    /// No endpoint or resource at the path, or an identifier of another type,
    /// whose expected type `detail` states.
    NotFound = "not_found",
    /// A resource was changed since the client read it.
    PreconditionFailed = "precondition_failed",
    /// The path holds another content object or an asset.
    PathInUse = "path_in_use",
    /// Content of the same kind already has the QTI identifier.
    QtiIdentifierInUse = "qti_identifier_in_use",
    /// The version to store follows one that is no longer the latest of its
    /// content object.
    StaleVersion = "stale_version",
    /// A delivery or a test version references a version of the content to
    /// delete, which `referenced_by` lists, or a delivery whose removal is in
    /// progress does.
    ContentInUse = "content_in_use",
    /// The delivery is closed, so it starts no new attempt, and its end and
    /// its keys of Safe Exam Browser do not change.
    DeliveryClosed = "delivery_closed",
    /// The attempt is completed.
    AttemptNotInProgress = "attempt_not_in_progress",
    /// The attempt is suspended, so it accepts no change but its resumption,
    /// termination, or time granted.
    AttemptSuspended = "attempt_suspended",
    /// The attempt is not suspended, so it cannot be resumed.
    AttemptNotSuspended = "attempt_not_suspended",
    /// The timed unit granted time has ended, the candidate has left it for
    /// good, or the attempt does not present it.
    TimedUnitEnded = "timed_unit_ended",
    /// An attempt of the delivery has started, so its schedule does not
    /// change.
    AttemptStarted = "attempt_started",
    /// Request fields are missing or invalid; `errors` names each.
    InvalidRequest = "invalid_request",
    /// The submitted document does not validate; `errors` lists each
    /// diagnostic.
    InvalidContent = "invalid_content",
    /// The test version uses a feature the kernel does not deliver, which
    /// `detail` names; `errors` lists each use of `qti-custom-interaction` and
    /// `qti-custom-operator`.
    ContentNotDeliverable = "content_not_deliverable",
    /// A CAT engine or its token endpoint is at an address the kernel does not
    /// call: one without `https`, or an internal one.
    CatEngineRefused = "cat_engine_refused",
    /// The item pool a CAT engine reports for an adaptive section differs from
    /// the items the section references; `errors` names each item.
    ItemPoolMismatch = "item_pool_mismatch",
    /// The idempotency key was used for a different request within 24 hours.
    IdempotencyKeyReused = "idempotency_key_reused",
    /// The kernel failed; the request may be repeated.
    InternalError = "internal_error",
    /// A CAT engine or its token endpoint could not be reached, or did not
    /// accept a call; the request may be repeated.
    CatEngineFailed = "cat_engine_failed",
}

impl<'de> Deserialize<'de> for ProblemCode {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer).map(Self::from)
    }
}

impl fmt::Display for ProblemCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// An RFC 9457 problem details document, with the kernel's stable code.
///
/// # Examples
///
/// ```
/// use provatia_kernel_client::{Problem, ProblemCode};
/// use reqwest::StatusCode;
///
/// let problem: Problem = serde_json::from_str(
///     r#"{ "type": "about:blank", "title": "Not Found", "status": 404, "code": "not_found",
///          "detail": "no such delivery" }"#,
/// )?;
/// assert_eq!((problem.status, problem.code), (StatusCode::NOT_FOUND, ProblemCode::NotFound));
/// assert!(problem.errors.is_empty());
/// # Ok::<(), serde_json::Error>(())
/// ```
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
    pub errors: Vec<ProblemEntry>,
    /// With `position_expired`: the position of the event log to read after
    /// once the resources are read again.
    pub position: Option<EventPosition>,
    /// With `content_in_use`: what references the content a deletion would
    /// remove, boxed so that every other problem, which names none, stays
    /// small.
    pub referenced_by: Option<Box<ReferencedBy>>,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({}): {}", self.code, self.status, self.detail)
    }
}

/// An entry of a problem's `errors`: a field of the request, or a file of
/// submitted content and the place in it, with what is wrong there.
#[derive(Debug, Deserialize)]
pub struct ProblemEntry {
    /// The parameter's name, or a JSON pointer to the member, for a field.
    pub field: Option<String>,
    /// The file's path in a package or a root, for a file.
    pub file: Option<String>,
    /// The line of the place, counted from 1, when the fault has one.
    pub line: Option<u32>,
    /// The column of the place, counted from 1 in characters, when the
    /// fault has one.
    pub column: Option<u32>,
    /// What is wrong.
    pub detail: String,
}

/// What references content a deletion would remove, each list holding at
/// most 100, the problem's detail counting the rest.
#[derive(Debug, Deserialize)]
pub struct ReferencedBy {
    /// The deliveries of a version of the content, or of a test version
    /// that pins one.
    pub deliveries: Vec<DeliveryId>,
    /// The test versions that pin a version of the content.
    pub test_versions: Vec<PinningTestVersion>,
}

/// A test version that pins a version of content.
#[derive(Debug, Deserialize)]
pub struct PinningTestVersion {
    /// The test.
    pub test: TestId,
    /// The number of its version.
    pub version: u32,
}

/// A request that did not succeed: refused by the kernel, or failed on the
/// way to it or back.
///
/// # Examples
///
/// ```no_run
/// use provatia_kernel_client::{AttemptId, Client, ProblemCode, RequestError};
///
/// # async fn example(client: &Client, attempt: &AttemptId) {
/// match client.get_result(attempt).await {
///     Ok(result) => println!("{:?}", result.test_outcomes),
///     Err(RequestError::Problem(problem))
///         if problem.code == ProblemCode::NotFound =>
///     {
///         println!("the attempt is not completed");
///     }
///     Err(error) => eprintln!("{error}"),
/// }
/// # }
/// ```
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The codes of the committed OpenAPI document, which the kernel's
    /// output is compared with.
    fn documented_codes() -> Vec<String> {
        let document: serde_json::Value =
            serde_json::from_str(include_str!("../../../docs/kernel-api/openapi.json"))
                .expect("the committed OpenAPI document is JSON");
        let codes = &document["components"]["schemas"]["Code"]["enum"];
        serde_json::from_value(codes.clone()).expect("the document lists the problem codes")
    }

    #[test]
    fn each_variant_is_a_documented_code() {
        let documented = documented_codes();
        for code in KNOWN_CODES {
            assert!(
                documented.iter().any(|documented| documented == code),
                "{code}"
            );
        }
    }
}
