//! Errors as RFC 9457 problem details documents, each with a stable `code`,
//! answered alike by the kernel's API where the two APIs share a condition.

mod responses;

use std::time::Duration;

use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use provatia_api::{
    BearerError, InvalidField, ProblemHeader, RequestCode, RequestError, UNAVAILABLE_RETRY_AFTER,
    capped, note_omitted, problem_response,
};
use provatia_qti::Diagnostic;
use provatia_service::telemetry::RefusalCode;
use provatia_service::{is_database_unavailable, log};
use serde::Serialize;
use serde_json::{Value, json};
use time::OffsetDateTime;
use utoipa::ToSchema;

use crate::id::EntryId;
use crate::staff::passwords::HashError;
use crate::turns::TURN_WAIT;

pub(crate) use responses::{
    ENTRY_NOT_ASSIGNED, ENTRY_OR_ROOM_NOT_ASSIGNED, EXAMINATION_NOT_ASSIGNED, KernelProblems,
    NO_ADMINISTRATOR, NO_CONFIRMED_ADMINISTRATOR, NOT_CHOSEN, RECORD_NOT_ASSIGNED,
    ROOMS_NOT_ASSIGNED, ReadingProblems, describe_problems,
};

/// An error the API answers with, its document boxed, so that a result that
/// holds one stays small.
#[derive(Debug)]
pub(crate) struct ApiError {
    problem: Box<Problem>,
    /// A header the response carries besides its media type.
    header: Option<ProblemHeader>,
}

impl ApiError {
    /// A problem with the `code` of its condition and a `detail` for this
    /// occurrence.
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
                referenced_by: None,
                identifiers_in_use: None,
                opens_at: None,
                examination_title: None,
                room: None,
                position: None,
                configuration: None,
                attempts: Vec::new(),
            }),
            header: None,
        }
    }

    /// Whether what the request names is not there.
    pub(crate) fn is_not_found(&self) -> bool {
        self.problem.code == Code::NotFound
    }

    /// The refusal of a deletion of content, with `detail`, since what
    /// `referenced_by` names references it.
    pub(crate) fn content_in_use(detail: impl Into<String>, referenced_by: ReferencedBy) -> Self {
        let mut refusal = Self::new(Code::ContentInUse, detail);
        refusal.problem.referenced_by = Some(referenced_by);
        refusal
    }

    /// The refusal of a package, with `detail`, since content has the QTI
    /// identifiers of the documents that `in_use` lists and differs from them.
    pub(crate) fn identifiers_in_use(
        detail: impl Into<String>,
        in_use: &provatia_kernel_client::IdentifiersInUse,
    ) -> Self {
        let documents = in_use.documents.iter().map(|it| IdentifierInUse {
            file: it.file.clone(),
            qti_identifier: it.qti_identifier.clone(),
            title: it.title.clone(),
            content: it.content.to_string(),
            content_title: it.content_title.clone(),
            version: it.version,
        });
        let mut refusal = Self::new(Code::QtiIdentifierInUse, detail);
        refusal.problem.identifiers_in_use = Some(IdentifiersInUse {
            count: in_use.count,
            documents: documents.collect(),
        });
        refusal
    }

    /// The refusal of an access code, with `detail`, of an entry, in `room`
    /// if it has one, whose candidate may enter from `opens_at`.
    pub(crate) fn examination_not_open(
        detail: impl Into<String>,
        opens_at: OffsetDateTime,
        room: Option<String>,
    ) -> Self {
        let mut refusal = Self::new(Code::ExaminationNotOpen, detail);
        refusal.problem.opens_at = Some(opens_at);
        refusal.problem.room = room;
        refusal
    }

    /// The refusal of the access code of an entry moved to the examination
    /// titled `title`, which opens at `opens_at`.
    pub(crate) fn entry_moved(title: &str, opens_at: OffsetDateTime) -> Self {
        let mut refusal = Self::new(
            Code::EntryMoved,
            "the entry was moved to another examination, whose access code its candidate is given",
        );
        refusal.problem.opens_at = Some(opens_at);
        refusal.problem.examination_title = Some(title.to_owned());
        refusal
    }

    /// The refusal of a request from outside Safe Exam Browser, with
    /// `detail`, where the browser reads the examination's configuration at
    /// `configuration` when it is given.
    pub(crate) fn safe_exam_browser_required(
        detail: impl Into<String>,
        configuration: Option<String>,
    ) -> Self {
        let mut refusal = Self::new(Code::SafeExamBrowserRequired, detail);
        refusal.problem.configuration = configuration;
        refusal
    }

    /// The refusal of a position of the event log after which events are
    /// deleted, for the client to read the resources again and go on after
    /// `position`.
    pub(crate) fn position_expired(position: String) -> Self {
        let mut refusal = Self::new(
            Code::PositionExpired,
            "events after the position are deleted, as each is 90 days after it was recorded; read the \
             resources again, and then the events after position",
        );
        refusal.problem.position = Some(position);
        refusal
    }

    /// The problem answered with the `Bearer` challenge of `realm` in the
    /// header `WWW-Authenticate`, with `error` when there is one to report.
    pub(crate) fn with_challenge(
        mut self,
        realm: &'static str,
        error: Option<BearerError>,
    ) -> Self {
        self.header = Some(ProblemHeader::Challenge { realm, error });
        self
    }

    /// The problem answered with the challenge of a staff session's cookie
    /// in the header `WWW-Authenticate`.
    pub(crate) fn with_session_challenge(mut self) -> Self {
        self.header = Some(ProblemHeader::CookieChallenge {
            realm: "staff_session",
        });
        self
    }

    /// The answer to a request whose database server fell silent, which was
    /// given up. What the kernel had done for it is settled as after any
    /// other failure of the database.
    pub(crate) fn of_silence() -> Response {
        Self::new(
            Code::TemporarilyUnavailable,
            "the database did not answer in time; the request may be repeated",
        )
        .into_response()
    }

    /// The refusal of a request the instance has no room for, with `detail`,
    /// and the time to `wait` before it is repeated, in the header
    /// `Retry-After`.
    pub(crate) fn no_room(detail: impl Into<String>, wait: Duration) -> Self {
        Self {
            header: Some(ProblemHeader::RetryAfter(wait)),
            ..Self::new(Code::TemporarilyUnavailable, detail)
        }
    }

    /// The problem naming `attempts`.
    pub(crate) fn with_attempts(
        mut self,
        attempts: impl IntoIterator<Item = provatia_kernel_client::AttemptId>,
    ) -> Self {
        self.problem.attempts = attempts
            .into_iter()
            .map(|attempt| attempt.as_str().to_owned())
            .collect();
        self
    }

    /// The code of the problem.
    pub(crate) const fn code(&self) -> Code {
        self.problem.code
    }

    /// The detail of the problem.
    pub(crate) fn detail(&self) -> &str {
        &self.problem.detail
    }

    /// The path names no resource of this API.
    pub(crate) fn not_found(detail: impl Into<String>) -> Self {
        Self::new(Code::NotFound, detail)
    }

    /// The assessment platform failed; the request may be repeated.
    /// `message` and `fields` say why, and are logged for the operator; the
    /// client is told nothing of them.
    pub(crate) fn internal(
        message: &str,
        fields: impl IntoIterator<Item = (&'static str, Value)>,
    ) -> Self {
        log::error(message, fields);
        Self::new(
            Code::InternalError,
            "the assessment platform could not complete the request",
        )
    }

    /// The problem with `errors`, the first `MAX_ERRORS_LISTED` of them
    /// listed and the rest counted.
    pub(crate) fn with_errors(mut self, errors: impl IntoIterator<Item = ProblemEntry>) -> Self {
        let (errors, omitted) = capped(errors);
        self.problem.errors = errors;
        note_omitted(&mut self.problem.detail, omitted);
        self
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let code = self.problem.code;
        let status = code.status();
        let header = self.header.or_else(|| {
            (status == StatusCode::SERVICE_UNAVAILABLE)
                .then_some(ProblemHeader::RetryAfter(UNAVAILABLE_RETRY_AFTER))
        });
        let mut response = problem_response(status, self.problem, header);
        response.extensions_mut().insert(RefusalCode(json!(code)));
        response
    }
}

