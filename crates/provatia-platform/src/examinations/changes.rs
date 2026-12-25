//! The change of an examination, as its state allows: everything of a draft,
//! and less of a published or a closed one.
//!
//! The end of a published examination, the schedule of its test parts, and
//! its Browser Exam Keys are its delivery's, so the kernel is asked for a
//! change of them first, and the change is recorded once the kernel has made
//! it, by the queue's worker when its answer was lost ([`kernel_requests`]).
//! The kernel thus accepts an added Browser Exam Key no later than the
//! assessment platform.
//!
//! Of two changes asked for at once, the kernel keeps the one that reached
//! it last, which neither request knows. Each recorded change is therefore
//! counted on the examination, and a request that finds another counted
//! since it read the examination asks the kernel again: the last change
//! recorded is the last the kernel made.

use axum::extract::State;
use provatia_api::{InvalidField, MergePatch, RequestError, json_pointer, member};
use provatia_kernel_client::{
    ANY_TAG, Client, Delivery, DeliveryEnd, DeliveryId, ProblemCode, SafeExamBrowserKeys,
    UpdateDelivery,
};
use provatia_service::sealing::SealingKeys;
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};
use thiserror::Error;
use time::OffsetDateTime;
use utoipa::ToSchema;
use utoipa::openapi::schema::Object;

use super::context::{ContextError, values_patch_schema};
use super::endpoints::{
    ExaminationView, attempt_limit, break_minutes, closed, exposure_limit, found, misplaced,
    no_context, offered_supports, start_code_minutes, too_many_needs, unknown, warning_minutes,
};
use super::held;
use super::kernel_requests::{self, Asked, KernelRequest};
use super::linking::{self, LINKING_ITEMS, LinkingItems};
use super::part_schedule::{self, ScheduledPart};
use super::practice::ReleaseNeeds;
use super::rank::{self, Rank, RankChange};
use super::supports::{OfferedSupports, OfferedSupportsError};
use super::window::{Window, WindowError};
use super::{
    Admission, CandidatesRead, DeviceCheck, ExaminationTitle, ResultsReleased, SolutionsShown,
};
use super::{Examination, ExaminationState, NewExamination, entries};
use crate::access::Scope;
use crate::access_needs::{self, SupportNeed};
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, authorize, change};
use crate::api::kernel;
use crate::api::path_id::PathId;
use crate::api::problem::{
    ApiError, Code, ExaminationSettingsChangeProblems, KernelProblems, MergePatchProblems, Problem,
};
use crate::cohort_scoring::{
    self,
    settings::{self as cohort_settings, CohortScore},
};
use crate::content::deletion;
use crate::content::test_templates::made_tests;
use crate::database::organization_transaction;
use crate::id::{ExaminationId, KernelRequestId, OrganizationId, TestId};
use crate::kernel::{Kernel, SETTLING_TIME, TenantError, unless_refused};
use crate::marking::settings::{self, SettingsChange, SettingsError};
use crate::records::event_type::EventType;
use crate::records::{self, Actor, AuditRecord};
use crate::results::ranks;
use crate::safe_exam_browser;
use crate::score_reports;
use crate::staff::assignments;
use crate::state::ApiState;
use provatia_api::{EntityTag, IfMatch, Tagged};

/// The schema of [`ExaminationChange::context_values`].
fn context_values_schema() -> Object {
    values_patch_schema(
        "A merge patch of the values of context variables its attempts start with, by the variable's \
         identifier: a value sets its variable's, and `null` removes it, or, in place of the object, every \
         one; of a draft or a published examination.",
    )
}

/// The entity tag of `examination`, of what a change of it changes, its
/// linking items among them, which an answer holds for a reader of content
/// alone.
pub(crate) fn entity_tag(examination: &Examination) -> EntityTag {
    /// What a change of an examination changes.
    #[derive(Serialize)]
    struct Changeable<'a> {
        #[serde(flatten)]
        examination: ExaminationView,
        linking_items: &'a LinkingItems,
    }
    EntityTag::of::<ExaminationChange>(&Changeable {
        examination: examination.clone().into(),
        linking_items: &examination.linking_items,
    })
}

