//! Errors as RFC 9457 problem details documents, each with a stable `code`,
//! and the problem responses that several endpoints describe alike.

mod responses;

use std::fmt::Write;
use std::sync::LazyLock;
use std::time::Duration;

use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use opentelemetry::metrics::Counter;
use opentelemetry::{KeyValue, global};
use provatia_api::{
    BearerError, InvalidField, ProblemHeader, RequestCode, RequestError, UNAVAILABLE_RETRY_AFTER,
    capped, note_omitted, problem_response,
};
use provatia_qti::{Diagnostic, Position};
use provatia_service::telemetry::{RefusalCode, SCOPE};
use provatia_service::{is_database_unavailable, log};
use serde::Serialize;
use serde_json::{Value, json};
use utoipa::ToSchema;

pub(crate) use self::responses::{
    ApiCredentialProblems, BreakProblems, CandidateSessionTokenProblems, InternalErrorProblem,
};
use crate::id::{ContentId, DeliveryId, TestId};
use crate::storage::NamingLate;

/// How often the kernel could not use data it stored, by the kind of data.
static UNUSABLE_STORED: LazyLock<Counter<u64>> = LazyLock::new(|| {
    global::meter(SCOPE)
        .u64_counter("provatia.stored_data.unusable")
        .with_unit("{failure}")
        .with_description("Stored data found not to be usable")
        .build()
});

