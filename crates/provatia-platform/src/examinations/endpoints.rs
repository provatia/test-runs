//! Examinations: created as drafts, retrieved, and listed, and the refusals
//! the modules that change, publish, and end one share.

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use provatia_api::member::{self, Enumeration};
use provatia_api::{InvalidField, Members, Page, PageQuery, RequestError, parameter};
use provatia_authoring::CohortScore;
use provatia_kernel_client::{Client, ContentDescription};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::awaited::{self, Awaited, Awaiting};
use super::changed_content::{self, ChangedContent};
use super::changes;
use super::context::ContextValues;
use super::cut_short::CutShort;
use super::entries::{self, RoomEntries};
use super::entry_times::{self, LongerTime, Told};
use super::held;
use super::kernel_requests::{self, Asked};
use super::needs::CandidateNeeds;
use super::part_schedule::{self, ScheduledPart};
use super::practice::ReleaseNeeds;
use super::rank::{self, Rank};
use super::retention;
use super::rooms::{self, ExaminationRoom, NamedRoom};
use super::settings::{
    FaultMembers, attempt_limit, break_minutes, set, start_code_minutes, warning_minutes,
};
use super::shared_items::{self, SharedItems};
use super::supports::OfferedSupports;
use super::window::Window;
use super::{
    Admission, CandidatesRead, DeviceCheck, Examination, ExaminationOrder, ExaminationQuery,
    ExaminationSettings, ExaminationState, ExaminationTitle, HeldBack, ResultsReleased,
    SolutionsShown,
};
use crate::access::Scope;
use crate::access_needs::{self, SupportNeed};
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, authorize, authorized, change_once};
use crate::api::idempotency::{IdempotencyKey, recorded};
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, Code, KernelProblems};
use crate::api::{Created, created, kernel};
use crate::cohort_scoring::endpoints::{self as cohort_endpoints, CohortScoringView};
use crate::cohort_scoring::settings as cohort_settings;
use crate::content::superseded::SupersededContent;
use crate::content::test_assembly::paper_points::{self, PaperPoints};
use crate::content::test_templates::made_tests;
use crate::content::{deletion, outlines};
use crate::database::organization_transaction;
use crate::examinations::offered_test::{read_description, soon};
use crate::id::{ExaminationId, OrganizationId, TestId};
use crate::marking::comparison;
use crate::marking::settings::{self, MarkingSettings, StatedSettings};
use crate::outages::KernelOutage;
use crate::records::AuditRecord;
use crate::records::event_type::EventType;
use crate::records::field_change::FieldChange;
use crate::results::rescoring_changes::{EndedRescoring, load_ended};
use crate::results::rescorings::{ReplacedItem, Rescored, load_rescored};
use crate::results::right_answers;
use crate::score_reports;
use crate::staff::assignments::{self, Coverage};
use crate::state::ApiState;
use provatia_api::Tagged;

/// An examination, as the API writes it.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = Examination)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each holds of an examination or not, apart from the others"
)]
pub(crate) struct ExaminationView {
    /// Its identifier.
    id: ExaminationId,
    /// Its title.
    title: String,
    /// The test it offers.
    test: TestId,
    /// The version of the test it offers.
    test_version: i32,
    /// The later version of the test whose scoring gives its results; absent
    /// until a rescoring with one has ended.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1)]
    scored_test_version: Option<i32>,
    /// From when an access code is accepted.
    #[serde(with = "time::serde::rfc3339")]
    opens_at: OffsetDateTime,
    /// After when no attempt starts.
    #[serde(with = "time::serde::rfc3339")]
    closes_at: OffsetDateTime,
    /// When the kernel completes every attempt still open, if the
    /// examination has an end.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    ends_at: Option<OffsetDateTime>,
    /// The attempts each entry may make.
    attempt_limit: i32,
    /// How its responses to mark are marked.
    marking: StatedSettings,
    /// What a candidate reads with their access code once their result is
    /// released.
    candidates_read: CandidatesRead,
    /// Who admits its entries: an invigilator, or the acceptance of their
    /// access code.
    admitted_by: Admission,
    /// What its candidates check before Start: nothing, their sound, or
    /// their sound and microphone.
    device_check: DeviceCheck,
    /// Whether a candidate's end waits until every question they can still
    /// answer is answered.
    end_waits_for_answers: bool,
    /// The minutes that the breaks of one attempt may take together, for the
    /// candidates whose PNP document grants them, if they are limited.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 0, maximum = 1440)]
    break_minutes: Option<i32>,
    /// The minutes after which its start code changes, if its candidates
    /// start with a code that a coordinator releases and an invigilator
    /// announces.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 5, maximum = 120)]
    start_code_minutes: Option<i32>,
    /// When each test part of its test opens and closes, in the test's
    /// order, each time in UTC; absent when its parts have no schedule.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
    part_schedule: Vec<ScheduledPart>,
    /// Its rooms: those it names, in the order it was given them, and every
    /// other in which one of its entries is; in an examination with rooms,
    /// those the assignments of a staff member who is not an administrator
    /// cover.
    rooms: Vec<ExaminationRoom>,
    /// Its entries without a room; none for a staff member who is not an
    /// administrator and is assigned to rooms alone.
    without_room: RoomEntries,
    /// The minutes before the end of a time limit at which a candidate is
    /// warned.
    #[schema(minimum = 1, maximum = 60)]
    time_warning_minutes: i32,
    /// The PNP document of the supports it offers every candidate as
    /// options, if it states one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    offered_supports: Option<String>,
    /// The access needs `offered_supports` offers.
    offered_needs: Vec<SupportNeed>,
    /// What `offered_supports` offers besides, which stays in it when the
    /// needs change, by the names of its elements, that of a setting after
    /// its support's and a slash.
    other_offered: Vec<String>,
    /// When its results are released: by a release of staff after its close,
    /// or as each attempt is completed.
    results_released: ResultsReleased,
    /// When its candidates read the solutions and the explanation of each
    /// question: every candidate from the close, or each as their result is
    /// released; absent where they read none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    solutions_shown: Option<SolutionsShown>,
    /// Whether its candidates may cancel the result of an attempt, once they
    /// have read it at its end, until the close.
    candidates_may_cancel: bool,
    /// The value of each context variable its attempts start with, by the
    /// variable's identifier, in the JSON binding of QTI values; absent when
    /// it states none.
    #[serde(skip_serializing_if = "Map::is_empty")]
    #[schema(value_type = BTreeMap<String, provatia_api::QtiValue>, required = false)]
    context_values: Map<String, Value>,
    /// The cohort scores it states, computed over its attempts once it is
    /// closed, or for each as it is completed where its result is released
    /// then; absent when it states none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
    cohort_scores: Vec<CohortScore>,
    /// How it ranks its entries; absent when it ranks none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    rank: Option<Rank>,
    /// Whether its score board is on: a public page of its released results
    /// by entry number, at `/candidate/board.html#` and its identifier.
    score_board: bool,
    /// Whether each final result it releases is issued as a numbered score
    /// report, signed under the organisation's report key, which its
    /// candidate downloads and anyone looks up by its number.
    score_reports: bool,
    /// Whether its candidates read, with their released results, the comments
    /// whose markers were told so.
    marker_comments_shown: bool,
    /// Whether its attempts are taken in Safe Exam Browser.
    safe_exam_browser: bool,
    /// The Browser Exam Keys of the versions of Safe Exam Browser its
    /// candidates run, in lower-case hexadecimal; absent where it is not
    /// taken in the browser.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
    browser_exam_keys: Vec<String>,
    /// The Config Key of its configuration of Safe Exam Browser, which its
    /// publication writes; absent before. Whoever reads the configuration
    /// computes it, while a Browser Exam Key rests on the browser's own code
    /// too.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    config_key: Option<String>,
    /// The outages of the kernel between its `opens_at` and its close, in
    /// which the time of every attempt stood still, the earliest first; absent
    /// when there was none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
    outages: Vec<KernelOutage>,
    /// Its state.
    state: ExaminationState,
    /// The identifier of its delivery in the kernel, once published.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    delivery: Option<String>,
    /// When it was created.
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    /// When it was closed: before its `closes_at` where a request closed it
    /// early; absent until it is.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    closed_at: Option<OffsetDateTime>,
}

