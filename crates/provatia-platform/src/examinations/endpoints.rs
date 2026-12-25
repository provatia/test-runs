//! Examinations: created as drafts, retrieved, and listed, and the refusals
//! the modules that change, publish, and end one share.

use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use provatia_api::member::{self, Enumeration};
use provatia_api::{InvalidField, Members, Page, PageQuery, RequestError, json_pointer, parameter};
use provatia_kernel_client::{Client, ContentDescription, RescoringProgress};
use provatia_service::log;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::awaited::{self, Awaited, Awaiting};
use super::breaks::{self, UnfitBreaks};
use super::changes;
use super::context::{ContextError, ContextValues};
use super::held;
use super::linking::{self, LINKING_ITEMS, LinkingItems, SharedItems};
use super::part_schedule::{self, ScheduledPart};
use super::practice::ReleaseNeeds;
use super::rank::{self, Rank};
use super::retention;
use super::settings::{
    DEFAULT_WARNING_MINUTES, MAX_ATTEMPT_LIMIT, MAX_BREAK_MINUTES, MAX_EXPOSURE_LIMIT_PERCENT,
    MAX_START_CODE_MINUTES, MAX_WARNING_MINUTES, MIN_ATTEMPT_LIMIT, MIN_EXPOSURE_LIMIT_PERCENT,
    MIN_START_CODE_MINUTES, MIN_WARNING_MINUTES,
};
use super::supports::{OfferedSupports, OfferedSupportsError};
use super::window::{Window, WindowError};
use super::{
    Admission, CandidatesRead, DeviceCheck, Examination, ExaminationOrder, ExaminationQuery,
    ExaminationState, ExaminationTitle, NewExamination, ResultsReleased, SolutionsShown, entries,
};
use crate::access::Scope;
use crate::access_needs::{self, SupportNeed};
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, authorize, authorized, change_once};
use crate::api::idempotency::{IdempotencyKey, recorded};
use crate::api::path_id::PathId;
use crate::api::problem::{
    ApiError, Code, ExaminationCreateProblems, ExaminationsReadProblems, JsonProblems,
    KernelProblems, Problem, ServiceProblems,
};
use crate::api::{Created, created, kernel};
use crate::cohort_scoring::endpoints::{self as cohort_endpoints, CohortScoringView};
use crate::cohort_scoring::settings::{self as cohort_settings, CohortScore};
use crate::content::test_templates::made_tests;
use crate::content::{deletion, outlines};
use crate::database::organization_transaction;
use crate::examinations::offered_test::{described, tested};
use crate::id::{ExaminationId, OrganizationId, TestId};
use crate::marking::settings::{self, MarkingSettings, StatedSettings};
use crate::records::AuditRecord;
use crate::records::event_type::EventType;
use crate::results::rescorings::{ReplacedItem, Rescored, load_rescored};
use crate::safe_exam_browser;
use crate::staff::assignments;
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
    /// Whether the first option a candidate chooses in a question of one
    /// choice is their final answer, which they confirm before it is given.
    answers_final_when_chosen: bool,
    /// The share of its attempts, in per cent, that may draw an item while
    /// enough others remain, if it has an exposure limit.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1, maximum = 99)]
    exposure_limit_percent: Option<i32>,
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
    /// closed; absent when it states none.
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
    /// publication writes; absent before.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    config_key: Option<String>,
    /// Its state.
    state: ExaminationState,
    /// The identifier of its delivery in the kernel, once published.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    delivery: Option<String>,
    /// When it was created.
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

