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

use std::collections::BTreeMap;

use axum::extract::State;
use provatia_api::{InvalidField, MergePatch, RequestError, changed_members, json_pointer, member};
use provatia_authoring::CohortScore;
use provatia_kernel_client::{
    ANY_TAG, Client, Delivery, DeliveryId, DeliveryState, ProblemCode, UpdateDelivery,
    UpdateSafeExamBrowser,
};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};
use thiserror::Error;
use time::OffsetDateTime;
use utoipa::ToSchema;
use utoipa::openapi::schema::Object;

use super::context::{self, ContextError, values_patch_schema};
use super::endpoints::{ExaminationView, closed, found, unknown, viewed};
use super::held;
use super::kernel_requests::{self, Asked, KernelRequest};
use super::offered_test::scored_by;
use super::part_schedule::{self, ScheduledPart};
use super::practice::ReleaseNeeds;
use super::rank::{self, UpdateRank};
use super::rooms::{self, NamedRoom, UpdateRoom};
use super::settings::{
    FaultMembers, attempt_limit, break_minutes, set, start_code_minutes, warning_minutes,
};
use super::supports::{OfferedSupports, OfferedSupportsError};
use super::window::{Window, WindowError};
use super::{
    Admission, CandidatesRead, DeviceCheck, Examination, ExaminationSettings, ExaminationState,
    ExaminationTitle, ResultsReleased, SolutionsShown, entries,
};
use crate::access::Scope;
use crate::access_needs::{self, SupportNeed};
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, authorize, change};
use crate::api::kernel;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, Code, KernelProblems};
use crate::cohort_scoring::ability_items::list_unfit;
use crate::cohort_scoring::{self, settings as cohort_settings};
use crate::content::deletion;
use crate::content::test_templates::made_tests;
use crate::database::organization_transaction;
use crate::id::{ExaminationId, KernelRequestId, OrganizationId, TestId};
use crate::kernel::{Tenant, TenantError, if_held, unless_empty};
use crate::marking::settings::{self, SettingsChange, SettingsError};
use crate::queue::Kind;
use crate::records::event_type::EventType;
use crate::records::field_change::{self, FieldChange};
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

/// The entity tag of `examination`, of its state and its last release, which
/// decide what goes with it when it is deleted, and of what a change of it
/// changes: of its rooms those it names, whoever is in them. Who is entered is
/// left out: each candidate entered meanwhile would refuse a colleague's change
/// of the hours.
pub(crate) fn entity_tag(examination: &Examination) -> EntityTag {
    EntityTag::of_value(&(
        examination.state,
        examination.last_released_at,
        changeable(examination),
    ))
}

/// The members of `examination` that a change of it changes, by their names.
fn changeable(examination: &Examination) -> BTreeMap<String, Value> {
    let named = ExaminationView::new(examination.clone(), BTreeMap::new());
    changed_members::<ExaminationChange>(&named)
}

/// The fields of an examination whose values an audit record tells: the times,
/// the numbers, and the choices. A text and a list are named alone.
const TOLD: [&str; 30] = [
    "admitted_by",
    "attempt_limit",
    "break_minutes",
    "candidates_may_cancel",
    "candidates_read",
    "closes_at",
    "device_check",
    "end_waits_for_answers",
    "ends_at",
    "marker_comments_shown",
    "marking/markers",
    "marking/resolution",
    "marking/tolerance",
    "opens_at",
    "part_schedule/closes_at",
    "part_schedule/opens_at",
    "rank/cut/multiple",
    "rank/cut/places",
    "rank/shown_to_candidates",
    "results_released",
    "rooms/closes_at",
    "rooms/opens_at",
    "safe_exam_browser",
    "score_board",
    "score_reports",
    "solutions_shown",
    "start_code_minutes",
    "test",
    "test_version",
    "time_warning_minutes",
];

/// The audit record of the change of the examination `before` to `after`,
/// which names `renamed`, the new names of its rooms, beside what differs.
pub(super) fn audited(
    before: &Examination,
    after: &Examination,
    renamed: Vec<FieldChange>,
) -> AuditRecord {
    let mut changes = renamed;
    changes.extend(field_change::between(
        &json!(changeable(before)),
        &json!(changeable(after)),
        &|name| TOLD.contains(&name),
    ));
    AuditRecord::new("examination.update", &after.id).naming(changes)
}

/// Renames the rooms that `asked` renames, and returns the audit record of the
/// change it made of the examination `before` to `after`: of its rooms, all
/// that it had and has, those that its entries alone state included.
async fn audited_change(
    transaction: &mut PgConnection,
    (mut before, mut after): (Examination, Examination),
    asked: &ExaminationChange,
) -> Result<AuditRecord, sqlx::Error> {
    let mut renamed = Vec::new();
    if let Some(given) = &asked.rooms {
        rooms::name_each(transaction, &mut before).await?;
        rooms::rename(transaction, after.id, given).await?;
        rooms::name_each(transaction, &mut after).await?;
        renamed = rooms::take_names(&mut before.settings.rooms, given);
    }
    Ok(audited(&before, &after, renamed))
}

