//! Moves of entries to other examinations: an entry whose candidate could
//! not finish, as one taken ill, is withdrawn, and an entry of the same
//! candidate record that has made no attempt is added to the other
//! examination, a make-up examination, with the reason; an attempt open at
//! the move is completed by it, which is no termination for misconduct
//! (`specs/platform/examinations` "Moving an entry whose attempt is open").
//! The module owns the table `entry_moves`.

use axum::Json;
use axum::extract::State;
use provatia_api::{InvalidField, Members, RequestError, member};
use provatia_kernel_client::{AttemptId, EventActor};
use provatia_service::log;
use serde::Serialize;
use serde_json::json;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::endpoints::{closed, not_published, unknown};
use super::entries::endpoints::{EntryView, lock_entry, read_entry, read_entry_again};
use super::entries::{self, Entry, EntryState};
use super::publication::issue_codes;
use super::withdrawals::reason;
use super::{Examination, ExaminationState};
use crate::access::Scope;
use crate::admission;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, act_once};
use crate::api::idempotency::IdempotencyKey;
use crate::api::path_id::PathIds;
use crate::api::problem::{
    ApiError, Code, ExaminationsWriteAssignedChangeProblems, JsonProblems, Problem, ServiceProblems,
};
use crate::id::{EntryId, ExaminationId, OrganizationId};
use crate::invigilation::interventions::PersistentIntervention;
use crate::kernel::TenantError;
use crate::notifications::Subject;
use crate::records::event_type::EventType;
use crate::records::{Actor, AuditRecord, Event};
use crate::results::ranks;
use crate::score_reports;
use crate::staff::assignments;
use crate::state::ApiState;

/// A move of an entry, as the record of an entry and the report of an
/// examination give it beside its time, its actor, and the attempt it
/// completed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Move {
    /// The entry withdrawn.
    pub entry: EntryId,
    /// The entry added to the other examination; `null` once it was deleted,
    /// by itself or with that examination.
    #[schema(required = true)]
    pub to_entry: Option<EntryId>,
    /// The other examination, which may have been deleted since.
    pub to_examination: ExaminationId,
    /// Its title, as it was at the move.
    pub to_title: String,
    /// Why the entry was moved.
    pub reason: String,
    /// The attempt the move completed, if one was open.
    #[serde(skip)]
    #[schema(ignore)]
    pub completed_attempt: Option<AttemptId>,
    /// The staff member or the platform credential that moved it.
    #[serde(skip)]
    #[schema(ignore)]
    pub actor: Actor,
    /// When.
    #[serde(skip)]
    #[schema(ignore)]
    pub moved_at: OffsetDateTime,
}

/// The columns of a move, as [`Move::read`] reads them.
type Row = (
    Uuid,
    Option<Uuid>,
    Uuid,
    String,
    String,
    Option<String>,
    String,
    Uuid,
    OffsetDateTime,
);

/// The columns of [`Row`], of the move `move`.
macro_rules! columns {
    () => {
        "move.entry_id, move.to_entry_id, move.to_examination_id, move.to_title, move.reason,
         move.completed_attempt_id, move.actor, move.actor_id, move.moved_at
         FROM entry_moves AS move"
    };
}

impl Move {
    fn read(row: Row) -> Result<Self, sqlx::Error> {
        let (entry, to_entry, to_examination, to_title, reason, attempt, actor, actor_id, at) = row;
        Ok(Self {
            entry: EntryId::from(entry),
            to_entry: to_entry.map(EntryId::from),
            to_examination: ExaminationId::from(to_examination),
            to_title,
            reason,
            completed_attempt: attempt.map(AttemptId::from),
            actor: Actor::read(&actor, Some(actor_id))?,
            moved_at: at,
        })
    }
}

/// The moves of the entries of `examination`, of the organisation
/// `transaction` acts for, in the order they were made.
///
/// # Errors
///
/// Returns the database's error.
pub async fn list(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Vec<Move>, sqlx::Error> {
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "SELECT ",
        columns!(),
        " JOIN entries AS moved ON moved.entry_id = move.entry_id
         WHERE moved.examination_id = $1 ORDER BY move.moved_at, move.entry_id"
    ))
    .bind(examination.uuid())
    .fetch_all(transaction)
    .await?;
    rows.into_iter().map(Move::read).collect()
}

