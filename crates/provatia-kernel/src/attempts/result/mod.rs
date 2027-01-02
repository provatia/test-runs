//! The result of a completed attempt: created when the attempt completes, in the
//! same transaction, and revised by each request that supplies scores, and by
//! each rescoring and each answer to a last report that changes it.

use std::collections::BTreeMap;

use provatia_api::{EntityTag, QtiValue, Tagged};
use provatia_qti::Identifier;
use provatia_qti_runtime::StoppedProcessing;
use serde::Serialize;
use serde_json::Value;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

/// What scoring gave of each item of a result, by its key, as of its revision
/// `v`: what the last revision up to it that names the item holds, as
/// `jsonb_object_agg` keeps the last value of a key.
macro_rules! items_as_of_revision {
    () => {
        "(SELECT coalesce(jsonb_object_agg(item.key, item.value ORDER BY earlier.revision), '{}')
          FROM result_revisions earlier CROSS JOIN jsonb_each(earlier.items) item
          WHERE earlier.tenant_id = v.tenant_id AND earlier.result_id = v.result_id
            AND earlier.revision <= v.revision)"
    };
}

/// A query selecting results of attempts a request retrieves, each with
/// one of its revisions, as [`ResultRow`] reads them, with their items where
/// the condition `$with_items` holds, completed by the conditions and order
/// given. It precedes the modules that use it, as a macro must.
macro_rules! select_results {
    ($with_items:literal, $rest:literal) => {
        concat!(
            "SELECT r.result_id AS id, r.attempt_id AS attempt, r.delivery_id AS delivery, r.candidate,
                    r.preview, a.pnp_document, v.status, v.revision, v.reason,
                    v.created_at AS revised_at, v.content, r.completed_at,
                    CASE WHEN ", $with_items, " THEN (
                        SELECT first.presented FROM result_revisions first
                        WHERE first.tenant_id = v.tenant_id AND first.result_id = v.result_id
                          AND first.revision = 1
                    ) END AS presented,
                    CASE WHEN ", $with_items, " THEN ", $crate::attempts::result::items_as_of_revision!(), " END AS items
             FROM results r JOIN result_revisions v USING (tenant_id, result_id)
                 JOIN retrievable_attempts a USING (tenant_id, attempt_id) ",
            $rest
        )
    };
}

pub(super) use {items_as_of_revision, select_results};

mod stored;

use stored::{Current, Recorded, StoredChange, StoredItem, presented_items, recorded_of};
pub(super) use stored::{ResultRow, StoredRescoring, StoredScore, StoredVersion};

use super::reevaluation::{self, LeftOut};
use super::session::AttemptSession;
use crate::api::problem::ApiError;
use crate::database::Transaction;
use crate::deliveries::ItemVersion;
use crate::events::{self, EventActor, EventType, NewEvent, Resource};
use crate::id::{AttemptId, DeliveryId, ItemId, ResultId, TenantId};

provatia_api::named_values! {
    /// Whether a result awaits anything: a score from outside the kernel, which
    /// a client gives or a CAT engine answers to a last report, a version whose
    /// processing ends, or the annulment of an item whose answer the kernel
    /// could not read.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(super) enum ResultStatus(
        "a status of a result",
        "Whether a result awaits anything: a score from outside the kernel, which a client gives or a CAT engine answers to a last report, a version whose processing ends, or the annulment of an item whose answer the kernel could not read."
    ) {
        /// An item, or the test, awaits the score of an outcome it declares
        /// externally scored, or its processing stopped, or an outcome of the
        /// test rests on an answer that the kernel could not read.
        PendingExternalScoring = "pending_external_scoring",
        /// Every outcome has its value.
        Final = "final",
    }
}

