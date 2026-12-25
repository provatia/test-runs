//! The responses several endpoints answer with, as the description lists
//! them.

use std::collections::BTreeMap;

use axum::http::StatusCode;
use provatia_api::responses::{challenged, described, unauthenticated, unavailable};
use utoipa::IntoResponses;
use utoipa::openapi::RefOr;
use utoipa::openapi::response::Response as DescribedResponse;

/// The description of the 500 response of every endpoint.
const INTERNAL_ERROR: &str = "The kernel failed; the request may be repeated: `internal_error`";
/// The description of the 503 response of every endpoint that takes a
/// tenant's secret.
const TEMPORARILY_UNAVAILABLE: &str = "The kernel instance cannot tell whether the tenant is \
    suspended, did not record within 15 minutes what the request stored, or the database did not \
    answer in time; the request may be repeated: `temporarily_unavailable`";
/// The description of the 503 response of every endpoint that takes the
/// operator credential.
const DATABASE_UNAVAILABLE: &str =
    "The database did not answer in time; the request may be repeated: `temporarily_unavailable`";
/// The problem responses of every endpoint that takes an API credential:
/// 401, 403, 500, and 503.
#[derive(Debug)]
pub(crate) struct ApiCredentialProblems;

impl IntoResponses for ApiCredentialProblems {
    fn responses() -> BTreeMap<String, RefOr<DescribedResponse>> {
        BTreeMap::from([
            unauthenticated("No valid API credential: `unauthenticated`"),
            challenged(
                StatusCode::FORBIDDEN,
                "The credential lacks the scope the operation's security requirement names: \
                 `missing_scope`; or its tenant is suspended: `tenant_suspended`",
                "The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for \
                 `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs",
            ),
            described(StatusCode::INTERNAL_SERVER_ERROR, INTERNAL_ERROR),
            unavailable(TEMPORARILY_UNAVAILABLE),
        ])
    }
}

/// The problem responses of the endpoints whose requests wait for a turn of
/// [`Turns`](crate::content::turns::Turns): those of
/// [`ApiCredentialProblems`], and for a 503 that the turn did not come.
#[derive(Debug)]
pub(crate) struct ContentTurnProblems;

impl IntoResponses for ContentTurnProblems {
    fn responses() -> BTreeMap<String, RefOr<DescribedResponse>> {
        let mut responses = ApiCredentialProblems::responses();
        responses.extend([unavailable(
            "As for every endpoint; or the kernel instance was at work on other content for 10 seconds: \
             `temporarily_unavailable`",
        )]);
        responses
    }
}

/// The problem responses of every endpoint that takes a candidate session
/// token: 401, 403, 500, and 503.
#[derive(Debug)]
pub(crate) struct CandidateSessionTokenProblems;

impl IntoResponses for CandidateSessionTokenProblems {
    fn responses() -> BTreeMap<String, RefOr<DescribedResponse>> {
        BTreeMap::from([
            unauthenticated("No valid candidate session token: `unauthenticated`"),
            challenged(
                StatusCode::FORBIDDEN,
                "The tenant of the candidate session token is suspended, or the attempt is open in a delivery \
                 taken in Safe Exam Browser and the request carries not the hashes of its keys, which suspends \
                 an attempt in progress: `tenant_suspended`, `safe_exam_browser_required`",
                "For `tenant_suspended`, the `Bearer` challenge of RFC 6750, section 3, whose realm is \
                 `candidate_session_token`",
            ),
            described(StatusCode::INTERNAL_SERVER_ERROR, INTERNAL_ERROR),
            unavailable(TEMPORARILY_UNAVAILABLE),
        ])
    }
}

/// [`CandidateSessionTokenProblems`], of the endpoint that starts a break,
/// which refuses one not granted with 403 too.
#[derive(Debug)]
pub(crate) struct BreakProblems;

impl IntoResponses for BreakProblems {
    fn responses() -> BTreeMap<String, RefOr<DescribedResponse>> {
        let mut responses = CandidateSessionTokenProblems::responses();
        responses.extend([challenged(
            StatusCode::FORBIDDEN,
            "The PNP document of the attempt grants its candidate no breaks, the tenant of the candidate session \
             token is suspended, or the attempt is open in a delivery taken in Safe Exam Browser and the request \
             carries not the hashes of its keys, which suspends an attempt in progress: `breaks_not_granted`, \
             `tenant_suspended`, `safe_exam_browser_required`",
            "For `tenant_suspended`, the `Bearer` challenge of RFC 6750, section 3, whose realm is \
             `candidate_session_token`",
        )]);
        responses
    }
}

/// The problem responses of every endpoint that takes the operator
/// credential: 401, 500, and 503.
#[derive(Debug)]
pub(crate) struct OperatorCredentialProblems;

impl IntoResponses for OperatorCredentialProblems {
    fn responses() -> BTreeMap<String, RefOr<DescribedResponse>> {
        BTreeMap::from([
            unauthenticated("Not the operator credential: `unauthenticated`"),
            described(StatusCode::INTERNAL_SERVER_ERROR, INTERNAL_ERROR),
            unavailable(DATABASE_UNAVAILABLE),
        ])
    }
}

/// The problem response of an endpoint that takes no credential: 500.
#[derive(Debug)]
pub(crate) struct InternalErrorProblem;

impl IntoResponses for InternalErrorProblem {
    fn responses() -> BTreeMap<String, RefOr<DescribedResponse>> {
        BTreeMap::from([described(StatusCode::INTERNAL_SERVER_ERROR, INTERNAL_ERROR)])
    }
}