/// Logs and counts that the kernel cannot use data it stored, which storing
/// it validated. `stored` names the kind of data, such as `content`, `reason`
/// says what is wrong with it, and `fields` say which it is.
pub(crate) fn report_unusable_stored(
    stored: &'static str,
    reason: &str,
    fields: impl IntoIterator<Item = (&'static str, Value)>,
) {
    UNUSABLE_STORED.add(1, &[KeyValue::new("provatia.stored_data", stored)]);
    let reason = std::iter::once(("reason", json!(reason)));
    log::error(
        &format!("stored {stored} cannot be used"),
        reason.chain(fields),
    );
}

/// An error the API answers with, boxed where it is large, so that a result
/// that holds one stays small.
#[derive(Debug)]
pub(crate) struct ApiError {
    problem: Box<Problem>,
    /// A header the response carries besides its media type.
    header: Option<ProblemHeader>,
    /// Whether the database or the object store failed.
    service_failed: bool,
}

impl ApiError {
    /// A problem with the `code` of its condition and a `detail` for this
    /// occurrence.
    #[must_use]
    pub(crate) fn new(code: Code, detail: impl Into<String>) -> Self {
        let status = code.status();
        Self {
            problem: Box::new(Problem {
                kind: "about:blank",
                title: status.canonical_reason().unwrap_or("Error"),
                status: status.as_u16(),
                code,
                detail: detail.into(),
                errors: Vec::new(),
                current_revision: None,
                seconds_until_allowed: None,
                position: None,
                referenced_by: None,
                identifiers_in_use: None,
            }),
            header: None,
            service_failed: false,
        }
    }

    /// The problem reporting the current revision of the item session a
    /// stale change was based on.
    #[must_use]
    pub(crate) fn with_current_revision(mut self, revision: i32) -> Self {
        self.problem.current_revision = Some(revision);
        self
    }

    /// The problem reporting how long the candidate waits before a
    /// minimum time allows what they asked for: `wait`, rounded up to the
    /// millisecond, so that who waits as long is not refused again.
    #[must_use]
    pub(crate) fn with_seconds_until_allowed(mut self, wait: Duration) -> Self {
        let milliseconds = u64::try_from(wait.as_nanos().div_ceil(1_000_000)).unwrap_or(u64::MAX);
        self.problem.seconds_until_allowed =
            Some(Duration::from_millis(milliseconds).as_secs_f64());
        self
    }

    /// The problem reporting the position to read the event log after once
    /// the client has read the resources again.
    #[must_use]
    pub(crate) fn with_position(mut self, position: String) -> Self {
        self.problem.position = Some(position);
        self
    }

    /// The problem asking the client to repeat the request after `wait`.
    #[must_use]
    pub(crate) fn with_retry_after(mut self, wait: Duration) -> Self {
        self.header = Some(ProblemHeader::RetryAfter(wait));
        self
    }

    /// The refusal of a request that carries no valid secret of the security
    /// scheme `scheme`, with its challenge.
    #[must_use]
    pub(crate) fn unauthenticated(headers: &HeaderMap, scheme: &'static str, detail: &str) -> Self {
        let error = provatia_api::bearer_token(headers).map(|_| BearerError::InvalidToken);
        Self::new(Code::Unauthenticated, detail).with_challenge(scheme, error)
    }

    /// The problem answered with the `Bearer` challenge of `realm` in the
    /// header `WWW-Authenticate`, with `error` when there is one to report.
    #[must_use]
    pub(crate) fn with_challenge(
        mut self,
        realm: &'static str,
        error: Option<BearerError>,
    ) -> Self {
        self.header = Some(ProblemHeader::Challenge { realm, error });
        self
    }

    /// The problem listing the resources that reference content to delete:
    /// the first [`MAX_ERRORS_LISTED`](provatia_api::MAX_ERRORS_LISTED) of
    /// `deliveries`, of `test_versions`, and of `content`, each a test or a
    /// content object and the number of its version, and the rest counted.
    #[must_use]
    pub(crate) fn with_referenced_by(
        mut self,
        deliveries: Vec<DeliveryId>,
        test_versions: Vec<(TestId, i32)>,
        content: Vec<(ContentId, i32)>,
    ) -> Self {
        let (deliveries, omitted_deliveries) = capped(deliveries);
        let (test_versions, omitted_test_versions) = capped(
            test_versions
                .into_iter()
                .map(|(test, version)| TestVersion { test, version }),
        );
        let (content, omitted_content) = capped(
            content
                .into_iter()
                .map(|(content, version)| ContentVersion { content, version }),
        );
        self.problem.referenced_by = Some(ReferencedBy {
            deliveries,
            test_versions,
            content,
        });
        let omitted = omitted_deliveries + omitted_test_versions + omitted_content;
        if omitted > 0 {
            // Writing to a string does not fail.
            let _ = write!(self.problem.detail, "; {omitted} more not listed");
        }
        self
    }

    /// The refusal of a package of which `count` documents differ from the
    /// content that has their QTI identifiers, `documents` being the first
    /// [`MAX_ERRORS_LISTED`](provatia_api::MAX_ERRORS_LISTED) of them.
    #[must_use]
    pub(crate) fn identifiers_in_use(documents: Vec<IdentifierInUse>, count: usize) -> Self {
        let mut refusal = Self::new(
            Code::QtiIdentifierInUse,
            "content here has the QTI identifiers of documents of the package that differ from it, as identifiers_in_use lists; import the package with new_versions where they are new versions of this content, and with an identifier_prefix where they are others",
        );
        refusal.problem.identifiers_in_use = Some(IdentifiersInUse { count, documents });
        refusal
    }

    /// The problem with one entry per invalid field, diagnostic, or refused
    /// response, the first
    /// [`MAX_ERRORS_LISTED`](provatia_api::MAX_ERRORS_LISTED) of `errors`
    /// listed and the rest counted.
    #[must_use]
    pub(crate) fn with_errors(mut self, errors: impl IntoIterator<Item = Invalid>) -> Self {
        let (errors, omitted) = capped(errors);
        self.problem.errors = errors;
        self.with_omitted(omitted)
    }

    /// The problem saying that `count` further problems were found and are
    /// not listed.
    #[must_use]
    pub(crate) fn with_omitted(mut self, count: usize) -> Self {
        note_omitted(&mut self.problem.detail, count);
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
        Self::failed()
    }

    /// What a client is told of a failure of the kernel, whose cause is
    /// logged.
    fn failed() -> Self {
        Self::new(
            Code::InternalError,
            "the kernel could not complete the request",
        )
    }

    /// The `service`, the database or the object store, gave no answer in
    /// time, or refused what was asked of it, as on a full disk.
    #[must_use]
    pub(crate) fn unavailable(service: &str) -> Self {
        Self::new(
            Code::TemporarilyUnavailable,
            format!("the {service} was unavailable; the request may be repeated"),
        )
    }

    /// The kernel cannot use data it stored, and failed for it, as
    /// [`report_unusable_stored`] reports of `stored` and `reason`.
    #[must_use]
    pub(crate) fn unusable_stored(stored: &'static str, reason: &str) -> Self {
        report_unusable_stored(stored, reason, []);
        Self::failed()
    }

    /// Whether the problem is that the path names no resource, as when a
    /// background worker finds the attempt it claimed removed since.
    pub(crate) fn is_not_found(&self) -> bool {
        matches!(self.problem.code, Code::NotFound)
    }

    /// Whether a later try may not meet the problem, a failure of the database
    /// or the object store or a lack of room, unlike stored data the kernel
    /// cannot use: a background worker tries again after the one and not
    /// after the other.
    pub(crate) fn may_pass(&self) -> bool {
        self.service_failed || matches!(self.problem.code, Code::TemporarilyUnavailable)
    }

    /// The problem answered with the header `Accept-Patch`, which names
    /// `media_type`, the patch format the endpoint takes.
    #[must_use]
    fn with_accept_patch(mut self, media_type: &'static str) -> Self {
        self.header = Some(ProblemHeader::AcceptPatch(media_type));
        self
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let code = self.problem.code;
        let header = self.header.or_else(|| {
            matches!(code, Code::TemporarilyUnavailable)
                .then_some(ProblemHeader::RetryAfter(UNAVAILABLE_RETRY_AFTER))
        });
        let mut response = problem_response(code.status(), self.problem, header);
        response.extensions_mut().insert(RefusalCode(json!(code)));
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
            ApiError::unavailable("database")
        } else {
            ApiError::internal("database error", [("error", json!(log::chain(&error)))])
        };
        ApiError {
            service_failed: true,
            ..problem
        }
    }
}