/// `examination`, as `transaction` holds it, with its entity tag.
async fn tagged(
    transaction: &mut PgConnection,
    examination: Examination,
) -> Result<Tagged<ExaminationView>, sqlx::Error> {
    let tag = entity_tag(&examination);
    Ok(Tagged::new(tag, viewed(transaction, examination).await?))
}

/// A change to an examination, as a JSON merge patch.
#[derive(Debug, Clone, Default, ToSchema)]
#[schema(as = UpdateExamination)]
pub(crate) struct ExaminationChange {
    /// Its title, of 1 to 200 characters.
    #[schema(value_type = Option<String>, min_length = 1, max_length = 200, nullable = false)]
    pub(crate) title: Option<ExaminationTitle>,
    /// The test of the item bank it offers, of a draft. Another than the one
    /// it offers takes the cohort scores with it, unless the request states
    /// `cohort_scores`: the examination then states those of the template
    /// the test was made from, and none for a test made otherwise.
    #[schema(nullable = false)]
    pub(crate) test: Option<TestId>,
    /// The version of the test it offers, of a draft.
    #[schema(minimum = 1, nullable = false)]
    pub(crate) test_version: Option<i32>,
    /// From when an access code is accepted, an RFC 3339 time, of a draft
    /// or a published examination.
    #[schema(value_type = Option<String>, format = DateTime, nullable = false)]
    pub(crate) opens_at: Option<OffsetDateTime>,
    /// After when no attempt starts, an RFC 3339 time later than
    /// `opens_at`, of a draft or a published examination.
    #[schema(value_type = Option<String>, format = DateTime, nullable = false)]
    pub(crate) closes_at: Option<OffsetDateTime>,
    /// When the kernel completes every attempt still open, an RFC 3339 time
    /// no earlier than `closes_at`, or `null` for no end, of a draft or a
    /// published examination.
    #[schema(value_type = Option<String>, format = DateTime)]
    pub(crate) ends_at: Option<member::Change<OffsetDateTime>>,
    /// The attempts each entry may make, from 1 to 10, of a draft.
    #[schema(minimum = 1, maximum = 10, nullable = false)]
    pub(crate) attempt_limit: Option<i32>,
    /// How its responses to mark are marked, of a draft.
    #[schema(nullable = false)]
    pub(crate) marking: Option<SettingsChange>,
    /// What a candidate reads with their access code once their result is
    /// released, until the first release.
    #[schema(nullable = false)]
    pub(crate) candidates_read: Option<CandidatesRead>,
    /// Who admits its entries, of a draft.
    #[schema(nullable = false)]
    pub(crate) admitted_by: Option<Admission>,
    /// What its candidates check before Start, of a draft.
    #[schema(nullable = false)]
    pub(crate) device_check: Option<DeviceCheck>,
    /// Whether a candidate's end waits until every question is answered, of
    /// a draft.
    #[schema(nullable = false)]
    pub(crate) end_waits_for_answers: Option<bool>,
    /// The minutes, from 0 to 1,440, that the breaks of one attempt may take
    /// together, for the candidates whose PNP document grants them, or
    /// `null` for no limit; of a draft.
    #[schema(value_type = Option<i32>, minimum = 0, maximum = 1440)]
    pub(crate) break_minutes: Option<member::Change<i32>>,
    /// The minutes, from 5 to 120, after which its start code changes, or
    /// `null` for no start code; of a draft.
    #[schema(value_type = Option<i32>, minimum = 5, maximum = 120)]
    pub(crate) start_code_minutes: Option<member::Change<i32>>,
    /// When each test part of its test opens and closes, in the place of
    /// the schedule it had, or `null` for none, of a draft; of a published
    /// examination, a schedule in the place of its own, which its delivery
    /// takes, until an attempt of it starts.
    #[schema(value_type = Option<Vec<ScheduledPart>>, min_items = 1, max_items = 100)]
    pub(crate) part_schedule: Option<Vec<ScheduledPart>>,
    /// Its rooms, each once, in the place of those it named, until the
    /// close. One left out stays a room of it while an entry is in it.
    #[schema(nullable = false, max_items = 1000)]
    pub(crate) rooms: Option<Vec<UpdateRoom>>,
    /// The minutes before the end of a time limit at which a candidate is
    /// warned, of a draft.
    #[schema(nullable = false, minimum = 1, maximum = 60)]
    pub(crate) time_warning_minutes: Option<i32>,
    /// The supports it offers every candidate, as a PNP document, or
    /// `null` for none; of a draft or a published examination, for the
    /// attempts started after the change.
    #[schema(value_type = Option<String>, max_length = 8192)]
    pub(crate) offered_supports: Option<member::Change<OfferedSupports>>,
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
    pub(crate) results_released: Option<ResultsReleased>,
    /// When its candidates read the solutions, of a draft whose candidates
    /// read them; `at_completion` needs what `results_released` needs.
    /// Candidates who come to read the solutions read them `at_close` unless
    /// the request says otherwise, and those who come to read none have no
    /// time for them.
    #[schema(nullable = false)]
    pub(crate) solutions_shown: Option<SolutionsShown>,
    /// Whether its candidates may cancel the result of an attempt, of a
    /// draft; `true` needs `results:release`.
    #[schema(nullable = false)]
    pub(crate) candidates_may_cancel: Option<bool>,
    /// A merge patch of the values of context variables, as
    /// `context_values_schema` describes it.
    #[schema(schema_with = context_values_schema)]
    pub(crate) context_values: Option<Value>,
    /// The cohort scores it states, each of a test outcome of its own, in the
    /// place of those it stated, until the first release. Once an attempt of
    /// it has started, they leave out no `target` of those. The score from
    /// elsewhere that an entry holds of a `target` they add is removed.
    #[schema(nullable = false)]
    pub(crate) cohort_scores: Option<Vec<CohortScore>>,
    /// How it ranks its entries, or `null` for no rank, until the first
    /// release.
    #[schema(value_type = Option<UpdateRank>)]
    pub(crate) rank: Option<member::Change<UpdateRank>>,
    /// Whether its score board is on: turned on in a draft alone, and off in
    /// any state; either needs `results:release`.
    #[schema(nullable = false)]
    pub(crate) score_board: Option<bool>,
    /// Whether each final result it releases is issued as a score report;
    /// `true` needs `results:release`.
    #[schema(nullable = false)]
    pub(crate) score_reports: Option<bool>,
    /// Whether its candidates read the comments of their markers, in any
    /// state: one whose marker was told otherwise is never shown.
    #[schema(nullable = false)]
    pub(crate) marker_comments_shown: Option<bool>,
    /// Whether its attempts are taken in Safe Exam Browser, in a draft
    /// alone; `false` also removes its Browser Exam Keys.
    #[schema(nullable = false)]
    pub(crate) safe_exam_browser: Option<bool>,
    /// The Browser Exam Keys of the versions of Safe Exam Browser its
    /// candidates run, from 1 to 20, each 64 hexadecimal digits, in the place
    /// of those it listed, until the close, which its delivery takes at once.
    /// Those of a draft count as computed from its configuration downloaded
    /// last, which another test or device check may change.
    #[schema(nullable = false, max_items = 20)]
    pub(crate) browser_exam_keys: Option<Vec<String>>,
}

