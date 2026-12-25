//! Errors as RFC 9457 problem details documents, each with a stable `code`,
//! and the problem responses that several endpoints describe alike.

mod responses;

use std::fmt::Write;
use std::num::NonZeroU32;
use std::time::Duration;

use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use provatia_api::{
    BearerError, InvalidField, ProblemHeader, RequestCode, RequestError, UNAVAILABLE_RETRY_AFTER,
    capped, note_omitted, problem_response,
};
use provatia_qti::{Diagnostic, Position};
use provatia_service::telemetry::RefusalCode;
use provatia_service::{is_database_unavailable, log};
use serde::Serialize;
use serde_json::{Value, json};
use utoipa::ToSchema;

pub(crate) use self::responses::{
    ApiCredentialProblems, BreakProblems, CandidateSessionTokenProblems, ContentTurnProblems,
    InternalErrorProblem, OperatorCredentialProblems,
};
use crate::id::{DeliveryId, TestId};
use crate::storage::NamingLate;
use crate::tenancy::TenantLookupError;

/// An error the API answers with.
#[derive(Debug)]
pub(crate) struct ApiError {
    code: Code,
    detail: String,
    errors: Vec<Invalid>,
    current_revision: Option<i32>,
    /// In milliseconds, the runtime's precision, up to 49 days, which keeps
    /// the problem small.
    milliseconds_until_allowed: Option<NonZeroU32>,
    /// Boxed, so that every other problem, which carries none, stays small.
    unanswered_items: Option<Box<UnansweredItems>>,
    position: Option<Box<str>>,
    /// Boxed, so that every other problem, which carries none, stays small.
    referenced_by: Option<Box<ReferencedBy>>,
    /// A header the response carries besides its media type, boxed as
    /// `referenced_by` is.
    header: Option<Box<ProblemHeader>>,
    /// Whether the database or the object store failed.
    service_failed: bool,
}

/// The numbers of the questions a problem names as not answered.
#[derive(Debug)]
struct UnansweredItems(Vec<usize>);