impl From<object_store::Error> for ApiError {
    /// An object store error is reported to the operator, never to the
    /// client. An object missing that a row names is the kernel's failure;
    /// any other error may not meet a repeated request, and is answered
    /// `temporarily_unavailable`.
    fn from(error: object_store::Error) -> Self {
        let fields = [("error", json!(log::chain(&error)))];
        let problem = if matches!(error, object_store::Error::NotFound { .. }) {
            ApiError::internal("object store error", fields)
        } else {
            log::warning("the object store was unavailable", fields);
            ApiError::unavailable("object store")
        };
        ApiError {
            service_failed: true,
            ..problem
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
                "what the request stored was not recorded in time; the request may be repeated",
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

provatia_api::named_values! {
    /// The stable, machine-readable condition of a problem. Each code has one
    /// status, and the codes are ordered by status.
    #[derive(Debug, Clone, Copy)]
    pub(crate) enum Code(
        "a problem code",
        "The stable, machine-readable condition of a problem. Each code has one status, and the codes are ordered by status.",
        as "ProblemCode",
    ) {
        /// The path or the query cannot be decoded, or the body cannot be received
        /// whole or is not JSON within its bounds.
        MalformedRequest = "malformed_request",
        /// No credential, or one that is unknown, revoked, or expired;
        /// `WWW-Authenticate` holds the challenge.
        Unauthenticated = "unauthenticated",
        /// The credential lacks the scope the operation needs, which `detail` and
        /// `WWW-Authenticate` name.
        MissingScope = "missing_scope",
        /// The tenant of the API credential, the candidate session token, or
        /// the asset URL is suspended.
        TenantSuspended = "tenant_suspended",
        /// An asset URL has expired; a newly retrieved item carries a valid one.
        GrantExpired = "grant_expired",
        /// A candidate request of an open attempt of a delivery taken in Safe
        /// Exam Browser lacks the hashes of its keys.
        SafeExamBrowserRequired = "safe_exam_browser_required",
        /// The PNP document of the attempt grants its candidate no breaks.
        BreaksNotGranted = "breaks_not_granted",
        /// No endpoint or resource at the path, or an identifier of another type,
        /// whose expected type `detail` states.
        NotFound = "not_found",
        /// No endpoint at the path takes the request's method; `Allow` names
        /// those that one takes.
        MethodNotAllowed = "method_not_allowed",
        /// The body stopped arriving, or a short one did not arrive in time; the
        /// request may be sent again.
        RequestTimeout = "request_timeout",
        /// The path of the root already holds another content object or an
        /// asset, or lies in the directory of an item or a section placed there.
        PathInUse = "path_in_use",
        /// Content of the same kind already has the QTI identifier; of a
        /// package, `identifiers_in_use` lists what has those of its documents.
        QtiIdentifierInUse = "qti_identifier_in_use",
        /// A delivery, a test version, or the latest version of other content
        /// references the content object, which therefore stays; `referenced_by`
        /// lists them.
        ContentInUse = "content_in_use",
        /// The delivery is closed, so it starts no new attempt, and its end and
        /// its keys of Safe Exam Browser do not change; or the last of its
        /// scheduled test parts has closed, so it starts none either.
        DeliveryClosed = "delivery_closed",
        /// The attempt would present no item with the context values given, so
        /// it does not start: the pre-conditions of the test pass over every test
        /// part that has not closed, as for a candidate who has chosen none.
        NothingPresented = "nothing_presented",
        /// An attempt of the delivery is open, so the delivery stays.
        DeliveryInUse = "delivery_in_use",
        /// An attempt of the delivery has started, so the schedule of its test
        /// parts does not change.
        AttemptStarted = "attempt_started",
        /// The attempt is completed, so nothing in it can change and it has no
        /// current item.
        AttemptNotInProgress = "attempt_not_in_progress",
        /// The attempt is suspended, so it accepts no change but its
        /// resumption, its termination, time granted, its candidate's return
        /// from a break, or, for 90 seconds after a client suspended it without
        /// a reason, what its candidate did at an item before.
        AttemptSuspended = "attempt_suspended",
        /// The attempt is not suspended, so it cannot be resumed.
        AttemptNotSuspended = "attempt_not_suspended",
        /// A suspension or a resumption of the attempt with a higher `order`
        /// was taken before this one, which its client asked for earlier and
        /// which therefore acts on nothing.
        StaleOrder = "stale_order",
        /// The breaks of the attempt have taken the time its delivery allows
        /// them, so its candidate takes no further one.
        BreaksUsedUp = "breaks_used_up",
        /// The timed unit has ended, the candidate has left it for good, or the
        /// attempt does not present it, so time granted to it would give the
        /// candidate none.
        TimedUnitEnded = "timed_unit_ended",
        /// A candidate's change states an item session revision that is no longer
        /// current; `current_revision` gives the current one.
        StaleRevision = "stale_revision",
        /// A candidate's move states a position that is no longer current;
        /// `detail` names the current one.
        StalePosition = "stale_position",
        /// The version to store follows one that is no longer the latest of its
        /// content object.
        StaleVersion = "stale_version",
        /// The item is not presented, or is closed, so its responses cannot
        /// change.
        ItemNotOpen = "item_not_open",
        /// The move goes where the test part does not let the candidate go.
        MoveNotAvailable = "move_not_available",
        /// The move or the end leaves a timed unit before its minimum time has
        /// passed; `seconds_until_allowed` gives the seconds until it has.
        MinimumTimeNotElapsed = "minimum_time_not_elapsed",
        /// The end waits for every answer, and questions the candidate can still
        /// answer are not answered; the detail names those within their reach.
        ItemsUnanswered = "items_unanswered",
        /// The test part submits its items together when it ends, so an item
        /// is not submitted on its own.
        SimultaneousSubmission = "simultaneous_submission",
        /// The item's session control allows no comment.
        CommentNotAllowed = "comment_not_allowed",
        /// The attempt is not completed, so it has no review.
        AttemptNotCompleted = "attempt_not_completed",
        /// The attempt awaits the next stage of an adaptive section from its
        /// CAT engine, so it presents no item until the stage arrives.
        AwaitingStage = "awaiting_stage",
        /// The attempt awaits the opening of a scheduled test part, so it
        /// presents no item until the part opens.
        AwaitingOpening = "awaiting_opening",
        /// Events after the position are deleted; `position` is the one to read
        /// after once the resources are read again.
        PositionExpired = "position_expired",
        /// The resource was changed since the client read it: its entity tag
        /// is none the request's `If-Match` names.
        PreconditionFailed = "precondition_failed",
        /// The body is longer than the endpoint takes.
        BodyTooLarge = "body_too_large",
        /// A package or a file did not arrive in the time the endpoint gives it,
        /// so it is too long for the client's connection.
        BodyTooSlow = "body_too_slow",
        /// The body is not in the media type the endpoint takes.
        UnsupportedMediaType = "unsupported_media_type",
        /// Request fields are missing or invalid; `errors` names each.
        InvalidRequest = "invalid_request",
        /// The submitted document does not validate; `errors` lists each fault.
        InvalidContent = "invalid_content",
        /// The kernel does not deliver the version of the test or of the item,
        /// as `detail` says: it presents no item, uses what the kernel does not
        /// run, or holds an adaptive section that the kernel cannot create on
        /// its CAT engine. `errors` lists each element whose behaviour a vendor
        /// defines.
        ContentNotDeliverable = "content_not_deliverable",
        /// A CAT engine or its token endpoint is at an address the kernel does
        /// not call: one without HTTPS, or an internal one.
        CatEngineRefused = "cat_engine_refused",
        /// The item pool a CAT engine reports for an adaptive section differs from
        /// the items the section references; `errors` names each item.
        ItemPoolMismatch = "item_pool_mismatch",
        /// A response is not a value the item accepts, or breaks a constraint of its
        /// interaction; `errors` names each response, once for each constraint it
        /// breaks; or the responses of the attempt would take too much together.
        InvalidResponse = "invalid_response",
        /// The idempotency key was used for a different request within 24 hours.
        IdempotencyKeyReused = "idempotency_key_reused",
        /// The change carries no `If-Match`, which every change by merge patch
        /// needs.
        PreconditionRequired = "precondition_required",
        /// The kernel failed; the request may be repeated.
        InternalError = "internal_error",
        /// A CAT engine or its token endpoint could not be reached, or did not
        /// accept a call; the request may be repeated.
        CatEngineFailed = "cat_engine_failed",
        /// The instance is at work on what other requests sent, did not record in
        /// time what the request stored, found the database or the object store
        /// unavailable, or has yet to record the outage after which it serves
        /// again; the request may be repeated, to this instance or to another,
        /// after the seconds of its `Retry-After`.
        TemporarilyUnavailable = "temporarily_unavailable",
    }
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
            Code::RequestTimeout => StatusCode::REQUEST_TIMEOUT,
            Code::PathInUse
            | Code::QtiIdentifierInUse
            | Code::ContentInUse
            | Code::DeliveryClosed
            | Code::NothingPresented
            | Code::DeliveryInUse
            | Code::AttemptStarted
            | Code::AttemptNotInProgress
            | Code::AttemptSuspended
            | Code::AttemptNotSuspended
            | Code::StaleOrder
            | Code::BreaksUsedUp
            | Code::TimedUnitEnded
            | Code::StaleRevision
            | Code::StalePosition
            | Code::StaleVersion
            | Code::ItemNotOpen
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
            Code::BodyTooLarge | Code::BodyTooSlow => StatusCode::PAYLOAD_TOO_LARGE,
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
            RequestCode::RequestTimeout => Code::RequestTimeout,
            RequestCode::BodyTooLarge => Code::BodyTooLarge,
            RequestCode::BodyTooSlow => Code::BodyTooSlow,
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

provatia_api::named_values! {
    /// A constraint an interaction declares on its response, named for the QTI
    /// 3 attribute that declares it. A later release may add values.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum ResponseConstraint(
        "a constraint of a response",
        "A constraint an interaction declares on its response, named for the QTI 3 attribute that declares it. A later release may add values."
    ) {
        /// `min-choices`: the fewest choices or points selected, every choice
        /// shown of an order or graphic order interaction that declares none,
        /// and one choice of an inline choice interaction whose `required` is
        /// true.
        MinChoices = "min_choices",
        /// `max-choices`: the most choices or points selected.
        MaxChoices = "max_choices",
        /// `min-associations`: the fewest pairs.
        MinAssociations = "min_associations",
        /// `max-associations`: the most pairs.
        MaxAssociations = "max_associations",
        /// `match-min` of a choice: the fewest pairs it is in.
        MatchMin = "match_min",
        /// `match-max` of a choice: the most pairs it is in; a gap holds one
        /// choice at most.
        MatchMax = "match_max",
        /// `required` of a gap: the gap is filled.
        RequiredGap = "required_gap",
        /// `min-strings`: the fewest strings that are not empty.
        MinStrings = "min_strings",
        /// `max-strings`: the most strings.
        MaxStrings = "max_strings",
        /// `pattern-mask`: each string entered matches it.
        PatternMask = "pattern_mask",
        /// `min-plays`: the fewest plays of the media.
        MinPlays = "min_plays",
    }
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
    /// With `position_expired`: the position of the last event of the log,
    /// to read after once the resources are read again.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    position: Option<String>,
    /// With `content_in_use`: what references the content; nothing where only
    /// deliveries whose removal is in progress do.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    referenced_by: Option<ReferencedBy>,
    /// With `qti_identifier_in_use` of a package: its documents that differ
    /// from the content that has their QTI identifiers.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    identifiers_in_use: Option<IdentifiersInUse>,
}

/// The documents of a package that differ from the content that has their QTI
/// identifiers.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct IdentifiersInUse {
    /// How many there are.
    #[schema(minimum = 1)]
    count: usize,
    /// The first 100 of them: tests, sections, items, and stimuli, each kind
    /// by path.
    documents: Vec<IdentifierInUse>,
}

/// A document of a package, and the content that has its QTI identifier.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct IdentifierInUse {
    /// The path of the document in the package.
    pub(crate) file: String,
    /// Its QTI identifier, with the prefix that the import gives it.
    pub(crate) qti_identifier: String,
    /// Its title.
    pub(crate) title: String,
    /// The content of its kind that has the identifier.
    pub(crate) content: ContentId,
    /// The title of the latest version of that content.
    pub(crate) content_title: String,
    /// The number of that version.
    #[schema(minimum = 1)]
    pub(crate) version: i32,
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
    /// The other content whose latest version refers to the content: the
    /// items that present a stimulus, and the section documents that hold an
    /// item or a section.
    content: Vec<ContentVersion>,
}

/// A version of a test.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct TestVersion {
    test: TestId,
    /// The number of the version.
    #[schema(minimum = 1)]
    version: i32,
}