impl ExaminationView {
    /// `examination`, of whose rooms, and of no room, `counted` holds the
    /// entries.
    pub(super) fn new(
        examination: Examination,
        counted: BTreeMap<Option<String>, RoomEntries>,
    ) -> Self {
        let settings = examination.settings;
        let (rooms, without_room) = rooms::with_entries(settings.rooms, counted);
        let (needs, others) = access_needs::stated_in(
            settings
                .offered_supports
                .as_ref()
                .map(OfferedSupports::as_str),
        );
        Self {
            id: examination.id,
            title: settings.title.into(),
            test: settings.test,
            test_version: settings.test_version,
            scored_test_version: examination.scored_test_version,
            opens_at: settings.window.opens_at(),
            closes_at: settings.window.closes_at(),
            ends_at: settings.window.ends_at(),
            attempt_limit: settings.attempt_limit,
            marking: settings.marking.into(),
            candidates_read: settings.candidates_read,
            admitted_by: settings.admission,
            device_check: settings.device_check,
            end_waits_for_answers: settings.end_waits_for_answers,
            break_minutes: settings.break_minutes,
            start_code_minutes: settings.start_code_minutes,
            part_schedule: settings.part_schedule,
            rooms,
            without_room,
            time_warning_minutes: settings.time_warning_minutes,
            offered_needs: needs.offered,
            other_offered: others.stated,
            offered_supports: settings
                .offered_supports
                .map(|supports| supports.as_str().to_owned()),
            results_released: settings.results_released,
            solutions_shown: settings.solutions_shown,
            candidates_may_cancel: settings.candidates_may_cancel,
            context_values: settings.context_values.to_members(),
            cohort_scores: settings.cohort_scores,
            rank: settings.rank,
            score_board: settings.score_board,
            score_reports: settings.score_reports,
            marker_comments_shown: settings.marker_comments_shown,
            safe_exam_browser: settings.safe_exam_browser,
            browser_exam_keys: settings.browser_exam_keys,
            config_key: examination.config_key,
            outages: examination.outages,
            state: examination.state,
            delivery: examination.delivery.map(|delivery| delivery.to_string()),
            created_at: examination.created_at,
            closed_at: examination.closed_at,
        }
    }
}

/// `examination`, as `transaction` holds it, the answer to a request that
/// changes it or acts on it.
pub(super) async fn viewed(
    transaction: &mut PgConnection,
    examination: Examination,
) -> Result<ExaminationView, sqlx::Error> {
    let counted = entries::count_by_room(transaction, examination.id, None).await?;
    Ok(ExaminationView::new(examination, counted))
}

