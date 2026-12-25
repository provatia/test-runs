//! The responses several endpoints answer with, as the description lists
//! them.

use std::collections::BTreeMap;

use axum::http::StatusCode;
use provatia_api::operations_mut;
use provatia_api::responses::{
    challenged, described, not_a_merge_patch, unauthenticated, unavailable,
};
use utoipa::IntoResponses;
use utoipa::openapi::response::Response as DescribedResponse;
use utoipa::openapi::{OpenApi, RefOr};

/// The description of the 500 response of every endpoint that reads the
/// database.
const INTERNAL_ERROR: &str =
    "The assessment platform failed; the request may be repeated: `internal_error`";
/// The description of the 503 response of every endpoint that reads the
/// database.
const TEMPORARILY_UNAVAILABLE: &str =
    "The database did not answer in time; the request may be repeated: `temporarily_unavailable`";

/// The description of the 503 response of every endpoint that asks the
/// kernel, which reads the database too.
const KERNEL_UNAVAILABLE: &str = "The kernel did not answer, or failed: `kernel_unavailable`; or the database did not answer in \
     time: `temporarily_unavailable`; the request may be repeated";

/// What the 403 response of every endpoint that asks the kernel adds to its
/// own refusals.
const ORGANIZATION_SUSPENDED: &str =
    "; or the operator has suspended the organisation: `organization_suspended`";

/// Adds to `description` that the endpoints that ask the kernel, which their
/// 503 response says, refuse a suspended organisation.
///
/// # Panics
///
/// Panics if one of them describes no 403 response.
pub(crate) fn describe_suspension(description: &mut OpenApi) {
    for operation in operations_mut(description) {
        let responses = &mut operation.responses.responses;
        let asks_the_kernel = matches!(
            responses.get("503"),
            Some(RefOr::T(response)) if response.description.contains("`kernel_unavailable`")
        );
        if asks_the_kernel {
            let Some(RefOr::T(refusal)) = responses.get_mut("403") else {
                panic!("an endpoint that asks the kernel describes its 403 response");
            };
            refusal.description.push_str(ORGANIZATION_SUSPENDED);
        }
    }
}

/// The responses of every endpoint that reads the database: the
/// assessment platform's failure, and a database that is unavailable.
pub(crate) struct ServiceProblems;

impl IntoResponses for ServiceProblems {
    fn responses() -> BTreeMap<String, RefOr<DescribedResponse>> {
        BTreeMap::from([
            described(StatusCode::INTERNAL_SERVER_ERROR, INTERNAL_ERROR),
            unavailable(TEMPORARILY_UNAVAILABLE),
        ])
    }
}

/// The responses of every endpoint that asks the kernel: those of
/// [`ServiceProblems`], with the kernel's silence or failure. A status has
/// one response in the description, so an endpoint gives one of the two.
pub(crate) struct KernelProblems;

impl IntoResponses for KernelProblems {
    fn responses() -> BTreeMap<String, RefOr<DescribedResponse>> {
        BTreeMap::from([
            described(StatusCode::INTERNAL_SERVER_ERROR, INTERNAL_ERROR),
            unavailable(KERNEL_UNAVAILABLE),
        ])
    }
}

/// The description of the 401 response of every staff endpoint.
const STAFF_UNAUTHENTICATED: &str = "No staff session or platform credential, or one that ended, was revoked, or expired: `unauthenticated`";

/// The refusal of a staff endpoint without a staff session or a platform
/// credential, with the challenge of the credential, for an endpoint whose
/// 403 response is its own.
pub(crate) struct StaffUnauthenticatedProblem;

impl IntoResponses for StaffUnauthenticatedProblem {
    fn responses() -> BTreeMap<String, RefOr<DescribedResponse>> {
        BTreeMap::from([unauthenticated(STAFF_UNAUTHENTICATED)])
    }
}

/// What the 403 response of a staff endpoint that changes something adds to
/// the description of one that reads.
const CROSS_ORIGIN: &str = "; or the request comes from another origin than the assessment platform's: `cross_origin_request`";

/// Defines, for what a staff endpoint needs of its actor, the responses of a
/// request that lacks it: not authenticated, or refused as described.
macro_rules! staff_problems {
    ($($name:ident: $refusal:literal $(, $changing:ident)?;)+) => {$(
        #[doc = concat!("The responses of a request refused: ", $refusal)]
        pub(crate) struct $name;

        impl IntoResponses for $name {
            fn responses() -> BTreeMap<String, RefOr<DescribedResponse>> {
                let refusal = [$refusal $(, staff_problems!(@$changing))?].concat();
                BTreeMap::from([
                    unauthenticated(STAFF_UNAUTHENTICATED),
                    described(StatusCode::FORBIDDEN, &refusal),
                ])
            }
        }
    )+};
    (@changing) => {
        CROSS_ORIGIN
    };
}