impl From<RequestError> for ApiError {
    /// A refusal both APIs share, answered with its code and its causes in
    /// the detail; work that did not complete is the assessment platform's
    /// failure, reported to the operator.
    fn from(error: RequestError) -> Self {
        let Some(code) = error.code() else {
            return Self::internal(&error.to_string(), [("error", json!(log::chain(&error)))]);
        };
        let problem = Self::new(code.into(), log::chain(&error));
        match error {
            RequestError::Invalid(errors) => {
                problem.with_errors(errors.into_iter().map(ProblemEntry::from))
            }
            RequestError::UnsupportedMediaType {
                accept_patch: Some(media_type),
                ..
            } => Self {
                header: Some(ProblemHeader::AcceptPatch(media_type)),
                ..problem
            },
            _ => problem,
        }
    }
}

impl From<sqlx::Error> for ApiError {
    /// A database error is reported to the operator, never to the client.
    /// A database that `is_database_unavailable` tells of is answered
    /// `temporarily_unavailable`, since repeating the request may succeed;
    /// any other failure is the assessment platform's.
    fn from(error: sqlx::Error) -> Self {
        if is_database_unavailable(&error) {
            log::warning(
                "the database was unavailable",
                [("error", json!(log::chain(&error)))],
            );
            Self::new(
                Code::TemporarilyUnavailable,
                "the database was unavailable; the request may be repeated",
            )
        } else {
            Self::internal("database error", [("error", json!(log::chain(&error)))])
        }
    }
}

impl From<HashError> for ApiError {
    fn from(error: HashError) -> Self {
        match error {
            HashError::Busy => Self::no_room(
                "too many passwords are being checked; the request may be repeated",
                TURN_WAIT,
            ),
            HashError::Interrupted(_) => {
                Self::internal(&error.to_string(), [("error", json!(log::chain(&error)))])
            }
        }
    }
}

