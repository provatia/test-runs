//! The scores from elsewhere that entries hold (`specs/platform/entries`
//! "Score from elsewhere"), as that of an earlier stage: each a test outcome
//! that the test declares scored outside it, given before the attempt,
//! during it, or after it.
//!
//! The entry holds a score before the kernel is asked, so that those of a
//! list are taken whole or not at all, and the kernel has them for each
//! completed attempt of the entry. The end of an attempt sends what the entry
//! holds before its result is released ([`following`](crate::following)). A
//! score that changes afterwards makes its entry due, at `outcomes_due_at`:
//! the request that gave it sends it at once, and the queue's worker what
//! such a request left, as when the kernel was gone. While the entry is due,
//! no score that the kernel holds of its results counts, nor a cohort score
//! computed from one ([`awaits_given`](super::awaits_given)). The kernel may
//! take an earlier score after a later one, whose sender was the faster: the
//! entry is due anew once a result of it is kept that holds another score
//! than the entry ([`update_outcomes`](super::update_outcomes)).

use std::collections::BTreeMap;
use std::time::Duration;

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use futures_util::{StreamExt, stream};
use provatia_api::{IfMatch, InvalidField, Members, RequestError, from_path, json_pointer};
use provatia_kernel_client::{
    AttemptId, AttemptResult, Client, QtiValue, RequestError as KernelError, ScoredItem,
    SuppliedScore,
};
use provatia_service::log;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgConnection;
use sqlx::types::Json as Stored;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::ReadOutcomes;
use super::endpoints::{EntryView, entity_tag, lock_entry, read_entry};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, authorized, change};
use crate::api::problem::{ApiError, KernelProblems};
use crate::cohort_scoring::standing_scale;
use crate::examinations::endpoints::unknown;
use crate::examinations::offered_test::{read_description, refuse_changed};
use crate::examinations::{self, needs};
use crate::id::{EntryId, ExaminationId, OrganizationId};
use crate::kernel::{REQUESTS_AT_ONCE, Tenant, TenantError, if_held, supply_scores};
use crate::marking::corrections;
use crate::marking::outcome_values::least;
use crate::queue::{self, Kind};
use crate::records::AuditRecord;
use crate::records::field_change::FieldChange;
use crate::results;
use crate::state::ApiState;

/// How long the queue leaves a score that changed, or that a marker gave, to
/// the request that gave it, which sends it at once. Both may send it, since
/// the kernel takes it once. Chosen, not measured.
pub(crate) const LEFT_TO_THE_REQUEST: Duration = Duration::from_secs(30);

/// The scores from elsewhere that an entry holds, by the test outcome's
/// identifier.
pub type GivenScores = BTreeMap<String, GivenScore>;

/// A score from elsewhere, as an entry holds it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GivenScore {
    /// The number, or NULL for a candidate who has no such score.
    pub(crate) value: QtiValue,
    /// Who gave it: the identifier of a staff member or of a platform
    /// credential.
    pub(crate) given_by: String,
    /// Why, where one was stated, as after the release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) reason: Option<String>,
}

/// Whether `held` and `given` are one number, or NULL both.
fn is_same(held: &QtiValue, given: &QtiValue) -> bool {
    held.number() == given.number()
}

/// The number of each of `scores`, or none for a candidate who has none, as
/// the API writes them.
pub(super) fn numbers(scores: &GivenScores) -> BTreeMap<String, Option<f64>> {
    (scores.iter())
        .map(|(outcome, given)| (outcome.clone(), given.value.number()))
        .collect()
}

/// Those of `given` that an entry which holds `held` does not hold.
pub(crate) fn changed(held: &GivenScores, given: &GivenScores) -> GivenScores {
    given
        .iter()
        .filter(|(outcome, given)| {
            !(held.get(*outcome)).is_some_and(|held| is_same(&held.value, &given.value))
        })
        .map(|(outcome, given)| (outcome.clone(), given.clone()))
        .collect()
}

/// The audit record of `scores` given to `entry`, which names their outcomes
/// and no value: that stands in the record of the entry, and goes with it.
pub(super) fn supplied(entry: &EntryId, scores: &GivenScores) -> AuditRecord {
    let named =
        (scores.keys()).map(|outcome| FieldChange::alone(json_pointer(&["outcomes", outcome])));
    AuditRecord::new("outcome.supply", entry).naming(named.collect())
}

