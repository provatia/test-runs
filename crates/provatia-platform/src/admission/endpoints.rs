//! Admission: an invigilator, or a client with `admission:write`, admits a
//! waiting entry, or every waiting entry of an examination. An admitted
//! entry goes on with its open attempt, or waits for its candidate to start
//! one (`admission::candidate`), so an admission asks nothing of the kernel.

use std::collections::BTreeSet;
use std::slice;

use axum::Json;
use axum::extract::State;
use provatia_api::{Members, fingerprint, member};
use serde::Serialize;
use serde_json::json;
use sqlx::PgConnection;
use utoipa::ToSchema;

use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, act_once};
use crate::api::idempotency::IdempotencyKey;
use crate::api::path_id::{PathId, PathIds};
use crate::api::problem::{ApiError, Code, ENTRY_NOT_ASSIGNED, EntryRefusal};
use crate::examinations::Examination;
use crate::examinations::endpoints::published;
use crate::examinations::entries::endpoints::{
    EntryView, lock_entry, read_entry, read_entry_again,
};
use crate::examinations::entries::{self, Entry, EntryQuery, EntryState};
use crate::examinations::kernel_requests::{self, Asked};
use crate::id::{EntryId, ExaminationId};
use crate::notifications::Subject;
use crate::records::event_type::EventType;
use crate::records::{AuditRecord, Event};
use crate::staff::assignments::{self, Coverage, Room, not_assigned};
use crate::state::ApiState;

/// The entries one request names at most.
const MAX_ENTRIES_NAMED: usize = 1000;

/// A request to admit waiting entries, those it names or those of a room; a
/// request without a body admits every one of the examination.
#[derive(Debug, Default, ToSchema)]
struct AdmitEvery {
    /// The entries to admit, 1 to 1,000, such as those an invigilator sees
    /// waiting, whatever room each is in by then.
    #[schema(min_items = 1, max_items = 1000, required = false, nullable = false)]
    entries: Option<Vec<EntryId>>,
    /// The room whose waiting entries to admit, of 1 to 100 characters, in a
    /// request that names no entries.
    #[schema(value_type = Option<String>, required = false, nullable = false, min_length = 1, max_length = 100)]
    room: Option<Room>,
}

impl AdmitEvery {
    /// The request `members` hold, if the request has a body.
    fn read(members: Option<Members<ApiError>>) -> Result<Self, ApiError> {
        let Some(mut members) = members else {
            return Ok(Self::default());
        };
        let entries = members.optional_list("entries", 1..=MAX_ENTRIES_NAMED, member::identifier);
        let room = members.optional("room", member::parsed);
        if entries.is_some() && room.is_some() {
            members.fault("room", "must not stand beside entries");
        }
        members.finish(Some(Self { entries, room }))
    }

    /// The entries of `examination` that the request names, or those that
    /// wait, in its room when it names one, within `covered`; each locked
    /// until `transaction` ends.
    async fn lock_asked(
        &self,
        transaction: &mut PgConnection,
        examination: ExaminationId,
        covered: &Coverage,
    ) -> Result<Vec<Entry>, sqlx::Error> {
        let of_examination = EntryQuery::of(examination);
        if let Some(named) = &self.entries {
            entries::lock_each(transaction, named).await?;
            let query = EntryQuery {
                entries: Some(named),
                ..of_examination
            };
            return entries::list(transaction, &query).await;
        }
        let rooms = covered.limited_to(self.room.as_ref().map(|room| room.as_str().to_owned()));
        entries::lock_in_state(transaction, examination, EntryState::Waiting).await?;
        let query = EntryQuery {
            state: Some(EntryState::Waiting),
            rooms: rooms.as_deref(),
            ..of_examination
        };
        entries::list(transaction, &query).await
    }
}

/// What an admission of every waiting entry did: a repeat with the
/// idempotency key of a request that completed admits none, and answers
/// with none admitted and none refused.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct AdmittedEvery {
    /// The entries the request admitted.
    admitted: usize,
    /// Each waiting entry the request did not admit, and each it names that
    /// is not waiting, with its reason.
    not_admitted: Vec<EntryRefusal>,
}

/// The refusal of an entry that is not waiting.
fn not_waiting(entry: EntryId) -> ApiError {
    ApiError::new(
        Code::EntryNotWaiting,
        format!("the entry {entry} is not waiting for admission"),
    )
}

/// The refusal of an entry that would start an attempt after the end of
/// admission.
pub(crate) fn admission_closed(entry: EntryId) -> ApiError {
    ApiError::new(
        Code::AdmissionClosed,
        format!(
            "admission to the examination has ended, and the entry {entry} has no open attempt"
        ),
    )
}

/// The refusal of an admission of every waiting entry to admit one whose
/// attempt is open, which moves the attempt to another browser.
fn attempt_open(entry: EntryId) -> ApiError {
    ApiError::new(
        Code::AttemptOpen,
        format!(
            "an attempt of the entry {entry} is open in another browser, so it is admitted on \
             its own"
        ),
    )
}

