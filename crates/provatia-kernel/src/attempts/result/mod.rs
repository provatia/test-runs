//! The result of a completed attempt: created when the attempt completes,
//! in the same transaction, and retrieved and listed by clients with
//! `results:read`.

/// A query selecting results of attempts a request retrieves, each with
/// one of its revisions, as [`ResultRow`] reads them, with `$items` as the
/// items, completed by the conditions and order given. It precedes the
/// modules that use it, as a macro must.
macro_rules! select_results {
    ($items:literal, $rest:literal) => {
        concat!(
            "SELECT r.result_id AS id, r.attempt_id AS attempt, r.delivery_id AS delivery, r.candidate,
                    r.preview, a.pnp_document, v.status, v.revision, v.reason,
                    v.created_at AS revised_at, v.content, r.created_at, ",
            $items,
            " AS items
             FROM results r JOIN result_revisions v USING (tenant_id, result_id)
                 JOIN retrievable_attempts a USING (tenant_id, attempt_id) ",
            $rest
        )
    };
}

pub(crate) mod answers;
pub(crate) mod listing;
pub(crate) mod scoring;
mod stored;
pub(crate) mod views;

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use provatia_api::member;
use provatia_qti::Identifier;
use provatia_qti_runtime::StoppedProcessing;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use self::stored::{
    Current, Recorded, ResultRow, StoredChange, StoredScore, StoredVersion, recorded_of,
};
use super::rescoring::LeftOut;
use super::session::{AttemptSession, begin_reading};

use crate::api::problem::{ApiCredentialProblems, ApiError, Problem};
use crate::content::cache::ContentCache;
use crate::database::Transaction;
use crate::deliveries::ItemVersion;
use crate::events::{self, EventActor, EventType, NewEvent, Resource};
use crate::id::{AttemptId, DeliveryId, ItemId, ResultId, TenantId};
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;
use provatia_api::QtiValue;

/// Whether a result awaits what only a client can give: a score from outside
/// the kernel, or a version of an item whose processing ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub(super) enum ResultStatus {
    /// An item or the test awaits the score of an outcome declared
    /// `external-scored`, or its processing stopped before its end.
    PendingExternalScoring,
    /// Every outcome has its value.
    Final,
}

impl member::Enumeration for ResultStatus {}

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
    /// The processing of the item that would have taken more work than one
    /// run may, and stopped, so that `outcomes` is no score of the
    /// responses; absent when every run ended.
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
    /// template variable, each in the JSON binding of QTI values.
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

/// A processing of an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
enum ItemProcessing {
    /// Template processing: the candidate was given the item with its
    /// template variables at their defaults.
    Template,
    /// Response processing.
    Response,
}

impl From<StoppedProcessing> for ItemProcessing {
    fn from(stopped: StoppedProcessing) -> Self {
        match stopped {
            StoppedProcessing::Template => Self::Template,
            StoppedProcessing::Response => Self::Response,
        }
    }
}