impl ApiError {
    /// A problem with the `code` of its condition and a `detail` for this
    /// occurrence.
    #[must_use]
    pub(crate) fn new(code: Code, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
            errors: Vec::new(),
            current_revision: None,
            milliseconds_until_allowed: None,
            unanswered_items: None,
            position: None,
            referenced_by: None,
            header: None,
            service_failed: false,
        }
    }

    /// The problem reporting the current revision of the item session a
    /// stale change was based on.
    #[must_use]
    pub(crate) fn with_current_revision(mut self, revision: i32) -> Self {
        self.current_revision = Some(revision);
        self
    }

    /// The problem reporting how long the candidate waits before a
    /// minimum time allows what they asked for: `wait`, which the runtime
    /// measures to the millisecond.
    #[must_use]
    pub(crate) fn with_seconds_until_allowed(mut self, wait: Duration) -> Self {
        let milliseconds = u32::try_from(wait.as_millis()).unwrap_or(u32::MAX);
        self.milliseconds_until_allowed = NonZeroU32::new(milliseconds);
        self
    }

    /// The problem naming the items that are not answered, by the numbers of
    /// their questions in the test.
    #[must_use]
    pub(crate) fn with_unanswered_items(mut self, numbers: Vec<usize>) -> Self {
        self.unanswered_items = Some(Box::new(UnansweredItems(numbers)));
        self
    }

    /// The problem reporting the position to read the event log after once
    /// the client has read the resources again.
    #[must_use]
    pub(crate) fn with_position(mut self, position: String) -> Self {
        self.position = Some(position.into());
        self
    }

    /// The problem answered with the header `Accept-Patch`, which names
    /// `media_type`, the patch format the endpoint takes.
    #[must_use]
    fn with_accept_patch(mut self, media_type: &'static str) -> Self {
        self.header = Some(Box::new(ProblemHeader::AcceptPatch(media_type)));
        self
    }

    /// The problem asking the client to repeat the request after `wait`.
    #[must_use]
    pub(crate) fn with_retry_after(mut self, wait: Duration) -> Self {
        self.header = Some(Box::new(ProblemHeader::RetryAfter(wait)));
        self
    }

    /// The problem answered with the `Bearer` challenge of `realm` in the
    /// header `WWW-Authenticate`, with `error` when there is one to report.
    #[must_use]
    pub(crate) fn with_challenge(
        mut self,
        realm: &'static str,
        error: Option<BearerError>,
    ) -> Self {
        self.header = Some(Box::new(ProblemHeader::Challenge { realm, error }));
        self
    }

    /// The problem listing the resources that reference content to delete:
    /// the first [`MAX_ERRORS_LISTED`](provatia_api::MAX_ERRORS_LISTED) of
    /// `deliveries` and of `test_versions`, each a test and the number of its
    /// version, and the rest counted.
    #[must_use]
    pub(crate) fn with_referenced_by(
        mut self,
        deliveries: Vec<DeliveryId>,
        test_versions: Vec<(TestId, i32)>,
    ) -> Self {
        let (deliveries, omitted_deliveries) = capped(deliveries);
        let (test_versions, omitted_test_versions) = capped(
            test_versions
                .into_iter()
                .map(|(test, version)| TestVersion { test, version }),
        );
        self.referenced_by = Some(Box::new(ReferencedBy {
            deliveries,
            test_versions,
        }));
        let omitted = omitted_deliveries + omitted_test_versions;
        if omitted > 0 {
            // Writing to a string does not fail.
            let _ = write!(self.detail, "; {omitted} more are not listed");
        }
        self
    }

    /// The problem with one entry per invalid field, diagnostic, or refused
    /// response, the first
    /// [`MAX_ERRORS_LISTED`](provatia_api::MAX_ERRORS_LISTED) of `errors`
    /// listed and the rest counted.
    #[must_use]
    pub(crate) fn with_errors(mut self, errors: impl IntoIterator<Item = Invalid>) -> Self {
        let (errors, omitted) = capped(errors);
        self.errors = errors;
        self.with_omitted(omitted)
    }

    /// The problem saying that `count` further problems were found and are
    /// not listed.
    #[must_use]
    pub(crate) fn with_omitted(mut self, count: usize) -> Self {
        note_omitted(&mut self.detail, count);
        self
    }

    /// The path names no resource of this API.
    #[must_use]
    pub(crate) fn not_found(detail: impl Into<String>) -> Self {
        Self::new(Code::NotFound, detail)
    }

    /// The request's fields are invalid, as `errors` lists.
    #[must_use]
    pub(crate) fn invalid_request(errors: Vec<Invalid>) -> Self {
        Self::new(
            Code::InvalidRequest,
            "the request has invalid fields, which errors lists",
        )
        .with_errors(errors)
    }

    /// The kernel failed; the request may be repeated. `message` and
    /// `fields` say why, and are logged for the operator; the client is told
    /// nothing of them.
    #[must_use]
    pub(crate) fn internal(
        message: &str,
        fields: impl IntoIterator<Item = (&'static str, Value)>,
    ) -> Self {
        log::error(message, fields);
        Self::new(
            Code::InternalError,
            "the kernel could not complete the request",
        )
    }

    /// The database did not answer in time, as when its server is gone.
    #[must_use]
    pub(crate) fn database_unavailable() -> Self {
        Self::new(
            Code::TemporarilyUnavailable,
            "the database did not answer in time; the request may be repeated",
        )
    }

    /// The kernel cannot use data it stored, which storing it validated:
    /// the kernel failed. `stored` names the data, such as `content`, and
    /// `reason` says what is wrong with it.
    #[must_use]
    pub(crate) fn unusable_stored(stored: &str, reason: &str) -> Self {
        Self::internal(
            &format!("stored {stored} cannot be used"),
            [("reason", json!(reason))],
        )
    }

    /// Whether the problem is that the path names no resource, as when a
    /// background worker finds the attempt it claimed removed since.
    pub(crate) fn is_not_found(&self) -> bool {
        matches!(self.code, Code::NotFound)
    }

    /// Whether the problem is a failure of the database or the object
    /// store, which a later try may not meet, unlike stored data the kernel
    /// cannot use: a background worker tries again after the one and not
    /// after the other.
    pub(crate) fn is_service_failure(&self) -> bool {
        self.service_failed
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = self.code.status();
        let document = Problem {
            kind: "about:blank",
            title: status.canonical_reason().unwrap_or("Error"),
            status: status.as_u16(),
            code: self.code,
            detail: self.detail,
            errors: self.errors,
            current_revision: self.current_revision,
            unanswered_items: self.unanswered_items.map(|items| items.0),
            seconds_until_allowed: self
                .milliseconds_until_allowed
                .map(|wait| Duration::from_millis(wait.get().into()).as_secs_f64()),
            position: self.position.map(String::from),
            referenced_by: self.referenced_by.map(|referenced_by| *referenced_by),
        };
        let header = match (self.header, self.code) {
            (Some(header), _) => Some(*header),
            (None, Code::TemporarilyUnavailable) => {
                Some(ProblemHeader::RetryAfter(UNAVAILABLE_RETRY_AFTER))
            }
            (None, _) => None,
        };
        let mut response = problem_response(status, document, header);
        response
            .extensions_mut()
            .insert(RefusalCode(json!(self.code)));
        response
    }
}