impl From<PathRejection> for ApiError {
    fn from(rejection: PathRejection) -> Self {
        Self::new(Code::MalformedRequest, rejection.body_text())
    }
}

impl From<QueryRejection> for ApiError {
    fn from(rejection: QueryRejection) -> Self {
        Self::new(Code::MalformedRequest, rejection.body_text())
    }
}

provatia_api::named_values! {
    /// The stable, machine-readable condition of a problem. Each code has one
    /// status, and the codes are ordered by status.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    #[expect(
        clippy::enum_variant_names,
        reason = "`UnknownAccessCode` is named as `specs/platform/admission` names the code"
    )]
    pub(crate) enum Code(
        "a problem code",
        "The stable, machine-readable condition of a problem. Each code has one status, and the codes are ordered by status.",
        as "ProblemCode",
    ) {
        /// The path or the query cannot be decoded, or the body cannot be received
        /// whole, is not JSON within its bounds, or, as a list to import, is not
        /// UTF-8.
        MalformedRequest = "malformed_request",
        /// No secret of the kind the endpoint takes, or one that is unknown,
        /// expired, or used.
        Unauthenticated = "unauthenticated",
        /// A sign-in is not accepted, whatever was wrong.
        SignInFailed = "sign_in_failed",
        /// The staff session, or the platform credential, lacks the scope the
        /// operation needs, which `detail` names.
        MissingScope = "missing_scope",
        /// The password or the one-time password a staff member confirms who they
        /// are with, or changes their password with, is wrong, whichever it is.
        ReauthenticationFailed = "reauthentication_failed",
        /// The operation needs the staff member to have confirmed who they are, by
        /// `POST /v1/me/confirmation`, within the last 10 minutes; nothing is
        /// changed, and the request may be repeated after that with the same
        /// `Idempotency-Key`.
        ConfirmationRequired = "confirmation_required",
        /// The operation is an administrator's, and the staff session's staff
        /// member holds no administrator role.
        AdministratorRequired = "administrator_required",
        /// No assignment of the staff member covers what the request acts on, in an
        /// examination with rooms, or an administrator chose others to mark the
        /// examination.
        NotAssigned = "not_assigned",
        /// The operation is a staff member's own, as a signature, and the
        /// request is a platform credential's.
        StaffMemberRequired = "staff_member_required",
        /// A changing request with a staff session comes from another origin
        /// than the assessment platform's.
        CrossOriginRequest = "cross_origin_request",
        /// The examination is taken in Safe Exam Browser, and the request does not
        /// carry the hashes of its keys; for an access code, `configuration` gives
        /// where the browser reads the examination's configuration, unless it is
        /// open with that already.
        SafeExamBrowserRequired = "safe_exam_browser_required",
        /// The operator has suspended the organisation in the kernel, or is deleting
        /// its tenant, so nothing that needs the kernel is served; once it is
        /// reinstated, the request may be repeated.
        OrganizationSuspended = "organization_suspended",
        /// No endpoint or resource at the path, or an identifier of another type.
        NotFound = "not_found",
        /// No endpoint at the path takes the request's method; `Allow` names
        /// those that one takes.
        MethodNotAllowed = "method_not_allowed",
        /// The body stopped arriving, or a short one did not arrive in time; the
        /// request may be sent again.
        RequestTimeout = "request_timeout",
        /// No password was set through the sign-in link, so no enrolment in
        /// two-step verification starts.
        PasswordNotSet = "password_not_set",
        /// No enrolment in two-step verification was started through the
        /// sign-in link, so no code confirms one.
        EnrollmentNotStarted = "enrollment_not_started",
        /// Another staff member of the installation has the email address,
        /// compared without regard to case.
        EmailAddressInUse = "email_address_in_use",
        /// The change would leave the organisation without an active
        /// administrator who has enrolled.
        LastAdministrator = "last_administrator",
        /// The staff member is active, and the operation removes the name of one
        /// who is deactivated.
        StaffMemberActive = "staff_member_active",
        /// The staff member's name is removed, after which they are not changed,
        /// reset, or activated.
        FormerStaffMember = "former_staff_member",
        /// Another candidate record of the organisation has the reference.
        ReferenceInUse = "reference_in_use",
        /// Another group of the organisation has the name.
        GroupNameInUse = "group_name_in_use",
        /// The organisation holds no photos of its candidates, and the
        /// operation stores one.
        PhotosOff = "photos_off",
        /// The photo of an entry's candidate is shown only from 24 hours before
        /// the opening of its examination until the close.
        PhotoNotShown = "photo_not_shown",
        /// The examination is closed or being closed, or its end has passed, and
        /// the operation needs it a draft or published.
        ExaminationClosed = "examination_closed",
        /// The examination is published, and the operation needs it a draft.
        ExaminationPublished = "examination_published",
        /// The examination's `closes_at` has passed, or it is being closed, so
        /// it admits no candidate to a new attempt.
        AdmissionClosed = "admission_closed",
        /// The draft was changed while the kernel was asked for its delivery, or
        /// what the candidates read while it was asked for a first release; or the
        /// examination was closed as the withdrawal or the reinstatement of an
        /// entry was asked for, which then needs something else; or what an entry
        /// takes along to another examination, or the test that takes it, or the
        /// test or the cohort scores that a change was checked against, were
        /// changed meanwhile.
        ExaminationChanged = "examination_changed",
        /// The examination is a draft, and the operation needs it published.
        ExaminationNotPublished = "examination_not_published",
        /// The examination is not closed, and the operation needs it closed.
        ExaminationNotClosed = "examination_not_closed",
        /// A candidate in the room may still start an attempt, or has not
        /// finished one, and the operation needs the room to be over.
        RoomNotFinished = "room_not_finished",
        /// Fewer entries can be given another room than the request names.
        TooFewEntries = "too_few_entries",
        /// The entry has no result to release, since it made no attempt or its
        /// results are cancelled, or one of its attempts is in progress, or
        /// awaits a mark or a cohort score; or, of a computation of cohort
        /// scores, an attempt awaits a mark.
        ResultNotFinal = "result_not_final",
        /// Staff hold the results of the entry back: only a release that names it
        /// takes them.
        ResultHeld = "result_held",
        /// The examination is being rescored, or the kernel is not known to have
        /// accepted or refused a rescoring of it: no result of it counts, of which
        /// a file is asked for or a choice made.
        RescoringInProgress = "rescoring_in_progress",
        /// A computation of the examination's cohort scores is at work: no
        /// result of it counts, of which a file is asked for or a choice made,
        /// and no other is begun.
        CohortScoringInProgress = "cohort_scoring_in_progress",
        /// An entry that is released or holds a cohort score lacks the outcome
        /// that one standardises, as once its score from elsewhere was taken
        /// back, so a new scale, also that of a rescoring, would leave it out,
        /// and move the scores of all others: it is given its score, or
        /// withdrawn, first.
        SourceMissing = "source_missing",
        /// The examination states no cohort scores to compute.
        NoCohortScores = "no_cohort_scores",
        /// The candidate may read no result of the entry: none is released, or
        /// the examination lets its candidates read none.
        ResultsNotReleased = "results_not_released",
        /// The examination issues no score reports.
        ReportsOff = "reports_off",
        /// The report holds letters that none of the fonts of the documents has.
        ReportNotPrintable = "report_not_printable",
        /// The examination lets its candidates read their score alone, so none
        /// reviews an attempt.
        AttemptNotReviewable = "attempt_not_reviewable",
        /// The candidate kept or cancelled the result already, and the choice
        /// does not change.
        ResultChosen = "result_chosen",
        /// No result of the entry awaits its candidate's choice: the examination
        /// offers none, or it is closed.
        ChoiceClosed = "choice_closed",
        /// Results of the examination are released, so what its candidates
        /// read, its cohort scores, and its rank do not change; or those of an
        /// entry are, which nobody can hold back any more.
        ResultsReleased = "results_released",
        /// The examination opens later, at the problem's `opens_at`, and the
        /// entry has no open attempt.
        ExaminationNotOpen = "examination_not_open",
        /// The configuration of Safe Exam Browser is served to staff from 30
        /// minutes before the examination opens until it closes.
        ConfigurationNotServed = "configuration_not_served",
        /// The examination is not taken in Safe Exam Browser, or is published
        /// and its quit password was sealed under a key that is lost.
        NoQuitPassword = "no_quit_password",
        /// The entry has no open attempt, and has made as many attempts as the
        /// examination allows.
        AttemptLimitReached = "attempt_limit_reached",
        /// Staff terminated the entry's last attempt, so it makes no other.
        AttemptTerminated = "attempt_terminated",
        /// The entry is not waiting for admission.
        EntryNotWaiting = "entry_not_waiting",
        /// The entry is waiting for admission, and the operation needs it not
        /// to.
        EntryWaiting = "entry_waiting",
        /// An attempt of the entry is open, and the operation needs none to be.
        AttemptOpen = "attempt_open",
        /// An attempt of the entry, or of the examination, has started, and the
        /// operation needs none to have.
        AttemptStarted = "attempt_started",
        /// The candidate has begun or ended an attempt of the entry since the
        /// client read it.
        AttemptChanged = "attempt_changed",
        /// The entry has no open attempt to intervene in.
        NoOpenAttempt = "no_open_attempt",
        /// The attempt is suspended already.
        AttemptSuspended = "attempt_suspended",
        /// The attempt is not suspended.
        AttemptNotSuspended = "attempt_not_suspended",
        /// The grant names no timed unit of the test with a time limit.
        NoTimeLimit = "no_time_limit",
        /// The grant names a timed unit whose time is over for the attempt.
        TimedUnitEnded = "timed_unit_ended",
        /// The entry is not admitted, so it has no attempt to start or take.
        EntryNotAdmitted = "entry_not_admitted",
        /// The entry is admitted and its candidate has not started its attempt,
        /// so it has none to take.
        AttemptNotStarted = "attempt_not_started",
        /// Every attempt of the examination is suspended, so no candidate
        /// starts one until they are resumed.
        ExaminationSuspended = "examination_suspended",
        /// The kernel refuses to start an attempt with the settings of the
        /// examination or of the entry, which `errors` names, such as a value of
        /// a context variable; staff correct them.
        ExaminationSettingsRefused = "examination_settings_refused",
        /// The test would present the attempt no question with the context values
        /// of the examination and of the entry, or of the preview, so it does not
        /// start: its candidate has chosen none of its parts, or those they chose
        /// have closed.
        NothingPresented = "nothing_presented",
        /// The entry was moved to another examination, which `examination_title`
        /// and `opens_at` name.
        EntryMoved = "entry_moved",
        /// The entry is withdrawn, and its access code refused until it is
        /// reinstated; or it is not withdrawn again, for another reason.
        EntryWithdrawn = "entry_withdrawn",
        /// The candidate record has an entry in the examination already.
        EntryExists = "entry_exists",
        /// The examination states no start code, is not published, or is
        /// outside the time its start code is released in.
        StartCodeClosed = "start_code_closed",
        /// No coordinator has released the examination's start code.
        StartCodeNotReleased = "start_code_not_released",
        /// No response of the item awaits a mark from the marker.
        NoResponseToMark = "no_response_to_mark",
        /// The response is not reserved to the marker.
        ResponseNotReserved = "response_not_reserved",
        /// The response awaits a mark, or the kernel its scores, and the
        /// operation corrects one of them, or changes a mark.
        ResponseNotSettled = "response_not_settled",
        /// The marker's mark is one that only a correction changes: it stood as it
        /// was recorded, or its result is released, a score of the response is
        /// corrected, or a third marker has taken it for adjudication.
        MarkStands = "mark_stands",
        /// Another test of the item bank has the QTI identifier.
        QtiIdentifierInUse = "qti_identifier_in_use",
        /// The test was imported, so it has no assembly to return or revise.
        TestNotAssembled = "test_not_assembled",
        /// The assessment platform assembled the test, so its assembly is revised
        /// where its questions change.
        TestAssembled = "test_assembled",
        /// The test uses a file of its package that a version with other
        /// questions would lack, or it is too large.
        QuestionsNotExchangeable = "questions_not_exchangeable",
        /// The test has a later version than the one whose questions are
        /// exchanged.
        TestChanged = "test_changed",
        /// The section was imported, so it is no question set to return or
        /// change.
        NotAQuestionSet = "not_a_question_set",
        /// The version of the item holds what a question does not, which a
        /// change of it as a question would lose.
        QuestionNotEditable = "question_not_editable",
        /// What `referenced_by` names uses the content, or, where it names
        /// nothing, a preview, which is now ended, or a deleted examination does,
        /// for some seconds more.
        ContentInUse = "content_in_use",
        /// Events after the position are deleted; the problem's `position` is the
        /// one to read after once the resources are read again.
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
        /// A file to import holds more than 10,000 rows.
        TooManyRows = "too_many_rows",
        /// The idempotency key was used for another request.
        IdempotencyKeyReused = "idempotency_key_reused",
        /// The password is commonly used, or made of names known of the staff
        /// member, compared without regard to case.
        PasswordTooCommon = "password_too_common",
        /// The kernel refused a content package or an assembled test; the problem
        /// says why.
        InvalidContent = "invalid_content",
        /// The test version uses a feature the kernel does not deliver, which
        /// the problem names.
        ContentNotDeliverable = "content_not_deliverable",
        /// A CAT engine or its token endpoint is at an address the kernel does
        /// not call.
        CatEngineRefused = "cat_engine_refused",
        /// The item pool a CAT engine reports for an adaptive section differs
        /// from the items the section references, which `errors` names.
        ItemPoolMismatch = "item_pool_mismatch",
        /// The examination would have more than 999,999 entries.
        TooManyEntries = "too_many_entries",
        /// The examination, or its room, has more than the 10,000 score reports that
        /// one document holds.
        TooManyReports = "too_many_reports",
        /// No entry of a published or closed examination has the access code.
        UnknownAccessCode = "unknown_access_code",
        /// The start code given is neither the current one nor the one before.
        StartCodeWrong = "start_code_wrong",
        /// The change carries no `If-Match`, which every change by merge patch
        /// needs.
        PreconditionRequired = "precondition_required",
        /// The assessment platform failed; the request may be repeated.
        InternalError = "internal_error",
        /// A CAT engine or its token endpoint could not be reached, or did not
        /// accept a call; the request may be repeated.
        CatEngineFailed = "cat_engine_failed",
        /// The assessment platform cannot serve the request now; it may be repeated
        /// after the seconds of its `Retry-After`.
        TemporarilyUnavailable = "temporarily_unavailable",
        /// The kernel did not answer, failed, or stayed busy, also when it was asked
        /// again for up to 30 seconds; the request may be repeated.
        KernelUnavailable = "kernel_unavailable",
    }
}