/// Gives each entry of `given`, all of one examination, the scores beside it,
/// in the place of those of the same outcomes, and returns the entries whose
/// completed attempts the kernel is to be sent them for, by the queue once
/// `left` has passed.
///
/// # Errors
///
/// Returns the database's error.
pub async fn update_given_scores(
    transaction: &mut PgConnection,
    given: &[(EntryId, GivenScores)],
    left: Duration,
) -> Result<Vec<EntryId>, sqlx::Error> {
    if given.is_empty() {
        return Ok(Vec::new());
    }
    let entries: Vec<EntryId> = given.iter().map(|(entry, _)| *entry).collect();
    let scores: Vec<Stored<&GivenScores>> =
        given.iter().map(|(_, scores)| Stored(scores)).collect();
    let due: Vec<(EntryId, ExaminationId, OffsetDateTime)> = sqlx::query_as(
        "WITH given AS (
             UPDATE entries AS entry
             SET outcomes = entry.outcomes || given.outcomes,
                 outcomes_due_at = CASE WHEN EXISTS (
                     SELECT FROM entry_attempts AS attempt
                     WHERE attempt.entry_id = entry.entry_id AND attempt.completed_at IS NOT NULL
                 ) THEN clock_timestamp() + make_interval(secs => $3) END
             FROM unnest($1::uuid[], $2::jsonb[]) AS given (entry_id, outcomes)
             WHERE entry.entry_id = given.entry_id
             RETURNING entry.entry_id, entry.examination_id, entry.outcomes_due_at
         ), kept AS (
             INSERT INTO entry_scores
               (organization_id, entry_id, outcome, value, given_by, reason, given_at)
             SELECT organization_id, entry_id, key, value -> 'value', value ->> 'given_by',
                    value ->> 'reason', clock_timestamp()
             FROM unnest($1::uuid[], $2::jsonb[]) AS given (entry_id, scores)
             JOIN entries USING (entry_id), jsonb_each(scores)
         )
         SELECT * FROM given WHERE outcomes_due_at IS NOT NULL",
    )
    .bind(&entries)
    .bind(&scores)
    .bind(left.as_secs_f64())
    .fetch_all(&mut *transaction)
    .await?;
    if let Some((.., due_at)) = due.first() {
        queue::insert(transaction, Kind::GivenScores, *due_at).await?;
        let changed: Vec<_> = due.iter().map(|(entry, of, _)| (*of, *entry)).collect();
        standing_scale::make_due_of(transaction, &changed).await?;
    }
    Ok(due.into_iter().map(|(entry, ..)| entry).collect())
}

/// Takes from the entries of `examination`, of the organisation `transaction`
/// acts for, the score that each holds of one of `outcomes`, and returns those
/// entries, in no order. One whose scores were on their way to the kernel is
/// due anew: a request that still sends the score ends before the entry's
/// results count again.
pub(crate) async fn remove_scores(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    outcomes: &[&str],
) -> Result<Vec<EntryId>, sqlx::Error> {
    if outcomes.is_empty() {
        return Ok(Vec::new());
    }
    sqlx::query_scalar(
        "WITH held AS (
             SELECT entry_id FROM entries WHERE examination_id = $1 AND outcomes ?| $2
             ORDER BY entry_id FOR UPDATE
         )
         UPDATE entries AS entry
         SET outcomes = entry.outcomes - $2,
             outcomes_due_at = CASE WHEN entry.outcomes_due_at IS NOT NULL
                                    THEN clock_timestamp() END
         FROM held WHERE entry.entry_id = held.entry_id
         RETURNING entry.entry_id",
    )
    .bind(examination)
    .bind(outcomes)
    .fetch_all(transaction)
    .await
}

/// Whether a score of an entry of `examination` that is not withdrawn is on
/// its way to the kernel, of the organisation `transaction` acts for.
pub(crate) async fn load_any_due(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM entries
                        WHERE examination_id = $1 AND outcomes_due_at IS NOT NULL
                          AND state <> 'withdrawn')",
    )
    .bind(examination)
    .fetch_one(transaction)
    .await
}

/// When the first entry of the organisation `transaction` acts for is due, or
/// `None` when none is.
pub(crate) async fn load_due(
    transaction: &mut PgConnection,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar("SELECT min(outcomes_due_at) FROM entries WHERE outcomes_due_at IS NOT NULL")
        .fetch_one(transaction)
        .await
}

/// Sends the kernel the scores of each entry of `tenant` that is due.
///
/// # Errors
///
/// As [`Tenant::each`].
pub(crate) async fn send_due(tenant: &Tenant) -> Result<(), TenantError> {
    let due: Vec<EntryId> = tenant
        .read(async |transaction| {
            sqlx::query_scalar(
                "SELECT entry_id FROM entries WHERE outcomes_due_at <= now()
                 ORDER BY outcomes_due_at, entry_id",
            )
            .fetch_all(transaction)
            .await
        })
        .await?;
    tenant
        .each(Kind::GivenScores, due, ToString::to_string, send)
        .await
}

