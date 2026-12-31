//! Moves of entries to other examinations: an entry whose candidate could not
//! finish, as one taken ill, is withdrawn, and an entry of the same candidate
//! record that has made no attempt is added to the other examination, a
//! make-up examination, with the reason; an attempt open at the move is
//! completed by it, which is no termination for misconduct
//! (`specs/platform/entries` "Moving an entry whose attempt is open"). A move
//! names the attempt as whoever asks for it has read it, so that a result they
//! have not seen is not withdrawn. The module owns the table `entry_moves`.

use std::slice;

use axum::Json;
use axum::extract::State;
use provatia_api::{InvalidField, Members, RequestError, member};
use provatia_kernel_client::AttemptId;
use provatia_service::log;
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::endpoints::{closed, not_published, unknown};
use super::entries::endpoints::{EntryView, issue, lock_entry, read_entry, read_entry_again};
use super::entries::{self, AttemptEnd, Entry, EntryQuery, EntryState};
use super::taken_along::{self, LeftOut, ReadTest};
use super::withdrawals::reason;
use super::{Examination, ExaminationState};
use crate::access::Scope;
use crate::admission;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, act_once, authorize, authorized};
use crate::api::idempotency::IdempotencyKey;
use crate::api::path_id::PathIds;
use crate::api::problem::{ApiError, Code, KernelProblems};
use crate::id::{EntryId, ExaminationId, OrganizationId};
use crate::invigilation::interventions::{self, Cause, Intervention};
use crate::kernel::HeldIdentifier;
use crate::notifications::Subject;
use crate::records::event_type::EventType;
use crate::records::{Actor, AuditRecord, Event};
use crate::results::{ranks, rescoring_changes};
use crate::score_reports;
use crate::staff::assignments::{self, Room};
use crate::state::ApiState;

/// A move of an entry, as the record of an entry and the report of an
/// examination give it beside its time, its actor, and the attempt it
/// completed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema, sqlx::FromRow)]
pub(crate) struct Move {
    /// The entry withdrawn.
    #[sqlx(rename = "entry_id")]
    pub(crate) entry: EntryId,
    /// The entry added to the other examination; `null` once it was deleted,
    /// by itself or with that examination.
    #[sqlx(rename = "to_entry_id")]
    #[schema(required = true)]
    pub(crate) to_entry: Option<EntryId>,
    /// The other examination, which may have been deleted since.
    #[sqlx(rename = "to_examination_id")]
    pub(crate) to_examination: ExaminationId,
    /// Its title, as it was at the move.
    pub(crate) to_title: String,
    /// Why the entry was moved.
    pub(crate) reason: String,
    /// The attempt the move completed, if one was open.
    #[serde(skip)]
    #[sqlx(rename = "completed_attempt_id", try_from = "HeldIdentifier")]
    #[schema(ignore)]
    pub(crate) completed_attempt: Option<AttemptId>,
    /// The staff member or the platform credential that moved it.
    #[serde(skip)]
    #[sqlx(flatten)]
    #[schema(ignore)]
    pub(crate) actor: Actor,
    /// When.
    #[serde(skip)]
    #[schema(ignore)]
    pub(crate) moved_at: OffsetDateTime,
}

/// The columns of a [`Move`], of the table named `move`.
macro_rules! columns {
    () => {
        "move.entry_id, move.to_entry_id, move.to_examination_id, move.to_title, move.reason,
         move.completed_attempt_id, move.actor, move.actor_id, move.moved_at
         FROM entry_moves AS move"
    };
}

/// The moves of `entries` to another examination, of the organisation
/// `transaction` acts for, in the order they were made.
pub(crate) async fn list(
    transaction: &mut PgConnection,
    entries: &[EntryId],
) -> Result<Vec<Move>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        columns!(),
        " WHERE move.entry_id = ANY($1) ORDER BY move.moved_at, move.entry_id"
    ))
    .bind(entries)
    .fetch_all(transaction)
    .await
}