/// What a result records of one item presented.
#[derive(Debug, Serialize, ToSchema)]
struct ItemResult {
    /// The item's key, as the candidate API names it: the identifier of its
    /// item reference, followed, in a section that selects with
    /// replacement, by the number of its instance in brackets, as `I1[2]`.
    key: String,
    item: ItemId,
    /// The number of the item version the attempt was delivered, whose
    /// markup the candidate was shown.
    #[schema(minimum = 1)]
    delivered_version: i32,
    /// The number of the item version whose processing gave the outcomes:
    /// the version delivered, or the replacement of a rescoring of the
    /// delivery recorded after the attempt started.
    #[schema(minimum = 1)]
    scored_version: i32,
    /// The last rescoring of the item, where it left the item out; absent
    /// otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    left_out: Option<LeftOut>,
    /// The processing of the item that stopped, so that `outcomes` is no
    /// score of the responses: it would have taken more work than one run
    /// may, or the kernel could not read what it had stored of the item as it
    /// completed the attempt; absent when every run ended. A rescoring with a
    /// version of the item whose processing ends, or its annulment, scores it.
    /// An item that could not be read has no response here: its annulment
    /// scores it, or its external scores where no response counts, and a
    /// rescoring leaves it out.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    stopped_processing: Option<ItemProcessing>,
    /// The item's outcome variables, by identifier, each in the JSON
    /// binding of QTI values.
    #[schema(value_type = BTreeMap<String, QtiValue>)]
    outcomes: BTreeMap<Identifier, Value>,
    /// The item's outcomes declared externally scored that await their
    /// score, in the order declared.
    #[schema(value_type = Vec<String>)]
    awaiting_scores: Vec<Identifier>,
    /// The item's outcomes whose value rests on a score still awaited, in the
    /// order declared: those of `awaiting_scores`, and each that a rule of the
    /// item sets from one, or sets where one decides whether it does. Where
    /// processing stopped, each that it sets is among them.
    #[schema(value_type = Vec<String>)]
    unsettled_outcomes: Vec<Identifier>,
    /// The candidate's responses, by response identifier, each in the JSON
    /// binding of QTI values; a file also carries the `id` of the candidate
    /// file, which `GET /v1/files/{file}` downloads.
    #[schema(value_type = BTreeMap<String, QtiValue>)]
    responses: BTreeMap<Identifier, Value>,
    /// The values the item's template processing drew for the attempt, by
    /// template variable, each in the JSON binding of QTI values. A rescoring
    /// changes none that the candidate was shown.
    #[schema(value_type = BTreeMap<String, QtiValue>)]
    template_values: BTreeMap<Identifier, Value>,
    /// The comment the candidate attached to the item, or null for none.
    comment: Option<String>,
    /// The number of attempts the candidate made at the item, QTI's
    /// `numAttempts`.
    #[schema(minimum = 0)]
    num_attempts: i64,
    /// The time the candidate spent on the item, in seconds.
    #[schema(minimum = 0)]
    duration: f64,
}

provatia_api::named_values! {
    /// A processing of an item.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum ItemProcessing("a processing of an item", "A processing of an item.") {
        /// Template processing: the candidate was given the item with its
        /// template variables at their defaults, and `outcomes` holds what
        /// response processing gave that item.
        Template = "template",
        /// Response processing: `outcomes` holds the values they started with.
        Response = "response",
    }
}

impl From<StoppedProcessing> for ItemProcessing {
    fn from(stopped: StoppedProcessing) -> Self {
        match stopped {
            StoppedProcessing::Template => Self::Template,
            StoppedProcessing::Response => Self::Response,
        }
    }
}

provatia_api::named_values! {
    /// Why a revision of a result was made.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum RevisionReason("a reason of a revision", "Why a revision of a result was made.") {
        /// The attempt completed, which created the result.
        Completion = "completion",
        /// A client supplied the scores of outcomes awaiting theirs.
        ExternalScore = "external_score",
        /// A client supplied scores, one of them in the place of one supplied
        /// before.
        ExternalScoreCorrected = "external_score_corrected",
        /// A rescoring of the delivery scored it with another version of an
        /// item or of the test, annulled an item of it, or left one out.
        Rescored = "rescored",
        /// The CAT engine of an adaptive section that the attempt left in the
        /// middle of a stage answered its last report.
        LastReport = "last_report",
    }
}