/// A version of a content object.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ContentVersion {
    content: ContentId,
    /// The number of the version.
    #[schema(minimum = 1)]
    version: i32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wait_is_rounded_up_to_the_millisecond() {
        let refused = ApiError::new(Code::MinimumTimeNotElapsed, "too early")
            .with_seconds_until_allowed(Duration::from_micros(1_200));
        assert_eq!(refused.problem.seconds_until_allowed, Some(0.002));
    }

    #[test]
    fn a_failure_of_a_service_may_pass_and_unusable_data_does_not() {
        let database = sqlx::Error::Protocol("a failure".to_owned());
        let object_store = object_store::Error::NotFound {
            path: "an-object".to_owned(),
            source: "a failure".into(),
        };
        assert!(ApiError::from(database).may_pass());
        assert!(ApiError::from(object_store).may_pass());
        assert!(!ApiError::unusable_stored("content", "a reason").may_pass());
    }

    #[test]
    fn every_temporarily_unavailable_asks_for_a_wait() {
        for (problem, wait) in [
            (ApiError::unavailable("database"), "1"),
            (ApiError::from(NamingLate), "1"),
            (
                ApiError::unavailable("database").with_retry_after(Duration::from_secs(10)),
                "10",
            ),
        ] {
            let response = problem.into_response();
            assert_eq!(response.headers()[axum::http::header::RETRY_AFTER], wait);
        }
    }
}