/// The moves from and to `entry`, of the organisation `transaction` acts
/// for, in the order they were made.
pub(crate) async fn list_of_entry(
    transaction: &mut PgConnection,
    entry: EntryId,
) -> Result<Vec<Move>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        columns!(),
        " WHERE move.entry_id = $1 OR move.to_entry_id = $1 ORDER BY move.moved_at"
    ))
    .bind(entry)
    .fetch_all(transaction)
    .await
}

/// The title and the opening of the examination that a move of `entry`, of
/// the organisation `transaction` acts for, entered its candidate in, or the
/// last of further moves from there: `None` without a move, and once the
/// entry there is deleted or withdrawn, from which on `entry` may be
/// reinstated, or moved again.
pub(crate) async fn moved_to(
    transaction: &mut PgConnection,
    entry: EntryId,
) -> Result<Option<(String, OffsetDateTime)>, sqlx::Error> {
    sqlx::query_as(
        "WITH RECURSIVE moved AS (
             SELECT to_entry_id AS entry_id FROM entry_moves WHERE entry_id = $1
             UNION
             SELECT move.to_entry_id FROM moved JOIN entry_moves AS move USING (entry_id)
         )
         SELECT target.title, COALESCE((named->>'opens_at')::timestamptz, target.opens_at)
         FROM moved
         JOIN entries AS added USING (entry_id)
         JOIN examinations AS target USING (examination_id)
         LEFT JOIN jsonb_array_elements(target.rooms) AS named
             ON named->>'name' = added.room
         WHERE added.state <> 'withdrawn'",
    )
    .bind(entry)
    .fetch_optional(transaction)
    .await
}

/// A request to move an entry to another examination.
#[derive(Debug, ToSchema)]
struct MoveEntry {
    /// The examination it is moved to, of the organisation, which is not
    /// closed and has no entry of its candidate record.
    #[schema(value_type = ExaminationId)]
    examination: ExaminationId,
    /// Why, in 1 to 500 characters, none a control character but tabs and line
    /// breaks.
    #[schema(min_length = 1, max_length = 500)]
    reason: String,
    /// The room, of 1 to 100 characters, the entry added is in; none when
    /// omitted.
    #[schema(value_type = Option<String>, nullable = false, min_length = 1, max_length = 100)]
    room: Option<Room>,
    /// The attempt that the entry had when it was read, or `null` where it had
    /// none.
    #[schema(value_type = Option<crate::id::AttemptId>, required = true)]
    attempt: Option<AttemptId>,
    /// Whether that attempt was open then.
    attempt_open: bool,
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
        let room = members.optional("room", member::parsed);
        let attempt = members.required("attempt", |value| match value {
            Value::Null => Ok(None),
            value => member::parsed::<crate::id::AttemptId>(value)
                .map(|attempt| Some(AttemptId::from(attempt.to_string()))),
        });
        let attempt_open = members.required("attempt_open", member::boolean);
        let named = examination.zip(reason).zip(attempt.zip(attempt_open));
        members.finish(
            named.map(|((examination, reason), (attempt, attempt_open))| Self {
                examination,
                reason,
                room,
                attempt,
                attempt_open,
            }),
        )
    }
}