impl From<Examination> for ExaminationView {
    fn from(examination: Examination) -> Self {
        let (needs, others) = access_needs::stated_in(
            examination
                .offered_supports
                .as_ref()
                .map(OfferedSupports::as_str),
        );
        Self {
            id: examination.id,
            title: examination.title,
            test: examination.test,
            test_version: examination.test_version,
            opens_at: examination.window.opens_at(),
            closes_at: examination.window.closes_at(),
            ends_at: examination.window.ends_at(),
            attempt_limit: examination.attempt_limit,
            marking: examination.marking.stated(),
            candidates_read: examination.candidates_read,
            admitted_by: examination.admission,
            device_check: examination.device_check,
            end_waits_for_answers: examination.end_waits_for_answers,
            answers_final_when_chosen: examination.answers_final_when_chosen,
            exposure_limit_percent: examination.exposure_limit_percent,
            break_minutes: examination.break_minutes,
            start_code_minutes: examination.start_code_minutes,
            part_schedule: examination.part_schedule,
            time_warning_minutes: examination.time_warning_minutes,
            offered_needs: needs.offered,
            other_offered: others.stated,
            offered_supports: examination
                .offered_supports
                .map(|supports| supports.as_str().to_owned()),
            results_released: examination.results_released,
            solutions_shown: examination.solutions_shown,
            candidates_may_cancel: examination.candidates_may_cancel,
            context_values: examination.context_values.to_members(),
            cohort_scores: examination.cohort_scores,
            rank: examination.rank,
            score_board: examination.score_board,
            score_reports: examination.score_reports,
            marker_comments_shown: examination.marker_comments_shown,
            safe_exam_browser: examination.safe_exam_browser,
            browser_exam_keys: examination.browser_exam_keys,
            config_key: examination.config_key,
            state: examination.state,
            delivery: examination.delivery.map(|delivery| delivery.to_string()),
            created_at: examination.created_at,
        }
    }
}

/// A request to create an examination, as a draft.
#[derive(Debug, ToSchema)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each holds of an examination or not, apart from the others"
)]
pub(crate) struct CreateExamination {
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
    /// attempt open at `closes_at` runs until its own time ends.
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
    /// that they also hear a recording of their voice played back.
    #[schema(required = false)]
    device_check: DeviceCheck,
    /// Whether a candidate's end waits until every question they can still
    /// answer is answered; `false` when omitted.
    #[schema(required = false)]
    end_waits_for_answers: bool,
    /// Whether the first option a candidate chooses in a question of one
    /// choice is their final answer; `false` when omitted.
    #[schema(required = false)]
    answers_final_when_chosen: bool,
    /// The share of its attempts, in per cent from 1 to 99, that may draw
    /// an item while enough others remain; no limit when omitted.
    #[schema(nullable = false, minimum = 1, maximum = 99)]
    exposure_limit_percent: Option<i32>,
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
    /// The QTI identifiers of the items it shares with other examinations
    /// on purpose, which no warning of shared items names, at most 1,000,
    /// each once; none when omitted. Needs `content:read`.
    #[schema(value_type = Vec<String>, required = false, nullable = false, max_items = 1000)]
    linking_items: Option<LinkingItems>,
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
    #[expect(
        dead_code,
        reason = "read into `offered_supports`; the field describes the member"
    )]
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
    /// released `at_completion`, an attempt limit of 1, and no rank.
    #[schema(required = false, nullable = false)]
    solutions_shown: Option<SolutionsShown>,
    /// Whether its candidates may cancel the result of an attempt, once they
    /// have read it at its end, until the close: `false` when omitted;
    /// `true` needs `results:release`, and candidates who read something.
    #[schema(required = false)]
    candidates_may_cancel: bool,
    /// The value of each context variable its attempts start with, by the
    /// variable's identifier, in the JSON binding of QTI values, at most
    /// 65,536 bytes in all; the kernel checks each against the test's
    /// declarations when an attempt starts.
    #[schema(value_type = BTreeMap<String, provatia_api::QtiValue>, required = false)]
    context_values: ContextValues,
    /// The cohort scores it states, each of a test outcome of its own,
    /// computed over its attempts once it is closed; when omitted, those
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
    /// Whether its candidates read, with their released results, the comment
    /// of the mark that settled each response, which needs candidates who read
    /// something; not when omitted. A marker is told so as they take a
    /// response, and a comment written before never comes with a result.
    #[schema(required = false)]
    marker_comments_shown: bool,
    /// Whether its attempts are taken in Safe Exam Browser, which needs
    /// admission by an invigilator; `false` when omitted.
    #[schema(required = false)]
    safe_exam_browser: bool,
    /// The Browser Exam Keys of the versions of Safe Exam Browser its
    /// candidates run, from 1 to 20 where it is taken in the browser, each
    /// 64 hexadecimal digits; none otherwise.
    #[schema(required = false, max_items = 20)]
    browser_exam_keys: Vec<String>,
}