impl From<RequestError> for ApiError {
    /// A refusal both APIs share, answered with the kernel's code for its
    /// condition and its causes in the detail; work that did not complete
    /// is the kernel's failure, reported to the operator.
    fn from(error: RequestError) -> Self {
        let Some(code) = error.code() else {
            return ApiError::internal(&error.to_string(), [("error", json!(log::chain(&error)))]);
        };
        let problem = ApiError::new(code.into(), log::chain(&error));
        match error {
            RequestError::Invalid(errors) => {
                problem.with_errors(errors.into_iter().map(Invalid::from))
            }
            RequestError::UnsupportedMediaType {
                accept_patch: Some(media_type),
                ..
            } => problem.with_accept_patch(media_type),
            _ => problem,
        }
    }
}

impl From<sqlx::Error> for ApiError {
    /// A database error is reported to the operator, never to the client.
    /// A database that `is_database_unavailable` tells of is answered
    /// `temporarily_unavailable`, since repeating the request may succeed;
    /// any other failure is the kernel's.
    fn from(error: sqlx::Error) -> Self {
        let problem = if is_database_unavailable(&error) {
            log::warning(
                "the database was unavailable",
                [("error", json!(log::chain(&error)))],
            );
            ApiError::database_unavailable()
        } else {
            ApiError::internal("database error", [("error", json!(log::chain(&error)))])
        };
        ApiError {
            service_failed: true,
            ..problem
        }
    }
}

impl From<TenantLookupError> for ApiError {
    /// A directory that names a database not configured is the operator's
    /// to repair.
    fn from(error: TenantLookupError) -> Self {
        match error {
            TenantLookupError::Database(error) => error.into(),
            TenantLookupError::UnknownDatabase(_) => ApiError::internal(
                "tenant directory lookup failed",
                [("error", json!(log::chain(&error)))],
            ),
        }
    }
}

impl From<object_store::Error> for ApiError {
    /// An object store error is reported to the operator, never to the
    /// client.
    fn from(error: object_store::Error) -> Self {
        ApiError {
            service_failed: true,
            ..ApiError::internal("object store error", [("error", json!(log::chain(&error)))])
        }
    }
}

impl From<NamingLate> for ApiError {
    /// Whether a commit sent before the deadline ended is not known, so the
    /// request is a failure of the database, whose objects the object store
    /// collection removes once no row names them.
    fn from(NamingLate: NamingLate) -> Self {
        ApiError {
            service_failed: true,
            ..ApiError::new(
                Code::TemporarilyUnavailable,
                "what the request stored was not recorded within 15 minutes of being written; \
                 the request may be repeated",
            )
        }
    }
}

impl From<PathRejection> for ApiError {
    fn from(rejection: PathRejection) -> Self {
        ApiError::new(Code::MalformedRequest, rejection.body_text())
    }
}

impl From<QueryRejection> for ApiError {
    fn from(rejection: QueryRejection) -> Self {
        ApiError::new(Code::MalformedRequest, rejection.body_text())
    }
}