impl Code {
    /// The status a problem with this code is answered with.
    #[expect(clippy::too_many_lines, reason = "a line for each code")]
    pub(crate) const fn status(self) -> StatusCode {
        match self {
            Self::MalformedRequest => StatusCode::BAD_REQUEST,
            Self::Unauthenticated | Self::SignInFailed => StatusCode::UNAUTHORIZED,
            Self::MissingScope
            | Self::ReauthenticationFailed
            | Self::ConfirmationRequired
            | Self::AdministratorRequired
            | Self::NotAssigned
            | Self::StaffMemberRequired
            | Self::CrossOriginRequest
            | Self::SafeExamBrowserRequired
            | Self::OrganizationSuspended => StatusCode::FORBIDDEN,
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::MethodNotAllowed => StatusCode::METHOD_NOT_ALLOWED,
            Self::RequestTimeout => StatusCode::REQUEST_TIMEOUT,
            Self::PasswordNotSet
            | Self::EnrollmentNotStarted
            | Self::EmailAddressInUse
            | Self::LastAdministrator
            | Self::StaffMemberActive
            | Self::FormerStaffMember
            | Self::ReferenceInUse
            | Self::GroupNameInUse
            | Self::PhotosOff
            | Self::PhotoNotShown
            | Self::ExaminationClosed
            | Self::ExaminationPublished
            | Self::ExaminationChanged
            | Self::AdmissionClosed
            | Self::ExaminationNotPublished
            | Self::ExaminationNotClosed
            | Self::RoomNotFinished
            | Self::TooFewEntries
            | Self::ResultNotFinal
            | Self::ResultHeld
            | Self::RescoringInProgress
            | Self::CohortScoringInProgress
            | Self::SourceMissing
            | Self::NoCohortScores
            | Self::ResultsNotReleased
            | Self::ReportsOff
            | Self::ReportNotPrintable
            | Self::ResultsReleased
            | Self::AttemptNotReviewable
            | Self::ResultChosen
            | Self::ChoiceClosed
            | Self::ExaminationNotOpen
            | Self::ConfigurationNotServed
            | Self::NoQuitPassword
            | Self::AttemptLimitReached
            | Self::AttemptTerminated
            | Self::EntryNotWaiting
            | Self::EntryWaiting
            | Self::AttemptOpen
            | Self::AttemptStarted
            | Self::AttemptChanged
            | Self::NoOpenAttempt
            | Self::AttemptSuspended
            | Self::AttemptNotSuspended
            | Self::NoTimeLimit
            | Self::TimedUnitEnded
            | Self::EntryNotAdmitted
            | Self::AttemptNotStarted
            | Self::ExaminationSuspended
            | Self::ExaminationSettingsRefused
            | Self::NothingPresented
            | Self::EntryMoved
            | Self::EntryWithdrawn
            | Self::EntryExists
            | Self::StartCodeClosed
            | Self::StartCodeNotReleased
            | Self::NoResponseToMark
            | Self::ResponseNotReserved
            | Self::ResponseNotSettled
            | Self::MarkStands
            | Self::QtiIdentifierInUse
            | Self::TestNotAssembled
            | Self::TestAssembled
            | Self::QuestionsNotExchangeable
            | Self::TestChanged
            | Self::NotAQuestionSet
            | Self::QuestionNotEditable
            | Self::ContentInUse => StatusCode::CONFLICT,
            Self::PositionExpired => StatusCode::GONE,
            Self::PreconditionFailed => StatusCode::PRECONDITION_FAILED,
            Self::BodyTooLarge | Self::BodyTooSlow => StatusCode::PAYLOAD_TOO_LARGE,
            Self::UnsupportedMediaType => StatusCode::UNSUPPORTED_MEDIA_TYPE,
            Self::InvalidRequest
            | Self::TooManyRows
            | Self::IdempotencyKeyReused
            | Self::PasswordTooCommon
            | Self::InvalidContent
            | Self::ContentNotDeliverable
            | Self::CatEngineRefused
            | Self::ItemPoolMismatch
            | Self::TooManyEntries
            | Self::TooManyReports
            | Self::StartCodeWrong
            | Self::UnknownAccessCode => StatusCode::UNPROCESSABLE_ENTITY,
            Self::PreconditionRequired => StatusCode::PRECONDITION_REQUIRED,
            Self::InternalError => StatusCode::INTERNAL_SERVER_ERROR,
            Self::CatEngineFailed => StatusCode::BAD_GATEWAY,
            Self::TemporarilyUnavailable | Self::KernelUnavailable => {
                StatusCode::SERVICE_UNAVAILABLE
            }
        }
    }
}