/// What a revision after the first changed: scores, or the item versions of
/// a rescoring, as `kind` names it.
#[derive(Debug, Serialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum RevisionChange {
    /// Scores supplied in one request.
    ExternalScore {
        /// Who gave them, as the client named them.
        scorer: String,
        /// Why, as the client explained it.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[schema(required = false, nullable = false)]
        explanation: Option<String>,
        /// The scores, in the order supplied.
        scores: Vec<OutcomeScore>,
    },
    /// The versions that rescorings put in place, of items and of the test.
    /// An annulment puts none in place: `annulled_items` says it.
    Rescoring {
        /// Each rescoring that put a version in place, in the order accepted.
        rescorings: Vec<RescoringTakenIn>,
    },
    /// The outcomes that the CAT engine of an adaptive section answered to the
    /// last report of it.
    LastReport {
        /// The QTI identifier of the section.
        #[schema(value_type = String)]
        section: Identifier,
    },
}

/// A rescoring that a revision of a result took in, with the versions that it
/// put in place: none of an item that the candidate was not given or that it
/// left out, nor one taken back by another before the revision.
#[derive(Debug, Serialize, ToSchema)]
struct RescoringTakenIn {
    /// Its place among those that the delivery accepted, counted from 1.
    #[schema(minimum = 1)]
    number: i32,
    /// Each item whose version it put in place, and that version.
    replacements: Vec<ItemVersion>,
    /// The version of the test that it put in place; absent where it put none.
    /// The next in the list may have put another in its place.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1)]
    test_version: Option<i32>,
}

/// An item annulled in a result.
#[derive(Debug, Serialize, ToSchema)]
struct ItemInAnnulment {
    /// The item.
    item: ItemId,
    /// The rescoring that annulled it, by its place among those that the
    /// delivery accepted, counted from 1.
    #[schema(minimum = 1)]
    rescoring: i32,
}

/// The score of one outcome.
#[derive(Debug, Serialize, ToSchema)]
struct OutcomeScore {
    /// The key of the item scored; absent for an outcome of the test.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    key: Option<String>,
    /// The outcome scored.
    #[schema(value_type = String)]
    outcome: Identifier,
    /// The score, in the JSON binding of QTI values.
    #[schema(value_type = QtiValue)]
    value: Value,
}