/// A request to create an examination, as a draft.
#[derive(ToSchema)]
#[expect(
    dead_code,
    clippy::struct_excessive_bools,
    reason = "describes the body, which `Requested::read` reads"
)]
struct CreateExamination {
    /// Its title, of 1 to 200 characters.
    #[schema(value_type = String, min_length = 1, max_length = 200)]
    title: ExaminationTitle,
    /// The test of the item bank it offers.
    test: TestId,
    /// The version of the test it offers.
    #[schema(minimum = 1)]
    test_version: i32,
    /// From when an access code is accepted, an RFC 3339 time.
    #[schema(value_type = String, format = DateTime)]
    opens_at: OffsetDateTime,
    /// After when no attempt starts, an RFC 3339 time later than
    /// `opens_at`.
    #[schema(value_type = String, format = DateTime)]
    closes_at: OffsetDateTime,
    /// When the kernel completes every attempt still open, an RFC 3339 time
    /// no earlier than `closes_at`; no end when omitted, so that an
    /// attempt open at `closes_at` runs until its candidate or its own time
    /// ends it.
    #[schema(value_type = String, format = DateTime, nullable = false, required = false)]
    ends_at: Option<OffsetDateTime>,
    /// The attempts each entry may make, from 1 to 10.
    #[schema(minimum = 1, maximum = 10)]
    attempt_limit: i32,
    /// How its responses to mark are marked; by 1 marker when omitted.
    #[schema(value_type = StatedSettings, required = false)]
    marking: MarkingSettings,
    /// What a candidate reads with their access code once their result is
    /// released; `nothing` when omitted.
    #[schema(required = false)]
    candidates_read: CandidatesRead,
    /// Who admits its entries: `invigilator`, by an admission of each
    /// waiting entry, or `automatic`, as its access code is accepted;
    /// `invigilator` when omitted.
    #[schema(required = false)]
    admitted_by: Admission,
    /// What its candidates check before Start: `none`, when omitted,
    /// `sound`, that they hear a sample sound, or `sound_and_microphone`,
    /// that they also hear a recording of their voice played back. The list
    /// of the tests gives the one that fits each.
    #[schema(required = false)]
    device_check: DeviceCheck,
    /// Whether a candidate's end waits until every question they can still
    /// answer is answered; `false` when omitted. In a test without a time
    /// limit, nothing but `ends_at` then ends the attempt of whoever leaves
    /// one open.
    #[schema(required = false)]
    end_waits_for_answers: bool,
    /// The minutes, from 0 to 1,440, that the breaks of one attempt may take
    /// together, for the candidates whose PNP document grants them; no
    /// limit when omitted.
    #[schema(nullable = false, minimum = 0, maximum = 1440)]
    break_minutes: Option<i32>,
    /// The minutes, from 5 to 120, after which its start code changes, by
    /// which its candidates start only with the code a coordinator releases
    /// and an invigilator announces; no start code when omitted.
    #[schema(nullable = false, minimum = 5, maximum = 120)]
    start_code_minutes: Option<i32>,
    /// When each test part of its test opens and closes: each part once, in
    /// the test's order, none opening before the one before closes; no
    /// schedule when omitted.
    #[schema(required = false, min_items = 1, max_items = 100)]
    part_schedule: Vec<ScheduledPart>,
    /// Its rooms, each once, with hours of its own within the window or
    /// with the window's; none when omitted.
    #[schema(required = false, max_items = 1000)]
    rooms: Vec<NamedRoom>,
    /// The minutes before the end of a time limit at which a candidate is
    /// warned, from 1 to 60; 5 when omitted.
    #[schema(required = false, minimum = 1, maximum = 60)]
    time_warning_minutes: i32,
    /// A PNP document of at most 8,192 bytes that offers supports as
    /// options to every candidate, and does nothing else.
    #[schema(value_type = String, required = false, max_length = 8192)]
    offered_supports: Option<OfferedSupports>,
    /// The access needs it offers every candidate, which are written into
    /// `offered_supports`.
    #[schema(required = false, nullable = false)]
    offered_needs: Option<Vec<SupportNeed>>,
    /// When its results are released: `by_staff`, when omitted, or
    /// `at_completion`, which needs no standardised cohort score, and
    /// `results:release`, but where entries are admitted automatically: there
    /// nothing else where candidates read no solutions, and `content:read` in
    /// its place where they do.
    #[schema(required = false)]
    results_released: ResultsReleased,
    /// When its candidates read the solutions and the explanation of each
    /// question, only where they read `score_responses_and_solutions`:
    /// `at_close`, when omitted, every candidate from the close, or
    /// `at_completion`, each as their result is released, which needs results
    /// released `at_completion`, and by which the first attempt of each entry
    /// decides its rank and its row of the score board.
    #[schema(required = false, nullable = false)]
    solutions_shown: Option<SolutionsShown>,
    /// Whether its candidates may cancel the result of an attempt, once they
    /// have read it at its end, until the close: `false` when omitted;
    /// `true` needs `results:release`, and candidates who read something.
    #[schema(required = false)]
    candidates_may_cancel: bool,
    /// The value of each context variable its attempts start with, by the
    /// variable's identifier, in the JSON binding of QTI values, at most
    /// 65,536 bytes and 1,000 values in all, each a value its test takes: of
    /// a variable that chooses test parts, the identifiers of those alone.
    #[schema(value_type = BTreeMap<String, provatia_api::QtiValue>, required = false)]
    context_values: ContextValues,
    /// The cohort scores it states, each of a test outcome of its own,
    /// computed over its attempts once it is closed, or for each as it is
    /// completed where its result is released then; when omitted, those
    /// that the template of its test states, and none for a test made
    /// otherwise.
    #[schema(nullable = false)]
    cohort_scores: Option<Vec<CohortScore>>,
    /// How it ranks its entries, by 1 to 5 numeric test outcomes in order,
    /// and whether its candidates read their rank; none when omitted.
    #[schema(required = false, nullable = false)]
    rank: Option<Rank>,
    /// Whether its score board is on, which needs `results:release`, results
    /// released `at_completion`, and candidates who read something; off when
    /// omitted.
    #[schema(required = false)]
    score_board: bool,
    /// Whether each final result it releases is issued as a score report,
    /// which needs `results:release` and candidates who read something;
    /// not when omitted.
    #[schema(required = false)]
    score_reports: bool,
    /// Whether its candidates read, with their released results, the comments
    /// of the marks that the scores of each response rest on, which needs
    /// candidates who read something; not when omitted. A marker is told so as
    /// they take a response, and a comment written before never comes with a
    /// result.
    #[schema(required = false)]
    marker_comments_shown: bool,
    /// Whether its attempts are taken in Safe Exam Browser, which needs
    /// admission by an invigilator; `false` when omitted. A change lists its
    /// Browser Exam Keys, once a browser has computed them from its
    /// configuration.
    #[schema(required = false)]
    safe_exam_browser: bool,
}

/// The examination that a [`CreateExamination`] asks for.
struct Requested {
    settings: ExaminationSettings,
    /// Whether it states cohort scores, be it none, so that those of the
    /// template of its test do not take their place.
    states_cohort_scores: bool,
}

impl Requested {
    /// The request `members` hold.
    fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let title = members.required("title", member::parsed);
        let test = members.required("test", member::identifier);
        let test_version = members.required("test_version", member::positive_integer);
        let opens_at = members.required("opens_at", member::rfc3339_time);
        let closes_at = members.required("closes_at", member::rfc3339_time);
        let ends_at = members.optional("ends_at", member::rfc3339_time);
        let attempt_limit = members.required("attempt_limit", attempt_limit);
        let marking = settings::read(&mut members);
        let candidates_read = members.optional("candidates_read", member::enumerated);
        let admission = members.optional("admitted_by", member::enumerated);
        let device_check = members.optional("device_check", member::enumerated);
        let end_waits_for_answers = flag(&mut members, "end_waits_for_answers");
        let break_minutes = members.optional("break_minutes", break_minutes);
        let start_code_minutes = members.optional("start_code_minutes", start_code_minutes);
        let part_schedule = part_schedule::read(&mut members);
        let rooms = rooms::read(&mut members);
        let time_warning_minutes = members.optional("time_warning_minutes", warning_minutes);
        let offered_supports = stated_supports(&mut members);
        let results_released = members.optional("results_released", member::enumerated);
        let solutions_shown = members.optional("solutions_shown", member::enumerated);
        let candidates_may_cancel = flag(&mut members, "candidates_may_cancel");
        let cohort_scores = cohort_settings::read(&mut members);
        let rank = rank::read(&mut members);
        let score_board = flag(&mut members, "score_board");
        let score_reports = flag(&mut members, "score_reports");
        let marker_comments_shown = flag(&mut members, "marker_comments_shown");
        let safe_exam_browser = flag(&mut members, "safe_exam_browser");
        let context_values = members.optional("context_values", context_object);
        let window = opens_at.zip(closes_at).and_then(|(opens_at, closes_at)| {
            Window::new(opens_at, closes_at, ends_at)
                .map_err(|error| members.fault(error.member(), &error.to_string()))
                .ok()
        });
        let states_cohort_scores = cohort_scores.is_some();
        let stated = title
            .zip(test.zip(test_version))
            .zip(window)
            .zip(attempt_limit);
        let stated = stated.map(|(((title, test), window), attempt_limit)| {
            let mut settings = ExaminationSettings::new(title, test, window);
            settings.attempt_limit = attempt_limit;
            settings.marking = marking;
            set(&mut settings.candidates_read, candidates_read);
            set(&mut settings.admission, admission);
            set(&mut settings.device_check, device_check);
            settings.end_waits_for_answers = end_waits_for_answers;
            settings.break_minutes = break_minutes;
            settings.start_code_minutes = start_code_minutes;
            set(&mut settings.part_schedule, part_schedule);
            set(&mut settings.rooms, rooms);
            set(&mut settings.time_warning_minutes, time_warning_minutes);
            settings.offered_supports = offered_supports;
            set(&mut settings.results_released, results_released);
            settings.show_solutions(solutions_shown);
            settings.candidates_may_cancel = candidates_may_cancel;
            set(&mut settings.cohort_scores, cohort_scores);
            settings.rank = rank;
            settings.score_board = score_board;
            settings.score_reports = score_reports;
            settings.marker_comments_shown = marker_comments_shown;
            settings.safe_exam_browser = safe_exam_browser;
            settings
        });
        let mut settings = members.finish(stated)?;
        if let Some(values) = context_values {
            settings.context_values = ContextValues::read(values)
                .map_err(|error| RequestError::Invalid(vec![error.field()]))?;
        }
        Ok(Self {
            settings,
            states_cohort_scores,
        })
    }
}