staff_problems! {
    AdmissionWriteChangeProblems: "The staff session or the platform credential lacks `admission:write`: `missing_scope`", changing;
    AuditReadProblems: "The staff session or the platform credential lacks `audit:read`: `missing_scope`";
    CandidatesReadProblems: "The staff session or the platform credential lacks `candidates:read`: `missing_scope`";
    CandidatesWriteChangeProblems: "The staff session or the platform credential lacks `candidates:write`: `missing_scope`", changing;
    ContentReadProblems: "The staff session or the platform credential lacks `content:read`: `missing_scope`";
    ContentReadChangeProblems: "The staff session or the platform credential lacks `content:read`: `missing_scope`", changing;
    PreviewStartProblems: "The staff session or the platform credential lacks `content:read`, or, to preview a question, `content:write`: `missing_scope`", changing;
    ContentWriteChangeProblems: "The staff session or the platform credential lacks `content:write`: `missing_scope`", changing;
    EventsReadProblems: "The staff session or the platform credential lacks `events:read`: `missing_scope`";
    ExaminationsReadProblems: "The staff session or the platform credential lacks `examinations:read`: `missing_scope`";
    ExaminationsWriteProblems: "The staff session or the platform credential lacks `examinations:write`: `missing_scope`";
    TestsReadProblems: "The staff session or the platform credential lacks both `examinations:write` and `content:read`: `missing_scope`";
    ExaminationCreateProblems: "The staff session or the platform credential lacks `examinations:write`; or, to release results `at_completion` where an invigilator admits, or where candidates read the solutions and `content:read` is lacking too, or to set `candidates_may_cancel` or `score_reports` to true, or `score_board`, `results:release`; or, to state cohort scores or list linking items, `content:read`: `missing_scope`", changing;
    ExaminationSettingsChangeProblems: "The staff session or the platform credential lacks `examinations:write`; or, to release results `at_completion` where an invigilator admits, or where candidates read the solutions and `content:read` is lacking too, or to set `candidates_may_cancel` or `score_reports` to true, or `score_board`, `results:release`; or, to state cohort scores or list linking items, `content:read`: `missing_scope`; or, in an examination with rooms, no assignment of the staff member covers every room: `not_assigned`", changing;
    InvigilationReadProblems: "The staff session or the platform credential lacks `invigilation:read`: `missing_scope`";
    InvigilationWriteChangeProblems: "The staff session or the platform credential lacks `invigilation:write`: `missing_scope`", changing;
    MarksReadProblems: "The staff session or the platform credential lacks `marks:read`: `missing_scope`";
    MarksWriteProblems: "The staff session or the platform credential lacks `marks:write`: `missing_scope`";
    MarksWriteChangeProblems: "The staff session or the platform credential lacks `marks:write`: `missing_scope`", changing;
    RecordsDeleteChangeProblems: "The staff session or the platform credential lacks `records:delete`: `missing_scope`", changing;
    ResultsReadProblems: "The staff session or the platform credential lacks `results:read`: `missing_scope`";
    ResultsReleaseChangeProblems: "The staff session or the platform credential lacks `results:release`: `missing_scope`", changing;
    ResultsWriteChangeProblems: "The staff session or the platform credential lacks `results:write`: `missing_scope`", changing;
    ExaminationsWriteWholeChangeProblems: "The staff session or the platform credential lacks `examinations:write`: `missing_scope`; or, in an examination with rooms, no assignment of the staff member covers every room: `not_assigned`", changing;
    AdmissionWriteAssignedProblems: "The staff session or the platform credential lacks `admission:write`: `missing_scope`; or, in an examination with rooms, no assignment of the staff member covers the entry: `not_assigned`";
    AdmissionWriteAssignedChangeProblems: "The staff session or the platform credential lacks `admission:write`: `missing_scope`; or, in an examination with rooms, no assignment of the staff member covers the entry: `not_assigned`", changing;
    CandidatesReadAssignedProblems: "The staff session or the platform credential lacks `candidates:read`: `missing_scope`; or every entry of the record is in an examination with rooms, and no assignment of the staff member covers one: `not_assigned`";
    CandidatesWriteAssignedChangeProblems: "The staff session or the platform credential lacks `candidates:write`: `missing_scope`; or every entry of the record is in an examination with rooms, and no assignment of the staff member covers one: `not_assigned`", changing;
    ExaminationsReadAssignedProblems: "The staff session or the platform credential lacks `examinations:read`: `missing_scope`; or, in an examination with rooms, no assignment of the staff member covers the entry: `not_assigned`";
    ExaminationsWriteAssignedChangeProblems: "The staff session or the platform credential lacks `examinations:write`: `missing_scope`; or, in an examination with rooms, no assignment of the staff member covers the entry: `not_assigned`", changing;
    InvigilationReadAssignedProblems: "The staff session or the platform credential lacks `invigilation:read`: `missing_scope`; or, in an examination with rooms, no assignment of the staff member covers the entry: `not_assigned`";
    InvigilationWriteAssignedChangeProblems: "The staff session or the platform credential lacks `invigilation:write`: `missing_scope`; or, in an examination with rooms, no assignment of the staff member covers the entry: `not_assigned`", changing;
    InvigilationReadExaminationProblems: "The staff session or the platform credential lacks `invigilation:read`: `missing_scope`; or, in an examination with rooms, no assignment of the staff member covers one of its entries: `not_assigned`";
    InvigilationWriteExaminationProblems: "The staff session or the platform credential lacks `invigilation:write`: `missing_scope`; or, in an examination with rooms, no assignment of the staff member covers one of its entries: `not_assigned`";
    SignatureProblems: "The staff session or the platform credential lacks `invigilation:write`: `missing_scope`; the request is a platform credential's: `staff_member_required`; or, in an examination with rooms, no assignment of the staff member covers one of its entries: `not_assigned`", changing;
    CoordinationWriteChangeProblems: "The staff session or the platform credential lacks `coordination:write`: `missing_scope`; or, in an examination with rooms, no assignment of the staff member covers one of its entries: `not_assigned`", changing;
    AdministratorProblems: "The request is no staff session of a staff member who holds the administrator role: `administrator_required`";
    AdministratorChangeProblems: "The request is no staff session of a staff member who holds the administrator role: `administrator_required`", changing;
    ConfirmedChangeProblems: "The request is no staff session of a staff member who holds the administrator role: `administrator_required`; or its staff member did not confirm who they are within the last 10 minutes: `confirmation_required`", changing;
}