/// The stable, machine-readable condition of a problem. Each code has one
/// status, and the codes are ordered by status.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Code {
    /// The path, query, or JSON body cannot be decoded.
    MalformedRequest,
    /// No credential, or one that is unknown, revoked, or expired.
    Unauthenticated,
    /// The credential lacks the scope the operation needs.
    MissingScope,
    /// The tenant of the API credential or the candidate session token is
    /// suspended.
    TenantSuspended,
    /// An asset URL has expired; a newly retrieved item carries a valid one.
    GrantExpired,
    /// A candidate request of an open attempt of a delivery taken in Safe
    /// Exam Browser carries not the hashes of its keys.
    SafeExamBrowserRequired,
    /// The PNP document of the attempt grants its candidate no breaks.
    BreaksNotGranted,
    /// No endpoint or resource at the path, or an identifier of another type.
    NotFound,
    /// No endpoint at the path takes the request's method; `Allow` names
    /// those that one takes.
    MethodNotAllowed,
    /// The tenant is being deleted, so it is neither suspended nor
    /// reinstated.
    TenantDeleting,
    /// The path of the root already holds another content object or an
    /// asset.
    PathInUse,
    /// Content of the same kind already has the QTI identifier.
    QtiIdentifierInUse,
    /// A delivery or a test version references a version of the content
    /// object, which therefore stays.
    ContentInUse,
    /// The delivery is closed, so it starts no new attempt, and its end and
    /// its keys of Safe Exam Browser do not change.
    DeliveryClosed,
    /// An attempt of the delivery is open, so the delivery stays.
    DeliveryInUse,
    /// An attempt of the delivery has started, so the schedule of its test
    /// parts does not change.
    AttemptStarted,
    /// The attempt is completed, so nothing in it can change and it has no
    /// current item.
    AttemptNotInProgress,
    /// The attempt is suspended, so it accepts no change but its
    /// resumption, its termination, time granted, or its candidate's return
    /// from a break.
    AttemptSuspended,
    /// The attempt is not suspended, so it cannot be resumed.
    AttemptNotSuspended,
    /// The breaks of the attempt have taken the time its delivery allows
    /// them, so its candidate takes no further one.
    BreaksUsedUp,
    /// The timed unit has ended, the candidate has left it for good, or the
    /// attempt does not present it, so time granted to it would give the
    /// candidate none.
    TimedUnitEnded,
    /// A candidate's change states an item session revision that is no
    /// longer current; the problem reports the current one.
    StaleRevision,
    /// A candidate's move states a position that is no longer current; the
    /// problem reports the current one.
    StalePosition,
    /// The version to store follows one that is no longer the latest of its
    /// content object.
    StaleVersion,
    /// The item is not presented, or is closed, so its responses cannot
    /// change.
    ItemNotOpen,
    /// The delivery makes the first option chosen the answer, and the
    /// item's answer is final, so it changes no more.
    AnswerFinal,
    /// The move goes where the test part does not let the candidate go.
    MoveNotAvailable,
    /// The move or the end leaves a timed unit before its minimum time has
    /// passed; the problem reports the seconds until it has.
    MinimumTimeNotElapsed,
    /// The end waits for every answer, and questions the candidate can still
    /// answer are not answered; the problem names them.
    ItemsUnanswered,
    /// The test part submits its items together when it ends, so an item
    /// is not submitted on its own.
    SimultaneousSubmission,
    /// The item's session control allows no comment.
    CommentNotAllowed,
    /// The attempt is not completed, so it has no review.
    AttemptNotCompleted,
    /// The attempt awaits the next stage of an adaptive section from its
    /// CAT engine, so it presents no item until the stage arrives.
    AwaitingStage,
    /// The attempt awaits the opening of a scheduled test part, so it
    /// presents no item until the part opens.
    AwaitingOpening,
    /// Events after the position are deleted; the problem reports the
    /// position to read after once the resources are read again.
    PositionExpired,
    /// The resource was changed since the client read it: its entity tag
    /// is none the request's `If-Match` names.
    PreconditionFailed,
    /// The body is longer than the endpoint takes.
    BodyTooLarge,
    /// The body is not in the media type the endpoint takes.
    UnsupportedMediaType,
    /// Request fields are missing or invalid.
    InvalidRequest,
    /// The submitted document does not validate.
    InvalidContent,
    /// The test version uses a feature the kernel does not deliver.
    ContentNotDeliverable,
    /// A CAT engine or its token endpoint is at an address the kernel does
    /// not call: one without HTTPS, or an internal one.
    CatEngineRefused,
    /// The item pool a CAT engine reports for an adaptive section differs
    /// from the items the section references.
    ItemPoolMismatch,
    /// A response is one the item cannot accept.
    InvalidResponse,
    /// The idempotency key was used for a different request.
    IdempotencyKeyReused,
    /// The change carries no `If-Match`, which every change by merge patch
    /// needs.
    PreconditionRequired,
    /// The kernel failed; the request may be repeated.
    InternalError,
    /// A CAT engine or its token endpoint could not be reached, or did not
    /// accept a call; the request may be repeated.
    CatEngineFailed,
    /// The kernel instance cannot tell whether the tenant is suspended, as
    /// it has not read the tenant directory for too long, did not record
    /// what the request stored in time, or the database did not answer in
    /// time; the request may be repeated.
    TemporarilyUnavailable,
}