/// A change to an examination, as a JSON merge patch.
#[derive(Debug, Default, ToSchema)]
#[schema(as = UpdateExamination)]
pub struct ExaminationChange {
    /// Its title, of 1 to 200 characters.
    #[schema(value_type = Option<String>, min_length = 1, max_length = 200, nullable = false)]
    pub title: Option<ExaminationTitle>,
    /// The test of the item bank it offers, of a draft. Another than the one
    /// it offers takes the cohort scores with it, unless the request states
    /// `cohort_scores`: the examination then states those of the template
    /// the test was made from, and none for a test made otherwise.
    #[schema(nullable = false)]
    pub test: Option<TestId>,
    /// The version of the test it offers, of a draft.
    #[schema(minimum = 1, nullable = false)]
    pub test_version: Option<i32>,
    /// From when an access code is accepted, an RFC 3339 time, of a draft
    /// or a published examination.
    #[schema(value_type = Option<String>, format = DateTime, nullable = false)]
    pub opens_at: Option<OffsetDateTime>,
    /// After when no attempt starts, an RFC 3339 time later than
    /// `opens_at`, of a draft or a published examination.
    #[schema(value_type = Option<String>, format = DateTime, nullable = false)]
    pub closes_at: Option<OffsetDateTime>,
    /// When the kernel completes every attempt still open, an RFC 3339 time
    /// no earlier than `closes_at`, or `null` for no end, of a draft or a
    /// published examination.
    #[schema(value_type = Option<String>, format = DateTime)]
    pub ends_at: Option<DeliveryEnd>,
    /// The attempts each entry may make, from 1 to 10, of a draft.
    #[schema(minimum = 1, maximum = 10, nullable = false)]
    pub attempt_limit: Option<i32>,
    /// How its responses to mark are marked, of a draft.
    #[schema(nullable = false)]
    pub marking: Option<SettingsChange>,
    /// What a candidate reads with their access code once their result is
    /// released, until the first release.
    #[schema(nullable = false)]
    pub candidates_read: Option<CandidatesRead>,
    /// Who admits its entries, of a draft.
    #[schema(nullable = false)]
    pub admitted_by: Option<Admission>,
    /// What its candidates check before Start, of a draft.
    #[schema(nullable = false)]
    pub device_check: Option<DeviceCheck>,
    /// Whether a candidate's end waits until every question is answered, of
    /// a draft.
    #[schema(nullable = false)]
    pub end_waits_for_answers: Option<bool>,
    /// Whether the first option a candidate chooses in a question of one
    /// choice is their final answer, of a draft.
    #[schema(nullable = false)]
    pub answers_final_when_chosen: Option<bool>,
    /// The share of its attempts, in per cent from 1 to 99, that may draw
    /// an item while enough others remain, or `null` for no limit; of a
    /// draft.
    #[schema(value_type = Option<i32>, minimum = 1, maximum = 99)]
    pub exposure_limit_percent: Option<Option<i32>>,
    /// The minutes, from 0 to 1,440, that the breaks of one attempt may take
    /// together, for the candidates whose PNP document grants them, or
    /// `null` for no limit; of a draft.
    #[schema(value_type = Option<i32>, minimum = 0, maximum = 1440)]
    pub break_minutes: Option<Option<i32>>,
    /// The minutes, from 5 to 120, after which its start code changes, or
    /// `null` for no start code; of a draft.
    #[schema(value_type = Option<i32>, minimum = 5, maximum = 120)]
    pub start_code_minutes: Option<Option<i32>>,
    /// When each test part of its test opens and closes, in the place of
    /// the schedule it had, or `null` for none, of a draft; of a published
    /// examination, a schedule in the place of its own, which its delivery
    /// takes, until an attempt of it starts.
    #[schema(value_type = Option<Vec<ScheduledPart>>, min_items = 1, max_items = 100)]
    pub part_schedule: Option<Vec<ScheduledPart>>,
    /// The QTI identifiers of the items it shares with other examinations
    /// on purpose, in the place of those it listed, of a draft. Needs
    /// `content:read`.
    #[schema(value_type = Option<Vec<String>>, nullable = false, max_items = 1000)]
    pub linking_items: Option<LinkingItems>,
    /// The minutes before the end of a time limit at which a candidate is
    /// warned, of a draft.
    #[schema(nullable = false, minimum = 1, maximum = 60)]
    pub time_warning_minutes: Option<i32>,
    /// The supports it offers every candidate, as a PNP document, or
    /// `null` for none; of a draft or a published examination, for the
    /// attempts started after the change.
    #[schema(value_type = Option<String>, max_length = 8192)]
    pub offered_supports: Option<Option<OfferedSupports>>,
    /// The access needs it offers every candidate from now on, whole, which
    /// are written into `offered_supports`, for as long as that changes.
    #[schema(nullable = false)]
    pub(crate) offered_needs: Option<Vec<SupportNeed>>,
    /// When its results are released, of a draft; `at_completion` needs
    /// `results:release`, but where entries are admitted automatically: there
    /// nothing else where candidates read no solutions, and `content:read` in
    /// its place where they do. While it is `at_completion`, a change that
    /// comes to need more, or that gives another test whose solutions
    /// candidates read, needs it too.
    #[schema(nullable = false)]
    pub results_released: Option<ResultsReleased>,
    /// When its candidates read the solutions, of a draft whose candidates
    /// read them; `at_completion` needs what `results_released` needs.
    /// Candidates who come to read the solutions read them `at_close` unless
    /// the request says otherwise, and those who come to read none have no
    /// time for them.
    #[schema(nullable = false)]
    pub solutions_shown: Option<SolutionsShown>,
    /// Whether its candidates may cancel the result of an attempt, of a
    /// draft; `true` needs `results:release`.
    #[schema(nullable = false)]
    pub candidates_may_cancel: Option<bool>,
    /// A merge patch of the values of context variables, as
    /// `context_values_schema` describes it.
    #[schema(schema_with = context_values_schema)]
    pub context_values: Option<Value>,
    /// The cohort scores it states, each of a test outcome of its own, in the
    /// place of those it stated, until the first release.
    #[schema(nullable = false)]
    pub cohort_scores: Option<Vec<CohortScore>>,
    /// How it ranks its entries, or `null` for no rank, until the first
    /// release.
    #[schema(value_type = Option<Rank>)]
    pub rank: Option<RankChange>,
    /// Whether its score board is on: turned on in a draft alone, and off in
    /// any state; either needs `results:release`.
    #[schema(nullable = false)]
    pub score_board: Option<bool>,
    /// Whether each final result it releases is issued as a score report;
    /// `true` needs `results:release`.
    #[schema(nullable = false)]
    pub score_reports: Option<bool>,
    /// Whether its candidates read the comments of their markers, in any
    /// state: one whose marker was told otherwise is never shown.
    #[schema(nullable = false)]
    pub marker_comments_shown: Option<bool>,
    /// Whether its attempts are taken in Safe Exam Browser, in a draft
    /// alone; `false` also removes its Browser Exam Keys.
    #[schema(nullable = false)]
    pub safe_exam_browser: Option<bool>,
    /// The Browser Exam Keys of the versions of Safe Exam Browser its
    /// candidates run, from 1 to 20, in the place of those it listed, until
    /// the close, which its delivery takes at once.
    #[schema(nullable = false, max_items = 20)]
    pub browser_exam_keys: Option<Vec<String>>,
}

impl ExaminationChange {
    /// Whether the kernel makes the change of the published `examination`
    /// first: it names its end or, of one taken in Safe Exam Browser, its
    /// Browser Exam Keys, or gives another schedule.
    fn asks_kernel(&self, examination: &Examination) -> bool {
        self.ends_at.is_some()
            || (self.browser_exam_keys.is_some() && examination.config_key.is_some())
            || self
                .part_schedule
                .as_ref()
                .is_some_and(|schedule| *schedule != examination.part_schedule)
    }