impl CreateExamination {
    /// The request `members` hold.
    fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let title = members.required("title", member::parsed);
        let test = members.required("test", member::identifier::<TestId>);
        let test_version = members.required("test_version", member::positive_integer);
        let opens_at = members.required("opens_at", member::rfc3339_time);
        let closes_at = members.required("closes_at", member::rfc3339_time);
        let ends_at = members.optional("ends_at", member::rfc3339_time);
        let attempt_limit = members.required("attempt_limit", attempt_limit);
        let marking = settings::read(&mut members);
        let candidates_read = members
            .optional("candidates_read", member::enumerated::<CandidatesRead>)
            .unwrap_or(CandidatesRead::Nothing);
        let admitted_by = members
            .optional("admitted_by", member::enumerated::<Admission>)
            .unwrap_or_default();
        let device_check = members
            .optional("device_check", member::enumerated::<DeviceCheck>)
            .unwrap_or_default();
        let end_waits_for_answers = flag(&mut members, "end_waits_for_answers");
        let answers_final_when_chosen = flag(&mut members, "answers_final_when_chosen");
        let exposure_limit_percent = members.optional("exposure_limit_percent", exposure_limit);
        let break_minutes = members.optional("break_minutes", break_minutes);
        let start_code_minutes = members.optional("start_code_minutes", start_code_minutes);
        let part_schedule = part_schedule::read(&mut members).unwrap_or_default();
        let linking_items = members.optional(LINKING_ITEMS, linking::read);
        let time_warning_minutes = members
            .optional("time_warning_minutes", warning_minutes)
            .unwrap_or(DEFAULT_WARNING_MINUTES);
        let (offered_supports, offered_needs) = stated_supports(&mut members);
        let results_released = members
            .optional("results_released", member::enumerated::<ResultsReleased>)
            .unwrap_or_default();
        let solutions_shown =
            members.optional("solutions_shown", member::enumerated::<SolutionsShown>);
        let candidates_may_cancel = flag(&mut members, "candidates_may_cancel");
        let cohort_scores = cohort_settings::read(&mut members);
        let rank = rank::read(&mut members);
        let score_board = flag(&mut members, "score_board");
        let score_reports = flag(&mut members, "score_reports");
        let marker_comments_shown = flag(&mut members, "marker_comments_shown");
        let (safe_exam_browser, browser_exam_keys) = safe_exam_browser::read(&mut members);
        let context_values = members.optional("context_values", context_object);
        if let Some(Err(error)) = opens_at
            .zip(closes_at)
            .map(|(opens_at, closes_at)| Window::new(opens_at, closes_at, ends_at))
        {
            members.fault(misplaced(error), &error.to_string());
        }
        let request = title
            .zip(test)
            .zip(test_version)
            .zip(opens_at.zip(closes_at))
            .zip(attempt_limit)
            .map(
                |((((title, test), test_version), (opens_at, closes_at)), attempt_limit)| Self {
                    title,
                    test,
                    test_version,
                    opens_at,
                    closes_at,
                    ends_at,
                    attempt_limit,
                    marking,
                    candidates_read,
                    admitted_by,
                    device_check,
                    end_waits_for_answers,
                    answers_final_when_chosen,
                    exposure_limit_percent,
                    break_minutes,
                    start_code_minutes,
                    part_schedule,
                    linking_items,
                    time_warning_minutes,
                    offered_supports,
                    offered_needs,
                    results_released,
                    solutions_shown,
                    candidates_may_cancel,
                    context_values: ContextValues::default(),
                    cohort_scores,
                    rank,
                    score_board,
                    score_reports,
                    marker_comments_shown,
                    safe_exam_browser,
                    browser_exam_keys: Vec::new(),
                },
            );
        let request = members.finish(request)?;
        Ok(Self {
            context_values: context_values
                .map_or(Ok(ContextValues::default()), ContextValues::read)
                .map_err(|error| RequestError::Invalid(vec![no_context(&error)]))?,
            browser_exam_keys: safe_exam_browser::browser_exam_keys(&browser_exam_keys)
                .map_err(RequestError::Invalid)?,
            ..request
        })
    }

    /// The examination the request creates.
    fn examination(self) -> NewExamination {
        NewExamination {
            title: self.title,
            test: self.test,
            test_version: self.test_version,
            window: Window::new(self.opens_at, self.closes_at, self.ends_at)
                .expect("the request was read with a window"),
            attempt_limit: self.attempt_limit,
            marking: self.marking,
            candidates_read: self.candidates_read,
            admission: self.admitted_by,
            device_check: self.device_check,
            end_waits_for_answers: self.end_waits_for_answers,
            answers_final_when_chosen: self.answers_final_when_chosen,
            exposure_limit_percent: self.exposure_limit_percent,
            break_minutes: self.break_minutes,
            start_code_minutes: self.start_code_minutes,
            part_schedule: self.part_schedule,
            linking_items: self.linking_items.unwrap_or_default(),
            time_warning_minutes: self.time_warning_minutes,
            offered_supports: self.offered_supports,
            results_released: self.results_released,
            // Candidates who read the solutions read them from the close
            // unless the request says otherwise.
            solutions_shown: self.solutions_shown.or((self.candidates_read
                == CandidatesRead::ScoreResponsesAndSolutions)
                .then_some(SolutionsShown::AtClose)),
            candidates_may_cancel: self.candidates_may_cancel,
            context_values: self.context_values,
            cohort_scores: self.cohort_scores.unwrap_or_default(),
            rank: self.rank,
            score_board: self.score_board,
            score_reports: self.score_reports,
            marker_comments_shown: self.marker_comments_shown,
            safe_exam_browser: self.safe_exam_browser,
            browser_exam_keys: self.browser_exam_keys,
        }
    }
}