/// Sends the kernel the scores of each of `entries`, of `organization`, which
/// a request has changed. One that the kernel does not take now stays due,
/// and the queue sends it.
pub(crate) async fn send_at_once(
    state: &ApiState,
    organization: OrganizationId,
    entries: &[EntryId],
) {
    let tenant = Tenant::new(state.database.clone(), state.kernel.clone(), organization);
    let sends: Vec<_> = entries.iter().map(|entry| send(&tenant, entry)).collect();
    let mut sending = stream::iter(sends).buffer_unordered(REQUESTS_AT_ONCE);
    while let Some(sent) = sending.next().await {
        if let Err(error) = sent {
            log::warning(
                "a score given to an entry waits for the kernel, which the queue asks again",
                [
                    ("organization", json!(organization)),
                    ("error", json!(log::chain(&error))),
                ],
            );
            return;
        }
    }
}

/// Sends the kernel the scores that `entry` holds for each of its completed
/// attempts, and makes it due no more, unless it is due anew: its scores
/// changed meanwhile, or a result holds others, as of an earlier send that
/// the kernel took last.
async fn send(tenant: &Tenant, entry: &EntryId) -> Result<(), TenantError> {
    let client = tenant.client().await?;
    let mut transaction = tenant.begin().await?;
    let held: Option<(ExaminationId, Stored<GivenScores>, OffsetDateTime)> = sqlx::query_as(
        "SELECT examination_id, outcomes, outcomes_due_at FROM entries
         WHERE entry_id = $1 AND outcomes_due_at IS NOT NULL",
    )
    .bind(entry)
    .fetch_optional(&mut *transaction)
    .await?;
    let Some((examination, Stored(scores), due_at)) = held else {
        // Sent or erased since.
        return Ok(());
    };
    let attempts: Vec<String> = sqlx::query_scalar(
        "SELECT attempt_id FROM entry_attempts WHERE entry_id = $1 AND completed_at IS NOT NULL",
    )
    .bind(entry)
    .fetch_all(&mut *transaction)
    .await?;
    transaction.commit().await?;
    let mut read = Vec::with_capacity(attempts.len());
    for attempt in attempts {
        let result = supply(client, &AttemptId::from(attempt), &scores).await?;
        read.extend(result.as_ref().map(ReadOutcomes::from));
    }
    let mut transaction = tenant.begin().await?;
    examinations::lock_shared(&mut transaction, examination).await?;
    let sent = sqlx::query(
        "UPDATE entries SET outcomes_due_at = NULL WHERE entry_id = $1 AND outcomes_due_at = $2",
    )
    .bind(entry)
    .bind(due_at)
    .execute(&mut *transaction)
    .await?;
    if sent.rows_affected() == 1 {
        let read: Vec<&ReadOutcomes> = read.iter().collect();
        super::update_outcomes(&mut transaction, &read).await?;
        standing_scale::make_due_of(&mut transaction, &[(examination, *entry)]).await?;
        // The follower may have kept the revision before, while no score of
        // the result counted.
        results::propagate(&mut transaction, &[(examination, *entry)]).await?;
    }
    transaction.commit().await?;
    Ok(())
}

/// Has the kernel take each of `scores` that the result of `attempt`, which is
/// completed, does not hold, and returns the result with them. An attempt erased
/// in the kernel since has none.
///
/// # Errors
///
/// Returns the kernel's refusal, or the failure of a request to it.
pub(crate) async fn supply(
    client: &Client,
    attempt: &AttemptId,
    scores: &GivenScores,
) -> Result<Option<AttemptResult<Vec<ScoredItem>>>, KernelError> {
    let Some(mut result) = if_held(client.get_result_scores(attempt).await)? else {
        return Ok(None);
    };
    for (outcome, given) in scores {
        let held = result
            .test_outcomes
            .iter()
            .find(|(identifier, _)| identifier.as_str() == outcome);
        let is_awaited = (result.awaiting_scores.iter()).any(|awaited| awaited.as_str() == outcome);
        let is_held = held.is_some_and(|(_, held)| is_same(held, &given.value));
        if is_held && !is_awaited {
            continue;
        }
        let score = SuppliedScore {
            key: None,
            outcome: outcome.clone().into(),
            value: given.value.clone(),
        };
        let revision = result.revision.to_be_bytes();
        let by = (&*given.given_by, given.reason.as_deref());
        match supply_scores(client, attempt, &revision, by, &[score], None).await? {
            Some(with_score) => result = with_score,
            None => return Ok(None),
        }
    }
    Ok(Some(result))
}

/// A score from elsewhere for an entry.
#[derive(Debug, ToSchema)]
struct GiveScore {
    /// A number of the outcome's type within its range; or `null`, by which
    /// the candidate has no such score, and the result goes without it.
    #[expect(dead_code, reason = "the schema of the member, which `give` reads")]
    #[schema(value_type = Option<f64>)]
    value: Value,
    /// Why, of 1 to 2,000 characters, none a control character but tabs and
    /// line breaks: required where it replaces a score of an entry whose
    /// results are released.
    #[expect(dead_code, reason = "the schema of the member, which `give` reads")]
    #[schema(min_length = 1, max_length = 2000, nullable = false)]
    reason: Option<String>,
}