/// Reads a member that must be an object of values by context variable.
fn context_object(value: &Value) -> Result<Map<String, Value>, String> {
    value
        .as_object()
        .cloned()
        .ok_or_else(|| "must be an object of values by context variable".to_owned())
}

/// The member `name`, a boolean, of `members`; `false` when omitted.
fn flag(members: &mut Members<ApiError>, name: &'static str) -> bool {
    members.optional(name, member::boolean).unwrap_or(false)
}

/// The supports that the members `offered_supports` and `offered_needs` of
/// `members` offer together.
fn stated_supports(members: &mut Members<ApiError>) -> Option<OfferedSupports> {
    let supports = members.optional("offered_supports", OfferedSupports::of_member);
    match access_needs::offered(members, "offered_needs") {
        None => supports,
        Some(needs) => {
            OfferedSupports::offering(supports.as_ref(), needs).unwrap_or_else(|error| {
                members.fault("offered_needs", &error.of_needs());
                None
            })
        }
    }
}

#[utoipa::path(
    post,
    path = "/examinations",
    operation_id = "create_examination",
    tag = "examinations",
    summary = "Create an examination",
    description = "Creates an examination as a draft, which offers one version of a test of the item bank within \
                   its window. An invigilator or a coordinator who creates one and is no administrator is assigned \
                   to the whole of it, unless they hold 1,000 assignments.",
    params(IdempotencyKey),
    request_body(content = CreateExamination, content_type = "application/json"),
    responses(
        (status = 201, description = "The examination, a draft", body = ExaminationView, headers(("Location" = String, description = "The path of the examination"))),
        (status = 403, description = "the staff session or the platform credential lacks `examinations:write`; or, to release results `at_completion` where an invigilator admits, or where candidates read the solutions and `content:read` is lacking too, or to set `candidates_may_cancel` or `score_reports` to true, or `score_board`, `results:release`; or, to state cohort scores, `content:read`: `missing_scope`"),
        (status = 422, description = "A member is missing or invalid, `closes_at` is no later than `opens_at`, `ends_at` is earlier than `closes_at`, the marking settings do not go together, Safe Exam Browser is required in an examination that admits automatically, a context value is one the test does not take, a variable it does not declare or a value not of each declaration's type, named as `/context_values/COHRT`, or the schedule of test parts is not one of each part of the test in its order, a part it does not hold named as `/part_schedule/0/test_part`, the test is being deleted from the item bank, named as `/test`, or the item bank lacks the version of it that one of these settings is checked against, named as `/test_version`: `invalid_request`"),
        KernelProblems,
    ),
    security(("staff_session" = ["examinations:write"]), ("platform_credential" = ["examinations:write"])),
)]
pub(crate) async fn create(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    members: Members<ApiError>,
) -> Result<Created<ExaminationView>, ApiError> {
    let once = key.of(members.fingerprint("create examination", &[]));
    let Requested {
        settings: mut request,
        states_cohort_scores,
    } = Requested::read(members)?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    // Before the database or the kernel is asked what the test holds.
    authorize(state.pool(), organization, actor, Scope::ExaminationsWrite).await?;
    let states_scores = !request.cohort_scores.is_empty();
    if !states_cohort_scores {
        let mut transaction = organization_transaction(state.pool(), organization).await?;
        let scores = made_tests::cohort_scores(&mut transaction, request.test).await?;
        request.cohort_scores = scores.to_vec();
        transaction.commit().await?;
    }
    let faults = request.faults(FaultMembers::OF_CREATION, ExaminationState::Draft);
    if !faults.is_empty() {
        return Err(RequestError::Invalid(faults).into());
    }
    // Solutions are shown at completion only where results are released then.
    let needs = ReleaseNeeds::of(&request);
    needs.authorize(state.pool(), organization, actor).await?;
    if request.candidates_may_cancel || request.score_board || request.score_reports {
        // A result read before its release, a public board of results, and
        // results disclosed as reports need `results:release`
        // (`specs/platform/access` "Write scopes of results and records").
        authorize(state.pool(), organization, actor, Scope::ResultsRelease).await?;
    }
    if states_scores {
        // They name what the test holds, which `content:read` reads
        // (`specs/platform/access` "Cohort scores stated with the content").
        authorize(state.pool(), organization, actor, Scope::ContentRead).await?;
        cohort_settings::check(&state, organization, &request, false).await?;
    }
    held::check(&state, organization, &request).await?;
    change_once(
        &state.database,
        organization,
        authenticated.actor(),
        Access::Scope(Scope::ExaminationsWrite),
        &once,
        async |transaction| {
            deletion::refuse_deleted_test(transaction, request.test).await?;
            let examination = super::insert(transaction, organization, &request).await?;
            let mut records = vec![AuditRecord::new("examination.create", &examination.id)];
            let assigned =
                assignments::insert_for_creator(transaction, actor, examination.id).await?;
            records.extend(assigned.map(|creator| {
                let assignments = FieldChange::alone("/assignments".to_owned());
                AuditRecord::new("staff.update", &creator).naming(vec![assignments])
            }));
            let created = examination.event(EventType::ExaminationCreated);
            Ok((
                examination.id.to_string(),
                Changed::of_each(
                    viewed(transaction, examination).await?,
                    records,
                    vec![created],
                ),
            ))
        },
        async |transaction, examination| current_in(transaction, recorded(&examination)?).await,
    )
    .await
    .map(|value| created(format!("/v1/examinations/{}", value.id), value))
}