impl Code {
    /// The status a problem with this code is answered with.
    #[must_use]
    const fn status(self) -> StatusCode {
        match self {
            Code::MalformedRequest => StatusCode::BAD_REQUEST,
            Code::Unauthenticated => StatusCode::UNAUTHORIZED,
            Code::MissingScope
            | Code::TenantSuspended
            | Code::GrantExpired
            | Code::SafeExamBrowserRequired
            | Code::BreaksNotGranted => StatusCode::FORBIDDEN,
            Code::NotFound => StatusCode::NOT_FOUND,
            Code::MethodNotAllowed => StatusCode::METHOD_NOT_ALLOWED,
            Code::TenantDeleting
            | Code::PathInUse
            | Code::QtiIdentifierInUse
            | Code::ContentInUse
            | Code::DeliveryClosed
            | Code::DeliveryInUse
            | Code::AttemptStarted
            | Code::AttemptNotInProgress
            | Code::AttemptSuspended
            | Code::AttemptNotSuspended
            | Code::BreaksUsedUp
            | Code::TimedUnitEnded
            | Code::StaleRevision
            | Code::StalePosition
            | Code::StaleVersion
            | Code::ItemNotOpen
            | Code::AnswerFinal
            | Code::MoveNotAvailable
            | Code::MinimumTimeNotElapsed
            | Code::ItemsUnanswered
            | Code::SimultaneousSubmission
            | Code::CommentNotAllowed
            | Code::AttemptNotCompleted
            | Code::AwaitingStage
            | Code::AwaitingOpening => StatusCode::CONFLICT,
            Code::PositionExpired => StatusCode::GONE,
            Code::PreconditionFailed => StatusCode::PRECONDITION_FAILED,
            Code::BodyTooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            Code::UnsupportedMediaType => StatusCode::UNSUPPORTED_MEDIA_TYPE,
            Code::InvalidRequest
            | Code::InvalidContent
            | Code::ContentNotDeliverable
            | Code::CatEngineRefused
            | Code::ItemPoolMismatch
            | Code::InvalidResponse
            | Code::IdempotencyKeyReused => StatusCode::UNPROCESSABLE_ENTITY,
            Code::PreconditionRequired => StatusCode::PRECONDITION_REQUIRED,
            Code::InternalError => StatusCode::INTERNAL_SERVER_ERROR,
            Code::CatEngineFailed => StatusCode::BAD_GATEWAY,
            Code::TemporarilyUnavailable => StatusCode::SERVICE_UNAVAILABLE,
        }
    }
}

impl From<RequestCode> for Code {
    fn from(code: RequestCode) -> Self {
        match code {
            RequestCode::MalformedRequest => Code::MalformedRequest,
            RequestCode::NotFound => Code::NotFound,
            RequestCode::MethodNotAllowed => Code::MethodNotAllowed,
            RequestCode::BodyTooLarge => Code::BodyTooLarge,
            RequestCode::UnsupportedMediaType => Code::UnsupportedMediaType,
            RequestCode::InvalidRequest => Code::InvalidRequest,
            RequestCode::PreconditionFailed => Code::PreconditionFailed,
            RequestCode::PreconditionRequired => Code::PreconditionRequired,
        }
    }
}

