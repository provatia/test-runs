//! Withdrawals of entries and their reinstatements: an entry whose candidate
//! will not sit, or whose result does not stand, leaves the examination with
//! its access code, its rank, and its score reports, and comes back as it was.
//! Until the close whoever changes the examination asks for either, and from
//! then on whoever releases its results, with a reason
//! (`specs/platform/entries` "Withdrawal after the close"). The module owns
//! the table `entry_withdrawals`.

use std::time::Duration;

use axum::Json;
use axum::extract::State;
use provatia_api::{InvalidField, Members, RequestError, fingerprint, member};
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::ExaminationState;
use super::endpoints::{not_published, unknown};
use super::entries::endpoints::{EntryView, lock_entry, read_entry, read_entry_again};
use super::entries::{self, Entry, EntryState};
use super::moves::moved_to;
use crate::access::Scope;
use crate::admission;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, act_once, held_scopes};
use crate::api::idempotency::IdempotencyKey;
use crate::api::path_id::PathIds;
use crate::api::problem::{ApiError, Code};
use crate::cohort_scoring;
use crate::database::organization_transaction;
use crate::id::{EntryId, ExaminationId};
use crate::notifications::Subject;
use crate::queue::{self, Kind};
use crate::records::event_type::EventType;
use crate::records::{Actor, AuditRecord, Event};
use crate::results::{ranks, rescoring_changes};
use crate::score_reports;
use crate::state::ApiState;

/// The characters a reason holds at most.
const MAX_REASON_CHARACTERS: usize = 500;

/// A withdrawal of an entry, or its reinstatement.
#[derive(Debug, Clone, Serialize, ToSchema, sqlx::FromRow)]
pub(crate) struct Withdrawal {
    /// The entry.
    #[sqlx(rename = "entry_id")]
    #[serde(skip)]
    #[schema(ignore)]
    pub(crate) entry: EntryId,
    /// Which of the two: `entry.withdrawn` or `entry.reinstated`.
    #[serde(rename = "type")]
    #[sqlx(rename = "event_type")]
    #[schema(value_type = String)]
    pub(crate) kind: EventType,
    /// Who asked for it: the identifier of a staff member or of a platform
    /// credential.
    #[sqlx(flatten)]
    #[schema(value_type = String)]
    pub(crate) actor: Actor,
    /// When.
    #[serde(with = "time::serde::rfc3339")]
    pub(crate) occurred_at: OffsetDateTime,
    /// Why, which one after the close always says.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(crate) reason: Option<String>,
}

/// The withdrawals and the reinstatements of `entries`, of the organisation
/// `transaction` acts for, in the order they were made.
pub(crate) async fn list(
    transaction: &mut PgConnection,
    entries: &[EntryId],
) -> Result<Vec<Withdrawal>, sqlx::Error> {
    sqlx::query_as(
        "SELECT entry_id, event_type, reason, actor, actor_id, occurred_at
         FROM entry_withdrawals WHERE entry_id = ANY($1)
         ORDER BY occurred_at, entry_id",
    )
    .bind(entries)
    .fetch_all(transaction)
    .await
}

/// Why an entry is withdrawn, reinstated, or moved, or a question annulled, as
/// `value` states it.
pub(crate) fn reason(value: &Value) -> Result<String, String> {
    member::lines(value, MAX_REASON_CHARACTERS)
}

/// A request to withdraw an entry or to reinstate it.
#[derive(Debug, Default, ToSchema)]
struct EntryReason {
    /// Why, in 1 to 500 characters, none a control character but tabs and line
    /// breaks; it is required once the examination is closed.
    #[schema(required = false, nullable = false, min_length = 1, max_length = 500)]
    reason: Option<String>,
}