/// The examination `examination` of the organisation `organization` as it
/// now stands, the answer to a repeat of an action on it.
pub(crate) async fn current(
    pool: &PgPool,
    organization: OrganizationId,
    examination: ExaminationId,
) -> Result<Json<ExaminationView>, ApiError> {
    let mut transaction = organization_transaction(pool, organization).await?;
    let current = current_in(&mut transaction, examination).await?;
    transaction.commit().await?;
    Ok(Json(current))
}

/// The same, of the organisation `transaction` acts for.
pub(super) async fn current_in(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<ExaminationView, ApiError> {
    let current = found(transaction, examination).await?;
    Ok(viewed(transaction, current).await?)
}

/// The examination `examination` of the organisation `transaction` acts
/// for; 404 when it has no such examination.
pub(crate) async fn found(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Examination, ApiError> {
    super::load(transaction, examination)
        .await?
        .ok_or_else(|| unknown(examination))
}

/// The published examination `examination` of the organisation `transaction`
/// acts for, whose entries are admitted and whose attempts are intervened
/// in; refuses a draft with `examination_not_published`, a closed one with
/// `examination_closed`, and any other identifier with 404.
pub(crate) async fn published(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Examination, ApiError> {
    let examination = found(transaction, examination).await?;
    match examination.state {
        ExaminationState::Draft => Err(not_published(examination.id)),
        ExaminationState::Published => Ok(examination),
        ExaminationState::Closed => Err(closed(examination.id)),
    }
}

/// The refusal of an identifier no examination of the organisation has.
pub(crate) fn unknown(examination: ExaminationId) -> ApiError {
    ApiError::not_found(format!("no examination is {examination}"))
}

/// The examinations a list is limited to.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct ExaminationFilter {
    /// Only the examinations in this state.
    #[param(value_type = Option<ExaminationState>, nullable = false)]
    state: Option<String>,
    /// Only the examinations that offer this test, in any version.
    #[param(value_type = Option<TestId>, nullable = false)]
    test: Option<String>,
    /// With `true`, only the examinations that await something of the staff
    /// that the request's scopes read: an entry that waits; a response to
    /// mark, with `marks:write`; or, with `results:read`, the release of a
    /// closed examination whose candidates read something of their results, a
    /// key in doubt, or cohort scores whose last computation was refused. With
    /// `false`, only the others.
    #[param(value_type = Option<bool>, nullable = false)]
    awaiting: Option<String>,
    /// The order of the examinations, `oldest` first when omitted.
    #[param(value_type = Option<ExaminationOrder>, inline, nullable = false)]
    order: Option<String>,
}

/// An examination in a list: what a list of them shows, and what it awaits
/// of the staff. Reading it alone gives the rest.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ListedExamination {
    /// Its identifier.
    id: ExaminationId,
    /// Its title.
    title: String,
    /// The test it offers.
    test: TestId,
    /// The title of the version of the test it offers; absent until the
    /// tests were listed once with that version.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    test_title: Option<String>,
    /// Its state.
    state: ExaminationState,
    /// From when an access code is accepted.
    #[serde(with = "time::serde::rfc3339")]
    opens_at: OffsetDateTime,
    /// After when no attempt starts.
    #[serde(with = "time::serde::rfc3339")]
    closes_at: OffsetDateTime,
    /// When it was closed: before its `closes_at` where a request closed it
    /// early; absent until it is.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    closed_at: Option<OffsetDateTime>,
    /// Who admits its entries: where that is `automatic`, none waits for a
    /// staff member.
    admitted_by: Admission,
    /// What a candidate reads with their access code once their result is
    /// released.
    candidates_read: CandidatesRead,
    /// What it awaits.
    #[serde(flatten)]
    awaited: Awaited,
}

impl ListedExamination {
    /// `examination` in a list, whose test version has the title
    /// `test_title`, awaiting `awaited`.
    fn new(examination: Examination, test_title: Option<String>, awaited: Awaited) -> Self {
        Self {
            id: examination.id,
            title: examination.settings.title.into(),
            test: examination.settings.test,
            test_title,
            state: examination.state,
            opens_at: examination.settings.window.opens_at(),
            closes_at: examination.settings.window.closes_at(),
            closed_at: examination.closed_at,
            admitted_by: examination.settings.admission,
            candidates_read: examination.settings.candidates_read,
            awaited,
        }
    }
}

#[utoipa::path(
    get,
    path = "/examinations",
    operation_id = "list_examinations",
    tag = "examinations",
    summary = "List examinations",
    description = "The organisation's examinations, oldest first unless asked otherwise, a page at a time, each \
                   with what it awaits of the staff, limited to those in a state, and to those that await \
                   something or nothing, when given.",
    params(ExaminationFilter, PageQuery),
    responses(
        (status = 200, description = "A page of examinations", body = Page<ListedExamination>),
    ),
    security(("staff_session" = ["examinations:read"]), ("platform_credential" = ["examinations:read"])),
)]
pub(crate) async fn list(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    page: Result<Query<PageQuery>, QueryRejection>,
    filter: Result<Query<ExaminationFilter>, QueryRejection>,
) -> Result<Json<Page<ListedExamination>>, ApiError> {
    let (page, asked) = page?.0.validate_with(filter?.0.read())?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let (mut transaction, held) =
        authorized(state.pool(), organization, actor, Scope::ExaminationsRead).await?;
    let bound = assignments::bound_staff_member(&mut transaction, actor).await?;
    let reader = (authenticated.staff_actor(), held.as_slice());
    let rows = super::list(
        &mut transaction,
        &ExaminationQuery {
            state: asked.state,
            awaiting: asked
                .awaiting
                .map(|something| Awaiting::of(reader, bound, something)),
            test: asked.test,
            page: Some(page),
            order: asked.order,
            ..ExaminationQuery::default()
        },
    )
    .await?;
    let page = page.page(rows, |examination| examination.id.uuid().as_u128());
    let listed: Vec<_> = page.data.iter().map(|examination| examination.id).collect();
    let awaited = awaited::count(&mut transaction, reader, bound, &listed).await?;
    let versions: Vec<_> = (page.data.iter())
        .map(|examination| examination.settings.tested())
        .collect();
    let titles = outlines::list_titles(&mut transaction, &versions).await?;
    transaction.commit().await?;
    Ok(Json(Page {
        data: page
            .data
            .into_iter()
            .zip(versions)
            .map(|(examination, version)| {
                let awaited = awaited(examination.id);
                ListedExamination::new(examination, titles.get(&version).cloned(), awaited)
            })
            .collect(),
        next_cursor: page.next_cursor,
    }))
}