/// One invalid field of a request, one diagnostic of submitted content, or
/// one response an item refuses.
#[derive(Debug, Serialize, ToSchema)]
#[serde(untagged)]
pub(crate) enum Invalid {
    /// A field of the request: a query parameter, or a member of the body;
    /// and, for a member that holds a document, the place in it, when the
    /// fault has one.
    Field {
        /// The parameter's name, or a JSON pointer to the member.
        field: String,
        /// The line of the place, counted from 1.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[schema(nullable = false, minimum = 1)]
        line: Option<usize>,
        /// The column of the place, counted from 1 in characters.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[schema(nullable = false, minimum = 1)]
        column: Option<usize>,
        /// What is wrong with it.
        detail: String,
    },
    /// A file: of a submitted package, by its path in the package, or a
    /// document of the root that a submitted document is created in or
    /// that holds the test to deliver, by its path in the root; and the
    /// place in it, when the fault has one.
    File {
        /// The file's path in the package or the root.
        file: String,
        /// The line of the place, counted from 1.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[schema(nullable = false, minimum = 1)]
        line: Option<usize>,
        /// The column of the place, counted from 1 in characters.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[schema(nullable = false, minimum = 1)]
        column: Option<usize>,
        /// What is wrong with it.
        detail: String,
    },
    /// A place in a submitted document. It has these three members alone,
    /// so that the entry of a file or a field, which may also have a line
    /// and a column, matches only its own schema.
    #[schema(max_properties = 3)]
    Content {
        /// The line, counted from 1.
        line: usize,
        /// The column, counted from 1 in characters.
        column: usize,
        /// The constraint the document violates there.
        detail: String,
    },
    /// A response a save or a submission refuses, once for each constraint
    /// it breaks.
    Response {
        /// A JSON pointer to the response among the item's `responses`, as
        /// a save sends them and the item view returns them:
        /// `/responses/` and the response identifier.
        pointer: String,
        /// The constraint its interaction declares that the response
        /// breaks; absent when the response is no value its interaction
        /// gives, such as a choice it does not offer.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[schema(nullable = false)]
        constraint: Option<ResponseConstraint>,
        /// What is wrong with it.
        detail: String,
    },
}

impl Invalid {
    /// The entry of the field `field`, a parameter's name or a JSON pointer
    /// to a member, with what is wrong with it.
    #[must_use]
    pub(crate) fn field(field: impl Into<String>, detail: impl Into<String>) -> Self {
        Invalid::Field {
            field: field.into(),
            line: None,
            column: None,
            detail: detail.into(),
        }
    }

    /// The entry of `diagnostic`, a violation in the document that the
    /// member `field`, a JSON pointer, holds.
    #[must_use]
    pub(crate) fn field_diagnostic(field: impl Into<String>, diagnostic: &Diagnostic) -> Self {
        Invalid::Field {
            field: field.into(),
            line: Some(diagnostic.position().line()),
            column: Some(diagnostic.position().column()),
            detail: diagnostic.message().to_owned(),
        }
    }

    /// The entry of the file at `file`, with what is wrong with it and, when
    /// known, the place of the fault.
    #[must_use]
    pub(crate) fn file(
        file: impl Into<String>,
        position: Option<Position>,
        detail: impl Into<String>,
    ) -> Self {
        Invalid::File {
            file: file.into(),
            line: position.map(Position::line),
            column: position.map(Position::column),
            detail: detail.into(),
        }
    }

    /// The entry of `diagnostic`, a violation in the file at `file`.
    #[must_use]
    pub(crate) fn file_diagnostic(file: impl Into<String>, diagnostic: &Diagnostic) -> Self {
        Self::file(file, Some(diagnostic.position()), diagnostic.message())
    }