impl From<RequestCode> for Code {
    fn from(code: RequestCode) -> Self {
        match code {
            RequestCode::MalformedRequest => Self::MalformedRequest,
            RequestCode::NotFound => Self::NotFound,
            RequestCode::MethodNotAllowed => Self::MethodNotAllowed,
            RequestCode::RequestTimeout => Self::RequestTimeout,
            RequestCode::BodyTooLarge => Self::BodyTooLarge,
            RequestCode::BodyTooSlow => Self::BodyTooSlow,
            RequestCode::UnsupportedMediaType => Self::UnsupportedMediaType,
            RequestCode::InvalidRequest => Self::InvalidRequest,
            RequestCode::PreconditionFailed => Self::PreconditionFailed,
            RequestCode::PreconditionRequired => Self::PreconditionRequired,
        }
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
    /// Each invalid field, each diagnostic of a refused package, or each
    /// fault of a row of a refused file, when there are any.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
    errors: Vec<ProblemEntry>,
    /// With `content_in_use`: what references the content.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    referenced_by: Option<ReferencedBy>,
    /// With `qti_identifier_in_use` of a package: its documents that differ
    /// from the content that has their QTI identifiers.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    identifiers_in_use: Option<IdentifiersInUse>,
    /// With `examination_not_open`: from when the access code is accepted,
    /// the hours of the entry's room, or else the examination's; with
    /// `entry_moved`, the same of the entry it was moved to.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    opens_at: Option<OffsetDateTime>,
    /// With `entry_moved`: the title of the examination the entry was moved
    /// to.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    examination_title: Option<String>,
    /// With `examination_not_open`: the room of the entry, if it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    room: Option<String>,
    /// With `position_expired`: the position of the last event of the log,
    /// to read after once the resources are read again.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    position: Option<String>,
    /// With `safe_exam_browser_required` of an access code: the `https`
    /// address, for 10 minutes, of the examination's configuration, which
    /// Safe Exam Browser opens under the scheme `sebs`; absent where the
    /// browser is open with it, and is of a version whose Browser Exam Key
    /// the examination does not list.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, format = "uri")]
    configuration: Option<String>,
    /// With `result_not_final` of a computation of cohort scores: the
    /// attempts that await a mark; with `source_missing`: those that lack the
    /// outcome that one standardises.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
    attempts: Vec<String>,
}

/// The documents of a package that differ from the content that has their QTI
/// identifiers.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct IdentifiersInUse {
    /// How many there are.
    #[schema(minimum = 1)]
    count: u32,
    /// The first 100 of them: tests, sections, items, and stimuli, each kind
    /// by path.
    documents: Vec<IdentifierInUse>,
}