/// The moves from and to `entry`, of the organisation `transaction` acts
/// for, in the order they were made.
///
/// # Errors
///
/// Returns the database's error.
pub async fn list_of_entry(
    transaction: &mut PgConnection,
    entry: EntryId,
) -> Result<Vec<Move>, sqlx::Error> {
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "SELECT ",
        columns!(),
        " WHERE move.entry_id = $1 OR move.to_entry_id = $1 ORDER BY move.moved_at"
    ))
    .bind(entry.uuid())
    .fetch_all(transaction)
    .await?;
    rows.into_iter().map(Move::read).collect()
}

/// The title and the opening of the examination `entry`, of the
/// organisation `transaction` acts for, was moved to, while it is that
/// examination's: `None` once the entry the move added was deleted, from
/// which on the entry may be reinstated, or moved again.
///
/// # Errors
///
/// Returns the database's error.
pub async fn moved_to(
    transaction: &mut PgConnection,
    entry: EntryId,
) -> Result<Option<(String, OffsetDateTime)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT target.title, target.opens_at
         FROM entry_moves AS move
         JOIN entries AS added ON added.entry_id = move.to_entry_id
         JOIN examinations AS target ON target.examination_id = added.examination_id
         WHERE move.entry_id = $1",
    )
    .bind(entry.uuid())
    .fetch_optional(transaction)
    .await
}

/// A request to move an entry to another examination.
#[derive(Debug, ToSchema)]
pub(crate) struct MoveEntry {
    /// The examination it is moved to, of the organisation, which is not
    /// closed and has no entry of its candidate record.
    #[schema(value_type = ExaminationId)]
    examination: ExaminationId,
    /// Why, in 1 to 500 characters, none a control character.
    #[schema(min_length = 1, max_length = 500)]
    reason: String,
}

impl MoveEntry {
    /// The request `members` hold.
    fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let examination = members.required("examination", |value| {
            member::string(value)?
                .parse::<ExaminationId>()
                .map_err(|error| error.to_string())
        });
        let reason = members.required("reason", reason);
        members.finish(examination.zip(reason).map(|(examination, reason)| Self {
            examination,
            reason,
        }))
    }
}