/// What the parameters of a list of examinations ask for.
struct AskedExaminations {
    state: Option<ExaminationState>,
    test: Option<TestId>,
    awaiting: Option<bool>,
    order: ExaminationOrder,
}

impl ExaminationFilter {
    /// What the parameters ask for, or each that is invalid.
    fn read(self) -> Result<AskedExaminations, Vec<InvalidField>> {
        let state = filter_state(self.state);
        let order = self
            .order
            .map(|order| member::enumerated(&Value::from(order)))
            .transpose()
            .map_err(|detail| vec![InvalidField::new("order", detail)]);
        let awaiting = self
            .awaiting
            .map(|asked| parameter::boolean("awaiting", &asked))
            .transpose()
            .map_err(|field| vec![field]);
        let test = self
            .test
            .map(|test| member::identifier(&Value::from(test)))
            .transpose()
            .map_err(|detail| vec![InvalidField::new("test", detail)]);
        match (state, test, awaiting, order) {
            (Ok(state), Ok(test), Ok(awaiting), Ok(order)) => Ok(AskedExaminations {
                state,
                test,
                awaiting,
                order: order.unwrap_or_default(),
            }),
            (state, test, awaiting, order) => {
                let refused = [state.err(), test.err(), awaiting.err(), order.err()];
                Err(refused.into_iter().flatten().flatten().collect())
            }
        }
    }
}

/// The state the parameter `state` of a list names, if it is given.
pub(crate) fn filter_state<T: Enumeration>(
    state: Option<String>,
) -> Result<Option<T>, Vec<InvalidField>> {
    state
        .map(|state| member::enumerated(&Value::from(state)))
        .transpose()
        .map_err(|detail| vec![InvalidField::new("state", detail)])
}

/// Refuses a change to `examination`, of the organisation `transaction` acts
/// for, when it is closed or its close is asked for. The answer holds until
/// the commit only where `transaction` has locked it.
pub(crate) async fn refuse_closed(
    transaction: &mut PgConnection,
    examination: &Examination,
) -> Result<(), ApiError> {
    if examination.state == ExaminationState::Closed
        || kernel_requests::load_any(transaction, examination.id, Asked::Close).await?
    {
        Err(closed(examination.id))
    } else {
        Ok(())
    }
}

/// The refusal of a change to a closed examination, or one whose close is
/// asked for.
pub(crate) fn closed(examination: ExaminationId) -> ApiError {
    ApiError::new(
        Code::ExaminationClosed,
        format!("the examination {examination} is closed or being closed"),
    )
}

/// The refusal of an operation of a published examination on a draft.
pub(crate) fn not_published(examination: ExaminationId) -> ApiError {
    ApiError::new(
        Code::ExaminationNotPublished,
        format!("the examination {examination} is not published"),
    )
}

/// An examination, with what its rescorings did as the kernel holds it.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct RescoredExamination {
    /// The examination.
    #[serde(flatten)]
    examination: ExaminationView,
    /// The title of the version of the test it offers; absent when the kernel
    /// does not answer with it within 1 second.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    test_title: Option<String>,
    /// The item versions its rescorings put in the place of those its test
    /// presents, the latest of each item.
    replacements: Vec<ReplacedItem>,
    /// The progress of its rescoring, while one runs.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    rescoring: Option<Progress>,
}

impl RescoredExamination {
    /// `examination`, of `organization`, with the title of its test and what
    /// its rescorings did; the kernel is asked only for a title the instance
    /// does not keep, and for an examination it has rescored.
    pub(crate) async fn load(
        state: &ApiState,
        organization: OrganizationId,
        examination: Examination,
    ) -> Result<Self, ApiError> {
        let client = if asks_kernel(&examination) {
            Some(kernel::client(state, organization).await?)
        } else {
            None
        };
        let client = client.as_ref();
        let described = test_description(state, organization, &examination).await;
        let described = described.as_deref();
        let mut transaction = organization_transaction(state.pool(), organization).await?;
        let counted = entries::count_by_room(&mut transaction, examination.id, None).await?;
        transaction.commit().await?;
        let examination = (examination, counted);
        Self::described(state, client, organization, examination, described).await
    }

    /// `examination`, whose entries `counted` holds by their room, as
    /// [`Self::load`] gives it, with the title of `described`, the description
    /// of its test version, its rescorings read with `client`.
    async fn described(
        state: &ApiState,
        client: Option<&Client>,
        organization: OrganizationId,
        (examination, counted): (Examination, BTreeMap<Option<String>, RoomEntries>),
        described: Option<&ContentDescription>,
    ) -> Result<Self, ApiError> {
        let rescored = match (&examination.delivery, client) {
            (Some(delivery), Some(client)) if examination.rescorings_ended.is_some() => {
                // A delivery deleted since is scored by nothing.
                let rescored =
                    load_rescored(client, &state.descriptions, organization, delivery).await;
                kernel::if_held(rescored)?.unwrap_or_default()
            }
            _ => Rescored::default(),
        };
        let rescoring = Progress::of(&rescored, &examination);
        Ok(Self {
            test_title: described.map(|described| described.title.clone()),
            examination: ExaminationView::new(examination, counted),
            replacements: rescored.replacements,
            rescoring,
        })
    }
}