impl EntryReason {
    /// The request `members` hold, if it has a body.
    fn read(members: Option<Members<ApiError>>) -> Result<Self, ApiError> {
        let Some(mut members) = members else {
            return Ok(Self::default());
        };
        let reason = members.optional("reason", reason);
        members.finish(Some(Self { reason }))
    }
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/entries/{entry}/withdrawal",
    operation_id = "withdraw_entry",
    tag = "examinations",
    summary = "Withdraw an entry",
    description = "Withdraws an entry that neither waits nor has an open attempt, one admitted whose candidate has \
                   not started included: of a published examination at a request with `entries:write`, and of \
                   a closed one, whether its result is released or not, at one with `results:release`, which gives \
                   the reason. From then on its access code is refused, its entry token too, it leaves the rank and \
                   the score board, and its score report is withdrawn within 60 seconds, until the entry is \
                   reinstated. A review its candidate has open goes on until its candidate session token ends, and \
                   cohort scores written before stay until they are computed again. Its results stay and say that \
                   it is withdrawn, and by whom, when, and why. A withdrawn entry is answered as it is, unless \
                   the request gives another reason. A request may send no body.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        ("entry" = EntryId, Path, description = "The entry"),
        IdempotencyKey,
    ),
    request_body(content = Option<EntryReason>, content_type = "application/json"),
    responses(
        (status = 200, description = "The entry, withdrawn", body = EntryView),
        (status = 403, description = "the staff session or the platform credential lacks `entries:write`, or for a closed examination `results:release`: `missing_scope`; or no assignment of the staff member covers the entry, in an examination with rooms: `not_assigned`"),
        (status = 409, description = "An attempt of the entry is open: `attempt_open`; the entry is waiting: `entry_waiting`; it was moved to another examination, where its candidate's entry is not withdrawn: `entry_moved`; it is withdrawn already, for another reason than the request gives: `entry_withdrawn`; the examination is a draft, whose entries are deleted: `examination_not_published`; or it was closed as the request was made: `examination_changed`"),
        (status = 422, description = "The reason is outside its bounds, or missing in a closed examination: `invalid_request`"),
    ),
    security(("staff_session" = ["entries:write"]), ("platform_credential" = ["entries:write"]), ("staff_session" = ["results:release"]), ("platform_credential" = ["results:release"])),
)]
pub(crate) async fn withdraw(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    PathIds(examination, entry): PathIds<ExaminationId, EntryId>,
    members: Result<Option<Members<ApiError>>, ApiError>,
) -> Result<Json<EntryView>, ApiError> {
    let of = (examination, entry);
    let asked = EntryReason::read(members?)?;
    let reason = asked.reason.clone();
    act(
        &state,
        &authenticated,
        key,
        of,
        ("withdraw entry", asked),
        async |transaction, held| {
            if held.state == EntryState::Withdrawn {
                if moved_to(transaction, entry).await?.is_some() {
                    return Err(ApiError::new(
                        Code::EntryMoved,
                        format!("the entry {entry} was moved to another examination, so it is not withdrawn"),
                    ));
                }
                let made = list(transaction, &[entry]).await?;
                if reason.is_some() && made.last().is_none_or(|last| last.reason != reason) {
                    return Err(ApiError::new(
                        Code::EntryWithdrawn,
                        format!("the entry {entry} is withdrawn already, for another reason"),
                    ));
                }
                return Ok(None);
            }
            if held.open_attempt {
                return Err(ApiError::new(
                    Code::AttemptOpen,
                    format!("an attempt of the entry {entry} is open, so it is not withdrawn"),
                ));
            }
            let to = EntryState::Withdrawn;
            let from = [
                EntryState::Absent,
                EntryState::Refused,
                EntryState::Completed,
                EntryState::Admitted,
            ];
            if entries::update_state(transaction, &[(entry, to)], &from)
                .await?
                .is_empty()
            {
                return Err(ApiError::new(
                    Code::EntryWaiting,
                    format!("the entry {entry} is waiting for admission, so it is not withdrawn"),
                ));
            }
            // The browser admitted before its candidate's start starts nothing,
            // and one that reads the entry reads it no longer.
            admission::end_entry_tokens(transaction, held).await?;
            cohort_scoring::make_awaited_due(transaction, &[examination]).await?;
            Ok(Some(to))
        },
    )
    .await
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/entries/{entry}/reinstatement",
    operation_id = "reinstate_entry",
    tag = "examinations",
    summary = "Reinstate a withdrawn entry",
    description = "Takes the withdrawal of an entry back, with the scope and the reason the withdrawal itself would \
                   need now: the entry is `completed` when it has made an attempt, which it keeps with its result, \
                   its release, and its place in the rank, and `absent` otherwise, its access code is accepted \
                   again, and a score report is issued again, under another number. An entry that is not withdrawn \
                   is answered as it is. A request may send no body.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        ("entry" = EntryId, Path, description = "The entry"),
        IdempotencyKey,
    ),
    request_body(content = Option<EntryReason>, content_type = "application/json"),
    responses(
        (status = 200, description = "The entry, reinstated", body = EntryView),
        (status = 403, description = "the staff session or the platform credential lacks `entries:write`, or for a closed examination `results:release`: `missing_scope`; or no assignment of the staff member covers the entry, in an examination with rooms: `not_assigned`"),
        (status = 409, description = "The entry was moved to another examination, where its candidate's entry is not withdrawn: `entry_moved`; the examination is a draft: `examination_not_published`; or it was closed as the request was made: `examination_changed`"),
        (status = 422, description = "The reason is outside its bounds, or missing in a closed examination: `invalid_request`"),
    ),
    security(("staff_session" = ["entries:write"]), ("platform_credential" = ["entries:write"]), ("staff_session" = ["results:release"]), ("platform_credential" = ["results:release"])),
)]
pub(crate) async fn reinstate(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    PathIds(examination, entry): PathIds<ExaminationId, EntryId>,
    members: Result<Option<Members<ApiError>>, ApiError>,
) -> Result<Json<EntryView>, ApiError> {
    let of = (examination, entry);
    let asked = ("reinstate entry", EntryReason::read(members?)?);
    act(&state, &authenticated, key, of, asked, async |transaction, held| {
        if held.state != EntryState::Withdrawn {
            return Ok(None);
        }
        if moved_to(transaction, entry).await?.is_some() {
            return Err(ApiError::new(
                Code::EntryMoved,
                format!("the entry {entry} was moved to another examination, so it is not reinstated"),
            ));
        }
        // An entry with an open attempt is not withdrawn, so each it has made
        // is completed.
        let to = if held.attempts > 0 {
            EntryState::Completed
        } else {
            EntryState::Absent
        };
        entries::update_state(transaction, &[(entry, to)], &[held.state]).await?;
        if to == EntryState::Completed {
            // A release at completion since the withdrawal left it out.
            queue::insert_after(transaction, Kind::Releases, Duration::ZERO).await?;
        }
        cohort_scoring::make_due_with(transaction, examination, entry).await?;
        Ok(Some(to))
    })
    .await
}