/// The refusals of a body that is too long, or is not JSON.
pub(crate) struct JsonProblems;

impl IntoResponses for JsonProblems {
    fn responses() -> BTreeMap<String, RefOr<DescribedResponse>> {
        BTreeMap::from([
            described(
                StatusCode::PAYLOAD_TOO_LARGE,
                "The body is longer than the endpoint accepts: `body_too_large`",
            ),
            described(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "The body is not `application/json`: `unsupported_media_type`",
            ),
        ])
    }
}

/// The refusal of an endpoint that takes a staff session alone, with the
/// challenge of its cookie.
pub(crate) struct StaffSessionProblems;

impl IntoResponses for StaffSessionProblems {
    fn responses() -> BTreeMap<String, RefOr<DescribedResponse>> {
        BTreeMap::from([challenged(
            StatusCode::UNAUTHORIZED,
            "No staff session, or one that ended: `unauthenticated`",
            "The challenge `Cookie realm=\"staff_session\"`; no scheme is registered for a cookie",
        )])
    }
}

/// The refusal of an endpoint that takes a sign-in link, with its challenge.
pub(crate) struct SignInLinkProblems;

impl IntoResponses for SignInLinkProblems {
    fn responses() -> BTreeMap<String, RefOr<DescribedResponse>> {
        BTreeMap::from([unauthenticated(
            "No sign-in link, or one that expired or was used up: `unauthenticated`",
        )])
    }
}

/// The refusals of an endpoint that takes an entry token: without one, with
/// its challenge, and from another browser than the examination asks for.
pub(crate) struct EntryTokenProblems;

impl IntoResponses for EntryTokenProblems {
    fn responses() -> BTreeMap<String, RefOr<DescribedResponse>> {
        BTreeMap::from([
            unauthenticated("No entry token, or one that expired or was ended: `unauthenticated`"),
            described(
                StatusCode::FORBIDDEN,
                "The examination is taken in Safe Exam Browser, and the request came from another browser while the entry waits or its attempt is open, which suspends the attempt: `safe_exam_browser_required`",
            ),
        ])
    }
}

/// The refusals of a change by merge patch: a body that is too long or of
/// another media type, and a change without `If-Match`, or of a resource
/// changed since it was read.
pub(crate) struct MergePatchProblems;

impl IntoResponses for MergePatchProblems {
    fn responses() -> BTreeMap<String, RefOr<DescribedResponse>> {
        BTreeMap::from([
            described(
                StatusCode::PRECONDITION_FAILED,
                "The resource was changed since it was read, as `If-Match` names it: `precondition_failed`",
            ),
            described(
                StatusCode::PAYLOAD_TOO_LARGE,
                "The body is longer than the endpoint accepts: `body_too_large`",
            ),
            not_a_merge_patch(),
            described(
                StatusCode::PRECONDITION_REQUIRED,
                "The request has no `If-Match`: `precondition_required`",
            ),
        ])
    }
}