/// An examination read alone, with its entries and what it awaits.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ExaminationInFull {
    /// The examination.
    #[serde(flatten)]
    examination: RescoredExamination,
    /// The entries it has, without those withdrawn, of those that the
    /// assignments of the staff member cover.
    #[schema(minimum = 0)]
    entries: i64,
    /// Whether the assignments of the staff member cover every entry of it,
    /// whatever its room.
    covers_every_entry: bool,
    /// Those of the `entries` that are `absent` or `refused`, whose candidates
    /// did not take the examination once it is closed.
    #[schema(minimum = 0)]
    entries_not_taken: i64,
    /// The longest an attempt of one of its entries runs without additional
    /// time, in seconds, by the test parts that its candidate takes, or before
    /// it has any, those that its `context_values` name; absent where nothing
    /// limits it, where that is no part, and when the kernel does not describe
    /// the test within 1 second.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 0)]
    maximum_seconds: Option<u64>,
    /// The rooms in which somebody may take longer than `maximum_seconds`, by
    /// the additional time or the breaks of a candidate, in order of their
    /// names, for a request with `candidates:read`: those that `rooms` names,
    /// for a staff member who is not an administrator. Absent when the kernel
    /// does not describe the test within 1 second.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    longer_times: Option<Vec<LongerTime>>,
    /// When its first result was released, after which what its candidates
    /// read, its cohort scores, and its rank do not change; absent before.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    first_released_at: Option<OffsetDateTime>,
    /// When it is deleted at the earliest, once it is closed in an
    /// organisation that gives closed examinations a retention.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    deletes_at: Option<OffsetDateTime>,
    /// The score reports its results are issued as, which its deletion
    /// erases, for a request with `records:delete`, once it is closed;
    /// absent where its results are not issued as score reports.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 0)]
    score_reports_issued: Option<i64>,
    /// What it awaits.
    #[serde(flatten)]
    awaited: Awaited,
    /// Whether a marker has marked a response of it, for a request with
    /// `marks:read`, so that `GET
    /// /v1/examinations/{examination}/markers/comparison` may have markers to
    /// compare once `responses_to_mark` is 0. A mark that waits for the range it
    /// was given in is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    marked: Option<bool>,
    /// Where its cohort scores stand, for a request with `results:read`,
    /// when it states any.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    cohort_scoring: Option<CohortScoringView>,
    /// Whether its right answers are being counted, for a request with
    /// `results:read`, once it is closed: the count of a release names no
    /// question until they are. `false` where it would name none, as of fewer
    /// than 30 candidates.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    counting_right_answers: Option<bool>,
    /// The last of its rescorings that ended, and how much it changed, for a
    /// request with `results:read`; absent before one has, while the results
    /// await their cohort scores after it, and once a program that is not the
    /// assessment platform has the kernel rescore the delivery.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    last_rescoring: Option<EndedRescoring>,
    /// The other examinations, published or closed, that can present items
    /// of its test version, whatever their test: the 20 that open last, the
    /// last first, after those in which an item of a draft is annulled; absent
    /// when the kernel does not describe its test version within 1 second, or,
    /// of a draft, does not say within another which items these are.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, max_items = 20)]
    shared_items: Option<Vec<SharedItems>>,
    /// Of a draft, the number of the latest version of its test, which is
    /// greater than `test_version` where the draft offers an earlier one;
    /// absent where `shared_items` is.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 1)]
    latest_test_version: Option<u32>,
    /// Of a draft, the questions, passages, and question sets that its test
    /// version holds in an earlier version than the item bank has, which its
    /// candidates would be given; absent where `shared_items` is.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    superseded_content: Option<Vec<SupersededContent>>,
    /// The entries whose additional time or breaks may not fit before
    /// `ends_at`; absent once it is closed, and when the kernel does not
    /// describe its test version within 1 second.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    cut_short: Option<CutShort>,
    /// Of a draft, what the papers of its candidates are worth, where its test
    /// is scored in points and gives them items worth different points; absent
    /// where an item declares no maximum of its score.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    paper_points: Option<PaperPoints>,
    /// What its test needs of each candidate beside their answers, without
    /// the scores that its cohort scores set; absent when the kernel does not
    /// describe its test version within 1 second.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    candidate_needs: Option<CandidateNeeds>,
}

/// Whether a read of `examination` asks the kernel what its rescorings did.
fn asks_kernel(examination: &Examination) -> bool {
    examination.rescorings_ended.is_some() && examination.delivery.is_some()
}

/// The description of the version of the test `examination`, of
/// `organization`, offers, or `None` when the kernel does not give it
/// [`soon`]: the answer then holds no title and no shared items, and the
/// examination is read whatever becomes of the kernel.
async fn test_description(
    state: &ApiState,
    organization: OrganizationId,
    examination: &Examination,
) -> Option<Arc<ContentDescription>> {
    let (test, version) = examination.settings.tested();
    let kept = (state.descriptions).kept_of_test(organization, (&test, version));
    if kept.is_some() {
        return kept;
    }
    let (reading, settings) = (state.clone(), examination.settings.clone());
    let read = async move { read_description(&reading, organization, &settings).await };
    soon(state, read).await
}

/// What became of the content of `examination`, of `organization`, or `None`
/// when it is no draft, or the kernel does not say so [`soon`].
async fn changed_content(
    state: &ApiState,
    organization: OrganizationId,
    examination: &Examination,
) -> Option<ChangedContent> {
    if examination.state != ExaminationState::Draft {
        return None;
    }
    let (reading, draft) = (state.clone(), examination.clone());
    // Boxed for its size: it holds three readings at once.
    let read = Box::pin(async move { changed_content::load(&reading, organization, &draft).await });
    soon(state, read).await
}

/// The progress of a rescoring, in completed attempts: 0 of each until the
/// kernel is known to have accepted it, and once the last is evaluated, until
/// its ranks are computed and every reading gives what it changed.
#[derive(Debug, Default, Serialize, ToSchema)]
#[schema(as = RescoringProgress)]
#[expect(
    clippy::struct_field_names,
    reason = "each count is named as the kernel's API names it"
)]
struct Progress {
    /// The attempts evaluated again so far.
    attempts_rescored: u64,
    /// The attempts skipped, whose stored state the kernel cannot use and
    /// whose results stay as they were.
    attempts_skipped: u64,
    /// The attempts left.
    attempts_remaining: u64,
}

impl Progress {
    /// That of `examination`, whose rescorings the kernel holds as `rescored`;
    /// `None` when the assessment platform has taken in every one.
    fn of(rescored: &Rescored, examination: &Examination) -> Option<Self> {
        if let Some(progress) = &rescored.progress {
            return Some(Self {
                attempts_rescored: progress.attempts_rescored.into(),
                attempts_skipped: progress.attempts_skipped.into(),
                attempts_remaining: progress.attempts_remaining.into(),
            });
        }
        // One that another client of the kernel asked for holds nothing back.
        let ended = usize::try_from(examination.rescorings_ended.unwrap_or(0)).unwrap_or(0);
        let goes_on =
            examination.held_back == Some(HeldBack::Rescoring) || rescored.accepted.len() > ended;
        goes_on.then(Self::default)
    }
}

/// What an examination says only by the description of its test, each member as
/// [`ExaminationInFull`] has it: nothing where the kernel does not give it.
#[derive(Default)]
struct OfTest {
    shared_items: Option<Vec<SharedItems>>,
    latest_test_version: Option<u32>,
    superseded_content: Option<Vec<SupersededContent>>,
    maximum_seconds: Option<u64>,
    cut_short: Option<CutShort>,
    longer_times: Option<Vec<LongerTime>>,
    candidate_needs: Option<CandidateNeeds>,
}