/// A document of a package, and the content that has its QTI identifier.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct IdentifierInUse {
    /// The path of the document in the package.
    file: String,
    /// Its QTI identifier, with the prefix that the import gives it.
    qti_identifier: String,
    /// Its title.
    title: String,
    /// The content of its kind that has the identifier, with the prefix of
    /// the kind.
    content: String,
    /// The title of the latest version of that content.
    content_title: String,
    /// The number of that version.
    #[schema(minimum = 1)]
    version: u32,
}

/// What references content a deletion would remove.
#[derive(Debug, Default, PartialEq, Eq, Serialize, ToSchema)]
pub(crate) struct ReferencedBy {
    /// How many examinations offer a version of the test; 0 for content of
    /// another kind.
    #[schema(minimum = 0)]
    pub(crate) examinations: i64,
    /// The test versions that pin a version of the content, up to 100; none
    /// of a test.
    pub(crate) test_versions: Vec<PinningTestVersion>,
    /// The content whose latest version refers to the content, up to 100: the
    /// questions about a passage, and the question sets that hold a question;
    /// none of a test.
    pub(crate) content: Vec<ReferringObject>,
    /// The deliveries of the kernel that take a version of the test, which
    /// another client of the tenant created, up to 100; none of content of
    /// another kind.
    pub(crate) deliveries: Vec<String>,
}