/// The result of an attempt, as of one of its revisions.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct AttemptResult {
    pub(super) id: ResultId,
    attempt: AttemptId,
    delivery: DeliveryId,
    /// The candidate's identifier.
    candidate: String,
    /// Whether its attempt is a preview.
    preview: bool,
    /// The PNP document of its attempt, as the client sent it; absent without
    /// one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pnp_document: Option<String>,
    /// Whether it awaited anything as of the revision.
    status: ResultStatus,
    /// The number of the revision, counted from 1.
    #[schema(minimum = 1)]
    revision: i32,
    /// The entity tag of the revision, as the `ETag` of the result: scores
    /// are supplied on it with `If-Match`.
    #[schema(value_type = String)]
    etag: EntityTag,
    /// Why the revision was made.
    reason: RevisionReason,
    /// What the revision changed, null for the first.
    change: Option<RevisionChange>,
    /// When the kernel recorded the revision, as the `occurred_at` of its event
    /// says.
    #[serde(with = "time::serde::rfc3339")]
    revised_at: OffsetDateTime,
    /// The number of the test version whose scoring gave `test_outcomes`: the
    /// version delivered, or the one a rescoring put in its place.
    #[schema(minimum = 1)]
    scored_test_version: i32,
    /// The test's outcome variables, by identifier, each in the JSON binding
    /// of QTI values.
    #[schema(value_type = BTreeMap<String, QtiValue>)]
    test_outcomes: BTreeMap<Identifier, Value>,
    /// The test's outcomes declared externally scored that await their
    /// score, in the order declared.
    #[schema(value_type = Vec<String>)]
    awaiting_scores: Vec<Identifier>,
    /// The test's outcomes whose value rests on a score still awaited, of an
    /// item or of the test, in the order declared: those of
    /// `awaiting_scores`, and each that a rule of outcome processing reads
    /// from such a score, or sets where one decides whether it does. Until a
    /// score is given, its outcome holds the value it starts with, 0 unless
    /// declared otherwise, so a total that counts it is no result yet. An
    /// item whose processing stopped awaits its scores, and where outcome
    /// processing stopped, every outcome does. One that reads an answer that
    /// the kernel could not read, or what only a CAT engine may have given
    /// its item, is among them until the item is annulled or, where its
    /// processing counts no response, each of its external scores is given.
    #[schema(value_type = Vec<String>)]
    unsettled_outcomes: Vec<Identifier>,
    /// The test's outcomes that hold what a CAT engine set, or a scorer gave
    /// in its place, by outcomes of an item that a rescoring has changed
    /// since, in the order declared. No rescoring changes them: each stays
    /// until its score is given, the same value included.
    #[schema(value_type = Vec<String>)]
    outdated_outcomes: Vec<Identifier>,
    /// Whether the test's outcome processing stopped, so that `test_outcomes`
    /// holds the values they started with, and `items` the scores of the
    /// items: it would have taken more work than one run may, or the kernel
    /// could not read what it had stored of the test as it completed the
    /// attempt. A rescoring with a version of the test that does less scores
    /// the test.
    outcome_processing_stopped: bool,
    /// The items presented, in the order the test presents them. Only a list
    /// asked for without items leaves them out.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    items: Option<Vec<ItemResult>>,
    /// The outcome variables of each item the attempt was given and its
    /// candidate never opened, by the item's key, each in the JSON binding of
    /// QTI values, as its processing leaves them without a response. An item
    /// that a pre-condition or a branch rule passed over is in neither, nor
    /// is one without a question that was never opened. They are left out
    /// where `items` is.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, value_type = Option<BTreeMap<String, BTreeMap<String, QtiValue>>>)]
    unopened_items: Option<BTreeMap<String, BTreeMap<Identifier, Value>>>,
    /// The QTI identifiers of the adaptive sections a CAT engine failure
    /// cut short, in the order cut: the engine failed for the whole retry
    /// period, and the section ended with the items it had presented.
    #[schema(value_type = Vec<String>)]
    sections_cut_short: Vec<Identifier>,
    /// The items annulled as of the revision that the candidate was given, in
    /// order of item: they have the points of each, whatever they answered,
    /// and of one they never opened, which `items` leaves out, too.
    annulled_items: Vec<ItemInAnnulment>,
    /// When the attempt completed: at the request that ended it, or, where
    /// its time or the end of its delivery did, at that moment, however late
    /// the kernel came to it.
    #[serde(with = "time::serde::rfc3339")]
    completed_at: OffsetDateTime,
}

impl AttemptResult {
    /// The result with the entity tag of its revision.
    pub(super) fn tagged(self) -> Tagged<Self> {
        Tagged::new(self.etag.clone(), self)
    }
}

/// What changed the session of a completed attempt, which [`revise`] records
/// in a revision of its result.
pub(super) enum RevisedBy {
    /// A client supplied the scores `scores`, which `scorer` gave, one of
    /// them in the place of a score supplied before when `corrected` holds.
    ExternalScore {
        scorer: String,
        explanation: Option<String>,
        scores: Vec<StoredScore>,
        corrected: bool,
    },
    /// The item sessions and the test were re-evaluated against the versions
    /// that `rescorings` put in place.
    Rescoring { rescorings: Vec<StoredRescoring> },
    /// The CAT engine of the adaptive section `section` answered its last
    /// report, whose outcomes the test and its items took.
    LastReport { section: Identifier },
}

impl RevisedBy {
    /// Why the revision recording the change is made.
    fn reason(&self) -> RevisionReason {
        match self {
            RevisedBy::ExternalScore {
                corrected: false, ..
            } => RevisionReason::ExternalScore,
            RevisedBy::ExternalScore {
                corrected: true, ..
            } => RevisionReason::ExternalScoreCorrected,
            RevisedBy::Rescoring { .. } => RevisionReason::Rescored,
            RevisedBy::LastReport { .. } => RevisionReason::LastReport,
        }
    }