/// Why a revision of a result was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
enum RevisionReason {
    /// The attempt completed, which created the result.
    Completion,
    /// A client supplied the scores of outcomes awaiting theirs.
    ExternalScore,
    /// A client supplied scores, one of them in the place of one supplied
    /// before.
    ExternalScoreCorrected,
    /// A rescoring of the delivery changed the attempt's outcomes.
    Rescored,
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
    /// The item versions the item sessions were re-evaluated against, and the
    /// version of the test whose scoring the test was: neither, where a
    /// rescoring annulled an item, which `annulled_items` says.
    Rescoring {
        /// Each item and the version it was re-evaluated against.
        replacements: Vec<ItemVersion>,
        /// The version of the test; absent where its scoring stayed.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[schema(nullable = false, minimum = 1)]
        test_version: Option<i32>,
    },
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
    id: ResultId,
    attempt: AttemptId,
    delivery: DeliveryId,
    /// The candidate's identifier.
    candidate: String,
    /// Whether its attempt is a preview.
    preview: bool,
    /// The PNP document of the attempt the result is of.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pnp_document: Option<String>,
    /// Whether it awaited a score from outside the kernel as of the
    /// revision.
    status: ResultStatus,
    /// The number of the revision, counted from 1.
    #[schema(minimum = 1)]
    revision: i32,
    /// Why the revision was made.
    reason: RevisionReason,
    /// What the revision changed, null for the first.
    change: Option<RevisionChange>,
    /// When the revision was made.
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
    /// from such a score, or sets where one decides whether it does. An item
    /// whose processing stopped awaits its scores, and where outcome
    /// processing stopped, every outcome does.
    #[schema(value_type = Vec<String>)]
    unsettled_outcomes: Vec<Identifier>,
    /// Whether the test's outcome processing would have taken more work than
    /// one run may, and stopped, so that `test_outcomes` is not what the
    /// outcomes of the items give.
    outcome_processing_stopped: bool,
    /// The items presented, in the order the test presents them. Only a list
    /// asked for without items leaves them out.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    items: Option<Vec<ItemResult>>,
    /// The outcome variables of each item the attempt was given and its
    /// candidate never opened, by the item's key, each in the JSON binding of
    /// QTI values, as its processing leaves them without a response. An item
    /// that a pre-condition or a branch rule passed over is in neither, and
    /// they are left out where `items` is.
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
    annulled_items: Vec<ItemId>,
    /// When the attempt completed.
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

/// A change to the session of a completed attempt, which [`revise`]
/// records in a revision of its result.
pub(super) enum Change {
    /// A client supplied the scores `scores`, which `scorer` gave, one of
    /// them in the place of a score supplied before when `corrected` holds.
    ExternalScore {
        scorer: String,
        explanation: Option<String>,
        scores: Vec<StoredScore>,
        corrected: bool,
    },
    /// A rescoring re-evaluated the item sessions against `items`, each an
    /// item and the version replacing its earlier ones, and the test with the
    /// scoring of its version `test_version`; only a change of outcomes, or
    /// of what the result says of them, makes a revision.
    Rescoring {
        items: Vec<(ItemId, i32)>,
        test_version: Option<i32>,
    },
}

impl Change {
    /// Why the revision recording the change is made.
    fn reason(&self) -> RevisionReason {
        match self {
            Change::ExternalScore {
                corrected: false, ..
            } => RevisionReason::ExternalScore,
            Change::ExternalScore {
                corrected: true, ..
            } => RevisionReason::ExternalScoreCorrected,
            Change::Rescoring { .. } => RevisionReason::Rescored,
        }
    }

    /// The change as a revision stores it.
    fn stored(self) -> StoredChange {
        match self {
            Change::ExternalScore {
                scorer,
                explanation,
                scores,
                corrected: _,
            } => StoredChange::ExternalScore {
                scorer,
                explanation,
                scores,
            },
            Change::Rescoring {
                items,
                test_version,
            } => StoredChange::Rescoring {
                test_version,
                replacements: items
                    .into_iter()
                    .map(|(item, version)| StoredVersion {
                        item: item.uuid(),
                        version,
                    })
                    .collect(),
            },
        }
    }
}

#[utoipa::path(
    get,
    path = "/attempts/{attempt}/result",
    operation_id = "get_result",
    tag = "results",
    summary = "Retrieve an attempt's result",
    description = "The result of a completed attempt, as of its current revision: the test's outcomes and, for each \
                   item presented, its outcomes, the candidate's responses and comment, its template values, the \
                   number of attempts, and the duration; the outcomes of each item given and never opened; and the \
                   PNP document the attempt was started with.",
    params(("attempt" = AttemptId, Path, description = "The attempt")),
    responses(
        (status = 200, description = "The result", body = AttemptResult),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such attempt, an identifier of another type, or an attempt not completed: `not_found`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["results:read"])),
)]
pub(crate) async fn get(
    credential: Credential,
    State(cache): State<Arc<ContentCache>>,
    attempt: Result<Path<String>, PathRejection>,
) -> Result<Json<AttemptResult>, ApiError> {
    credential.require(Scope::ResultsRead)?;
    let id: AttemptId = provatia_api::from_path(&attempt?.0)?;
    let (mut transaction, _) =
        begin_reading(&credential.database, &cache, (credential.tenant, id)).await?;
    let result = load(&mut transaction, id, None).await?;
    transaction.commit().await?;
    Ok(Json(result.ok_or_else(|| not_found(id))?))
}

/// The path of a revision of an attempt's result.
#[derive(Debug, Deserialize)]
pub(crate) struct RevisionPath {
    attempt: String,
    revision: String,
}