/// The refusal of a score that changes a released result without a reason.
pub(crate) fn no_reason() -> InvalidField {
    InvalidField::new(
        json_pointer(&["reason"]),
        "is required, since the results are released",
    )
}

#[utoipa::path(
    put,
    path = "/examinations/{examination}/entries/{entry}/outcomes/{outcome}",
    operation_id = "give_entry_outcome",
    tag = "examinations",
    summary = "Give an entry a score from elsewhere",
    description = "Gives an entry a score that comes from elsewhere, such as that of an earlier stage: a test outcome \
                   that `candidate_needs` of the examination names under `scores`, before the attempt, during it, or \
                   after it. The results of the entry's completed attempts are computed again with it at once, or, \
                   where the kernel does not answer, as soon as it does; one that is still to end is computed with it. \
                   The same value again changes nothing. It is given on the entry as it was read, by its entity tag, \
                   or with `*` in the place of any score the entry holds.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        ("entry" = EntryId, Path, description = "The entry"),
        ("outcome" = String, Path, description = "The test outcome's identifier, such as `SKD`"),
        IfMatch,
    ),
    request_body(content = GiveScore, content_type = "application/json"),
    responses(
        (status = 200, description = "The entry with its scores", body = EntryView),
        (status = 404, description = "The examination has no such entry, or its test needs no such score from elsewhere: `not_found`"),
        (status = 409, description = "The test or the cohort scores that the score was checked against were changed meanwhile: `examination_changed`"),
        (status = 422, description = "The value is neither a number of the outcome's type within its range nor `null`, or it replaces a score of an entry whose results are released, and no reason is given, or the item bank lacks the version of the examination's test, named as `/test_version`: `invalid_request`"),
        KernelProblems,
    ),
    security(("staff_session" = ["results:write"]), ("platform_credential" = ["results:write"])),
)]
pub(crate) async fn give(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    path: Result<Path<(String, String, String)>, PathRejection>,
    if_match: IfMatch,
    mut members: Members<ApiError>,
) -> Result<Json<EntryView>, ApiError> {
    let Path((examination, entry, outcome)) = path?;
    let examination: ExaminationId = from_path(&examination)?;
    let entry: EntryId = from_path(&entry)?;
    let value = members.required("value", |value| Ok(value.clone()));
    let reason = members.optional("reason", corrections::reason);
    let value = members.finish(value)?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let (mut transaction, _) =
        authorized(state.pool(), organization, actor, Scope::ResultsWrite).await?;
    let read = examinations::load(&mut transaction, examination)
        .await?
        .ok_or_else(|| unknown(examination))?;
    transaction.commit().await?;
    let described = read_description(&state, organization, &read.settings).await?;
    let declared = described
        .outcome(&outcome)
        .filter(|outcome| needs::is_needed(&described, outcome, &read.settings.cohort_scores))
        .ok_or_else(|| {
            ApiError::not_found(format!(
                "the test of the examination {examination} needs no score {outcome} from elsewhere"
            ))
        })?;
    let value = needs::value_of(declared, least(declared), &value).map_err(|detail| {
        RequestError::Invalid(vec![InvalidField::new(json_pointer(&["value"]), detail)])
    })?;
    let is_reasoned = reason.is_some();
    let given = GivenScore {
        value,
        given_by: authenticated.staff_actor().to_string(),
        reason,
    };
    let given = GivenScores::from([(outcome, given)]);
    let (answer, due) = change(
        &state.database,
        organization,
        actor,
        Access::Scope(Scope::ResultsWrite),
        async |transaction| {
            let held = examinations::lock_shared(transaction, examination)
                .await?
                .ok_or_else(|| unknown(examination))?;
            refuse_changed(&held, &read.settings)?;
            let locked = lock_entry(transaction, actor, examination, entry).await?;
            let scores = changed(&locked.outcomes, &given);
            let read = EntryView::new(locked.clone(), None);
            if_match.check_put(&entity_tag(&read), scores.is_empty())?;
            if scores.is_empty() {
                return Ok(Changed::unchanged((read, Vec::new())));
            }
            if locked.needs_reason(&scores) && !is_reasoned {
                return Err(RequestError::Invalid(vec![no_reason()]).into());
            }
            let record = supplied(&entry, &scores);
            let given = [(entry, scores)];
            let due = update_given_scores(transaction, &given, LEFT_TO_THE_REQUEST).await?;
            Ok(Changed::new(
                (read_entry(transaction, examination, entry).await?, due),
                record,
                Vec::new(),
            ))
        },
    )
    .await?;
    send_at_once(&state, organization, &due).await;
    Ok(Json(answer))
}