    /// The change as a revision stores it.
    fn stored(self) -> StoredChange {
        match self {
            RevisedBy::ExternalScore {
                scorer,
                explanation,
                scores,
                corrected: _,
            } => StoredChange::ExternalScore {
                scorer,
                explanation,
                scores,
            },
            RevisedBy::Rescoring { rescorings } => StoredChange::Rescoring { rescorings },
            RevisedBy::LastReport { section } => StoredChange::LastReport { section },
        }
    }
}

/// Stores the result of `attempt`, just completed by `actor`, recording
/// the items at the plan indexes `presented` marks, and returns the events
/// that record it: `result.created` and, for a final result,
/// `result.finalized`.
pub(super) async fn insert(
    transaction: &mut Transaction,
    attempt: &AttemptSession,
    actor: EventActor,
    presented: &[bool],
) -> Result<Vec<NewEvent>, ApiError> {
    let tenant = attempt.record.tenant;
    let annulled = reevaluation::annulments(transaction, attempt).await?;
    let recorded = recorded_of(attempt, presented, annulled)?;
    let status = recorded.status;
    let id = ResultId::generate();
    sqlx::query(
        "INSERT INTO results (tenant_id, result_id, attempt_id, delivery_id, candidate, preview, status, revision,
                              completed_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, 1, $8)",
    )
    .bind(tenant.uuid())
    .bind(id.uuid())
    .bind(attempt.record.id.uuid())
    .bind(attempt.record.delivery.uuid())
    .bind(&attempt.record.candidate)
    .bind(attempt.record.preview)
    .bind(status)
    .bind(attempt.record.now)
    .execute(&mut **transaction)
    .await?;
    insert_revision(
        transaction,
        tenant,
        id,
        1,
        RevisionReason::Completion,
        &recorded,
        Some(&presented_items(attempt, presented)?),
    )
    .await?;
    let state =
        serde_json::json!({ "attempt": attempt.record.id, "status": status, "revision": 1 });
    let mut recorded = vec![NewEvent {
        kind: EventType::ResultCreated,
        actor,
        resource: Resource::Result(id),
        state: state.clone(),
        preview: attempt.record.preview,
    }];
    if status == ResultStatus::Final {
        recorded.push(NewEvent {
            kind: EventType::ResultFinalized,
            actor,
            resource: Resource::Result(id),
            state,
            preview: attempt.record.preview,
        });
    }
    Ok(recorded)
}