    /// What the change, which makes `given` of `examination`, needs for the
    /// release of its results at completion.
    fn release_needs(&self, examination: &Examination, given: &NewExamination) -> ReleaseNeeds {
        let asks = self.results_released.is_some()
            || self.solutions_shown == Some(SolutionsShown::AtCompletion);
        ReleaseNeeds::of_change(examination, given, asks)
    }

    /// The request `members` hold.
    fn read(MergePatch(mut members): MergePatch<ApiError>) -> Result<Self, ApiError> {
        let request = Self {
            title: members.optional("title", member::parsed),
            test: members.optional("test", member::identifier),
            test_version: members.optional("test_version", member::positive_integer),
            opens_at: members.optional("opens_at", member::rfc3339_time),
            closes_at: members.optional("closes_at", member::rfc3339_time),
            ends_at: members.optional("ends_at", |value| {
                if value.is_null() {
                    Ok(DeliveryEnd::Removed)
                } else {
                    member::rfc3339_time(value).map(DeliveryEnd::At)
                }
            }),
            attempt_limit: members.optional("attempt_limit", attempt_limit),
            marking: settings::read_change(&mut members),
            candidates_read: members.optional("candidates_read", member::enumerated),
            admitted_by: members.optional("admitted_by", member::enumerated),
            device_check: members.optional("device_check", member::enumerated),
            end_waits_for_answers: members.optional("end_waits_for_answers", member::boolean),
            answers_final_when_chosen: members
                .optional("answers_final_when_chosen", member::boolean),
            exposure_limit_percent: members.optional("exposure_limit_percent", |value| {
                if value.is_null() {
                    Ok(None)
                } else {
                    exposure_limit(value).map(Some)
                }
            }),
            break_minutes: members.optional("break_minutes", |value| {
                if value.is_null() {
                    Ok(None)
                } else {
                    break_minutes(value).map(Some)
                }
            }),
            start_code_minutes: members.optional("start_code_minutes", |value| {
                if value.is_null() {
                    Ok(None)
                } else {
                    start_code_minutes(value).map(Some)
                }
            }),
            part_schedule: part_schedule::read_change(&mut members),
            linking_items: members.optional(LINKING_ITEMS, linking::read),
            time_warning_minutes: members.optional("time_warning_minutes", warning_minutes),
            offered_supports: members.optional("offered_supports", |value| {
                if value.is_null() {
                    Ok(None)
                } else {
                    offered_supports(value).map(Some)
                }
            }),
            offered_needs: access_needs::offered(&mut members, "offered_needs"),
            results_released: members.optional("results_released", member::enumerated),
            solutions_shown: members.optional("solutions_shown", member::enumerated),
            candidates_may_cancel: members.optional("candidates_may_cancel", member::boolean),
            context_values: members.optional("context_values", |value| {
                if value.is_null() || value.is_object() {
                    Ok(value.clone())
                } else {
                    Err("must be an object of values by context variable, or null".to_owned())
                }
            }),
            cohort_scores: cohort_settings::read(&mut members),
            rank: rank::read_change(&mut members),
            score_board: members.optional("score_board", member::boolean),
            score_reports: members.optional("score_reports", member::boolean),
            marker_comments_shown: members.optional("marker_comments_shown", member::boolean),
            safe_exam_browser: members.optional("safe_exam_browser", member::boolean),
            browser_exam_keys: members
                .optional("browser_exam_keys", safe_exam_browser::listed_keys),
        };
        let request = members.finish(Some(request))?;
        Ok(Self {
            browser_exam_keys: request
                .browser_exam_keys
                .map(|keys| safe_exam_browser::browser_exam_keys(&keys))
                .transpose()
                .map_err(RequestError::Invalid)?,
            ..request
        })
    }
}