    /// The entry of the response `response` sends by its identifier,
    /// refused for breaking `constraint`, or for being no value its
    /// interaction gives where that is `None`, with what is wrong with it.
    #[must_use]
    pub(crate) fn response(
        response: &str,
        constraint: Option<ResponseConstraint>,
        detail: impl Into<String>,
    ) -> Self {
        Invalid::Response {
            pointer: provatia_api::json_pointer(&["responses", response]),
            constraint,
            detail: detail.into(),
        }
    }
}

impl From<InvalidField> for Invalid {
    fn from(InvalidField { field, detail }: InvalidField) -> Self {
        Invalid::field(field, detail)
    }
}

/// A constraint an interaction declares on its response, named for the QTI 3
/// attribute that declares it. A later release may add values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ResponseConstraint {
    /// `min-choices`: the fewest choices or points selected, every choice
    /// shown of an order or graphic order interaction that declares none,
    /// and one choice of an inline choice interaction whose `required` is
    /// true.
    MinChoices,
    /// `max-choices`: the most choices or points selected.
    MaxChoices,
    /// `min-associations`: the fewest pairs.
    MinAssociations,
    /// `max-associations`: the most pairs.
    MaxAssociations,
    /// `match-min` of a choice: the fewest pairs it is in.
    MatchMin,
    /// `match-max` of a choice: the most pairs it is in; a gap holds one
    /// choice at most.
    MatchMax,
    /// `required` of a gap: the gap is filled.
    RequiredGap,
    /// `min-strings`: the fewest strings that are not empty.
    MinStrings,
    /// `max-strings`: the most strings.
    MaxStrings,
    /// `pattern-mask`: each string entered matches it.
    PatternMask,
    /// `min-plays`: the fewest plays of the media.
    MinPlays,
}

/// An RFC 9457 problem details document, as the API serves it with the
/// media type `application/problem+json`.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct Problem {
    /// Always `about:blank`: `code` identifies the condition.
    #[serde(rename = "type")]
    kind: &'static str,
    /// The reason phrase of the status.
    title: &'static str,
    /// The HTTP status.
    status: u16,
    /// The condition, stable across releases and endpoints.
    code: Code,
    /// What went wrong in this occurrence.
    detail: String,
    /// Each invalid field, content diagnostic, or refused response, when
    /// there are any.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    errors: Vec<Invalid>,
    /// With `stale_revision`: the current revision of the item session.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    current_revision: Option<i32>,
    /// With `minimum_time_not_elapsed`: the seconds, to the millisecond,
    /// until the minimum time of each timed unit the move or the end leaves
    /// has passed.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 0.001)]
    seconds_until_allowed: Option<f64>,
    /// With `items_unanswered`: the number of each question of the items that
    /// the candidate can still answer and has not, in order.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    unanswered_items: Option<Vec<usize>>,
    /// With `position_expired`: the position of the last event of the log,
    /// to read after once the resources are read again.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    position: Option<String>,
    /// With `content_in_use`: the deliveries and test versions that
    /// reference the content.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    referenced_by: Option<ReferencedBy>,
}

/// The resources that reference content a request would delete, each list
/// holding at most 100, the problem's detail counting the rest.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ReferencedBy {
    /// The deliveries of a version of the content, or of a test version
    /// that pins one.
    deliveries: Vec<DeliveryId>,
    /// The test versions that pin a version of the content.
    test_versions: Vec<TestVersion>,
}

/// A version of a test.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct TestVersion {
    test: TestId,
    /// The number of the version.
    #[schema(minimum = 1)]
    version: i32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tenant_not_found_for_a_busy_database_is_answered_as_unavailable() {
        let busy = TenantLookupError::Database(sqlx::Error::PoolTimedOut);
        let problem = ApiError::from(busy).into_response();
        assert_eq!(problem.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[test]
    fn every_temporarily_unavailable_asks_for_a_wait() {
        for (problem, wait) in [
            (ApiError::database_unavailable(), "1"),
            (ApiError::from(NamingLate), "1"),
            (
                ApiError::database_unavailable().with_retry_after(Duration::from_secs(10)),
                "10",
            ),
        ] {
            let response = problem.into_response();
            assert_eq!(response.headers()[axum::http::header::RETRY_AFTER], wait);
        }
    }
}