/// An entry moved, and the entry added in its place.
#[derive(Serialize, ToSchema)]
pub(crate) struct MovedEntry {
    /// The entry, withdrawn.
    withdrawn: EntryView,
    /// The entry added to the other examination, which has made no attempt.
    added: EntryView,
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/entries/{entry}/move",
    operation_id = "move_entry",
    tag = "examinations",
    summary = "Move an entry to another examination",
    description = "Moves an entry of a published examination to another examination of the organisation, as a \
                   candidate who could not finish to a make-up examination, with the reason: in one step it \
                   withdraws the entry, as a withdrawal does, and adds to the other an entry of the same \
                   candidate record that has made no attempt, with an access code once that examination is \
                   published, which the answer discloses once, as adding an entry does. An attempt open at the \
                   move is completed with the responses saved so far, once the kernel answers, which \
                   is no termination: the record of the entry and the report of the examination hold the move. \
                   A moved entry is not reinstated.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        ("entry" = EntryId, Path, description = "The entry"),
        IdempotencyKey,
    ),
    request_body(content = MoveEntry, content_type = "application/json"),
    responses(
        (status = 200, description = "The entry, withdrawn, and the entry added", body = MovedEntry),
        (status = 400, description = "The path cannot be decoded, or the body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ExaminationsWriteAssignedChangeProblems,
        (status = 404, description = "No entry of an examination of the organisation has the identifiers: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The entry is waiting: `entry_waiting`; it was moved already: `entry_moved`; its examination is a draft: `examination_not_published`; it, or the other examination, is closed: `examination_closed`; or the candidate record has an entry in the other examination: `entry_exists`", body = Problem, content_type = "application/problem+json"),
        JsonProblems,
        (status = 422, description = "The reason is missing or outside its bounds, or the other examination is unknown or the entry's own: `invalid_request`; or the other examination is published and has 999,999 entries: `too_many_entries`; or the `Idempotency-Key` header is invalid: `invalid_request`, or names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = ["examinations:write"]), ("platform_credential" = ["examinations:write"])),
)]
pub(crate) async fn move_entry(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    named: Result<PathIds<ExaminationId, EntryId>, ApiError>,
    members: Members<ApiError>,
) -> Result<Json<MovedEntry>, ApiError> {
    let PathIds(examination, entry) = named?;
    let once = key.of(members.fingerprint(
        "move entry",
        &[examination.uuid().as_bytes(), entry.uuid().as_bytes()],
    ));
    let request = MoveEntry::read(members)?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let (moved, completion) = act_once(
        &state.database,
        organization,
        actor,
        Access::Scope(Scope::ExaminationsWrite),
        &once,
        entry.to_string(),
        async |transaction| {
            record(
                transaction,
                (&state, organization, actor),
                (examination, entry),
                &request,
            )
            .await
        },
        async |transaction| {
            let target = request.examination;
            let added = list_of_entry(transaction, entry)
                .await?
                .into_iter()
                .filter(|moved| moved.entry == entry && moved.to_examination == target)
                .find_map(|moved| moved.to_entry)
                .ok_or_else(|| {
                    ApiError::not_found(format!(
                        "the entry added to the examination {target} by the move was deleted"
                    ))
                })?;
            let moved = MovedEntry {
                withdrawn: read_entry_again(transaction, actor, examination, entry).await?,
                added: read_entry(transaction, target, added).await?,
            };
            Ok((Json(moved), None))
        },
    )
    .await?;
    if let Some(completion) = completion {
        complete(&state, organization, entry, &completion).await;
    }
    Ok(moved)
}

/// Has the kernel complete the attempt that was open as `entry`, of
/// `organization`, was moved. The move stands whatever the kernel answers: a
/// failure is logged, and the queue asks again.
async fn complete(
    state: &ApiState,
    organization: OrganizationId,
    entry: EntryId,
    completion: &PersistentIntervention,
) {
    let pool = state.pool();
    let completed = async {
        let client = state
            .kernel
            .client(pool, &state.secret_keys, organization)
            .await?;
        completion.carry_out(pool, &client, organization).await
    }
    .await;
    if let Err::<(), TenantError>(error) = completed {
        log::warning(
            "the attempt of a moved entry was not completed, which the queue asks for again",
            [
                ("entry", json!(entry)),
                ("error", json!(log::chain(&error))),
            ],
        );
    }
}

/// Moves `entry`, of `examination`, as `request` asks, by `actor` of
/// `organization`, in `transaction`, and stores the completion of its open
/// attempt, if any, which the kernel is asked for once the move commits: an
/// attempt completed before would be taken for one its candidate ended, and
/// released.
async fn record(
    transaction: &mut PgConnection,
    (state, organization, actor): (&ApiState, OrganizationId, Actor),
    (examination, entry): (ExaminationId, EntryId),
    request: &MoveEntry,
) -> Result<Changed<(Json<MovedEntry>, Option<PersistentIntervention>)>, ApiError> {
    let (moved, other) = movable(transaction, actor, (examination, entry), request).await?;
    let open = moved.attempt.as_ref().filter(|_| moved.open_attempt);
    let completion = match open {
        Some(attempt) => {
            // The follower of the kernel's events finds it completed, and
            // leaves the entry withdrawn.
            let completion = (
                attempt,
                Some(EventActor::Credential),
                OffsetDateTime::now_utc(),
            );
            entries::update_completed_at(transaction, &[completion]).await?;
            let of = (examination, entry, attempt);
            let stored =
                PersistentIntervention::completion_of_move(transaction, organization, of, actor);
            Some(stored.await?)
        }
        None => None,
    };
    let from = [
        EntryState::Absent,
        EntryState::Completed,
        EntryState::Admitted,
        EntryState::Withdrawn,
    ];
    let withdrawn = EntryState::Withdrawn;
    entries::update_state(transaction, &[(entry, withdrawn)], &from).await?;
    score_reports::queue(transaction, &[entry]).await?;
    admission::end_entry_tokens(transaction, &moved).await?;
    let target = request.examination;
    let entered = entries::insert(
        transaction,
        organization,
        target,
        &[moved.candidate_record],
        None,
    )
    .await?
    .into_iter()
    .next()
    .ok_or_else(|| entry_exists(target))?;
    let added = entered.id;
    let view = if other.state == ExaminationState::Published {
        let mut issued = issue_codes(transaction, state, organization, target, &[added]).await?;
        let covered = assignments::coverage(transaction, actor, target).await?;
        let given = issued.remove(&added).expect("the entry added is issued");
        EntryView::issued(entered, given, &covered)
    } else {
        EntryView::new(entered, None)
    };
    let to = (added, target, other.title.as_str());
    insert(transaction, (entry, to), &request.reason, open, actor).await?;
    // A withdrawn entry is not ranked (`specs/platform/results` "Rank").
    ranks::make_due(transaction, &[examination]).await?;
    let events = vec![
        Event {
            kind: EventType::EntryWithdrawn,
            resource: entry.to_string(),
            state: json!({ "examination": examination, "state": withdrawn }),
        },
        Event {
            kind: EventType::EntryAdded,
            resource: added.to_string(),
            state: json!({ "examination": target, "state": EntryState::Absent }),
        },
    ];
    let answer = MovedEntry {
        withdrawn: read_entry(transaction, examination, entry).await?,
        added: view,
    };
    Ok(Changed::new(
        (Json(answer), completion),
        AuditRecord::new("entry.move", &entry),
        events,
    )
    .notifying([Subject::Entry(entry)]))
}

/// The entry `entry`, of `examination` of the organisation `transaction`
/// acts for, locked, once `actor` may move it as `request` asks
/// (`specs/platform/examinations` "Move refused"), and the examination it is
/// moved to.
async fn movable(
    transaction: &mut PgConnection,
    actor: Actor,
    (examination, entry): (ExaminationId, EntryId),
    request: &MoveEntry,
) -> Result<(Entry, Examination), ApiError> {
    let held = super::lock_shared(transaction, examination)
        .await?
        .ok_or_else(|| unknown(examination))?;
    match held.state {
        ExaminationState::Draft => return Err(not_published(examination)),
        ExaminationState::Closed => return Err(closed(examination)),
        ExaminationState::Published => {}
    }
    let target = request.examination;
    let other = super::lock_shared(transaction, target)
        .await?
        .filter(|_| target != examination)
        .ok_or_else(|| {
            ApiError::from(RequestError::Invalid(vec![InvalidField::new(
                "/examination",
                format!("no other examination of the organisation is {target}"),
            )]))
        })?;
    if other.state == ExaminationState::Closed {
        return Err(closed(target));
    }
    let locked = lock_entry(transaction, actor, examination, entry).await?;
    if moved_to(transaction, entry).await?.is_some() {
        return Err(ApiError::new(
            Code::EntryMoved,
            format!("the entry {entry} was moved to another examination, so it is not moved again"),
        ));
    }
    if locked.state == EntryState::Waiting {
        return Err(ApiError::new(
            Code::EntryWaiting,
            format!("the entry {entry} is waiting for admission, so it is not moved"),
        ));
    }
    let entered: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM entries
                        WHERE examination_id = $1 AND candidate_record_id = $2)",
    )
    .bind(target.uuid())
    .bind(locked.candidate_record.uuid())
    .fetch_one(&mut *transaction)
    .await?;
    if entered {
        return Err(entry_exists(target));
    }
    Ok((locked, other))
}

/// Records the move of `entry` to the entry `added` of the examination
/// `target`, titled `title`, for `reason`, by `actor`, which completed
/// `attempt`, if one was open.
async fn insert(
    transaction: &mut PgConnection,
    (entry, (added, target, title)): (EntryId, (EntryId, ExaminationId, &str)),
    reason: &str,
    attempt: Option<&AttemptId>,
    actor: Actor,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO entry_moves (organization_id, entry_id, to_entry_id, to_examination_id,
                                  to_title, reason, completed_attempt_id, actor, actor_id,
                                  moved_at)
         VALUES (provatia_current_organization(), $1, $2, $3, $4, $5, $6, $7, $8, now())",
    )
    .bind(entry.uuid())
    .bind(added.uuid())
    .bind(target.uuid())
    .bind(title)
    .bind(reason)
    .bind(attempt.map(AttemptId::as_str))
    .bind(actor.kind())
    .bind(actor.id())
    .execute(transaction)
    .await?;
    Ok(())
}

/// The refusal of a move to `examination`, in which the candidate record
/// has an entry.
fn entry_exists(examination: ExaminationId) -> ApiError {
    ApiError::new(
        Code::EntryExists,
        format!("the candidate record has an entry in the examination {examination}"),
    )
}