impl OfTest {
    /// That of `examination`, of `organization`, whose test version is
    /// `described`, for a request with the scopes `held`, which reads the rooms
    /// of `rooms`, or none; nothing where the test is not described.
    async fn load(
        state: &ApiState,
        organization: OrganizationId,
        held: &[Scope],
        (examination, rooms): (&Examination, Option<&Coverage>),
        described: Option<&Arc<ContentDescription>>,
    ) -> Result<Self, ApiError> {
        let Some(described) = described else {
            return Ok(Self::default());
        };
        let changed = changed_content(state, organization, examination).await;
        let mut transaction = organization_transaction(state.pool(), organization).await?;
        let reads_content = held.contains(&Scope::ContentRead);
        // A draft is published on what is said of its items, which is thus said
        // whole or not at all.
        let is_told = examination.state != ExaminationState::Draft || changed.is_some();
        let shared = if is_told {
            let annulled = changed.as_ref().map(|changed| changed.annulled.as_slice());
            let told = (annulled, reads_content);
            Some(shared_items::list(&mut transaction, examination, described, told).await?)
        } else {
            None
        };
        let reads_candidates = held.contains(&Scope::CandidatesRead);
        let rooms = rooms.filter(|_| reads_candidates);
        let Told {
            maximum_seconds,
            cut_short,
            longer_times,
        } = entry_times::tell(&mut transaction, examination, described, rooms).await?;
        let needs =
            CandidateNeeds::in_examination(&mut transaction, examination, described).await?;
        transaction.commit().await?;
        Ok(Self {
            shared_items: shared,
            latest_test_version: changed.as_ref().map(|changed| changed.latest_test_version),
            superseded_content: changed.map(|changed| {
                let mut superseded = changed.superseded;
                if !reads_content {
                    for content in &mut superseded {
                        content.title = None;
                    }
                }
                superseded
            }),
            maximum_seconds,
            cut_short,
            longer_times: reads_candidates.then_some(longer_times),
            candidate_needs: Some(needs),
        })
    }
}

#[utoipa::path(
    get,
    path = "/examinations/{examination}",
    operation_id = "get_examination",
    tag = "examinations",
    summary = "Retrieve an examination",
    description = "The examination, with the number of its entries, when its first result \
                   was released, when it is deleted once it is closed, what it awaits of the staff, the item versions its rescorings put in the place of those its test presents, and the \
                   progress of a rescoring while one runs, the last two as the kernel holds them, the rooms in \
                   which additional time or breaks let somebody take longer, and the other \
                   examinations that can present items of its test version; until its close, also how many of its \
                   entries may not finish before its end with their additional time or breaks, and of a \
                   draft what their papers are worth where that differs.",
    params(("examination" = ExaminationId, Path, description = "The examination")),
    responses(
        (status = 200, description = "The examination", body = ExaminationInFull, headers(
            ("ETag" = String, description = "The entity tag of what a change of the examination changes"),
        )),
        KernelProblems,
    ),
    security(("staff_session" = ["examinations:read"]), ("platform_credential" = ["examinations:read"])),
)]
pub(crate) async fn get(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(examination): PathId<ExaminationId>,
) -> Result<Tagged<ExaminationInFull>, ApiError> {
    let (organization, actor) = (authenticated.organization(), authenticated.actor());
    let (mut transaction, held) =
        authorized(state.pool(), organization, actor, Scope::ExaminationsRead).await?;
    let mut found = found(&mut transaction, examination).await?;
    let tag = changes::entity_tag(&found);
    let covered = assignments::coverage(&mut transaction, actor, examination).await?;
    let entries_not_taken =
        entries::count_not_taken(&mut transaction, examination, covered.rooms()).await?;
    let first_released_at = entries::load_first_release(&mut transaction, examination).await?;
    let deletes_at = if found.state == ExaminationState::Closed {
        retention::load_passing(&mut transaction, examination).await?
    } else {
        None
    };
    let erases_reports = found.state == ExaminationState::Closed
        && found.settings.score_reports
        && held.contains(&Scope::RecordsDelete);
    let score_reports_issued = if erases_reports {
        Some(score_reports::count_issued(&mut transaction, examination).await?)
    } else {
        None
    };
    let counted = entries::count_by_room(&mut transaction, examination, covered.rooms()).await?;
    let entries = counted.values().map(|counted| counted.entries).sum();
    (found.settings).retain_rooms(|room| covered.covers(Some(room)));
    let bound = covered.bound(actor);
    let reader = (authenticated.staff_actor(), held.as_slice());
    let awaited = awaited::count(&mut transaction, reader, bound, &[examination]).await?;
    let marked = comparison::load_marked(&mut transaction, &held, examination).await?;
    let cohort_scoring = if held.contains(&Scope::ResultsRead) {
        cohort_endpoints::view(&mut transaction, &found).await?
    } else {
        None
    };
    let counting_right_answers =
        right_answers::load_counting(&mut transaction, &held, &found).await?;
    let paper_points = if found.state == ExaminationState::Draft {
        let (test, version) = (found.settings.test, found.settings.test_version);
        paper_points::load(&mut transaction, test, version).await?
    } else {
        None
    };
    let client = if asks_kernel(&found) {
        Some(kernel::client_in(&state, &mut transaction, organization).await?)
    } else {
        None
    };
    transaction.commit().await?;
    let client = client.as_ref();
    let described = test_description(&state, organization, &found).await;
    let last_rescoring = load_ended((&state, client), organization, &held, &found).await?;
    // Where no candidate has a room, none may take longer in one.
    let rooms = (counted.keys().any(Option::is_some)).then_some(&covered);
    let read = (&found, rooms);
    let of_test = OfTest::load(&state, organization, &held, read, described.as_ref()).await?;
    Ok(Tagged::new(
        tag,
        ExaminationInFull {
            examination: RescoredExamination::described(
                &state,
                client,
                organization,
                (found, counted),
                described.as_deref(),
            )
            .await?,
            entries,
            covers_every_entry: covered == Coverage::Every,
            entries_not_taken,
            maximum_seconds: of_test.maximum_seconds,
            longer_times: of_test.longer_times,
            first_released_at,
            deletes_at,
            score_reports_issued,
            awaited: awaited(examination),
            marked,
            cohort_scoring,
            counting_right_answers,
            last_rescoring,
            shared_items: of_test.shared_items,
            latest_test_version: of_test.latest_test_version,
            superseded_content: of_test.superseded_content,
            cut_short: of_test.cut_short,
            paper_points,
            candidate_needs: of_test.candidate_needs,
        },
    ))
}