/// Deletes the results of `attempts`, with every revision of them.
pub(super) async fn delete(
    transaction: &mut Transaction,
    attempts: &[AttemptId],
) -> Result<(), sqlx::Error> {
    let attempts: Vec<Uuid> = attempts.iter().map(|attempt| attempt.uuid()).collect();
    sqlx::query(
        "DELETE FROM result_revisions
         WHERE result_id IN (SELECT result_id FROM results WHERE attempt_id = ANY ($1))",
    )
    .bind(&attempts)
    .execute(&mut **transaction)
    .await?;
    sqlx::query("DELETE FROM results WHERE attempt_id = ANY ($1)")
        .bind(&attempts)
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

/// Writes a revision of the result of `attempt`, completed, whose session
/// `change` has just altered, as `actor`, recording the items at the plan
/// indexes `presented` marks that it changed; and records `result.finalized`
/// when the revision makes the result final, and `result.revised` otherwise. A
/// change that leaves the outcomes, and what the result says of them, as they
/// were, as a rescoring with an item the candidate was never given, writes
/// nothing, but for scores a client supplied.
pub(super) async fn revise(
    transaction: &mut Transaction,
    attempt: &AttemptSession,
    presented: &[bool],
    change: RevisedBy,
    actor: EventActor,
) -> Result<(), ApiError> {
    // The attempt's record is locked, so no other change writes its result.
    let current: Option<Current> = sqlx::query_as(concat!(
        "SELECT r.result_id, r.revision, r.status, v.content, ",
        items_as_of_revision!(),
        " AS items
         FROM results r JOIN result_revisions v USING (tenant_id, result_id)
         WHERE r.attempt_id = $1 AND v.revision = r.revision",
    ))
    .bind(attempt.record.id.uuid())
    .fetch_optional(&mut **transaction)
    .await?;
    let current = current
        .ok_or_else(|| ApiError::unusable_stored("result", "a completed attempt has no result"))?;
    let was_final = current.recorded.status == ResultStatus::Final;
    let annulled = reevaluation::annulments(transaction, attempt).await?;
    let mut recorded = recorded_of(attempt, presented, annulled)?;
    let is_changed = recorded.keep_changes_from(current.recorded);
    if !matches!(change, RevisedBy::ExternalScore { .. }) && !is_changed {
        return Ok(());
    }
    let reason = change.reason();
    recorded.content.change = Some(change.stored());
    let status = recorded.status;
    let revision = current.revision + 1;
    let id = ResultId::from(current.result_id);
    insert_revision(
        transaction,
        attempt.record.tenant,
        id,
        revision,
        reason,
        &recorded,
        None,
    )
    .await?;
    sqlx::query("UPDATE results SET status = $2, revision = $3 WHERE result_id = $1")
        .bind(id.uuid())
        .bind(status)
        .bind(revision)
        .execute(&mut **transaction)
        .await?;
    let kind = if status == ResultStatus::Final && !was_final {
        EventType::ResultFinalized
    } else {
        EventType::ResultRevised
    };
    events::insert(
        transaction,
        attempt.record.tenant,
        NewEvent {
            kind,
            actor,
            resource: Resource::Result(id),
            state: serde_json::json!({ "attempt": attempt.record.id, "status": status, "revision": revision }),
            preview: attempt.record.preview,
        },
    )
    .await?;
    Ok(())
}

/// The problem of an attempt that has no result.
pub(super) fn not_found(attempt: AttemptId) -> ApiError {
    ApiError::not_found(format!(
        "the attempt {attempt} has no result: it is not completed, or does not exist"
    ))
}

/// The entity tag of the result of `attempt` as of `revision`, on which scores
/// are supplied: every change of a result is a revision.
fn entity_tag(attempt: AttemptId, revision: i32) -> EntityTag {
    EntityTag::of_value(&(attempt, revision))
}

/// The entity tag of the result of `attempt` as of its current revision.
pub(super) async fn load_entity_tag(
    transaction: &mut Transaction,
    attempt: AttemptId,
) -> Result<EntityTag, ApiError> {
    let revision: Option<i32> =
        sqlx::query_scalar("SELECT revision FROM results WHERE attempt_id = $1")
            .bind(attempt.uuid())
            .fetch_optional(&mut **transaction)
            .await?;
    revision
        .map(|revision| entity_tag(attempt, revision))
        .ok_or_else(|| not_found(attempt))
}

/// The result of `attempt` as of `revision`, or of its current revision
/// when `None`; `None` when the attempt has no result or the result no
/// such revision.
pub(super) async fn load(
    transaction: &mut Transaction,
    attempt: AttemptId,
    revision: Option<i32>,
) -> Result<Option<AttemptResult>, ApiError> {
    let row: Option<ResultRow> = sqlx::query_as(select_results!(
        "TRUE",
        "WHERE r.attempt_id = $1 AND v.revision = coalesce($2, r.revision)"
    ))
    .bind(attempt.uuid())
    .bind(revision)
    .fetch_optional(&mut **transaction)
    .await?;
    row.map(ResultRow::result).transpose()
}

/// Stores what `recorded` holds as the revision `revision` of the result
/// `id`, made for `reason`, the first with the items `presented`.
async fn insert_revision(
    transaction: &mut Transaction,
    tenant: TenantId,
    id: ResultId,
    revision: i32,
    reason: RevisionReason,
    recorded: &Recorded,
    presented: Option<&[StoredItem]>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO result_revisions (tenant_id, result_id, revision, reason, status, content, items, presented)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(tenant.uuid())
    .bind(id.uuid())
    .bind(revision)
    .bind(reason)
    .bind(recorded.status)
    .bind(sqlx::types::Json(&recorded.content))
    .bind(sqlx::types::Json(&recorded.items))
    .bind(presented.map(sqlx::types::Json))
    .execute(&mut **transaction)
    .await?;
    Ok(())
}