#[utoipa::path(
    get,
    path = "/attempts/{attempt}/result/revisions/{revision}",
    operation_id = "get_result_revision",
    tag = "results",
    summary = "Retrieve a revision of an attempt's result",
    description = "The result of a completed attempt as of one of its revisions, from the first, written at \
                   completion, to the current one, which the result gives. A revision never changes.",
    params(
        ("attempt" = AttemptId, Path, description = "The attempt"),
        ("revision" = u32, Path, minimum = 1, description = "The revision's number, counted from 1")
    ),
    responses(
        (status = 200, description = "The result as of the revision", body = AttemptResult),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such attempt or revision, an identifier of another type, or an attempt not completed: `not_found`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["results:read"])),
)]
pub(crate) async fn get_revision(
    credential: Credential,
    State(cache): State<Arc<ContentCache>>,
    path: Result<Path<RevisionPath>, PathRejection>,
) -> Result<Json<AttemptResult>, ApiError> {
    credential.require(Scope::ResultsRead)?;
    let Path(RevisionPath { attempt, revision }) = path?;
    let id: AttemptId = provatia_api::from_path(&attempt)?;
    let missing = || {
        ApiError::not_found(format!(
            "the result of the attempt {id} has no revision {revision}"
        ))
    };
    let number: i32 = revision
        .parse()
        .ok()
        .filter(|number| *number > 0)
        .ok_or_else(missing)?;
    let (mut transaction, _) =
        begin_reading(&credential.database, &cache, (credential.tenant, id)).await?;
    let result = load(&mut transaction, id, Some(number)).await?;
    transaction.commit().await?;
    Ok(Json(result.ok_or_else(missing)?))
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
    let recorded = recorded_of(attempt, presented)?;
    let status = recorded.status;
    let id = ResultId::generate();
    sqlx::query(
        "INSERT INTO results (tenant_id, result_id, attempt_id, delivery_id, candidate, preview, status, revision)
         VALUES ($1, $2, $3, $4, $5, $6, $7, 1)",
    )
    .bind(tenant.uuid())
    .bind(id.uuid())
    .bind(attempt.record.id.uuid())
    .bind(attempt.record.delivery.uuid())
    .bind(&attempt.record.candidate)
    .bind(attempt.record.preview)
    .bind(status)
    .execute(&mut **transaction)
    .await?;
    insert_revision(
        transaction,
        tenant,
        id,
        1,
        RevisionReason::Completion,
        &recorded,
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

/// Stores what `recorded` holds as the revision `revision` of the result
/// `id`, made for `reason`.
async fn insert_revision(
    transaction: &mut Transaction,
    tenant: TenantId,
    id: ResultId,
    revision: i32,
    reason: RevisionReason,
    recorded: &Recorded,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO result_revisions (tenant_id, result_id, revision, reason, status, content, items)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(tenant.uuid())
    .bind(id.uuid())
    .bind(revision)
    .bind(reason)
    .bind(recorded.status)
    .bind(sqlx::types::Json(&recorded.content))
    .bind(sqlx::types::Json(&recorded.items))
    .execute(&mut **transaction)
    .await?;
    Ok(())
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
/// indexes `presented` marks; and records `result.finalized` when the
/// revision makes the result final, and `result.revised` otherwise. A
/// rescoring that leaves the outcomes, and what the result says of them, as
/// they were, as one with an item the candidate was never given, writes
/// nothing.
pub(super) async fn revise(
    transaction: &mut Transaction,
    attempt: &AttemptSession,
    presented: &[bool],
    change: Change,
    actor: EventActor,
) -> Result<(), ApiError> {
    // The attempt's record is locked, so no other change writes its result.
    let current: Option<Current> = sqlx::query_as(
        "SELECT r.result_id, r.revision, r.status, v.content, v.items
         FROM results r JOIN result_revisions v USING (tenant_id, result_id)
         WHERE r.attempt_id = $1 AND v.revision = r.revision",
    )
    .bind(attempt.record.id.uuid())
    .fetch_optional(&mut **transaction)
    .await?;
    let current = current
        .ok_or_else(|| ApiError::unusable_stored("result", "a completed attempt has no result"))?;
    let mut recorded = recorded_of(attempt, presented)?;
    if matches!(change, Change::Rescoring { .. })
        && recorded.outcomes() == current.recorded.outcomes()
        && recorded.remarks_as(&current.recorded)
    {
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
    )
    .await?;
    sqlx::query("UPDATE results SET status = $2, revision = $3 WHERE result_id = $1")
        .bind(id.uuid())
        .bind(status)
        .bind(revision)
        .execute(&mut **transaction)
        .await?;
    let kind = if status == ResultStatus::Final && current.recorded.status != ResultStatus::Final {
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

/// The result of `attempt` as of `revision`, or of its current revision
/// when `None`; `None` when the attempt has no result or the result no
/// such revision.
pub(super) async fn load(
    transaction: &mut Transaction,
    attempt: AttemptId,
    revision: Option<i32>,
) -> Result<Option<AttemptResult>, ApiError> {
    let row: Option<ResultRow> = sqlx::query_as(select_results!(
        "v.items",
        "WHERE r.attempt_id = $1 AND v.revision = coalesce($2, r.revision)"
    ))
    .bind(attempt.uuid())
    .bind(revision)
    .fetch_optional(&mut **transaction)
    .await?;
    row.map(ResultRow::result).transpose()
}