/// An entry moved, and the entry added in its place.
#[derive(Serialize, ToSchema)]
pub(crate) struct MovedEntry {
    /// The entry, withdrawn.
    withdrawn: EntryView,
    /// The entry added to the other examination, which has made no attempt.
    added: EntryView,
    /// What the entry withdrawn states and the test of the other examination
    /// does not take, so that the entry added does not state it; for a repeat,
    /// nothing.
    left_out: Vec<LeftOut>,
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
                   published, which the answer discloses once, and in the room the request names, if any, as \
                   adding an entry does. The entry added states the additional time, the values of context \
                   variables, and the scores from elsewhere of the one withdrawn, but for those that the test \
                   there does not take, which the answer names. The request names the attempt of the entry as it \
                   was read, and is refused where the candidate has begun or ended one since. An attempt open at the \
                   move is completed with the responses saved so far, once the kernel answers, which \
                   is no termination: the record of the entry and the report of the examination hold the move. \
                   A moved entry is neither reinstated nor moved again before the entry added is withdrawn or \
                   deleted.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        ("entry" = EntryId, Path, description = "The entry"),
        IdempotencyKey,
    ),
    request_body(content = MoveEntry, content_type = "application/json"),
    responses(
        (status = 200, description = "The entry, withdrawn, and the entry added", body = MovedEntry),
        (status = 403, description = "the staff session or the platform credential lacks `entries:write`, or, to move an entry whose attempt is open, `invigilation:write`: `missing_scope`; or no assignment of the staff member covers the entry, in an examination with rooms, or the room that the request gives an entry without one: `not_assigned`"),
        (status = 409, description = "The entry is waiting: `entry_waiting`; it was moved already: `entry_moved`; its candidate has begun or ended an attempt since it was read: `attempt_changed`; its examination is a draft: `examination_not_published`; it, or the other examination, is closed: `examination_closed`; the candidate record has an entry in the other examination: `entry_exists`; or what the entry takes along, or the test that takes it, was changed meanwhile: `examination_changed`"),
        (status = 422, description = "The reason, the attempt, or whether it was open is missing or not valid, the other examination is unknown or the entry's own, or the item bank lacks the version of its test, named as `/test_version`: `invalid_request`; or the other examination is published and has 999,999 entries: `too_many_entries`"),
        KernelProblems,
    ),
    security(("staff_session" = ["entries:write"]), ("platform_credential" = ["entries:write"])),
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
    if request.attempt_open {
        // The move ends the attempt.
        authorize(state.pool(), organization, actor, Scope::InvigilationWrite).await?;
    }
    let (transaction, _) =
        authorized(state.pool(), organization, actor, Scope::EntriesWrite).await?;
    let named = EntryQuery {
        entries: Some(&[entry]),
        ..EntryQuery::of(examination)
    };
    let between = (examination, request.examination);
    let test = taken_along::read_test(&state, organization, transaction, between, &named).await?;
    let (moved, completion) = act_once(
        &state.database,
        organization,
        actor,
        Access::Scope(Scope::EntriesWrite),
        &once,
        entry.to_string(),
        async |transaction| {
            record(
                transaction,
                (&state, organization, actor),
                (examination, entry),
                &request,
                test.as_ref(),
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
                left_out: Vec::new(),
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
    completion: &Intervention,
) {
    if let Err(error) = completion.carry_out(&state.tenant(organization)).await {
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
/// released. The entry added states what the one withdrawn does, but for what
/// the test of the other examination, `test` where it had to be read, does not
/// take.
async fn record(
    transaction: &mut PgConnection,
    (state, organization, actor): (&ApiState, OrganizationId, Actor),
    (examination, entry): (ExaminationId, EntryId),
    request: &MoveEntry,
    test: Option<&ReadTest>,
) -> Result<Changed<(Json<MovedEntry>, Option<Intervention>)>, ApiError> {
    let (moved, held, other) = movable(transaction, actor, (examination, entry), request).await?;
    let open = moved.attempt.as_ref().filter(|_| moved.open_attempt);
    let completion = match open {
        Some(attempt) => {
            // The follower of the kernel's events finds it completed, and
            // leaves the entry withdrawn.
            let completion = (attempt, Some(AttemptEnd::DeliveryEnded), None);
            entries::update_completed_at(transaction, &[completion]).await?;
            let of = (entry, attempt);
            let stored =
                interventions::insert_for(transaction, organization, of, Cause::Move, actor);
            Some(stored.await?)
        }
        None => None,
    };
    let from = [
        EntryState::Absent,
        EntryState::Refused,
        EntryState::Completed,
        EntryState::Admitted,
        EntryState::Withdrawn,
    ];
    let withdrawn = EntryState::Withdrawn;
    entries::update_state(transaction, &[(entry, withdrawn)], &from).await?;
    score_reports::queue(transaction, &[entry]).await?;
    admission::end_entry_tokens(transaction, &moved).await?;
    let target = request.examination;
    let mut added = entries::insert(
        transaction,
        organization,
        target,
        &[moved.candidate_record],
        request.room.as_ref(),
    )
    .await?;
    let former = slice::from_ref(&moved);
    let left_out =
        taken_along::take_along(transaction, (&held, &other), test, former, &mut added).await?;
    let entered = added.pop().ok_or_else(|| entry_exists(target))?;
    let added = entered.id;
    let view = if other.state == ExaminationState::Published {
        issue(
            transaction,
            state,
            (organization, actor),
            target,
            vec![entered],
        )
        .await?
        .pop()
        .expect("the entry added is issued")
    } else {
        EntryView::new(entered, None)
    };
    let title = String::from(other.settings.title);
    let to = (added, target, title.as_str());
    insert(transaction, (entry, to), &request.reason, open, actor).await?;
    // A withdrawn entry is not ranked (`specs/platform/ranks` "Rank").
    ranks::make_due(transaction, &[examination]).await?;
    rescoring_changes::delete_by_entry(transaction, &[entry]).await?;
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
        left_out,
    };
    Ok(Changed::new(
        (Json(answer), completion),
        AuditRecord::new("entry.move", &entry),
        events,
    )
    .notifying([Subject::Entry(entry)]))
}

/// The entry `entry`, of `examination` of the organisation `transaction` acts
/// for, locked, once `actor` may move it as `request` asks
/// (`specs/platform/entries` "Move refused"), `examination`, and the one it is
/// moved to.
async fn movable(
    transaction: &mut PgConnection,
    actor: Actor,
    (examination, entry): (ExaminationId, EntryId),
    request: &MoveEntry,
) -> Result<(Entry, Examination, Examination), ApiError> {
    let target = request.examination;
    super::lock_each(transaction, &[examination, target], &[]).await?;
    let held = super::load(transaction, examination)
        .await?
        .ok_or_else(|| unknown(examination))?;
    match held.state {
        ExaminationState::Draft => return Err(not_published(examination)),
        ExaminationState::Closed => return Err(closed(examination)),
        ExaminationState::Published => {}
    }
    let other = super::load(transaction, target)
        .await?
        .filter(|_| target != examination)
        .ok_or_else(|| no_other("/examination", target))?;
    if other.state == ExaminationState::Closed {
        return Err(closed(target));
    }
    if let Some(room) = &request.room {
        assignments::rooms_to_give(transaction, actor, target)
            .await?
            .require(Some(room.as_str()))?;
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
    if (&locked.attempt, locked.open_attempt) != (&request.attempt, request.attempt_open) {
        return Err(ApiError::new(
            Code::AttemptChanged,
            format!(
                "the candidate of the entry {entry} has begun or ended an attempt since it was \
                 read, so it is not moved: read it again"
            ),
        ));
    }
    Ok((locked, held, other))
}

/// Records the move of `entry` to the entry `added` of the examination
/// `target`, titled `title`, for `reason`, by `actor`, which completed
/// `attempt`, if one was open. The time is that of the insertion, as of a
/// withdrawal, which stands in the same history.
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
         VALUES (provatia_current_organization(), $1, $2, $3, $4, $5, $6, $7, $8,
                 clock_timestamp())",
    )
    .bind(entry)
    .bind(added)
    .bind(target)
    .bind(title)
    .bind(reason)
    .bind(attempt.map(AttemptId::as_str))
    .bind(actor.kind())
    .bind(actor.id())
    .execute(transaction)
    .await?;
    Ok(())
}

/// The refusal of a request whose member at `field` names `examination`, which
/// is no other examination of the organisation.
pub(super) fn no_other(field: &str, examination: ExaminationId) -> ApiError {
    let detail = format!("no other examination of the organisation is {examination}");
    RequestError::Invalid(vec![InvalidField::new(field, detail)]).into()
}

/// The refusal of a move to `examination`, in which the candidate record
/// has an entry.
fn entry_exists(examination: ExaminationId) -> ApiError {
    ApiError::new(
        Code::EntryExists,
        format!("the candidate record has an entry in the examination {examination}"),
    )
}