/// The field at fault of values of context variables `error` refuses.
pub(crate) fn no_context(error: &ContextError) -> InvalidField {
    let member = "context_values";
    let field = match &error {
        ContextError::NoBinding(variable) => json_pointer(&[member, variable]),
        ContextError::TooLong(_) => json_pointer(&[member]),
    };
    InvalidField::new(field, error.to_string())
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

/// Reads a member that must be an attempt limit.
pub(crate) fn attempt_limit(value: &Value) -> Result<i32, String> {
    member::integer_within(value, MIN_ATTEMPT_LIMIT..=MAX_ATTEMPT_LIMIT)
}

/// Reads the minutes before the end of a time limit at which a candidate is
/// warned, from 1 to 60.
pub(crate) fn warning_minutes(value: &Value) -> Result<i32, String> {
    member::integer_within(value, MIN_WARNING_MINUTES..=MAX_WARNING_MINUTES)
}

/// Reads the share of an examination's attempts that may draw an item, from
/// 1 to 99 per cent.
pub(crate) fn exposure_limit(value: &Value) -> Result<i32, String> {
    member::integer_within(
        value,
        MIN_EXPOSURE_LIMIT_PERCENT..=MAX_EXPOSURE_LIMIT_PERCENT,
    )
}

/// Reads the minutes that the breaks of one attempt may take together, from
/// 0 to 1,440.
pub(crate) fn break_minutes(value: &Value) -> Result<i32, String> {
    member::integer_within(value, 0..=MAX_BREAK_MINUTES)
}

/// Reads the minutes after which an examination's start code changes, from
/// 5 to 120.
pub(crate) fn start_code_minutes(value: &Value) -> Result<i32, String> {
    member::integer_within(value, MIN_START_CODE_MINUTES..=MAX_START_CODE_MINUTES)
}

/// Reads the supports an examination offers every candidate.
pub(crate) fn offered_supports(value: &Value) -> Result<OfferedSupports, String> {
    let text = value
        .as_str()
        .ok_or_else(|| "must be a PNP document as a string".to_owned())?;
    OfferedSupports::read(text.to_owned()).map_err(|error| error.to_string())
}

/// The supports that the members `offered_supports` and `offered_needs` of
/// `members` offer together, and the needs of the second.
fn stated_supports(
    members: &mut Members<ApiError>,
) -> (Option<OfferedSupports>, Option<Vec<SupportNeed>>) {
    let supports = members.optional("offered_supports", offered_supports);
    let needs = access_needs::offered(members, "offered_needs");
    let offered = match needs.clone() {
        None => supports,
        Some(needs) => {
            OfferedSupports::offering(supports.as_ref(), needs).unwrap_or_else(|error| {
                members.fault("offered_needs", &too_many_needs(&error));
                None
            })
        }
    };
    (offered, needs)
}

/// The fault of the member `offered_needs`, whose needs `offered_supports`
/// does not take for `error`.
pub(crate) fn too_many_needs(error: &OfferedSupportsError) -> String {
    format!("make a document of offered supports that {error}")
}

/// The member that holds the time `error` finds out of order.
pub(crate) const fn misplaced(error: WindowError) -> &'static str {
    match error {
        WindowError::ClosesBeforeOpening => "closes_at",
        WindowError::EndsBeforeClosing => "ends_at",
    }
}