/// Why `entry`, which waits in `examination`, is not admitted: after the end
/// of admission, or once a close is asked for, only to its open attempt.
fn refusal((examination, closing): (&Examination, bool), entry: &Entry) -> Option<ApiError> {
    let window = examination.settings.window_in(entry.room.as_deref());
    (!entry.open_attempt && (closing || window.closes_at() <= examination.read_at))
        .then(|| admission_closed(entry.id))
}

/// The published examination `examination`, of the organisation
/// `transaction` acts for, and whether its close is asked for.
async fn admitting(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<(Examination, bool), ApiError> {
    let held_in = published(transaction, examination).await?;
    let closing = kernel_requests::load_any(transaction, examination, Asked::Close).await?;
    Ok((held_in, closing))
}

/// The event that `entry`, of `examination`, was admitted.
fn admitted_event(examination: ExaminationId, entry: &Entry) -> Event {
    let mut state = json!({ "examination": examination, "state": EntryState::Admitted });
    if let Some(attempt) = entry.attempt.as_ref().filter(|_| entry.open_attempt) {
        state["attempt"] = json!(attempt);
    }
    Event {
        kind: EventType::EntryAdmitted,
        resource: entry.id.to_string(),
        state,
    }
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/entries/{entry}/admission",
    operation_id = "admit_entry",
    tag = "examinations",
    summary = "Admit a waiting entry",
    description = "Makes the entry admitted: its candidate starts an attempt with `POST /v1/entry/attempts`, \
                   or goes on with the one open, in the browser the entry waited in.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        ("entry" = EntryId, Path, description = "The entry, waiting"),
        IdempotencyKey,
    ),
    responses(
        (status = 200, description = "The entry, admitted", body = EntryView),
        (status = 403, description = ENTRY_NOT_ASSIGNED),
        (status = 409, description = "The entry is not waiting: `entry_not_waiting`; or the examination's `closes_at` has passed and the entry has no open attempt: `admission_closed`; or the examination is a draft: `examination_not_published`; or closed: `examination_closed`"),
    ),
    security(("staff_session" = ["admission:write"]), ("platform_credential" = ["admission:write"])),
)]
pub(crate) async fn admit_entry(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    PathIds(examination, entry): PathIds<ExaminationId, EntryId>,
) -> Result<Json<EntryView>, ApiError> {
    let once = key.of(fingerprint(
        "admit entry",
        &[examination.uuid().as_bytes(), entry.uuid().as_bytes()],
    ));
    let actor = authenticated.actor();
    act_once(
        &state.database,
        authenticated.organization(),
        actor,
        Access::Scope(Scope::AdmissionWrite),
        &once,
        entry.to_string(),
        async |transaction| {
            let (held_in, closing) = admitting(transaction, examination).await?;
            let waiting = lock_entry(transaction, actor, examination, entry).await?;
            if waiting.state != EntryState::Waiting {
                return Err(not_waiting(entry));
            }
            if let Some(refused) = refusal((&held_in, closing), &waiting) {
                return Err(refused);
            }
            super::admit(transaction, slice::from_ref(&entry)).await?;
            // An admission changes no attempt of the entry, which its event names.
            Ok(Changed::new(
                read_entry(transaction, examination, entry).await?,
                AuditRecord::new("entry.admit", &entry),
                vec![admitted_event(examination, &waiting)],
            )
            .notifying([Subject::Entry(entry)]))
        },
        async |transaction| read_entry_again(transaction, actor, examination, entry).await,
    )
    .await
    .map(Json)
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/admission",
    operation_id = "admit_every_waiting_entry",
    tag = "examinations",
    summary = "Admit every waiting entry",
    description = "Admits each waiting entry of the examination with no open attempt, as an admission of that \
                   entry alone does, and answers with the number admitted and each waiting entry not admitted, \
                   with the code, the detail, and the errors of the problem its own admission would have been \
                   answered with. A repeat with the idempotency key of a request that completed admits none of \
                   the entries waiting then, and answers so. An entry that waits while its attempt is open, \
                   whose admission moves the attempt to another browser, is left waiting with the reason \
                   `attempt_open`. A request that names entries admits those alone, whatever room each is in, and \
                   answers with each of them that is not waiting, with the reason `entry_not_waiting`. A request \
                   that names a room, and no entries, admits the waiting entries of that room alone. In an \
                   examination with rooms, an invigilator or a coordinator who is not an administrator admits the \
                   entries their assignments cover alone, and a named entry beyond them has the reason \
                   `not_assigned`. A request may send no body.",
    params(("examination" = ExaminationId, Path, description = "The examination"), IdempotencyKey),
    request_body(content = Option<AdmitEvery>, content_type = "application/json"),
    responses(
        (status = 200, description = "What the admission did", body = AdmittedEvery),
        (status = 409, description = "The examination is a draft: `examination_not_published`; or it is closed: `examination_closed`"),
    ),
    security(("staff_session" = ["admission:write"]), ("platform_credential" = ["admission:write"])),
)]
pub(crate) async fn admit_every(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    PathId(examination): PathId<ExaminationId>,
    members: Result<Option<Members<ApiError>>, ApiError>,
) -> Result<Json<AdmittedEvery>, ApiError> {
    let request = AdmitEvery::read(members?)?;
    let once = key.of(fingerprint(
        "admit every waiting entry",
        &[
            examination.uuid().as_bytes(),
            json!(request.entries).to_string().as_bytes(),
            request.room.as_ref().map_or("", Room::as_str).as_bytes(),
        ],
    ));
    let actor = authenticated.actor();
    act_once(
        &state.database,
        authenticated.organization(),
        actor,
        Access::Scope(Scope::AdmissionWrite),
        &once,
        examination.to_string(),
        async |transaction| {
            let (held_in, closing) = admitting(transaction, examination).await?;
            let covered = assignments::coverage(transaction, actor, examination).await?;
            let asked = request
                .lock_asked(transaction, examination, &covered)
                .await?;
            // Those it names that are no entries of the examination.
            let mut unknown: BTreeSet<EntryId> =
                request.entries.iter().flatten().copied().collect();
            let mut admissible = Vec::new();
            let mut not_admitted = Vec::new();
            for entry in asked {
                unknown.remove(&entry.id);
                let refused = if !covered.covers(entry.room.as_deref()) {
                    Some(not_assigned())
                } else if entry.state != EntryState::Waiting {
                    Some(not_waiting(entry.id))
                } else if entry.open_attempt {
                    Some(attempt_open(entry.id))
                } else {
                    refusal((&held_in, closing), &entry)
                };
                match refused {
                    Some(refused) => not_admitted.push(EntryRefusal::new(entry.id, refused)),
                    None => admissible.push(entry),
                }
            }
            not_admitted.extend(
                unknown
                    .into_iter()
                    .map(|entry| EntryRefusal::new(entry, not_waiting(entry))),
            );
            let admitted: Vec<EntryId> = admissible.iter().map(|entry| entry.id).collect();
            super::admit(transaction, &admitted).await?;
            let records = admissible
                .iter()
                .map(|entry| AuditRecord::new("entry.admit", &entry.id))
                .collect();
            let events = admissible
                .iter()
                .map(|entry| admitted_event(examination, entry))
                .collect();
            let report = AdmittedEvery {
                admitted: admissible.len(),
                not_admitted,
            };
            Ok(Changed::of_each(Json(report), records, events)
                .notifying(admissible.iter().map(|entry| Subject::Entry(entry.id))))
        },
        async |_| {
            Ok(Json(AdmittedEvery {
                admitted: 0,
                not_admitted: Vec::new(),
            }))
        },
    )
    .await
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/entries/{entry}/refusal",
    operation_id = "refuse_entry",
    tag = "examinations",
    summary = "Refuse a waiting entry",
    description = "Ends the entry token the entry waited with, and makes the entry `refused`, or, where it has made \
                   an attempt, `completed`, or `admitted` while that is open in another browser. The candidate may \
                   enter the access code again.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        ("entry" = EntryId, Path, description = "The entry, waiting"),
        IdempotencyKey,
    ),
    responses(
        (status = 200, description = "The entry, refused", body = EntryView),
        (status = 403, description = ENTRY_NOT_ASSIGNED),
        (status = 409, description = "The entry is not waiting: `entry_not_waiting`; or the examination is a draft: `examination_not_published`; or closed: `examination_closed`"),
    ),
    security(("staff_session" = ["admission:write"]), ("platform_credential" = ["admission:write"])),
)]
pub(crate) async fn refuse(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    PathIds(examination, entry): PathIds<ExaminationId, EntryId>,
) -> Result<Json<EntryView>, ApiError> {
    let once = key.of(fingerprint(
        "refuse entry",
        &[examination.uuid().as_bytes(), entry.uuid().as_bytes()],
    ));
    let actor = authenticated.actor();
    act_once(
        &state.database,
        authenticated.organization(),
        actor,
        Access::Scope(Scope::AdmissionWrite),
        &once,
        entry.to_string(),
        async |transaction| {
            published(transaction, examination).await?;
            let waiting = lock_entry(transaction, actor, examination, entry).await?;
            let refused_to = super::refuse(transaction, slice::from_ref(&waiting))
                .await?
                .pop()
                .map(|(_, state)| state)
                .ok_or_else(|| not_waiting(entry))?;
            let refused = read_entry(transaction, examination, entry).await?;
            Ok(Changed::new(
                Json(refused),
                AuditRecord::new("entry.refuse", &entry),
                vec![super::refused_event(examination, entry, refused_to)],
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
