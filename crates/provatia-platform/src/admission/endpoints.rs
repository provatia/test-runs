//! Admission: an invigilator, or a client with `admission:write`, admits a
//! waiting entry, or every waiting entry of an examination. An admitted
//! entry goes on with its open attempt, or waits for its candidate to start
//! one (`admission::candidate`), so an admission asks nothing of the kernel.

use std::collections::{BTreeSet, HashSet};
use std::slice;

use axum::Json;
use axum::extract::State;
use provatia_api::{Members, fingerprint, member};
use serde::Serialize;
use serde_json::json;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;

use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, act_once};
use crate::api::idempotency::IdempotencyKey;
use crate::api::path_id::{PathId, PathIds};
use crate::api::problem::{
    AdmissionWriteAssignedChangeProblems, AdmissionWriteChangeProblems, ApiError, Code,
    EntryRefusal, Problem, ServiceProblems,
};
use crate::examinations::Examination;
use crate::examinations::endpoints::published;
use crate::examinations::entries::endpoints::{
    EntryView, lock_entry, read_entry, read_entry_again,
};
use crate::examinations::entries::{Entry, EntryState};
use crate::examinations::kernel_requests::{self, Asked};
use crate::id::{EntryId, ExaminationId};
use crate::notifications::Subject;
use crate::records::event_type::EventType;
use crate::records::{AuditRecord, Event};
use crate::staff::assignments::{self, Coverage, Room, not_assigned};
use crate::state::ApiState;

/// The entries one request names at most.
const MAX_ENTRIES_NAMED: usize = 1000;

/// A request to admit waiting entries; a request without a body admits every
/// one of the examination.
#[derive(Debug, Default, ToSchema)]
pub(crate) struct AdmitEvery {
    /// The entries to admit, 1 to 1,000, such as those an invigilator sees
    /// waiting; every waiting entry when omitted.
    #[schema(min_items = 1, max_items = 1000, required = false, nullable = false)]
    entries: Option<Vec<EntryId>>,
    /// The room whose waiting entries to admit alone, of 1 to 100
    /// characters; those of every room when omitted.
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
        members.finish(Some(Self { entries, room }))
    }

    /// Those of `waiting` that the request admits, within `covered`, and
    /// the entries it names that it does not admit, with the reason: that
    /// they do not wait, or that the request's assignments do not cover
    /// them.
    fn chosen(&self, waiting: Vec<Entry>, covered: &Coverage) -> (Vec<Entry>, Vec<EntryRefusal>) {
        let rooms = covered.limited_to(self.room.as_ref().map(|room| room.as_str().to_owned()));
        let (within, beyond): (Vec<Entry>, Vec<Entry>) = waiting.into_iter().partition(|entry| {
            rooms
                .as_ref()
                .is_none_or(|rooms| entry.room.as_ref().is_some_and(|room| rooms.contains(room)))
        });
        let Some(named) = &self.entries else {
            return (within, Vec::new());
        };
        let beyond: HashSet<EntryId> = beyond.iter().map(|entry| entry.id).collect();
        let mut absent: BTreeSet<EntryId> = named.iter().copied().collect();
        let chosen = within
            .into_iter()
            .filter(|entry| absent.remove(&entry.id))
            .collect();
        let refused = absent
            .into_iter()
            .map(|entry| {
                let refusal = if beyond.contains(&entry) && self.room.is_none() {
                    not_assigned()
                } else {
                    not_waiting(entry)
                };
                EntryRefusal::new(entry, refusal)
            })
            .collect();
        (chosen, refused)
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
pub(crate) fn not_waiting(entry: EntryId) -> ApiError {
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

/// Why `entry`, which waits in `examination`, is not admitted at `now`:
/// after the end of admission, or once a close is asked for, only to its
/// open attempt.
fn refusal(
    (examination, closing): (&Examination, bool),
    entry: &Entry,
    now: OffsetDateTime,
) -> Option<ApiError> {
    (!entry.open_attempt && (closing || examination.window.closes_at() <= now))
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
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        AdmissionWriteAssignedChangeProblems,
        (status = 404, description = "No entry of an examination of the organisation has the identifiers: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The entry is not waiting: `entry_not_waiting`; or the examination's `closes_at` has passed and the entry has no open attempt: `admission_closed`; or the examination is a draft: `examination_not_published`; or closed: `examination_closed`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The `Idempotency-Key` header is invalid: `invalid_request`, or names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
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
            let now = OffsetDateTime::now_utc();
            if let Some(refused) = refusal((&held_in, closing), &waiting, now) {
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
                   `attempt_open`. A request that names entries admits those alone, and answers with each of \
                   them that is not waiting, with the reason `entry_not_waiting`. A request that names a room \
                   admits the waiting entries of that room alone. In an examination with rooms, an invigilator or a \
                   coordinator who is not an administrator admits the entries their assignments cover alone, and a \
                   named entry beyond them has the reason `not_assigned`. A request may send no body.",
    params(("examination" = ExaminationId, Path, description = "The examination"), IdempotencyKey),
    request_body(content = Option<AdmitEvery>, content_type = "application/json"),
    responses(
        (status = 200, description = "What the admission did", body = AdmittedEvery),
        (status = 400, description = "The path or the body cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        AdmissionWriteChangeProblems,
        (status = 404, description = "No examination of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The examination is a draft: `examination_not_published`; or it is closed: `examination_closed`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "A body is sent and is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The body is invalid: `invalid_request`; or the `Idempotency-Key` header is invalid: `invalid_request`, or names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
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
            let waiting = super::list_waiting(transaction, examination).await?;
            let covered = assignments::coverage(transaction, actor, examination).await?;
            let (chosen, mut not_admitted) = request.chosen(waiting, &covered);
            let now = OffsetDateTime::now_utc();
            let mut admissible = Vec::new();
            for entry in chosen {
                let refused = if entry.open_attempt {
                    Some(attempt_open(entry.id))
                } else {
                    refusal((&held_in, closing), &entry, now)
                };
                match refused {
                    Some(refused) => not_admitted.push(EntryRefusal::new(entry.id, refused)),
                    None => admissible.push(entry),
                }
            }
            let named: Vec<EntryId> = admissible.iter().map(|entry| entry.id).collect();
            let admitted = super::admit(transaction, &named).await?;
            admissible.retain(|entry| admitted.contains(&entry.id));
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
    description = "Returns the entry to the state it had before it waited, `absent`, `completed`, or `admitted` while \
                   its attempt is open in another browser, and ends the entry token it waited with. The candidate \
                   may enter the access code again.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        ("entry" = EntryId, Path, description = "The entry, waiting"),
        IdempotencyKey,
    ),
    responses(
        (status = 200, description = "The entry, refused", body = EntryView),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        AdmissionWriteAssignedChangeProblems,
        (status = 404, description = "No entry of an examination of the organisation has the identifiers: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The entry is not waiting: `entry_not_waiting`; or the examination is a draft: `examination_not_published`; or closed: `examination_closed`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The `Idempotency-Key` header is invalid: `invalid_request`, or names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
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