/// A change an examination does not take.
#[derive(Debug, Error)]
pub enum ChangeError {
    /// Its times make no window.
    #[error("the times make no window")]
    Window(#[from] WindowError),
    /// Its marking settings do not go together.
    #[error("the marking settings do not go together")]
    Marking(#[from] SettingsError),
    /// Its values of context variables are none.
    #[error("the context is none an attempt starts with")]
    Context(#[from] ContextError),
    /// Its access needs make no document of offered supports.
    #[error("the needs make no document of offered supports")]
    Supports(#[from] OfferedSupportsError),
}

impl Examination {
    /// What a request gives the examination, once `change` is made to it.
    ///
    /// # Errors
    ///
    /// Refuses times that do not make a window, marking settings that do
    /// not go together, and values of context variables that are none.
    pub fn changed_by(&self, change: &ExaminationChange) -> Result<NewExamination, ChangeError> {
        Ok(NewExamination {
            title: change
                .title
                .clone()
                .unwrap_or_else(|| ExaminationTitle(self.title.clone())),
            test: change.test.unwrap_or(self.test),
            test_version: change.test_version.unwrap_or(self.test_version),
            window: Window::new(
                change.opens_at.unwrap_or(self.window.opens_at()),
                change.closes_at.unwrap_or(self.window.closes_at()),
                match change.ends_at {
                    Some(DeliveryEnd::At(ends_at)) => Some(ends_at),
                    Some(DeliveryEnd::Removed) => None,
                    None => self.window.ends_at(),
                },
            )?,
            attempt_limit: change.attempt_limit.unwrap_or(self.attempt_limit),
            marking: match &change.marking {
                Some(change) => self.marking.changed_by(change)?,
                None => self.marking,
            },
            candidates_read: change.candidates_read.unwrap_or(self.candidates_read),
            admission: change.admitted_by.unwrap_or(self.admission),
            device_check: change.device_check.unwrap_or(self.device_check),
            end_waits_for_answers: change
                .end_waits_for_answers
                .unwrap_or(self.end_waits_for_answers),
            answers_final_when_chosen: change
                .answers_final_when_chosen
                .unwrap_or(self.answers_final_when_chosen),
            exposure_limit_percent: change
                .exposure_limit_percent
                .unwrap_or(self.exposure_limit_percent),
            break_minutes: change.break_minutes.unwrap_or(self.break_minutes),
            start_code_minutes: change.start_code_minutes.unwrap_or(self.start_code_minutes),
            part_schedule: change
                .part_schedule
                .clone()
                .unwrap_or_else(|| self.part_schedule.clone()),
            linking_items: change
                .linking_items
                .clone()
                .unwrap_or_else(|| self.linking_items.clone()),
            time_warning_minutes: change
                .time_warning_minutes
                .unwrap_or(self.time_warning_minutes),
            offered_supports: {
                let stated = change.offered_supports.as_ref();
                let held = stated.unwrap_or(&self.offered_supports);
                match change.offered_needs.clone() {
                    Some(needs) => OfferedSupports::offering(held.as_ref(), needs)?,
                    None => held.clone(),
                }
            },
            results_released: change.results_released.unwrap_or(self.results_released),
            solutions_shown: change.solutions_shown.or(
                match change.candidates_read.unwrap_or(self.candidates_read) {
                    CandidatesRead::ScoreResponsesAndSolutions => {
                        self.solutions_shown.or(Some(SolutionsShown::AtClose))
                    }
                    _ => None,
                },
            ),
            candidates_may_cancel: change
                .candidates_may_cancel
                .unwrap_or(self.candidates_may_cancel),
            context_values: match &change.context_values {
                Some(patch) => self.context_values.patched(patch)?,
                None => self.context_values.clone(),
            },
            cohort_scores: change
                .cohort_scores
                .clone()
                .unwrap_or_else(|| self.cohort_scores.clone()),
            rank: match &change.rank {
                Some(RankChange::To(rank)) => Some(rank.clone()),
                Some(RankChange::Removed) => None,
                None => self.rank.clone(),
            },
            score_board: change.score_board.unwrap_or(self.score_board),
            score_reports: change.score_reports.unwrap_or(self.score_reports),
            marker_comments_shown: change
                .marker_comments_shown
                .unwrap_or(self.marker_comments_shown),
            safe_exam_browser: change.safe_exam_browser.unwrap_or(self.safe_exam_browser),
            browser_exam_keys: match (&change.browser_exam_keys, change.safe_exam_browser) {
                (Some(keys), _) => keys.clone(),
                (None, Some(false)) => Vec::new(),
                (None, _) => self.browser_exam_keys.clone(),
            },
        })
    }
}

/// Gives the published examination `examination`, locked by `transaction`,
/// what `given` holds, its end being the one the kernel gave its delivery
/// for `request`, which is settled; returns the examination when that
/// changed it.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn record(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    given: &NewExamination,
    request: KernelRequestId,
) -> Result<Option<Examination>, sqlx::Error> {
    super::update_end_changes(transaction, examination).await?;
    kernel_requests::delete(transaction, request).await?;
    super::update(transaction, examination, given).await
}

/// Settles each change of `organization` asked for [`SETTLING_TIME`] ago or
/// earlier, whose request is no longer at work, as `settle` does, with a
/// client of its tenant from `kernel`, whose API credential opens with
/// `key`. One the kernel refuses to settle is logged, and tried again by
/// the next run.
///
/// # Errors
///
/// Returns the failure of the database, of the credential, or of the
/// kernel itself, which would fail every change.
pub async fn settle_each(
    pool: &PgPool,
    kernel: &Kernel,
    key: &SealingKeys,
    organization: OrganizationId,
) -> Result<(), TenantError> {
    let mut transaction = organization_transaction(pool, organization).await?;
    let asked_by = OffsetDateTime::now_utc() - SETTLING_TIME;
    let mut requests = kernel_requests::list(&mut transaction, Asked::End).await?;
    transaction.commit().await?;
    requests.retain(|request| request.asked_at <= asked_by);
    if requests.is_empty() {
        return Ok(());
    }
    let client = kernel.client(pool, key, organization).await?;
    for request in &requests {
        let done = settle(pool, &client, organization, request).await;
        unless_refused(
            done,
            "the kernel refused to settle the end of an examination, which the next run tries again",
            ("examination", json!(request.examination.to_string())),
        )?;
    }
    Ok(())
}

/// Records, for the actor of `request`, the end, the schedule, and the
/// Browser Exam Keys that the delivery of its examination now has, read with
/// `client`. When the window has been changed meanwhile so that it cannot
/// end then, the delivery is given the examination's end again.
async fn settle(
    pool: &PgPool,
    client: &Client,
    organization: OrganizationId,
    request: &KernelRequest,
) -> Result<(), TenantError> {
    loop {
        let mut transaction = organization_transaction(pool, organization).await?;
        let found = super::load(&mut transaction, request.examination).await?;
        let published = found
            .filter(|found| found.state == ExaminationState::Published)
            .and_then(|found| found.delivery.clone().map(|delivery| (found, delivery)));
        let Some((read, delivery)) = published else {
            // The delivery of a closed examination has no attempt to end.
            kernel_requests::delete(&mut transaction, request.id).await?;
            transaction.commit().await?;
            return Ok(());
        };
        transaction.commit().await?;
        let delivered = client.get_tagged_delivery(&delivery).await?;
        let mut change = ExaminationChange {
            ends_at: Some(end(delivered.value.ends_at)),
            part_schedule: Some(scheduled(&delivered.value)),
            browser_exam_keys: delivered
                .value
                .safe_exam_browser
                .map(|keys| keys.browser_exam_keys),
            ..ExaminationChange::default()
        };
        if read.changed_by(&change).is_err() {
            let update = UpdateDelivery {
                ends_at: Some(end(read.window.ends_at())),
                ..UpdateDelivery::default()
            };
            client
                .update_delivery(&delivery, &update, &delivered.tag)
                .await?;
            change.ends_at = None;
        }
        let mut transaction = organization_transaction(pool, organization).await?;
        let locked = super::lock(&mut transaction, request.examination).await?;
        let given = locked
            .filter(|locked| {
                locked.state == ExaminationState::Published
                    && locked.end_changes == read.end_changes
            })
            .and_then(|locked| locked.changed_by(&change).ok());
        let Some(given) = given else {
            continue;
        };
        if let Some(changed) =
            record(&mut transaction, request.examination, &given, request.id).await?
        {
            records::write(
                &mut transaction,
                organization,
                request.actor,
                &[AuditRecord::new("examination.update", &changed.id)],
                &[changed.event(EventType::ExaminationChanged)],
            )
            .await?;
        }
        transaction.commit().await?;
        return Ok(());
    }
}

/// The schedule of the test parts of `delivery`, as an examination holds
/// it.
fn scheduled(delivery: &Delivery) -> Vec<ScheduledPart> {
    delivery
        .part_schedule
        .iter()
        .flatten()
        .map(|part| ScheduledPart {
            test_part: part
                .test_part
                .as_str()
                .parse()
                .expect("the kernel names a test part by its QTI identifier"),
            opens_at: part.opens_at,
            closes_at: part.closes_at,
        })
        .collect()
}

/// The end `ends_at` states, as a change of a delivery gives it.
const fn end(ends_at: Option<OffsetDateTime>) -> DeliveryEnd {
    match ends_at {
        Some(ends_at) => DeliveryEnd::At(ends_at),
        None => DeliveryEnd::Removed,
    }
}

#[utoipa::path(
    patch,
    path = "/examinations/{examination}",
    operation_id = "update_examination",
    tag = "examinations",
    summary = "Change an examination",
    description = "Changes an examination: a draft, anything a request that creates one gives; a published one, its \
                   title, its window, the context of its attempts, its offered supports, its Browser Exam Keys, \
                   whether its results are issued as score reports, and its score board to off, and, until an \
                   attempt of it starts, the schedule of its test parts; and a closed one, its title, whether its \
                   results are issued as score reports, and its score board to off. Until its first release, what \
                   its candidates read, its rank, and its cohort scores change in any state. A change of a \
                   published examination's `ends_at`, `part_schedule`, or `browser_exam_keys` changes its delivery's in the kernel. In an \
                   examination with rooms, an invigilator or a coordinator who is not an administrator changes it \
                   only with an assignment to the whole of it.",
    params(("examination" = ExaminationId, Path, description = "The examination"), IfMatch),
    request_body(content = ExaminationChange, content_type = "application/merge-patch+json"),
    responses(
        (status = 200, description = "The examination, changed", body = ExaminationView, headers(
            ("ETag" = String, description = "The entity tag of what a change of the examination changes"),
        )),
        (status = 400, description = "The path or the body cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ExaminationSettingsChangeProblems,
        (status = 404, description = "No examination of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The change is none a published examination takes, as a schedule removed: `examination_published`; none a closed one takes, or of an end that has passed: `examination_closed`; of the schedule, after an attempt of it started: `attempt_started`; or of what candidates read, the rank, or the cohort scores, after the first release: `results_released`", body = Problem, content_type = "application/problem+json"),
        MergePatchProblems,
        (status = 422, description = "A member is unknown or invalid, the times changed make no window, the marking settings changed do not go together, a value of a context variable is none or one the test does not take, as after a change of the test, named as `/context_values/COHRT`, the schedule of test parts is not one of each part of the test in its order, a part it does not hold named as `/part_schedule/0/test_part`, the test given is being deleted from the item bank, named as `/test`, or the kernel refuses the end, as one not in the future: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        KernelProblems,
    ),
    security(("staff_session" = ["examinations:write"]), ("platform_credential" = ["examinations:write"])),
)]
pub(crate) async fn update(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    named: Result<PathId<ExaminationId>, ApiError>,
    if_match: IfMatch,
    patch: MergePatch<ApiError>,
) -> Result<Tagged<ExaminationView>, ApiError> {
    let PathId(examination) = named?;
    let mut asked = ExaminationChange::read(patch)?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    authorize_change(state.pool(), organization, actor, (examination, &asked)).await?;
    let states_scores = asked.cohort_scores.is_some();
    if let (Some(test), false) = (asked.test, states_scores) {
        asked.cohort_scores =
            scores_of_test(state.pool(), organization, (examination, test)).await?;
    }
    check_with_test(&state, organization, (examination, &asked), states_scores).await?;
    let of = (examination, &asked);
    let mut earlier = None;
    let refused = loop {
        let authorized = match authorize_release(&state, organization, actor, of).await {
            Ok(authorized) => authorized,
            Err(refused) => break refused,
        };
        let end = match change_delivery(&state, &authenticated, &if_match, of, earlier).await {
            Ok(end) => end,
            Err(refused) => break refused,
        };
        earlier = end.as_ref().map(|end| end.request);
        let changed = change(
            &state.database,
            organization,
            actor,
            Access::Scope(Scope::ExaminationsWrite),
            async |transaction| {
                let locked = super::lock(transaction, examination)
                    .await?
                    .ok_or_else(|| unknown(examination))?;
                if_match.check(&entity_tag(&locked))?;
                let given = permitted(transaction, &locked, &asked).await?;
                if asked.release_needs(&locked, &given) > authorized {
                    // Changed since the scopes were looked for.
                    return Ok(Changed::unchanged(None));
                }
                if given.test != locked.test {
                    deletion::refuse_deleted_test(transaction, given.test).await?;
                }
                let published = locked.state == ExaminationState::Published;
                let updated = if published && asked.asks_kernel(&locked) {
                    match &end {
                        Some(end) if end.end_changes == locked.end_changes => {
                            record(transaction, examination, &given, end.request).await?
                        }
                        // Published, or its delivery changed, since it was
                        // read.
                        _ => return Ok(Changed::unchanged(None)),
                    }
                } else {
                    super::update(transaction, examination, &given).await?
                };
                if given.cohort_scores != locked.cohort_scores {
                    cohort_scoring::restart(transaction, examination).await?;
                }
                if given.title.0 != locked.title || given.score_reports != locked.score_reports {
                    score_reports::queue_examination(transaction, examination).await?;
                }
                if given.rank != locked.rank
                    || given.candidates_may_cancel != locked.candidates_may_cancel
                {
                    ranks::update(transaction, examination).await?;
                }
                Ok(match updated {
                    Some(updated) => {
                        let event = updated.event(EventType::ExaminationChanged);
                        Changed::new(
                            Some(updated),
                            AuditRecord::new("examination.update", &examination),
                            vec![event],
                        )
                    }
                    None => Changed::unchanged(Some(locked)),
                })
            },
        )
        .await;
        match changed {
            Ok(Some(changed)) => {
                return Ok(Tagged::new(entity_tag(&changed), changed.into()));
            }
            // The delivery is changed again, and the scopes are read again.
            Ok(None) => {}
            Err(refused) => break refused,
        }
    };
    // A failure leaves what the kernel did for the queue to record, and a
    // refusal is of the whole change.
    if let Some(request) = earlier
        && refused.code().status().is_client_error()
    {
        restore(&state, organization, (examination, &asked), request).await?;
    }
    Err(refused)
}

/// Refuses `actor`, of `organization`, unless they are bound to no room of
/// `examination`, and their scopes take `asked`: `examinations:write`, and
/// what a creation that gives the same needs.
async fn authorize_change(
    pool: &PgPool,
    organization: OrganizationId,
    actor: Actor,
    (examination, asked): (ExaminationId, &ExaminationChange),
) -> Result<(), ApiError> {
    let scope = Scope::ExaminationsWrite;
    assignments::authorize_whole(pool, organization, actor, scope, examination).await?;
    if asked.candidates_may_cancel == Some(true)
        || asked.score_board.is_some()
        || asked.score_reports == Some(true)
    {
        // As a creation that offers to cancel results, turns its score
        // board on or off, or issues its results as reports.
        authorize(pool, organization, actor, Scope::ResultsRelease).await?;
    }
    if asked
        .cohort_scores
        .as_ref()
        .is_some_and(|scores| !scores.is_empty())
    {
        // As a creation that states cohort scores.
        authorize(pool, organization, actor, Scope::ContentRead).await?;
    }
    if asked.linking_items.is_some() {
        // As a creation that lists linking items.
        authorize(pool, organization, actor, Scope::ContentRead).await?;
    }
    Ok(())
}

/// The cohort scores that a change of `examination`, of `organization`, to
/// `test` gives it when it states none: those of that test's template, which
/// are none for a test made otherwise; `None` where `test` is its test
/// already (`specs/platform/test-templates` "Cohort scores of another test").
async fn scores_of_test(
    pool: &PgPool,
    organization: OrganizationId,
    (examination, test): (ExaminationId, TestId),
) -> Result<Option<Vec<CohortScore>>, ApiError> {
    let mut transaction = organization_transaction(pool, organization).await?;
    let read = found(&mut transaction, examination).await?;
    let scores = made_tests::cohort_scores(&mut transaction, test).await?;
    transaction.commit().await?;
    Ok((test != read.test).then(|| scores.to_vec()))
}

/// What `change` of `examination` needs for the release of its results at
/// completion, which `actor`, of `organization`, is refused without.
async fn authorize_release(
    state: &ApiState,
    organization: OrganizationId,
    actor: Actor,
    (examination, change): (ExaminationId, &ExaminationChange),
) -> Result<ReleaseNeeds, ApiError> {
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let read = found(&mut transaction, examination).await?;
    transaction.commit().await?;
    // `permitted` names the faults of a change that cannot be made.
    let needs = read
        .changed_by(change)
        .map_or(ReleaseNeeds::Nothing, |given| {
            change.release_needs(&read, &given)
        });
    needs.authorize(state.pool(), organization, actor).await?;
    Ok(needs)
}

/// Gives the delivery of `examination`, of `organization`, back what the
/// examination records of what `change` had the kernel change before it was
/// refused, and deletes `request`, which the queue would otherwise record.
/// This counts as a change of the delivery, so that one made at once, which
/// the kernel may have made before this, is made again.
///
/// Should the kernel not answer, or the examination have had no schedule,
/// which a delivery is not given back, the request stays, and the queue
/// records what the delivery holds.
async fn restore(
    state: &ApiState,
    organization: OrganizationId,
    (examination, change): (ExaminationId, &ExaminationChange),
    request: KernelRequestId,
) -> Result<(), ApiError> {
    loop {
        let mut transaction = organization_transaction(state.pool(), organization).await?;
        let read = found(&mut transaction, examination).await?;
        let client = kernel::client_in(state, &mut transaction, organization).await?;
        transaction.commit().await?;
        let (ExaminationState::Published, Some(delivery)) = (read.state, &read.delivery) else {
            return Ok(());
        };
        if change.part_schedule.is_some() && read.part_schedule.is_empty() {
            return Ok(());
        }
        let recorded = ExaminationChange {
            ends_at: change.ends_at.map(|_| end(read.window.ends_at())),
            part_schedule: change
                .part_schedule
                .as_ref()
                .map(|_| read.part_schedule.clone()),
            browser_exam_keys: change
                .browser_exam_keys
                .as_ref()
                .map(|_| read.browser_exam_keys.clone()),
            ..ExaminationChange::default()
        };
        update_delivery(&client, delivery, &read, &recorded)
            .await
            .map_err(|error| kernel::refusal(&error))?;
        let mut transaction = organization_transaction(state.pool(), organization).await?;
        let locked = super::lock(&mut transaction, examination).await?;
        if locked.is_some_and(|locked| locked.end_changes == read.end_changes) {
            super::update_end_changes(&mut transaction, examination).await?;
            kernel_requests::delete(&mut transaction, request).await?;
            transaction.commit().await?;
            return Ok(());
        }
    }
}

/// Has the kernel, through `client`, give `delivery`, of `examination`, the
/// end, the schedule, and the Browser Exam Keys that `change` holds.
async fn update_delivery(
    client: &Client,
    delivery: &DeliveryId,
    examination: &Examination,
    change: &ExaminationChange,
) -> Result<(), provatia_kernel_client::RequestError> {
    let schedule: Vec<_> = change
        .part_schedule
        .iter()
        .flatten()
        .map(ScheduledPart::delivered)
        .collect();
    let keys = change
        .browser_exam_keys
        .as_ref()
        .zip(examination.config_key.as_ref())
        .map(|(keys, config_key)| SafeExamBrowserKeys {
            config_key: config_key.clone(),
            browser_exam_keys: keys.clone(),
        });
    let update = UpdateDelivery {
        ends_at: change.ends_at,
        part_schedule: (!schedule.is_empty()).then_some(schedule.as_slice()),
        safe_exam_browser: keys.as_ref(),
        ..UpdateDelivery::default()
    };
    client
        .update_delivery(delivery, &update, ANY_TAG)
        .await
        .map(drop)
}

/// Checks what `change` gives `examination`, of `organization`, against the
/// test it gives it, where it changes either: its cohort scores, its rank,
/// its context values (`specs/platform/examinations` "Context the kernel
/// refuses"), and its schedule of test parts ("Schedule of test parts").
/// `states_scores` tells whether staff stated its cohort scores, and not
/// the template of its test.
async fn check_with_test(
    state: &ApiState,
    organization: OrganizationId,
    (examination, change): (ExaminationId, &ExaminationChange),
    states_scores: bool,
) -> Result<(), ApiError> {
    let test_changed = change.test.is_some() || change.test_version.is_some();
    // Values taken away leave the others as they were checked.
    let gives_values = change
        .context_values
        .as_ref()
        .and_then(Value::as_object)
        .is_some_and(|values| values.values().any(|value| !value.is_null()));
    // A schedule taken away is none to check.
    let gives_schedule = change
        .part_schedule
        .as_ref()
        .is_some_and(|schedule| !schedule.is_empty());
    if !(test_changed || gives_values || gives_schedule || states_scores || change.rank.is_some()) {
        return Ok(());
    }
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let read = found(&mut transaction, examination).await?;
    transaction.commit().await?;
    let Ok(given) = read.changed_by(change) else {
        // `permitted` refuses it, naming each fault.
        return Ok(());
    };
    let (test, version) = given.tested();
    let tested = (&test, version);
    // The publication checks that a test outcome scored outside the kernel
    // has a score.
    if states_scores || test_changed && !given.cohort_scores.is_empty() {
        let scores = (given.cohort_scores.as_slice(), states_scores);
        cohort_settings::check(state, organization, tested, scores).await?;
    }
    if change.rank.is_some() || test_changed {
        rank::check(state, organization, tested, given.rank.as_ref()).await?;
    }
    if gives_values || test_changed {
        held::check_context(state, organization, tested, &given.context_values).await?;
    }
    if gives_schedule || test_changed {
        part_schedule::check(state, organization, tested, &given.part_schedule).await?;
    }
    Ok(())
}

/// A change of a delivery the kernel has made and the examination does not
/// record.
struct ChangedDelivery {
    /// The request that asked for it.
    request: KernelRequestId,
    /// The changes of the end the examination had recorded before.
    end_changes: i32,
}

/// Has the kernel change the delivery of `examination` as `change` asks, when
/// the examination is published, takes the change, and
/// [`ExaminationChange::asks_kernel`] says so. `earlier` is the request with
/// which the kernel made the change before, when another change of the
/// delivery was recorded since and it is asked again.
async fn change_delivery(
    state: &ApiState,
    authenticated: &Authenticated,
    if_match: &IfMatch,
    (examination, change): (ExaminationId, &ExaminationChange),
    earlier: Option<KernelRequestId>,
) -> Result<Option<ChangedDelivery>, ApiError> {
    let pool = state.pool();
    let organization = authenticated.organization();
    let mut transaction = organization_transaction(pool, organization).await?;
    let read = found(&mut transaction, examination).await?;
    // Before the kernel is asked, and again as the change is recorded.
    if_match.check(&entity_tag(&read))?;
    let (ExaminationState::Published, Some(delivery)) = (read.state, &read.delivery) else {
        return Ok(None);
    };
    if !change.asks_kernel(&read) {
        return Ok(None);
    }
    permitted(&mut transaction, &read, change).await?;
    let request = match earlier {
        Some(request) => request,
        None => {
            kernel_requests::insert(
                &mut transaction,
                organization,
                examination,
                Asked::End,
                authenticated.actor(),
            )
            .await?
        }
    };
    let client = kernel::client_in(state, &mut transaction, organization).await?;
    transaction.commit().await?;
    let given = ExaminationChange {
        ends_at: change.ends_at,
        part_schedule: change
            .part_schedule
            .clone()
            .filter(|schedule| *schedule != read.part_schedule),
        browser_exam_keys: change.browser_exam_keys.clone(),
        ..ExaminationChange::default()
    };
    let Err(error) = update_delivery(&client, delivery, &read, &given).await else {
        return Ok(Some(ChangedDelivery {
            request,
            end_changes: read.end_changes,
        }));
    };
    if let Some(problem) = error.problem()
        && problem.status.is_client_error()
    {
        // What the kernel changed before is given back.
        if earlier.is_none() {
            let mut transaction = organization_transaction(pool, organization).await?;
            kernel_requests::delete(&mut transaction, request).await?;
            transaction.commit().await?;
        }
        if problem.code == ProblemCode::DeliveryClosed {
            return Err(ApiError::new(
                Code::ExaminationClosed,
                format!("the kernel refused the change: {}", problem.detail),
            ));
        }
        if problem.code == ProblemCode::AttemptStarted {
            return Err(ApiError::new(
                Code::AttemptStarted,
                format!(
                    "an attempt of the examination {examination} has started, so the schedule of \
                     its test parts does not change"
                ),
            ));
        }
    }
    Err(kernel::refusal(&error))
}

/// The member a request that makes `change` sets, which a fault of its
/// solutions at completion names: their time where it sets that, or else
/// what it sets that solutions at completion exclude.
fn solutions_member(change: &ExaminationChange) -> &'static str {
    if change.solutions_shown.is_some() {
        "solutions_shown"
    } else if change.rank.is_some() {
        "rank"
    } else if change.score_board.is_some() {
        "score_board"
    } else if change.attempt_limit.is_some() {
        "attempt_limit"
    } else {
        "results_released"
    }
}

/// Whether `given`, what `change` gives `examination`, offers its candidates
/// what it offered: what a published examination keeps.
fn offers_the_same(
    examination: &Examination,
    change: &ExaminationChange,
    given: &NewExamination,
) -> bool {
    // A time for solutions that follows from a change of what candidates
    // read changes with it.
    let solutions_the_same = change
        .solutions_shown
        .is_none_or(|shown| examination.solutions_shown == Some(shown));
    solutions_the_same
        && given.test == examination.test
        && given.test_version == examination.test_version
        && given.attempt_limit == examination.attempt_limit
        && given.marking == examination.marking
        && given.admission == examination.admission
        && given.device_check == examination.device_check
        && given.end_waits_for_answers == examination.end_waits_for_answers
        && given.answers_final_when_chosen == examination.answers_final_when_chosen
        && given.exposure_limit_percent == examination.exposure_limit_percent
        && given.break_minutes == examination.break_minutes
        && given.start_code_minutes == examination.start_code_minutes
        && given.linking_items == examination.linking_items
        && given.time_warning_minutes == examination.time_warning_minutes
        && given.results_released == examination.results_released
        && given.candidates_may_cancel == examination.candidates_may_cancel
        && given.safe_exam_browser == examination.safe_exam_browser
}

/// The faults of the settings `given`, what `change` gives `examination`,
/// that do not go together.
fn faults_of(
    given: &NewExamination,
    examination: &Examination,
    change: &ExaminationChange,
) -> Vec<InvalidField> {
    [
        given.release_fault(),
        given.cancel_fault(),
        given.rank_fault(),
        given.solutions_fault(solutions_member(change)),
        given.board_fault(),
        given.reports_fault(if change.score_reports.is_some() {
            "score_reports"
        } else {
            "candidates_read"
        }),
        given.comments_fault(if change.marker_comments_shown.is_some() {
            "marker_comments_shown"
        } else {
            "candidates_read"
        }),
    ]
    .into_iter()
    .flatten()
    .chain(given.safe_exam_browser_faults(examination.state != ExaminationState::Draft))
    .collect()
}

/// What a request gives `examination` once `change` is made to it, when its
/// state lets a request make the change: the test version, the attempt
/// limit, the marking settings, and the removal of a schedule of a draft
/// alone, and of a closed examination, or one whose close is asked for, only
/// the title and, until its first release, what its candidates read.
async fn permitted(
    transaction: &mut PgConnection,
    examination: &Examination,
    change: &ExaminationChange,
) -> Result<NewExamination, ApiError> {
    let given = examination.changed_by(change).map_err(|error| {
        RequestError::Invalid(match error {
            ChangeError::Window(error) => {
                vec![InvalidField::new(
                    json_pointer(&[misplaced(error)]),
                    error.to_string(),
                )]
            }
            ChangeError::Marking(error) => settings::refused(&error),
            ChangeError::Context(error) => vec![no_context(&error)],
            ChangeError::Supports(error) => vec![InvalidField::new(
                json_pointer(&["offered_needs"]),
                too_many_needs(&error),
            )],
        })
    })?;
    let faults = faults_of(&given, examination, change);
    if !faults.is_empty() {
        return Err(RequestError::Invalid(faults).into());
    }
    let offers_the_same = offers_the_same(examination, change, &given);
    let closing = kernel_requests::load_any(transaction, examination.id, Asked::Close).await?;
    // Every candidate is told of a board before Start
    // (`specs/platform/examinations` "Score board turned on before the
    // publication").
    let board_turned_on = given.score_board && !examination.score_board;
    match examination.state {
        ExaminationState::Draft => {}
        ExaminationState::Published if !closing => {
            // A delivery keeps a schedule it was given.
            let schedule_removed =
                given.part_schedule.is_empty() && !examination.part_schedule.is_empty();
            if !offers_the_same || schedule_removed || board_turned_on {
                return Err(ApiError::new(
                    Code::ExaminationPublished,
                    format!(
                        "the examination {} is published, so its test version, its attempt \
                         limit, its marking settings, its admission, its device check, whether its end waits \
                         for every answer, whether a first answer is final, its exposure \
                         limit, its breaks, its linking items, its warning minutes, when its results \
                         and solutions are released, whether its candidates may cancel one, and \
                         whether it is taken in Safe Exam Browser do not change, \
                         its schedule of test parts is not removed, and its score board is not \
                         turned on",
                        examination.id
                    ),
                ));
            }
        }
        ExaminationState::Published | ExaminationState::Closed => {
            let same_context = given.context_values == examination.context_values
                && given.offered_supports == examination.offered_supports
                && given.part_schedule == examination.part_schedule;
            if !offers_the_same
                || board_turned_on
                || given.window != examination.window
                || !same_context
                || given.browser_exam_keys != examination.browser_exam_keys
            {
                return Err(closed(examination.id));
            }
        }
    }
    // In any state: results released at completion are released while the
    // examination is published.
    let read_differently = given.candidates_read != examination.candidates_read
        || given.cohort_scores != examination.cohort_scores
        || given.rank != examination.rank;
    if read_differently
        && entries::load_first_release(transaction, examination.id)
            .await?
            .is_some()
    {
        return Err(ApiError::new(
            Code::ResultsReleased,
            format!(
                "results of the examination {} are released, so what its candidates read, its \
                 cohort scores, and its rank do not change",
                examination.id
            ),
        ));
    }
    Ok(given)
}