impl ExaminationChange {
    /// Whether the kernel makes the change of the published `examination`
    /// first: it gives another end or schedule or, of one taken in Safe Exam
    /// Browser, names its Browser Exam Keys.
    fn asks_kernel(&self, examination: &Examination) -> bool {
        let held = end(examination.settings.window.ends_at());
        self.ends_at.is_some_and(|given| given != held)
            || (self.browser_exam_keys.is_some() && examination.config_key.is_some())
            || self
                .part_schedule
                .as_ref()
                .is_some_and(|schedule| *schedule != examination.settings.part_schedule)
    }

    /// What the change, which makes `given` of `examination`, needs for the
    /// release of its results at completion.
    fn release_needs(
        &self,
        examination: &Examination,
        given: &ExaminationSettings,
    ) -> ReleaseNeeds {
        let asks = self.results_released.is_some()
            || self.solutions_shown == Some(SolutionsShown::AtCompletion);
        ReleaseNeeds::of_change(&examination.settings, given, asks)
    }

    /// The request `members` hold.
    fn read(MergePatch(mut members): MergePatch<ApiError>) -> Result<Self, ApiError> {
        let request = Self {
            title: members.optional("title", member::parsed),
            test: members.optional("test", member::identifier),
            test_version: members.optional("test_version", member::positive_integer),
            opens_at: members.optional("opens_at", member::rfc3339_time),
            closes_at: members.optional("closes_at", member::rfc3339_time),
            ends_at: members.optional("ends_at", member::removable(member::rfc3339_time)),
            attempt_limit: members.optional("attempt_limit", attempt_limit),
            marking: settings::read_change(&mut members),
            candidates_read: members.optional("candidates_read", member::enumerated),
            admitted_by: members.optional("admitted_by", member::enumerated),
            device_check: members.optional("device_check", member::enumerated),
            end_waits_for_answers: members.optional("end_waits_for_answers", member::boolean),
            break_minutes: members.optional("break_minutes", member::removable(break_minutes)),
            start_code_minutes: members
                .optional("start_code_minutes", member::removable(start_code_minutes)),
            part_schedule: part_schedule::read_change(&mut members),
            rooms: rooms::read_change(&mut members),
            time_warning_minutes: members.optional("time_warning_minutes", warning_minutes),
            offered_supports: members.optional(
                "offered_supports",
                member::removable(OfferedSupports::of_member),
            ),
            offered_needs: access_needs::offered(&mut members, "offered_needs"),
            results_released: members.optional("results_released", member::enumerated),
            solutions_shown: members.optional("solutions_shown", member::enumerated),
            candidates_may_cancel: members.optional("candidates_may_cancel", member::boolean),
            context_values: context::read_patch(&mut members),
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
pub(crate) enum ChangeError {
    /// Its times make no window.
    #[error("the times make no window")]
    Window(#[from] WindowError),
    /// Its marking settings do not go together.
    #[error("the marking settings do not go together")]
    Marking(#[from] SettingsError),
    /// Its values of context variables are none.
    #[error("the context is none an attempt starts with")]
    Context(#[from] ContextError),
    /// Its rank lacks a member, or holds one at fault.
    #[error("the rank is at fault")]
    Rank(#[source] RequestError),
    /// Its access needs make no document of offered supports.
    #[error("the needs make no document of offered supports")]
    Supports(#[from] OfferedSupportsError),
}

impl ExaminationSettings {
    /// The settings once `change` is made to them.
    ///
    /// # Errors
    ///
    /// Refuses times that do not make a window, marking settings that do not go
    /// together, values of context variables that are none, a rank at fault,
    /// and access needs that make no document of offered supports.
    fn changed_by(&self, change: &ExaminationChange) -> Result<Self, ChangeError> {
        let (mut given, change) = (self.clone(), change.clone());
        set(&mut given.title, change.title);
        set(&mut given.test, change.test);
        set(&mut given.test_version, change.test_version);
        given.window = Window::new(
            change.opens_at.unwrap_or(self.window.opens_at()),
            change.closes_at.unwrap_or(self.window.closes_at()),
            match change.ends_at {
                Some(ends_at) => ends_at.into_value(),
                None => self.window.ends_at(),
            },
        )?;
        set(&mut given.attempt_limit, change.attempt_limit);
        if let Some(change) = change.marking {
            given.marking = self.marking.changed_by(&change)?;
        }
        set(&mut given.candidates_read, change.candidates_read);
        set(&mut given.admission, change.admitted_by);
        set(&mut given.device_check, change.device_check);
        set(
            &mut given.end_waits_for_answers,
            change.end_waits_for_answers,
        );
        let break_minutes = change.break_minutes.map(member::Change::into_value);
        set(&mut given.break_minutes, break_minutes);
        let start_code_minutes = change.start_code_minutes.map(member::Change::into_value);
        set(&mut given.start_code_minutes, start_code_minutes);
        set(&mut given.part_schedule, change.part_schedule);
        let rooms = change
            .rooms
            .map(|rooms| rooms.into_iter().map(NamedRoom::from).collect());
        set(&mut given.rooms, rooms);
        set(&mut given.time_warning_minutes, change.time_warning_minutes);
        let offered_supports = change.offered_supports.map(member::Change::into_value);
        set(&mut given.offered_supports, offered_supports);
        if let Some(needs) = change.offered_needs {
            given.offered_supports =
                OfferedSupports::offering(given.offered_supports.as_ref(), needs)?;
        }
        set(&mut given.results_released, change.results_released);
        given.show_solutions(change.solutions_shown);
        set(
            &mut given.candidates_may_cancel,
            change.candidates_may_cancel,
        );
        if let Some(patch) = change.context_values {
            given.context_values = self.context_values.patched(&patch)?;
        }
        set(&mut given.cohort_scores, change.cohort_scores);
        if let Some(change) = change.rank {
            given.rank = rank::changed(self.rank.as_ref(), &change).map_err(ChangeError::Rank)?;
        }
        set(&mut given.score_board, change.score_board);
        set(&mut given.score_reports, change.score_reports);
        set(
            &mut given.marker_comments_shown,
            change.marker_comments_shown,
        );
        set(&mut given.safe_exam_browser, change.safe_exam_browser);
        if change.safe_exam_browser == Some(false) {
            given.browser_exam_keys.clear();
        }
        set(&mut given.browser_exam_keys, change.browser_exam_keys);
        Ok(given)
    }
}

/// Gives the examination `examination`, locked by `transaction`,
/// what `given` holds, its end being the one the kernel gave its delivery
/// for `request`, which is settled; returns the examination when that
/// changed it.
pub(crate) async fn record(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    given: &ExaminationSettings,
    request: KernelRequestId,
) -> Result<Option<Examination>, sqlx::Error> {
    super::update_end_changes(transaction, examination).await?;
    kernel_requests::delete(transaction, request).await?;
    super::update(transaction, examination, given).await
}

/// Settles each change of the end of an examination of `tenant` whose request
/// is no longer at work.
///
/// # Errors
///
/// As [`Tenant::each`].
pub async fn settle_each(tenant: &Tenant) -> Result<(), TenantError> {
    let requests = tenant
        .read(async |transaction| kernel_requests::list_due(transaction, &[Asked::End]).await)
        .await?;
    let named = |request: &KernelRequest| request.examination.to_string();
    tenant.each(Kind::Ends, requests, named, settle).await
}

/// Records, for the actor of `request`, the end, the schedule, and the Browser
/// Exam Keys that the delivery of its examination now has. When the window has
/// been changed meanwhile so that it cannot end then, the delivery is given
/// the examination's end again, as it is where the assessment platform asks
/// after an outage and the examination ends later: of the end that the kernel
/// moved and the one that the platform moved, the later stands. A closed
/// delivery takes no end, and may have cut candidates off at the one it had:
/// the examination takes that one, and admits nobody after it, unless it opens
/// later.
async fn settle(tenant: &Tenant, request: &KernelRequest) -> Result<(), TenantError> {
    let client = tenant.client().await?;
    loop {
        let mut transaction = tenant.begin().await?;
        let found = super::load(&mut transaction, request.examination).await?;
        transaction.commit().await?;
        let published = found.and_then(|found| found.delivery.clone().map(|own| (found, own)));
        let Some((read, delivery)) = published else {
            return drop_request(tenant, request).await;
        };
        let Some(delivered) = if_held(client.get_tagged_delivery(&delivery).await)? else {
            return drop_request(tenant, request).await;
        };
        let is_open = delivered.value.state == DeliveryState::Open;
        let mut change = ExaminationChange {
            ends_at: Some(end(delivered.value.ends_at)),
            part_schedule: Some(scheduled(&delivered.value)),
            browser_exam_keys: delivered
                .value
                .safe_exam_browser
                .map(|keys| keys.browser_exam_keys),
            ..ExaminationChange::default()
        };
        let window = &read.settings.window;
        if !is_open {
            change.closes_at = delivered
                .value
                .ends_at
                .map(|end| end.min(window.closes_at()));
        }
        let ends_at = window.ends_at();
        let is_later = request.actor == Actor::AssessmentPlatform
            && (ends_at.zip(delivered.value.ends_at)).is_some_and(|(own, given)| own > given);
        let is_refused = read.settings.changed_by(&change).is_err();
        if is_refused && !is_open {
            return drop_request(tenant, request).await;
        }
        if is_open && (is_later || is_refused) {
            let update = UpdateDelivery {
                ends_at: Some(ends_at),
                ..UpdateDelivery::default()
            };
            client
                .update_delivery(&delivery, &update, &delivered.tag)
                .await?;
            change.ends_at = None;
        }
        let mut transaction = tenant.begin().await?;
        let locked = super::lock(&mut transaction, request.examination).await?;
        let given = locked
            .filter(|locked| locked.end_changes == read.end_changes)
            .and_then(|locked| Some((locked.settings.changed_by(&change).ok()?, locked)));
        let Some((given, locked)) = given else {
            continue;
        };
        if let Some(changed) =
            record(&mut transaction, request.examination, &given, request.id).await?
        {
            let audited = (request.actor != Actor::AssessmentPlatform)
                .then(|| audited(&locked, &changed, Vec::new()).asked_at(request.asked_at));
            records::write(
                &mut transaction,
                tenant.organization,
                request.actor,
                audited.as_slice(),
                &[changed.event(EventType::ExaminationChanged)],
            )
            .await?;
        }
        transaction.commit().await?;
        return Ok(());
    }
}

/// Settles `request`, of which nothing is left to record.
async fn drop_request(tenant: &Tenant, request: &KernelRequest) -> Result<(), TenantError> {
    let mut transaction = tenant.begin().await?;
    kernel_requests::delete(&mut transaction, request.id).await?;
    transaction.commit().await?;
    Ok(())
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

/// The end `ends_at` states, as a change gives it.
fn end(ends_at: Option<OffsetDateTime>) -> member::Change<OffsetDateTime> {
    ends_at.map_or(member::Change::Removed, member::Change::To)
}

#[utoipa::path(
    patch,
    path = "/examinations/{examination}",
    operation_id = "update_examination",
    tag = "examinations",
    summary = "Change an examination",
    description = "Changes an examination: a draft, anything a request that creates one gives, and its Browser Exam \
                   Keys; and a published one, its window, its rooms, the context of its attempts, its offered \
                   supports, its Browser Exam Keys, and, until an attempt of it starts, the schedule of its test \
                   parts. In any state its title changes, whether its results are issued as score reports, whether \
                   its candidates read the comments of their markers, and its score board to off, and, until its \
                   first release, what its candidates read, its rank, and its cohort scores. A change of a \
                   published examination's `ends_at`, `part_schedule`, or `browser_exam_keys` changes its \
                   delivery's in the kernel. In an examination with rooms, an invigilator or a coordinator who is \
                   not an administrator changes it only with an assignment to the whole of it.",
    params(("examination" = ExaminationId, Path, description = "The examination"), IfMatch),
    request_body(content = ExaminationChange, content_type = "application/merge-patch+json"),
    responses(
        (status = 200, description = "The examination, changed", body = ExaminationView, headers(
            ("ETag" = String, description = "The entity tag of what a change of the examination changes"),
        )),
        (status = 403, description = "the staff session or the platform credential lacks `examinations:write`; or, to release results `at_completion` where an invigilator admits, or where candidates read the solutions and `content:read` is lacking too, or to set `candidates_may_cancel` or `score_reports` to true, or `score_board`, `results:release`; or, to state cohort scores, `content:read`: `missing_scope`; or no assignment of the staff member covers every room, in an examination with rooms: `not_assigned`"),
        (status = 409, description = "The change is none a published examination takes, as a schedule removed: `examination_published`; none a closed one takes, or of an end that has passed: `examination_closed`; of the schedule, or cohort scores without the target of one it states, after an attempt of it started: `attempt_started`; or of what candidates read, the rank, or the cohort scores, after the first release: `results_released`"),
        (status = 422, description = "A member is unknown or invalid, the times changed make no window, or one that does not hold the hours of a room, named as `/rooms/0/closes_at`, a room renamed is none of the examination, named as `/rooms/0/renamed_from`, or takes the name of another, named as `/rooms/0/name`, a Browser Exam Key of a draft was listed before another configuration was downloaded, named as `/browser_exam_keys/0`, the marking settings changed do not go together, a value of a context variable is none or one the test does not take, as after a change of the test, named as `/context_values/COHRT`, the schedule of test parts is not one of each part of the test in its order, a part it does not hold named as `/part_schedule/0/test_part`, the test given is being deleted from the item bank, named as `/test`, the item bank lacks the version of it that a setting is checked against, named as `/test_version`, or the kernel refuses the end, as one not in the future: `invalid_request`"),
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
                if given.test != locked.settings.test {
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
                let mut scores_removed = Vec::new();
                if given.cohort_scores != locked.settings.cohort_scores {
                    let targets =
                        targets_added(&locked.settings.cohort_scores, &given.cohort_scores);
                    scores_removed =
                        entries::remove_scores(transaction, examination, &targets).await?;
                    cohort_scoring::restart(transaction, examination).await?;
                }
                if given.title != locked.settings.title
                    || given.score_reports != locked.settings.score_reports
                {
                    score_reports::queue_examination(transaction, examination).await?;
                }
                if given.rank != locked.settings.rank {
                    ranks::update(transaction, examination).await?;
                }
                Ok(match updated {
                    Some(updated) => {
                        let change = (locked, updated.clone());
                        let record = audited_change(transaction, change, &asked).await?;
                        let mut records = vec![record];
                        let removed = scores_removed.iter();
                        records
                            .extend(removed.map(|entry| AuditRecord::new("outcome.remove", entry)));
                        let event = updated.event(EventType::ExaminationChanged);
                        let changed = Some(tagged(transaction, updated).await?);
                        Changed::of_each(changed, records, vec![event])
                    }
                    None => Changed::unchanged(Some(tagged(transaction, locked).await?)),
                })
            },
        )
        .await;
        match changed {
            Ok(Some(changed)) => return Ok(changed),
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

/// The test outcomes that `given` target and `held` did not. The score of one
/// comes from elsewhere no more, and what entries hold of it goes
/// (`specs/platform/cohort-scoring` "Target that entries hold a score of").
fn targets_added<'a>(held: &[CohortScore], given: &'a [CohortScore]) -> Vec<&'a str> {
    (given.iter())
        .map(|score| score.target.as_str())
        .filter(|target| held.iter().all(|held| held.target.as_str() != *target))
        .collect()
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
    Ok((test != read.settings.test).then(|| scores.to_vec()))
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
        .settings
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
        if change.part_schedule.is_some() && read.settings.part_schedule.is_empty() {
            return Ok(());
        }
        let recorded = ExaminationChange {
            ends_at: change.ends_at.map(|_| end(read.settings.window.ends_at())),
            part_schedule: change
                .part_schedule
                .as_ref()
                .map(|_| read.settings.part_schedule.clone()),
            browser_exam_keys: change
                .browser_exam_keys
                .as_ref()
                .map(|_| read.settings.browser_exam_keys.clone()),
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
    let schedule = change.part_schedule.iter().flatten();
    let update = UpdateDelivery {
        ends_at: change.ends_at.map(member::Change::into_value),
        part_schedule: unless_empty(schedule.map(ScheduledPart::delivered)),
        safe_exam_browser: examination
            .config_key
            .as_ref()
            .and(change.browser_exam_keys.clone())
            .map(|keys| UpdateSafeExamBrowser {
                browser_exam_keys: Some(keys),
                ..UpdateSafeExamBrowser::default()
            }),
        ..UpdateDelivery::default()
    };
    client
        .update_delivery(delivery, &update, ANY_TAG)
        .await
        .map(drop)
}

/// Checks what `change` gives `examination`, of `organization`, against the
/// test it gives it, where it changes either: its cohort scores, its rank, its
/// context values (`specs/platform/attempt-settings` "Context the kernel
/// refuses"), and its schedule of test parts ("Schedule of test parts").
/// `states_scores` tells whether staff stated its cohort scores, and not the
/// template of its test.
async fn check_with_test(
    state: &ApiState,
    organization: OrganizationId,
    (examination, change): (ExaminationId, &ExaminationChange),
    states_scores: bool,
) -> Result<(), ApiError> {
    let test_changed = change.test.is_some() || change.test_version.is_some();
    // What is taken away leaves the rest as it was checked.
    let gives_value = change
        .context_values
        .as_ref()
        .and_then(Value::as_object)
        .is_some_and(|values| values.values().any(|value| !value.is_null()));
    let gives_schedule =
        (change.part_schedule.as_ref()).is_some_and(|schedule| !schedule.is_empty());
    let gives_rank = matches!(change.rank, Some(member::Change::To(_)));
    if !(test_changed || gives_value || gives_schedule || gives_rank || states_scores) {
        return Ok(());
    }
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let read = found(&mut transaction, examination).await?;
    transaction.commit().await?;
    let given = match read.settings.changed_by(change) {
        Ok(given) if given.faults(fault_members(change), read.state).is_empty() => given,
        // `permitted` refuses it, naming each fault.
        _ => return Ok(()),
    };
    // The publication checks that a test outcome scored outside the kernel
    // has a score.
    if states_scores || test_changed && !given.cohort_scores.is_empty() {
        cohort_settings::check(state, organization, &given, states_scores).await?;
    }
    // The publication checks the questions of a draft.
    if states_scores && let Some(delivery) = &read.delivery {
        let client = kernel::client(state, organization).await?;
        let delivery = client.get_delivery(delivery).await;
        let replaced = delivery
            .map_err(|error| kernel::failure(&error))?
            .replacements;
        let (test, version) = scored_by(&read);
        let unfit = list_unfit(&client, &given.cohort_scores, (&test, version), &replaced).await;
        let unfit = unfit.map_err(|error| kernel::failure(&error))?;
        if !unfit.is_empty() {
            let faults = cohort_settings::faults(unfit).collect();
            return Err(RequestError::Invalid(faults).into());
        }
    }
    held::check(state, organization, &given).await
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
            .filter(|schedule| *schedule != read.settings.part_schedule),
        browser_exam_keys: change.browser_exam_keys.clone(),
        ..ExaminationChange::default()
    };
    let Err(error) = update_delivery(&client, delivery, &read, &given).await else {
        return Ok(Some(ChangedDelivery {
            request,
            end_changes: read.end_changes,
        }));
    };
    // What the kernel changed before is given back.
    if earlier.is_none() && error.is_not_carried_out() {
        let mut transaction = organization_transaction(pool, organization).await?;
        kernel_requests::delete(&mut transaction, request).await?;
        transaction.commit().await?;
    }
    if let Some(problem) = error.problem() {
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

impl Examination {
    /// The faults of the Browser Exam Keys `given` to a draft that it lists
    /// already, where staff have downloaded another configuration since they
    /// listed them: a browser computes another key from that one
    /// (`specs/platform/safe-exam-browser` "Configuration of the keys").
    fn keys_of_another_configuration(&self, given: &[String]) -> Vec<InvalidField> {
        let held = &self.settings.browser_exam_keys;
        if self.state != ExaminationState::Draft
            || self.keys_config_key == self.downloaded_config_key
            || given == held
        {
            return Vec::new();
        }
        given
            .iter()
            .enumerate()
            .filter(|(_, key)| held.contains(key))
            .map(|(index, _)| {
                InvalidField::new(
                    format!("/browser_exam_keys/{index}"),
                    "was computed from an earlier configuration of the examination than the one \
                     downloaded last",
                )
            })
            .collect()
    }
}

/// Whether `given`, what `change` makes of `held`, keeps what a published
/// examination does: every setting but those named here.
fn keeps_what_is_published(
    held: &ExaminationSettings,
    change: &ExaminationChange,
    given: &ExaminationSettings,
) -> bool {
    let changed = given.clone();
    // A time for solutions that follows from a change of what candidates
    // read changes with it.
    let solutions_shown = match change.solutions_shown {
        Some(_) => held.solutions_shown,
        None => given.solutions_shown,
    };
    *given
        == ExaminationSettings {
            title: changed.title,
            window: changed.window,
            candidates_read: changed.candidates_read,
            part_schedule: changed.part_schedule,
            rooms: changed.rooms,
            offered_supports: changed.offered_supports,
            solutions_shown,
            context_values: changed.context_values,
            cohort_scores: changed.cohort_scores,
            rank: changed.rank,
            score_board: changed.score_board,
            score_reports: changed.score_reports,
            marker_comments_shown: changed.marker_comments_shown,
            browser_exam_keys: changed.browser_exam_keys,
            ..held.clone()
        }
}

/// The members that name the faults of what `change` makes: those it sets, or
/// else the ones they do not go with.
fn fault_members(change: &ExaminationChange) -> FaultMembers {
    let own = FaultMembers::OF_CREATION;
    FaultMembers {
        solutions: if change.solutions_shown.is_some() {
            own.solutions
        } else {
            "results_released"
        },
        reports: if change.score_reports.is_some() {
            own.reports
        } else {
            "candidates_read"
        },
        comments: if change.marker_comments_shown.is_some() {
            own.comments
        } else {
            "candidates_read"
        },
    }
}

/// What a request gives `examination` once `change` is made to it, when its
/// state lets a request make the change, as the description of [`update`]
/// says. One whose close is asked for takes what a closed one does.
async fn permitted(
    transaction: &mut PgConnection,
    examination: &Examination,
    change: &ExaminationChange,
) -> Result<ExaminationSettings, ApiError> {
    let held = &examination.settings;
    let given = held.changed_by(change).map_err(|error| {
        RequestError::Invalid(match error {
            ChangeError::Window(error) => {
                vec![InvalidField::new(
                    json_pointer(&[error.member()]),
                    error.to_string(),
                )]
            }
            ChangeError::Marking(error) => settings::refused(&error),
            ChangeError::Context(error) => vec![error.field()],
            ChangeError::Rank(refused) => return refused,
            ChangeError::Supports(error) => vec![InvalidField::new(
                json_pointer(&["offered_needs"]),
                error.of_needs(),
            )],
        })
    })?;
    let mut faults = given.faults(fault_members(change), examination.state);
    faults.extend(examination.keys_of_another_configuration(&given.browser_exam_keys));
    if !faults.is_empty() {
        return Err(RequestError::Invalid(faults).into());
    }
    if let Some(given) = &change.rooms {
        rooms::check_renamed(transaction, examination, given).await?;
    }
    let published_kept = keeps_what_is_published(held, change, &given);
    let closing = kernel_requests::load_any(transaction, examination.id, Asked::Close).await?;
    // Every candidate is told of a board before Start
    // (`specs/platform/score-board` "Score board turned on before the
    // publication").
    let board_turned_on = given.score_board && !held.score_board;
    match examination.state {
        ExaminationState::Draft => {}
        ExaminationState::Published if !closing => {
            // A delivery keeps a schedule it was given.
            let schedule_removed = given.part_schedule.is_empty() && !held.part_schedule.is_empty();
            if !published_kept || schedule_removed || board_turned_on {
                return Err(ApiError::new(
                    Code::ExaminationPublished,
                    format!(
                        "the examination {} is published, so its test version, its attempt \
                         limit, its marking settings, its admission, its start code, its device \
                         check, whether its end waits for every answer, its breaks, its warning \
                         minutes, when its results and solutions are released, whether its \
                         candidates may cancel one, and whether it is taken in Safe Exam Browser do \
                         not change, its schedule of test parts is not removed, and its score board \
                         is not turned on",
                        examination.id
                    ),
                ));
            }
        }
        ExaminationState::Published | ExaminationState::Closed => {
            let same_context = given.context_values == held.context_values
                && given.offered_supports == held.offered_supports
                && given.part_schedule == held.part_schedule;
            if !published_kept
                || board_turned_on
                || given.window != held.window
                || given.rooms != held.rooms
                || !same_context
                || given.browser_exam_keys != held.browser_exam_keys
            {
                return Err(closed(examination.id));
            }
        }
    }
    // In any state: results released at completion are released while the
    // examination is published.
    let read_differently = given.candidates_read != held.candidates_read
        || given.cohort_scores != held.cohort_scores
        || given.rank != held.rank;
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
    refuse_taken_out(transaction, examination, &given.cohort_scores).await?;
    Ok(given)
}

/// Refuses `given` where they leave out the target of a cohort score that
/// `examination` states and an attempt of it has started: a result may hold
/// that score, and would await no other.
async fn refuse_taken_out(
    transaction: &mut PgConnection,
    examination: &Examination,
    given: &[CohortScore],
) -> Result<(), ApiError> {
    let taken_out = examination
        .settings
        .cohort_scores
        .iter()
        .find(|held| given.iter().all(|given| given.target != held.target));
    if let Some(score) = taken_out
        && entries::load_any_started(transaction, examination.id).await?
    {
        return Err(ApiError::new(
            Code::AttemptStarted,
            format!(
                "an attempt of the examination {} has started, so the cohort score of {} is not \
                 taken out",
                examination.id, score.target
            ),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::collections::BTreeSet;

    use utoipa::PartialSchema;
    use utoipa::openapi::{RefOr, Schema};

    #[test]
    fn a_change_names_alone_only_what_is_a_text_or_a_list() {
        let RefOr::T(Schema::Object(change)) = ExaminationChange::schema() else {
            panic!("a change is an object");
        };
        let members: BTreeSet<&str> = change.properties.keys().map(String::as_str).collect();
        let told: BTreeSet<&str> = (TOLD.iter())
            .filter_map(|name| name.split('/').next())
            .collect();

        assert_eq!(told.difference(&members).next(), None);
        assert_eq!(
            members.difference(&told).copied().collect::<Vec<_>>(),
            [
                "browser_exam_keys",
                "cohort_scores",
                "context_values",
                "offered_needs",
                "offered_supports",
                "title",
            ]
        );
    }
}