/// Withdraws or reinstates `entry`, of `examination`, once for the request
/// `name` with `key`, for the reason it gives, as `make` does, which returns
/// the state it leaves the entry in, or `None` when the entry is already as
/// the request asks.
async fn act(
    state: &ApiState,
    authenticated: &Authenticated,
    key: IdempotencyKey,
    (examination, entry): (ExaminationId, EntryId),
    (name, EntryReason { reason }): (&'static str, EntryReason),
    make: impl AsyncFnOnce(&mut PgConnection, &Entry) -> Result<Option<EntryState>, ApiError>,
) -> Result<Json<EntryView>, ApiError> {
    let once = key.of(fingerprint(
        name,
        &[
            examination.uuid().as_bytes(),
            entry.uuid().as_bytes(),
            reason.as_deref().unwrap_or_default().as_bytes(),
        ],
    ));
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let found = super::load(&mut transaction, examination).await?;
    let was_closed = (found.as_ref()).is_some_and(|found| found.state == ExaminationState::Closed);
    // Either scope learns that the examination is gone.
    let scope = if was_closed
        || found.is_none()
            && (held_scopes(&mut transaction, actor).await?).contains(&Scope::ResultsRelease)
    {
        Scope::ResultsRelease
    } else {
        Scope::EntriesWrite
    };
    transaction.commit().await?;
    act_once(
        &state.database,
        organization,
        actor,
        Access::Scope(scope),
        &once,
        entry.to_string(),
        async |transaction| {
            let held_in = super::lock_shared(transaction, examination)
                .await?
                .ok_or_else(|| unknown(examination))?;
            match held_in.state {
                ExaminationState::Draft => return Err(not_published(examination)),
                // The scope checked is that of a published examination.
                ExaminationState::Closed if !was_closed => {
                    return Err(ApiError::new(
                        Code::ExaminationChanged,
                        format!("the examination {examination} was closed as the request was made"),
                    ));
                }
                ExaminationState::Closed if reason.is_none() => {
                    return Err(RequestError::Invalid(vec![InvalidField::new(
                        "/reason",
                        "is required once the examination is closed",
                    )])
                    .into());
                }
                ExaminationState::Closed | ExaminationState::Published => {}
            }
            let held = lock_entry(transaction, actor, examination, entry).await?;
            let Some(to) = make(transaction, &held).await? else {
                return Ok(Changed::unchanged(Json(EntryView::new(held, None))));
            };
            let (action, kind) = if to == EntryState::Withdrawn {
                ("entry.withdraw", EventType::EntryWithdrawn)
            } else {
                ("entry.reinstate", EventType::EntryReinstated)
            };
            insert(transaction, (entry, kind), reason.as_deref(), actor).await?;
            score_reports::queue(transaction, &[entry]).await?;
            ranks::make_due(transaction, &[examination]).await?;
            if to == EntryState::Withdrawn {
                rescoring_changes::delete_by_entry(transaction, &[entry]).await?;
            }
            let event = Event {
                kind,
                resource: entry.to_string(),
                state: json!({ "examination": examination, "state": to }),
            };
            Ok(Changed::new(
                Json(read_entry(transaction, examination, entry).await?),
                AuditRecord::new(action, &entry),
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

/// Records that `actor` withdrew or reinstated `entry`, as `kind` says, for
/// `reason`, if one was given. The time is that of the insertion, once the
/// entry is locked: by the time its transaction began, a request that waited
/// for another would stand before it in the history it follows.
async fn insert(
    transaction: &mut PgConnection,
    (entry, kind): (EntryId, EventType),
    reason: Option<&str>,
    actor: Actor,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO entry_withdrawals (organization_id, entry_id, event_type, reason, actor,
                                        actor_id, occurred_at)
         VALUES (provatia_current_organization(), $1, $2, $3, $4, $5, clock_timestamp())",
    )
    .bind(entry)
    .bind(kind)
    .bind(reason)
    .bind(actor.kind())
    .bind(actor.id())
    .execute(transaction)
    .await?;
    Ok(())
}