#[utoipa::path(
    post,
    path = "/examinations",
    operation_id = "create_examination",
    tag = "examinations",
    summary = "Create an examination",
    description = "Creates an examination as a draft, which offers one version of a test of the item bank within \
                   its window.",
    params(IdempotencyKey),
    request_body(content = CreateExamination, content_type = "application/json"),
    responses(
        (status = 201, description = "The examination, a draft", body = ExaminationView, headers(("Location" = String, description = "The path of the examination"))),
        (status = 400, description = "The body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ExaminationCreateProblems,
        JsonProblems,
        (status = 422, description = "A member is missing or invalid, `closes_at` is no later than `opens_at`, `ends_at` is earlier than `closes_at`, the marking settings do not go together, Safe Exam Browser is required in an examination that admits automatically, a context value is one the test does not take, a variable it does not declare or a value not of each declaration's type, named as `/context_values/COHRT`, or the schedule of test parts is not one of each part of the test in its order, a part it does not hold named as `/part_schedule/0/test_part`, or the test is being deleted from the item bank, named as `/test`: `invalid_request`; or the `Idempotency-Key` header is invalid: `invalid_request`, or names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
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
    let request = CreateExamination::read(members)?;
    let linked = request.linking_items.is_some();
    let has_scores = request.cohort_scores.is_some();
    let mut request = request.examination();
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    // Before the database or the kernel is asked what the test holds.
    authorize(state.pool(), organization, actor, Scope::ExaminationsWrite).await?;
    let states_scores = !request.cohort_scores.is_empty();
    if !has_scores {
        let mut transaction = organization_transaction(state.pool(), organization).await?;
        let scores = made_tests::cohort_scores(&mut transaction, request.test).await?;
        request.cohort_scores = scores.to_vec();
        transaction.commit().await?;
    }
    let faults: Vec<_> = [
        request.release_fault(),
        request.cancel_fault(),
        request.rank_fault(),
        request.solutions_fault("solutions_shown"),
        request.board_fault(),
        request.reports_fault("score_reports"),
        request.comments_fault("marker_comments_shown"),
    ]
    .into_iter()
    .flatten()
    .chain(request.safe_exam_browser_faults(false))
    .collect();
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
    if linked || states_scores {
        // Cohort scores and linking items name what the test holds, which
        // `content:read` reads (`specs/platform/access` "Cohort scores stated
        // with the content", `specs/platform/examinations` "Items listed for
        // linking").
        authorize(state.pool(), organization, actor, Scope::ContentRead).await?;
    }
    if states_scores {
        let (test, version) = request.tested();
        let scores = (request.cohort_scores.as_slice(), false);
        cohort_settings::check(&state, organization, (&test, version), scores).await?;
    }
    let (test, version) = request.tested();
    rank::check(
        &state,
        organization,
        (&test, version),
        request.rank.as_ref(),
    )
    .await?;
    held::check_context(
        &state,
        organization,
        (&test, version),
        &request.context_values,
    )
    .await?;
    part_schedule::check(
        &state,
        organization,
        (&test, version),
        &request.part_schedule,
    )
    .await?;
    change_once(
        &state.database,
        organization,
        authenticated.actor(),
        Access::Scope(Scope::ExaminationsWrite),
        &once,
        async |transaction| {
            deletion::refuse_deleted_test(transaction, request.test).await?;
            let examination = super::insert(transaction, organization, &request).await?;
            let record = AuditRecord::new("examination.create", &examination.id);
            let created = examination.event(EventType::ExaminationCreated);
            Ok((
                examination.id.to_string(),
                Changed::new(
                    (StatusCode::CREATED, Json(examination.into())),
                    record,
                    vec![created],
                ),
            ))
        },
        async |transaction, examination| {
            let created = found(transaction, recorded(&examination)?).await?;
            Ok((StatusCode::CREATED, Json(created.into())))
        },
    )
    .await
    .map(|(_, Json(value)): (_, Json<ExaminationView>)| {
        created(format!("/v1/examinations/{}", value.id), value)
    })
}

/// The examination `examination` of the organisation `organization` as it
/// now stands, the answer to a repeat of an action on it.
pub(crate) async fn current(
    pool: &PgPool,
    organization: OrganizationId,
    examination: ExaminationId,
) -> Result<Json<ExaminationView>, ApiError> {
    let mut transaction = organization_transaction(pool, organization).await?;
    let current = found(&mut transaction, examination).await?;
    transaction.commit().await?;
    Ok(Json(current.into()))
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
    /// closed examination whose candidates read something of their results.
    /// With `false`, only the others.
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
    /// Its state.
    state: ExaminationState,
    /// From when an access code is accepted.
    #[serde(with = "time::serde::rfc3339")]
    opens_at: OffsetDateTime,
    /// After when no attempt starts.
    #[serde(with = "time::serde::rfc3339")]
    closes_at: OffsetDateTime,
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
    /// `examination` in a list, awaiting `awaited`.
    fn new(examination: Examination, awaited: Awaited) -> Self {
        Self {
            id: examination.id,
            title: examination.title,
            state: examination.state,
            opens_at: examination.window.opens_at(),
            closes_at: examination.window.closes_at(),
            admitted_by: examination.admission,
            candidates_read: examination.candidates_read,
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
        (status = 400, description = "The query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ExaminationsReadProblems,
        (status = 422, description = "The state, `awaiting`, the order, the limit, or the cursor is invalid: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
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
    let (mut transaction, held) = authorized(
        state.pool(),
        organization,
        authenticated.actor(),
        Scope::ExaminationsRead,
    )
    .await?;
    let rows = super::list(
        &mut transaction,
        &ExaminationQuery {
            state: asked.state,
            awaiting: asked
                .awaiting
                .map(|something| Awaiting::of(&held, something)),
            test: asked.test,
            page: Some(page),
            order: asked.order,
            ..ExaminationQuery::default()
        },
    )
    .await?;
    let page = page.page(rows, |examination| examination.id.uuid().as_u128());
    let listed: Vec<_> = page.data.iter().map(|examination| examination.id).collect();
    let awaited = awaited::count(&mut transaction, &held, &listed).await?;
    transaction.commit().await?;
    Ok(Json(Page {
        data: page
            .data
            .into_iter()
            .map(|examination| {
                let awaited = awaited(examination.id);
                ListedExamination::new(examination, awaited)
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

/// Refuses a change to the closed examination `examination`.
pub(crate) fn refuse_closed(examination: &Examination) -> Result<(), ApiError> {
    if examination.state == ExaminationState::Closed {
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
        format!("the examination {examination} is closed"),
    )
}

/// The refusal of an operation of a published examination on a draft.
pub(crate) fn not_published(examination: ExaminationId) -> ApiError {
    ApiError::new(
        Code::ExaminationNotPublished,
        format!("the examination {examination} is not published"),
    )
}

/// How long the kernel is given to describe the test of an examination,
/// whose other members the assessment platform holds. Chosen, not measured.
const DESCRIPTION_DEADLINE: Duration = Duration::from_secs(1);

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
    /// Whether that version declares context variables, as an outline of a
    /// test says it; absent as its title is.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    declares_context_variables: Option<bool>,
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
        let client = if asks_kernel(state, organization, &examination) {
            Some(kernel::client(state, organization).await?)
        } else {
            None
        };
        let client = client.as_ref();
        let described = test_description(state, client, organization, &examination).await;
        Self::described(client, examination, described.as_deref()).await
    }

    /// `examination` as [`Self::load`] gives it, with the title of
    /// `described`, the description of its test version, its rescorings
    /// read with `client`.
    async fn described(
        client: Option<&Client>,
        examination: Examination,
        described: Option<&ContentDescription>,
    ) -> Result<Self, ApiError> {
        let rescored = match (&examination.delivery, client) {
            (Some(delivery), Some(client)) if examination.rescored => {
                load_rescored(client, delivery)
                    .await
                    .map_err(|error| kernel::failure(&error))?
            }
            _ => Rescored::default(),
        };
        Ok(Self {
            test_title: described.map(|described| described.title.clone()),
            declares_context_variables: described.map(outlines::declares_context_variables),
            examination: examination.into(),
            replacements: rescored.replacements,
            rescoring: rescored.progress.map(Progress::from),
        })
    }
}

/// An examination read alone, with its entries and what it awaits.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ExaminationInFull {
    /// The examination.
    #[serde(flatten)]
    examination: RescoredExamination,
    /// The entries it has, without those withdrawn.
    #[schema(minimum = 0)]
    entries: i64,
    /// The rooms of its entries, in order of their names: in an examination
    /// with rooms, those the assignments of a staff member who is not an
    /// administrator cover.
    rooms: Vec<String>,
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
    /// What it awaits.
    #[serde(flatten)]
    awaited: Awaited,
    /// Where its cohort scores stand, for a request with `results:read`,
    /// when it states any.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    cohort_scoring: Option<CohortScoringView>,
    /// The QTI identifiers of the items it shares with other examinations
    /// on purpose, for a request with `content:read`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<Vec<String>>, required = false, nullable = false)]
    linking_items: Option<LinkingItems>,
    /// Each other examination, published or closed, that can present items
    /// of its test version that it does not list for linking, whatever its
    /// test, in order of identifier; absent when the kernel does not
    /// describe its test version within 1 second.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    shared_items: Option<Vec<SharedItems>>,
    /// Of a draft, the entries whose candidates are granted breaks that may
    /// not fit before `ends_at`; absent when the kernel does not describe
    /// its test version within 1 second.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    unfit_breaks: Option<UnfitBreaks>,
}

/// Whether a read of `examination`, of `organization`, asks the kernel:
/// for the description of its test version, which the instance does not
/// keep yet, or for what its rescorings did.
fn asks_kernel(state: &ApiState, organization: OrganizationId, examination: &Examination) -> bool {
    let (test, version) = tested(examination);
    let kept = state
        .descriptions
        .kept_of_test(organization, (&test, version));
    kept.is_none() || (examination.rescored && examination.delivery.is_some())
}

/// The description of the version of the test `examination`, of
/// `organization`, offers, read with `client` unless the instance keeps it,
/// or `None` when the kernel does not answer with it within
/// [`DESCRIPTION_DEADLINE`].
async fn test_description(
    state: &ApiState,
    client: Option<&Client>,
    organization: OrganizationId,
    examination: &Examination,
) -> Option<Arc<ContentDescription>> {
    let (test, version) = tested(examination);
    let kept = state
        .descriptions
        .kept_of_test(organization, (&test, version));
    if kept.is_some() {
        kept
    } else {
        let client = client?;
        let read = described(state, client, organization, examination);
        // The answer holds no title and no shared items then, and the
        // examination is read whatever becomes of the kernel.
        match tokio::time::timeout(DESCRIPTION_DEADLINE, read).await {
            Ok(Ok(described)) => Some(described),
            Ok(Err(error)) => {
                log::warning(
                    "the kernel did not describe the test of an examination",
                    [("error", json!(log::chain(&error)))],
                );
                None
            }
            Err(_) => None,
        }
    }
}

/// The progress of a rescoring, in completed attempts.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = RescoringProgress)]
#[expect(
    clippy::struct_field_names,
    reason = "each count is named as the kernel's API names it"
)]
pub(crate) struct Progress {
    /// The attempts evaluated again so far.
    attempts_rescored: u64,
    /// The attempts skipped, whose stored state the kernel cannot use and
    /// whose results stay as they were.
    attempts_skipped: u64,
    /// The attempts left.
    attempts_remaining: u64,
}

impl From<RescoringProgress> for Progress {
    fn from(progress: RescoringProgress) -> Self {
        Self {
            attempts_rescored: progress.attempts_rescored,
            attempts_skipped: progress.attempts_skipped,
            attempts_remaining: progress.attempts_remaining,
        }
    }
}

#[utoipa::path(
    get,
    path = "/examinations/{examination}",
    operation_id = "get_examination",
    tag = "examinations",
    summary = "Retrieve an examination",
    description = "The examination, with the number of its entries, the rooms they are in, when its first result \
                   was released, when it is deleted once it is closed, what it awaits of the staff, the item versions its rescorings put in the place of those its test presents, and the \
                   progress of a rescoring while one runs, the last two as the kernel holds them, and the other \
                   examinations that can present items of its test version that it does not list for linking; of a \
                   draft, also how many of its entries may not finish before its end with the breaks their \
                   candidates are granted.",
    params(("examination" = ExaminationId, Path, description = "The examination")),
    responses(
        (status = 200, description = "The examination", body = ExaminationInFull, headers(
            ("ETag" = String, description = "The entity tag of what a change of the examination changes"),
        )),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ExaminationsReadProblems,
        (status = 404, description = "No examination of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        KernelProblems,
    ),
    security(("staff_session" = ["examinations:read"]), ("platform_credential" = ["examinations:read"])),
)]
pub(crate) async fn get(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(examination): PathId<ExaminationId>,
) -> Result<Tagged<ExaminationInFull>, ApiError> {
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let (mut transaction, held) =
        authorized(state.pool(), organization, actor, Scope::ExaminationsRead).await?;
    let found = found(&mut transaction, examination).await?;
    let entries = entries::count(&mut transaction, examination).await?;
    let first_released_at = entries::load_first_release(&mut transaction, examination).await?;
    let deletes_at = if found.state == ExaminationState::Closed {
        retention::load_passing(&mut transaction, examination).await?
    } else {
        None
    };
    let covered = assignments::coverage(&mut transaction, actor, examination).await?;
    let rooms = entries::list_rooms(&mut transaction, examination, covered.rooms()).await?;
    let awaited = awaited::count(&mut transaction, &held, &[examination]).await?;
    let cohort_scoring = if held.contains(&Scope::ResultsRead) {
        cohort_endpoints::view(&mut transaction, &found).await?
    } else {
        None
    };
    let client = if asks_kernel(&state, organization, &found) {
        Some(kernel::client_in(&state, &mut transaction, organization).await?)
    } else {
        None
    };
    transaction.commit().await?;
    let client = client.as_ref();
    let described = test_description(&state, client, organization, &found).await;
    let reads_content = held.contains(&Scope::ContentRead);
    let (shared_items, unfit_breaks) = match &described {
        Some(described) => {
            let mut transaction = organization_transaction(state.pool(), organization).await?;
            let shared = linking::list(
                &mut transaction,
                examination,
                described,
                &found.linking_items,
                reads_content,
            )
            .await?;
            let unfit = if found.state == ExaminationState::Draft {
                Some(breaks::count_unfit(&mut transaction, &found, described).await?)
            } else {
                None
            };
            transaction.commit().await?;
            (Some(shared), unfit)
        }
        None => (None, None),
    };
    let linking_items = reads_content.then(|| found.linking_items.clone());
    let tag = changes::entity_tag(&found);
    Ok(Tagged::new(
        tag,
        ExaminationInFull {
            examination: RescoredExamination::described(client, found, described.as_deref())
                .await?,
            entries,
            rooms,
            first_released_at,
            deletes_at,
            awaited: awaited(examination),
            cohort_scoring,
            linking_items,
            shared_items,
            unfit_breaks,
        },
    ))
}
