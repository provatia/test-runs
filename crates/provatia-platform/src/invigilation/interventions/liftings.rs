//! Terminations lifted: whoever releases the results of an examination takes
//! the measure for misconduct back, also after its close, and the attempt
//! counts from then on as one that the close ended (`specs/platform/invigilation`
//! "Lifting a termination"). The termination stays on record, beside who lifted
//! it, when, and why, in the table `interventions`.

use axum::Json;
use axum::extract::State;
use provatia_api::{Members, fingerprint};
use provatia_kernel_client::AttemptId;
use serde_json::json;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;

use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, act_once};
use crate::api::idempotency::IdempotencyKey;
use crate::api::path_id::PathIds;
use crate::api::problem::{ApiError, Code};
use crate::cohort_scoring::standing_scale;
use crate::examinations::entries::endpoints::{
    EntryView, lock_entry, read_entry, read_entry_again,
};
use crate::examinations::{self, endpoints::unknown, withdrawals};
use crate::id::{EntryId, ExaminationId};
use crate::notifications::Subject;
use crate::records::event_type::EventType;
use crate::records::{Actor, AuditRecord, Event};
use crate::results;
use crate::state::ApiState;

/// A request to lift a termination.
#[derive(Debug, ToSchema)]
struct TerminationLifting {
    /// Why, in 1 to 500 characters, none a control character but tabs and line
    /// breaks: what cleared the candidate.
    #[schema(min_length = 1, max_length = 500)]
    reason: String,
}

/// The lifting of the termination of an attempt.
#[derive(Debug, sqlx::FromRow)]
pub(crate) struct Lifting {
    /// The entry.
    #[sqlx(rename = "entry_id")]
    pub(crate) entry: EntryId,
    /// The entry's attempt.
    #[sqlx(rename = "attempt_id", try_from = "String")]
    pub(crate) attempt: AttemptId,
    /// Who lifted it.
    #[sqlx(flatten)]
    pub(crate) actor: Actor,
    /// Why.
    #[sqlx(rename = "lifting_reason")]
    pub(crate) reason: String,
    /// When.
    pub(crate) lifted_at: OffsetDateTime,
}

/// The terminations of the attempts of `entries` that were lifted, of the
/// organisation `transaction` acts for, in the order they were.
pub(crate) async fn list(
    transaction: &mut PgConnection,
    entries: &[EntryId],
) -> Result<Vec<Lifting>, sqlx::Error> {
    sqlx::query_as(
        "SELECT entry_id, attempt_id, lifted_by AS actor, lifted_by_id AS actor_id,
                lifting_reason, lifted_at
         FROM interventions WHERE entry_id = ANY($1) AND lifted_at IS NOT NULL
         ORDER BY lifted_at, intervention_id",
    )
    .bind(entries)
    .fetch_all(transaction)
    .await
}

/// Lifts the termination that stands in an attempt of `entry` for `actor`, who
/// gives `reason`, and returns the attempt, or `None` where none stands. An
/// entry makes no attempt after a termination that stands, so it has one at
/// most, which two requests may have asked for.
async fn update_lifted(
    transaction: &mut PgConnection,
    entry: EntryId,
    reason: &str,
    actor: Actor,
) -> Result<Option<String>, sqlx::Error> {
    let mut lifted: Vec<String> = sqlx::query_scalar(
        "UPDATE interventions
         SET lifted_at = clock_timestamp(), lifted_by = $2, lifted_by_id = $3, lifting_reason = $4
         WHERE entry_id = $1 AND kind = 'termination' AND cause IS NULL AND lifted_at IS NULL
         RETURNING attempt_id",
    )
    .bind(entry)
    .bind(actor.kind())
    .bind(actor.id())
    .bind(reason)
    .fetch_all(transaction)
    .await?;
    Ok(lifted.pop())
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/entries/{entry}/termination-lifting",
    operation_id = "lift_termination",
    tag = "invigilation",
    summary = "Lift the termination of an attempt",
    description = "Takes the measure for misconduct back from the entry's attempt that a request terminated, also \
                   after the close and the release: the attempt counts from then on as one that the close ended, \
                   with a place in the rank and on the score board, a score report, and a part in the scale of \
                   cohort scores that are computed after. Its candidate is given no time back. The report of the \
                   examination and the record of the entry hold the termination and the lifting, each with its \
                   reason. An entry in which no termination stands is answered as it is.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        ("entry" = EntryId, Path, description = "The entry"),
        IdempotencyKey,
    ),
    request_body(content = TerminationLifting, content_type = "application/json"),
    responses(
        (status = 200, description = "The entry, in which no termination stands", body = EntryView),
        (status = 403, description = "the staff session or the platform credential lacks `results:release`: `missing_scope`; or no assignment of the staff member covers the entry, in an examination with rooms: `not_assigned`"),
        (status = 409, description = "An attempt of the entry is open, as until the assessment platform has followed the kernel's event of its termination: `attempt_open`"),
    ),
    security(("staff_session" = ["results:release"]), ("platform_credential" = ["results:release"])),
)]
pub(crate) async fn lift(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    named: Result<PathIds<ExaminationId, EntryId>, ApiError>,
    mut members: Members<ApiError>,
) -> Result<Json<EntryView>, ApiError> {
    let PathIds(examination, entry) = named?;
    let reason = members.required("reason", withdrawals::reason);
    let TerminationLifting { reason } =
        members.finish(reason.map(|reason| TerminationLifting { reason }))?;
    let once = key.of(fingerprint(
        "lift termination",
        &[
            examination.uuid().as_bytes(),
            entry.uuid().as_bytes(),
            reason.as_bytes(),
        ],
    ));
    let actor = authenticated.actor();
    act_once(
        &state.database,
        authenticated.organization(),
        actor,
        Access::Scope(Scope::ResultsRelease),
        &once,
        entry.to_string(),
        async |transaction| {
            examinations::lock_shared(transaction, examination)
                .await?
                .ok_or_else(|| unknown(examination))?;
            let held = lock_entry(transaction, actor, examination, entry).await?;
            if held.open_attempt {
                return Err(ApiError::new(
                    Code::AttemptOpen,
                    format!("an attempt of the entry {entry} is open, so no termination is lifted"),
                ));
            }
            let Some(attempt) = update_lifted(transaction, entry, &reason, actor).await? else {
                return Ok(Changed::unchanged(Json(EntryView::new(held, None))));
            };
            let of = [(examination, entry)];
            standing_scale::make_due_of(transaction, &of).await?;
            results::propagate(transaction, &of).await?;
            let event = Event {
                kind: EventType::AttemptTerminationLifted,
                state: json!({ "examination": examination, "entry": entry, "attempt": attempt }),
                resource: attempt.clone(),
            };
            Ok(Changed::new(
                Json(read_entry(transaction, examination, entry).await?),
                AuditRecord::new("attempt.lift_termination", &attempt),
                vec![event],
            )
            .notifying([Subject::Entry(entry)]))
        },
        async |transaction| {
            Ok(Json(
                read_entry_again(transaction, actor, examination, entry).await?,
            ))
        },
    )
    .await
}