/// A test version that pins a version of content.
#[derive(Debug, PartialEq, Eq, Serialize, ToSchema)]
pub(crate) struct PinningTestVersion {
    /// The test.
    #[schema(value_type = crate::id::TestId)]
    pub(crate) test: String,
    /// The title of the test's latest version.
    pub(crate) title: String,
    /// The number of its version.
    #[schema(minimum = 1)]
    pub(crate) version: u32,
}

/// Content whose latest version refers to other content.
#[derive(Debug, PartialEq, Eq, Serialize, ToSchema)]
pub(crate) struct ReferringObject {
    /// Its identifier, with the prefix of its kind.
    pub(crate) content: String,
    /// The title of its latest version.
    pub(crate) title: String,
    /// The number of its latest version.
    #[schema(minimum = 1)]
    pub(crate) version: u32,
}

/// An entry a request on every entry of an examination did not act on, and
/// why.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct EntryRefusal {
    /// The entry.
    entry: EntryId,
    /// The code of the problem a request on the entry alone would have been
    /// answered with.
    reason: Code,
    /// The problem's detail.
    detail: String,
}

impl EntryRefusal {
    /// The refusal of `entry` with `error`.
    pub(crate) fn new(entry: EntryId, error: ApiError) -> Self {
        Self {
            entry,
            reason: error.problem.code,
            detail: error.problem.detail,
        }
    }
}

/// An entry of a problem's `errors`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(untagged)]
pub(crate) enum ProblemEntry {
    /// A field of the request: a query parameter, or a member of the body;
    /// and, for a member that holds a document, the place in it.
    Field {
        /// The parameter's name, or a JSON pointer to the member.
        field: String,
        /// The line of the place, counted from 1.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[schema(nullable = false, minimum = 1)]
        line: Option<u32>,
        /// The column of the place, counted from 1 in characters.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[schema(nullable = false, minimum = 1)]
        column: Option<u32>,
        /// What is wrong with it.
        detail: String,
    },
    /// A file of a package or the document of an assembled test the kernel
    /// refused, by its path, and the place in it, when the fault has one.
    File {
        /// The file's path in the package, or the document's in its root.
        file: String,
        /// The line of the place, counted from 1.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[schema(nullable = false, minimum = 1)]
        line: Option<u32>,
        /// The column of the place, counted from 1 in characters.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[schema(nullable = false, minimum = 1)]
        column: Option<u32>,
        /// What is wrong with it.
        detail: String,
    },
    /// A row of an imported file of comma-separated values. One against the
    /// format, as with a double quote that nothing closes, is the last named,
    /// since where the next row starts is unknown.
    Row {
        /// The number of the row, counted from 1 after the line that names
        /// the columns.
        #[schema(minimum = 1)]
        row: usize,
        /// The name of the column at fault, absent for the row as a whole,
        /// as for one with another number of fields.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[schema(value_type = Option<String>, nullable = false)]
        column_name: Option<&'static str>,
        /// What is wrong with it.
        detail: String,
    },
}

impl ProblemEntry {
    /// The entry of `entry`, a diagnostic of the kernel's refusal of
    /// content, of the file it names or otherwise of `document`.
    pub(crate) fn of_kernel(entry: &provatia_kernel_client::Invalid, document: &str) -> Self {
        Self::File {
            file: entry.file.clone().unwrap_or_else(|| document.to_owned()),
            line: entry.line,
            column: entry.column,
            detail: entry.detail.clone(),
        }
    }

    /// The entry of `diagnostic`, a violation in the document the member
    /// `field`, a JSON pointer, holds.
    pub(crate) fn diagnostic(field: &str, diagnostic: &Diagnostic) -> Self {
        let place = |number: usize| u32::try_from(number).ok();
        let position = diagnostic.position();
        Self::Field {
            field: field.to_owned(),
            line: place(position.line()),
            column: place(position.column()),
            detail: diagnostic.message().to_owned(),
        }
    }
}

impl From<InvalidField> for ProblemEntry {
    fn from(invalid: InvalidField) -> Self {
        Self::Field {
            field: invalid.field,
            line: None,
            column: None,
            detail: invalid.detail,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use axum::body::to_bytes;
    use axum::http::header;

    /// The status, media type, and document of `error`'s response.
    async fn answered(error: ApiError) -> (StatusCode, String, Value) {
        let response = error.into_response();
        let status = response.status();
        let media_type = response.headers()[header::CONTENT_TYPE]
            .to_str()
            .expect("a media type")
            .to_owned();
        let body = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("the document");
        (
            status,
            media_type,
            serde_json::from_slice(&body).expect("a JSON document"),
        )
    }

    #[test]
    fn a_password_without_a_turn_is_answered_with_when_to_send_it_again() {
        let response = ApiError::from(HashError::Busy).into_response();
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(response.headers()[header::RETRY_AFTER], "10");
    }

    #[test]
    fn every_503_says_when_to_send_the_request_again() {
        for response in [
            ApiError::new(Code::KernelUnavailable, "the kernel did not answer").into_response(),
            ApiError::of_silence(),
        ] {
            assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
            assert_eq!(response.headers()[header::RETRY_AFTER], "1");
        }
    }

    #[tokio::test]
    async fn a_refusal_both_apis_share_is_answered_with_its_code_and_fields() {
        let error = RequestError::Invalid(vec![
            InvalidField::new("/title", "is empty"),
            InvalidField::new("/attempt_limit", "is less than 1"),
        ]);
        let (status, media_type, document) = answered(error.into()).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(media_type, "application/problem+json");
        assert_eq!(document["type"], "about:blank");
        assert_eq!(document["title"], "Unprocessable Entity");
        assert_eq!(document["status"], 422);
        assert_eq!(document["code"], "invalid_request");
        assert_eq!(
            document["errors"],
            json!([
                { "field": "/title", "detail": "is empty" },
                { "field": "/attempt_limit", "detail": "is less than 1" },
            ])
        );
    }

    #[tokio::test]
    async fn every_shared_refusal_has_the_status_of_its_code() {
        for (failure, status, code) in [
            (RequestError::TooDeep, 400, "malformed_request"),
            (
                RequestError::Silent(Duration::from_secs(60)),
                408,
                "request_timeout",
            ),
            (RequestError::TooLarge, 413, "body_too_large"),
            (
                RequestError::Slow(Duration::from_secs(600)),
                413,
                "body_too_slow",
            ),
            (
                RequestError::UnsupportedMediaType {
                    expected: "the body is JSON",
                    accept_patch: None,
                },
                415,
                "unsupported_media_type",
            ),
        ] {
            let (answered_status, _, document) = answered(failure.into()).await;
            assert_eq!(answered_status.as_u16(), status, "{code}");
            assert_eq!(document["code"], code);
            assert!(document.get("errors").is_none(), "{document}");
        }
    }
}
