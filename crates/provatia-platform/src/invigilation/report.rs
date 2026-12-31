//! The report of a closed examination, or of a room of it once nobody there
//! can write any more: its attendance list, what happened in it in the order
//! of time, and the signatures of its staff, each with whether the report
//! still holds what was signed. A signature records the SHA-256 digest of the
//! report its signer read, without its signatures, the names of its staff, and
//! the entries that moves added to other examinations, so that neither another
//! name of a staff member nor anything outside a room touches what was signed
//! of it. The module owns the table `report_signatures`.

use std::collections::{HashMap, HashSet};

use aws_lc_rs::digest::{SHA256, digest};
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use provatia_api::{EntityTag, IfMatch, Members, Tagged, fingerprint};
use provatia_kernel_client::AttemptId;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use sqlx::types::Json as Held;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::breaks::{self, EntryBreak};
use super::incidents::{self, Incident, IncidentQuery};
use super::interventions::{self, Act, liftings};
use super::observation::RoomFilter;
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, act_once, authorize, authorized};
use crate::api::idempotency::IdempotencyKey;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, Code};
use crate::examinations::endpoints::found;
use crate::examinations::entries::{self, EntryState};
use crate::examinations::moves::{self, Move};
use crate::examinations::{self, ExaminationState, closing, withdrawals};
use crate::id::{EntryId, ExaminationId, StaffMemberId};
use crate::records::event_type::EventType;
use crate::records::{self, Actor, AuditQuery, AuditRecord};
use crate::staff::assignments::{self, InRoom, Room};
use crate::state::ApiState;

/// The report of an examination, or of one of its rooms.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct Report {
    /// The examination.
    examination: ExaminationId,
    /// Its title.
    title: String,
    /// The room it is of, unless it is of the whole examination.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    room: Option<String>,
    /// The entries, in the order of their numbers.
    attendance: Vec<Attended>,
    /// What happened, in the order of time.
    happenings: Vec<Occurrence>,
    /// The staff members who did something that happened, by their names, but
    /// for those whose names were removed.
    staff: Vec<Named>,
    /// The signatures of its staff, in the order they were made; the report
    /// of the whole examination holds those of its rooms too.
    signatures: Vec<Signature>,
}

/// An entry of the attendance list.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
struct Attended {
    /// The entry.
    entry: EntryId,
    /// Its number.
    #[schema(required = true)]
    number: Option<i32>,
    /// Its room, if it has one.
    #[schema(required = true)]
    room: Option<String>,
    /// Its state.
    state: EntryState,
    /// Each of its attempts, in order.
    attempts: Vec<AttemptTimes>,
    /// The examination it was moved to, if it was.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    moved_to: Option<MovedTo>,
    /// Its candidate's name, to a reader with `candidates:read`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    name: Option<String>,
    /// Its candidate's reference, to a reader with `candidates:read`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    reference: Option<String>,
}

/// An attempt of the attendance list.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
struct AttemptTimes {
    /// The attempt, in the kernel.
    #[schema(value_type = crate::id::AttemptId)]
    attempt: AttemptId,
    /// When it started.
    #[serde(with = "time::serde::rfc3339")]
    started_at: OffsetDateTime,
    /// When it was completed, unless it was not.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(value_type = Option<String>, format = DateTime, required = true)]
    completed_at: Option<OffsetDateTime>,
    /// The QTI identifiers of its sections that a failure of their CAT engine
    /// ended early; absent when there is none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
    sections_cut_short: Vec<String>,
}

/// The examination an entry was moved to.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
struct MovedTo {
    /// The examination.
    examination: ExaminationId,
    /// Its title.
    title: String,
}

/// Something that happened in the examination.
#[derive(Debug, Clone, Serialize, ToSchema)]
struct Occurrence {
    /// What: `start_code.released`, `entry.refused`, `attempt.suspended`, `attempt.resumed`,
    /// `attempt.time_granted`, `attempt.terminated`,
    /// `attempt.termination_lifted`, `attempt.cut_off` for a time in which
    /// nothing was heard of the candidate, `break.taken`, `incident.recorded`,
    /// `entry.withdrawn`, `entry.reinstated`, `entry.moved`, or
    /// `examination.closed` for a close that a request asked for: once for the
    /// examination, and once for each attempt that it ended.
    #[serde(rename = "type")]
    kind: &'static str,
    /// When; for a break, when it started, and for a time in which nothing
    /// was heard of the candidate, since when.
    #[serde(with = "time::serde::rfc3339")]
    occurred_at: OffsetDateTime,
    /// Who: the identifier of a staff member or of a platform credential,
    /// `assessment_platform` for what it did by itself, or `candidate` for a
    /// break and for a time in which nothing was heard of them.
    actor: String,
    /// The entry it concerns, if one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    entry: Option<EntryId>,
    /// The attempt it concerns, if one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = crate::id::AttemptId, required = false)]
    attempt: Option<AttemptId>,
    /// The timed unit given time.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    unit: Option<String>,
    /// The seconds given.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    seconds: Option<i32>,
    /// When the break ended, or until when nothing was heard of the
    /// candidate: until their next request, or the suspension or the end of
    /// the attempt that came first.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    ended_at: Option<OffsetDateTime>,
    /// What ended the break: `candidate`; `kernel`, at the limit of breaks or
    /// at an end of the attempt; the identifier of the staff member or of the
    /// platform credential who resumed, suspended, or terminated the
    /// attempt; or `assessment_platform`, as at the close. `candidate`, where
    /// they were heard again, or absent, where a suspension or the end of the
    /// attempt came first.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    ended_by: Option<String>,
    /// Why the entry was withdrawn or reinstated, if the request said so, or
    /// its attempt terminated or that lifted.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    stated_reason: Option<String>,
    /// The incident.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    incident: Option<Incident>,
    /// The move.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    moved: Option<Move>,
}

/// A staff member by name.
#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
struct Named {
    /// The staff member.
    #[sqlx(rename = "staff_member_id")]
    id: StaffMemberId,
    /// Their display name.
    #[sqlx(rename = "display_name")]
    name: String,
}

/// A signature of the report.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct Signature {
    /// The staff member who signed.
    staff_member: StaffMemberId,
    /// The display name they had as they signed.
    name: String,
    /// When.
    #[serde(with = "time::serde::rfc3339")]
    signed_at: OffsetDateTime,
    /// The room whose report they signed, unless it was the whole.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    room: Option<String>,
    /// Whether the report still holds what was signed.
    current: bool,
}

impl Report {
    /// The report with the entity tag of what a signature of it is of.
    fn tagged(self) -> Tagged<Self> {
        let tag = EntityTag::of_digest(&self.digest(self.room.as_deref()));
        Tagged::new(tag, self)
    }

    /// The SHA-256 digest of what the report holds of `room`, or of all it
    /// holds, without its signatures, the names of its staff, and the entries
    /// that moves added to other examinations, which may be deleted there.
    fn digest(&self, room: Option<&str>) -> [u8; 32] {
        let attendance: Vec<Attended> = self
            .attendance
            .iter()
            .filter(|attended| room.is_none() || attended.room.as_deref() == room)
            .cloned()
            .collect();
        let entries: HashSet<EntryId> = attendance.iter().map(|attended| attended.entry).collect();
        let happenings: Vec<Occurrence> = self
            .happenings
            .iter()
            .filter(
                |happening| match (happening.entry, room, &happening.incident) {
                    (Some(entry), ..) => entries.contains(&entry),
                    (None, None, _) => true,
                    (None, Some(_), None) => false,
                    // Of that room, or of the whole examination.
                    (None, Some(room), Some(incident)) => {
                        incident.room.as_deref().is_none_or(|of| of == room)
                    }
                },
            )
            .cloned()
            .map(|mut happening| {
                if let Some(moved) = &mut happening.moved {
                    moved.to_entry = None;
                }
                happening
            })
            .collect();
        let held = serde_json::to_vec(&(&attendance, &happenings))
            .expect("a report is written as JSON, its maps' keys strings");
        digest(&SHA256, &held)
            .as_ref()
            .try_into()
            .expect("a SHA-256 digest has 32 bytes")
    }
}

/// The report of `examination`, or of its room `room`, of the organisation
/// `transaction` acts for, with the names of its candidates, once `actor` may
/// read and sign it.
async fn load(
    transaction: &mut PgConnection,
    actor: Actor,
    examination: ExaminationId,
    room: Option<&str>,
) -> Result<Report, ApiError> {
    let held = found(transaction, examination).await?;
    // The whole holds the entries without a room too.
    assignments::coverage(transaction, actor, examination)
        .await?
        .require(room)?;
    let is_closed = held.state == ExaminationState::Closed;
    if !is_closed && (room.is_none() || held.state == ExaminationState::Draft) {
        return Err(ApiError::new(
            Code::ExaminationNotClosed,
            format!("the examination {examination} is not closed, so it has no report yet"),
        ));
    }
    let attendance = attendance(transaction, examination, room).await?;
    if let Some(room) = room {
        if attendance.is_empty() {
            return Err(ApiError::new(
                Code::NotFound,
                format!("the examination {examination} has no entry in the room {room:?}"),
            ));
        }
        let may_write = held.read_at < held.settings.window_in(Some(room)).closes_at()
            || attendance.iter().any(|attended| {
                matches!(attended.state, EntryState::Waiting | EntryState::Admitted)
            });
        if !is_closed && may_write {
            return Err(ApiError::new(
                Code::RoomNotFinished,
                format!("a candidate in the room {room:?} may still start, or has not finished"),
            ));
        }
    }
    let entries: Vec<EntryId> = attendance.iter().map(|attended| attended.entry).collect();
    let mut happenings = happenings(transaction, (examination, room), &entries).await?;
    happenings.extend(close(transaction, (examination, room), &entries).await?);
    if room.is_none() {
        happenings.extend(releases(transaction, examination).await?);
    }
    happenings.sort_by(|one, other| {
        (one.occurred_at, one.kind, one.entry).cmp(&(other.occurred_at, other.kind, other.entry))
    });
    let mut report = Report {
        examination,
        title: held.settings.title.into(),
        room: room.map(str::to_owned),
        attendance,
        staff: names(transaction, &happenings).await?,
        happenings,
        signatures: Vec::new(),
    };
    report.signatures = signatures(transaction, &report).await?;
    Ok(report)
}

/// The columns of an entry of the attendance list.
type AttendedRow = (
    EntryId,
    Option<i32>,
    Option<String>,
    EntryState,
    String,
    String,
    Held<Vec<AttemptTimes>>,
    Option<ExaminationId>,
    Option<String>,
);

/// The attendance list of `examination`, or of its room `room` alone.
async fn attendance(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    room: Option<&str>,
) -> Result<Vec<Attended>, ApiError> {
    let rows: Vec<AttendedRow> = sqlx::query_as(
        "SELECT entry.entry_id, entry.number, entry.room, entry.state, record.name,
                record.reference,
                coalesce(jsonb_agg(jsonb_build_object(
                    'attempt', attempt.attempt_id, 'started_at', attempt.started_at,
                    'completed_at', attempt.completed_at,
                    'sections_cut_short', attempt.sections_cut_short) ORDER BY attempt.started_at)
                    FILTER (WHERE attempt.attempt_id IS NOT NULL), '[]'),
                move.to_examination_id, move.to_title
         FROM entries AS entry
         JOIN candidate_records AS record USING (organization_id, candidate_record_id)
         LEFT JOIN entry_attempts AS attempt
                ON attempt.organization_id = entry.organization_id
               AND attempt.entry_id = entry.entry_id
         -- The last move of an entry it left withdrawn: one reinstated since
         -- is in no other examination.
         LEFT JOIN LATERAL (
             SELECT to_examination_id, to_title FROM entry_moves
             WHERE organization_id = entry.organization_id AND entry_id = entry.entry_id
               AND entry.state = 'withdrawn'
             ORDER BY moved_at DESC LIMIT 1) AS move ON true
         WHERE entry.examination_id = $1 AND ($2::text IS NULL OR entry.room = $2)
         GROUP BY entry.organization_id, entry.entry_id, record.organization_id,
                  record.candidate_record_id, move.to_examination_id, move.to_title
         ORDER BY entry.number NULLS LAST, entry.entry_id",
    )
    .bind(examination)
    .bind(room)
    .fetch_all(transaction)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(entry, number, room, state, name, reference, Held(attempts), moved, title)| {
                Attended {
                    entry,
                    number,
                    room,
                    state,
                    attempts,
                    moved_to: moved
                        .zip(title)
                        .map(|(examination, title)| MovedTo { examination, title }),
                    name: Some(name),
                    reference: Some(reference),
                }
            },
        )
        .collect())
}

/// What happened at `occurred_at` by `actor`, of the kind `kind` alone.
fn blank(kind: &'static str, occurred_at: OffsetDateTime, actor: Actor) -> Occurrence {
    Occurrence {
        kind,
        occurred_at,
        actor: actor.to_string(),
        entry: None,
        attempt: None,
        unit: None,
        seconds: None,
        ended_at: None,
        ended_by: None,
        stated_reason: None,
        incident: None,
        moved: None,
    }
}

/// The releases of the start code of `examination`, in no order.
async fn releases(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<impl Iterator<Item = Occurrence>, sqlx::Error> {
    let query = AuditQuery {
        action: Some("examination.release_start_code"),
        resource: Some(&examination.to_string()),
        ..AuditQuery::default()
    };
    let released = records::list(transaction, &query, None).await?;
    Ok(released
        .into_iter()
        .map(|asked| blank("start_code.released", asked.recorded_at, asked.actor)))
}

/// The close of `examination` that a request asked for, if one did, in no
/// order: that of each attempt of `entries` which it ended, and, unless these
/// are those of its room `room` alone, that of the examination.
async fn close(
    transaction: &mut PgConnection,
    (examination, room): (ExaminationId, Option<&str>),
    entries: &[EntryId],
) -> Result<Vec<Occurrence>, sqlx::Error> {
    let Some(asked) = closing::load_asked(transaction, examination).await? else {
        return Ok(Vec::new());
    };
    let closed = |at| blank(EventType::ExaminationClosed.name(), at, asked.actor);
    let mut ends: Vec<Occurrence> = entries::list_ended_by_close(transaction, entries)
        .await?
        .into_iter()
        .map(|(entry, attempt, ended_at)| Occurrence {
            entry: Some(entry),
            attempt: Some(attempt),
            ..closed(ended_at)
        })
        .collect();
    if room.is_none() {
        ends.push(closed(asked.recorded_at));
    }
    Ok(ends)
}

/// What happened to `entries`, those of `examination` or of its room `room`,
/// in no order: the refusals, the interventions, but the completion of a
/// moved entry's attempt, which its move stands for, the incidents, the
/// breaks, the times in which nothing was heard of a candidate, the
/// withdrawals and reinstatements, the terminations lifted, and the moves.
async fn happenings(
    transaction: &mut PgConnection,
    (examination, room): (ExaminationId, Option<&str>),
    entries: &[EntryId],
) -> Result<Vec<Occurrence>, ApiError> {
    let mut happenings = Vec::new();
    for refusal in records::list_refusals(transaction, entries).await? {
        happenings.push(Occurrence {
            entry: Some(refusal.entry),
            ..blank("entry.refused", refusal.occurred_at, refusal.actor)
        });
    }
    for intervention in interventions::list_recorded(transaction, entries).await? {
        let kind = match intervention.act {
            Act::Suspend => "attempt.suspended",
            Act::Resume | Act::ResumeKeepingBreak => "attempt.resumed",
            Act::GrantTime { .. } => "attempt.time_granted",
            Act::Terminate => "attempt.terminated",
        };
        let (unit, seconds) = intervention.act.grant();
        happenings.push(Occurrence {
            entry: Some(intervention.entry),
            unit: unit.map(str::to_owned),
            seconds,
            attempt: Some(intervention.attempt),
            stated_reason: intervention.stated_reason,
            ..blank(kind, intervention.asked_at, intervention.actor)
        });
    }
    let rooms = room.map(|room| [room.to_owned()]);
    let query = IncidentQuery {
        examination,
        entry: None,
        rooms: rooms.as_ref().map(<[String; 1]>::as_slice),
        page: None,
    };
    for incident in incidents::list(transaction, &query).await? {
        let (at, actor) = (incident.occurred_at, incident.recorder);
        happenings.push(Occurrence {
            entry: incident.entry,
            incident: Some(incident),
            ..blank("incident.recorded", at, actor)
        });
    }
    for EntryBreak {
        entry,
        attempt,
        taken,
    } in breaks::list(transaction, entries).await?
    {
        happenings.push(Occurrence {
            entry: Some(entry),
            attempt: Some(attempt),
            ended_at: Some(taken.ended_at),
            ended_by: Some(taken.ended_by.to_string()),
            ..blank("break.taken", taken.started_at, Actor::Candidate)
        });
    }
    for (entry, attempt, silence) in entries::list_silences(transaction, entries).await? {
        happenings.push(Occurrence {
            entry: Some(entry),
            attempt: Some(attempt),
            ended_at: Some(silence.ended_at),
            ended_by: (silence.heard_again).then(|| Actor::Candidate.to_string()),
            ..blank("attempt.cut_off", silence.last_heard_at, Actor::Candidate)
        });
    }
    for withdrawal in withdrawals::list(transaction, entries).await? {
        let (kind, at) = (withdrawal.kind.name(), withdrawal.occurred_at);
        happenings.push(Occurrence {
            entry: Some(withdrawal.entry),
            stated_reason: withdrawal.reason,
            ..blank(kind, at, withdrawal.actor)
        });
    }
    for lifting in liftings::list(transaction, entries).await? {
        let kind = EventType::AttemptTerminationLifted.name();
        happenings.push(Occurrence {
            entry: Some(lifting.entry),
            attempt: Some(lifting.attempt),
            stated_reason: Some(lifting.reason),
            ..blank(kind, lifting.lifted_at, lifting.actor)
        });
    }
    for moved in moves::list(transaction, entries).await? {
        happenings.push(Occurrence {
            entry: Some(moved.entry),
            attempt: moved.completed_attempt.clone(),
            moved: Some(moved.clone()),
            ..blank("entry.moved", moved.moved_at, moved.actor)
        });
    }
    Ok(happenings)
}

/// The staff members who did one of `happenings`, or ended a break of one, by
/// their names.
async fn names(
    transaction: &mut PgConnection,
    happenings: &[Occurrence],
) -> Result<Vec<Named>, sqlx::Error> {
    let who: HashSet<StaffMemberId> = happenings
        .iter()
        .flat_map(|happening| [Some(&happening.actor), happening.ended_by.as_ref()])
        .filter_map(|actor| actor?.parse().ok())
        .collect();
    sqlx::query_as(
        "SELECT staff_member_id, display_name FROM staff_members
         WHERE staff_member_id = ANY($1) AND display_name IS NOT NULL ORDER BY staff_member_id",
    )
    .bind(Vec::from_iter(who))
    .fetch_all(transaction)
    .await
}

/// The signatures of `report`, each current where what it signed still
/// stands so.
async fn signatures(
    transaction: &mut PgConnection,
    report: &Report,
) -> Result<Vec<Signature>, sqlx::Error> {
    type Signed = (
        StaffMemberId,
        String,
        OffsetDateTime,
        Option<String>,
        Vec<u8>,
    );
    let rows: Vec<Signed> = sqlx::query_as(
        "SELECT staff_member_id, signer_name, signed_at, room, digest
         FROM report_signatures
         WHERE examination_id = $1 AND ($2::text IS NULL OR room = $2)
         ORDER BY signed_at, staff_member_id",
    )
    .bind(report.examination)
    .bind(&report.room)
    .fetch_all(transaction)
    .await?;
    let mut digests = HashMap::new();
    Ok(rows
        .into_iter()
        .map(|(staff_member, name, signed_at, room, signed)| {
            let held = digests
                .entry(room.clone())
                .or_insert_with(|| report.digest(room.as_deref()));
            Signature {
                staff_member,
                name,
                signed_at,
                current: signed == *held,
                room,
            }
        })
        .collect())
}

/// Why no report is there to read or to sign yet, in the API description.
const NOT_FINISHED: &str = "The examination is not closed: `examination_not_closed`; or a candidate in the room named \
     may still start, or has not finished: `room_not_finished`";

#[utoipa::path(
    get,
    path = "/examinations/{examination}/report",
    operation_id = "get_report",
    tag = "invigilation",
    summary = "Read the report of an examination or of a room",
    description = "Returns the report of a closed examination or, where `room` names one, of that room, from when \
                   its hours are over and none of its candidates writes: its attendance list, each entry with its \
                   number, room, state, the times of its attempts, and the examination it was moved to, with its \
                   candidate's name and reference to a request that also has `candidates:read`; the refusals, \
                   suspensions, resumptions, grants of time, terminations, incidents, withdrawals, \
                   reinstatements, moves, breaks, times in which nothing was heard of a candidate, the 100 longest \
                   of an attempt, and ends of an attempt by a close that a request asked for, in the order of time, \
                   each with its actor, and for the whole examination that close and the releases of its start code; \
                   the names of the staff members among these; and its staff's signatures, each \
                   with whether the report still holds what was signed. In an examination with rooms, an \
                   invigilator or a coordinator who is not an administrator reads the report of a room they are \
                   assigned to.",
    params(("examination" = ExaminationId, Path, description = "The examination"), RoomFilter),
    responses(
        (status = 200, description = "The report", body = Report, headers(
            ("ETag" = String, description = "The entity tag of what a signature of the report is of"),
        )),
        (status = 403, description = "no assignment of the staff member covers the room or, where none is named, every room: `not_assigned`"),
        (status = 409, description = NOT_FINISHED),
    ),
    security(("staff_session" = ["invigilation:read"]), ("platform_credential" = ["invigilation:read"])),
)]
pub(crate) async fn get(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(examination): PathId<ExaminationId>,
    filter: Result<Query<RoomFilter>, QueryRejection>,
) -> Result<Tagged<Report>, ApiError> {
    let Query(RoomFilter { room }) = filter?;
    let actor = authenticated.actor();
    let (mut transaction, scopes) = authorized(
        state.pool(),
        authenticated.organization(),
        actor,
        Scope::InvigilationRead,
    )
    .await?;
    let mut report = load(&mut transaction, actor, examination, room.as_deref()).await?;
    transaction.commit().await?;
    if !scopes.contains(&Scope::CandidatesRead) {
        for attended in &mut report.attendance {
            attended.name = None;
            attended.reference = None;
        }
    }
    Ok(report.tagged())
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/report/signatures",
    operation_id = "sign_report",
    tag = "invigilation",
    summary = "Sign the report of an examination or of a room",
    description = "Signs the report of a closed examination or, where the request names one, of a room, as the staff \
                   member of the staff session read it, recording the time and the SHA-256 digest of that report, \
                   with the names of its candidates and without those of its staff, its signatures, and the \
                   `to_entry` of its moves, and returns it. A staff member signs a report again only once it has changed since their last \
                   signature of it, which stays: a signature of an unchanged report records nothing. No operation \
                   removes a signature. A request may send no body.",
    params(("examination" = ExaminationId, Path, description = "The examination"), IdempotencyKey, IfMatch),
    request_body(content = Option<InRoom>, content_type = "application/json"),
    responses(
        (status = 200, description = "The report, signed", body = Report, headers(
            ("ETag" = String, description = "The entity tag of what a signature of the report is of"),
        )),
        (status = 403, description = "the request is a platform credential's: `staff_member_required`; or no assignment of the staff member covers the room or, where none is named, every room: `not_assigned`"),
        (status = 409, description = NOT_FINISHED),
    ),
    security(("staff_session" = ["invigilation:write"])),
)]
pub(crate) async fn sign(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    if_match: IfMatch,
    PathId(examination): PathId<ExaminationId>,
    members: Result<Option<Members<ApiError>>, ApiError>,
) -> Result<Tagged<Report>, ApiError> {
    let actor = authenticated.actor();
    let organization = authenticated.organization();
    authorize(state.pool(), organization, actor, Scope::InvigilationWrite).await?;
    let Actor::StaffMember(staff_member) = actor else {
        return Err(ApiError::new(
            Code::StaffMemberRequired,
            "a report is signed by a staff member, through a staff session",
        ));
    };
    let InRoom { room } = InRoom::read(members?)?;
    let room = room.as_ref().map(Room::as_str);
    let once = key.of(fingerprint(
        "sign report",
        &[
            examination.uuid().as_bytes(),
            room.unwrap_or_default().as_bytes(),
        ],
    ));
    act_once(
        &state.database,
        organization,
        actor,
        Access::Scope(Scope::InvigilationWrite),
        &once,
        examination.to_string(),
        async |transaction| {
            // Two signatures at once are made one after the other.
            examinations::lock(transaction, examination).await?;
            // Whoever may sign reads the names (`access::scopes_of`).
            let mut report = load(transaction, actor, examination, room).await?;
            let digest = report.digest(room);
            if_match.check(&EntityTag::of_digest(&digest))?;
            // Signed again only once the report changed since the last
            // signature of the staff member.
            let signed = sqlx::query(
                "INSERT INTO report_signatures
                     (organization_id, examination_id, room, staff_member_id, signer_name,
                      signed_at, digest)
                 SELECT organization_id, $1, $4, staff_member_id, display_name, now(), $3
                 FROM staff_members
                 WHERE staff_member_id = $2 AND $3 IS DISTINCT FROM (
                     SELECT digest FROM report_signatures
                     WHERE examination_id = $1 AND staff_member_id = $2
                       AND room IS NOT DISTINCT FROM $4
                     ORDER BY signed_at DESC LIMIT 1)",
            )
            .bind(examination)
            .bind(staff_member)
            .bind(digest.as_slice())
            .bind(room)
            .execute(&mut *transaction)
            .await?
            .rows_affected()
                > 0;
            if signed {
                report.signatures = signatures(transaction, &report).await?;
            }
            Ok(Changed::recorded_if(
                signed,
                report.tagged(),
                AuditRecord::new("examination.sign_report", &examination),
            ))
        },
        async |transaction| {
            let report = load(transaction, actor, examination, room).await?;
            Ok(report.tagged())
        },
    )
    .await
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;
    use uuid::Uuid;

    use super::*;
    use crate::id::IncidentId;

    /// platform/invigilation#Signed before an upgrade
    /// platform/invigilation#Make-up draft deleted after the signatures
    #[test]
    fn a_signature_is_of_the_same_bytes_in_every_version_and_of_no_entry_elsewhere() {
        const SIGNED: &str = concat!(
            r#"[[{"entry":"ent_00000000000000000000000001","number":1,"room":"Lab 2","#,
            r#""state":"withdrawn","attempts":[{"attempt":"att_1","#,
            r#""started_at":"2027-03-01T08:02:00Z","completed_at":"2027-03-01T09:20:00Z","#,
            r#""sections_cut_short":["S1"]}],"#,
            r#""moved_to":{"examination":"exm_00000000000000000000000002","title":"Make-up"},"#,
            r#""name":"Budi Santoso","reference":"2027-0042"}],"#,
            r#"[{"type":"entry.moved","occurred_at":"2027-03-01T09:20:00Z","#,
            r#""actor":"stf_00000000000000000000000003","#,
            r#""entry":"ent_00000000000000000000000001","attempt":"att_1","unit":"TEST","#,
            r#""seconds":300,"ended_at":"2027-03-01T09:20:00Z","ended_by":"candidate","#,
            r#""stated_reason":"Absent","incident":{"id":"inc_00000000000000000000000004","#,
            r#""entry":"ent_00000000000000000000000001","attempt":"att_1","#,
            r#""text":"Taken ill","severity":0.5,"code":"ill","#,
            r#""occurred_at":"2027-03-01T09:20:00Z","#,
            r#""recorder":"stf_00000000000000000000000003","#,
            r#""recorded_at":"2027-03-01T09:20:00Z"},"#,
            r#""moved":{"entry":"ent_00000000000000000000000001","to_entry":null,"#,
            r#""to_examination":"exm_00000000000000000000000002","to_title":"Make-up","#,
            r#""reason":"Taken ill"}}]]"#,
        );
        let entry = EntryId::from(Uuid::from_u128(1));
        let elsewhere = ExaminationId::from(Uuid::from_u128(2));
        let actor = Actor::StaffMember(StaffMemberId::from(Uuid::from_u128(3)));
        let attempt = AttemptId::from("att_1".to_owned());
        let at = datetime!(2027-03-01 09:20 UTC);
        let report = Report {
            examination: ExaminationId::from(Uuid::from_u128(5)),
            title: "Mathematics".to_owned(),
            room: None,
            attendance: vec![Attended {
                entry,
                number: Some(1),
                room: Some("Lab 2".to_owned()),
                state: EntryState::Withdrawn,
                attempts: vec![AttemptTimes {
                    attempt: attempt.clone(),
                    started_at: datetime!(2027-03-01 08:02 UTC),
                    completed_at: Some(at),
                    sections_cut_short: vec!["S1".to_owned()],
                }],
                moved_to: Some(MovedTo {
                    examination: elsewhere,
                    title: "Make-up".to_owned(),
                }),
                name: Some("Budi Santoso".to_owned()),
                reference: Some("2027-0042".to_owned()),
            }],
            // Every member at once, as no happening has them.
            happenings: vec![Occurrence {
                entry: Some(entry),
                attempt: Some(attempt.clone()),
                unit: Some("TEST".to_owned()),
                seconds: Some(300),
                ended_at: Some(at),
                ended_by: Some("candidate".to_owned()),
                stated_reason: Some("Absent".to_owned()),
                incident: Some(Incident {
                    id: IncidentId::from(Uuid::from_u128(4)),
                    entry: Some(entry),
                    room: None,
                    attempt: Some(attempt.clone()),
                    text: "Taken ill".to_owned(),
                    severity: Some(0.5),
                    code: Some("ill".to_owned()),
                    occurred_at: at,
                    recorder: actor,
                    recorded_at: at,
                }),
                moved: Some(Move {
                    entry,
                    to_entry: Some(EntryId::from(Uuid::from_u128(6))),
                    to_examination: elsewhere,
                    to_title: "Make-up".to_owned(),
                    reason: "Taken ill".to_owned(),
                    completed_attempt: Some(attempt),
                    actor,
                    moved_at: at,
                }),
                ..blank("entry.moved", at, actor)
            }],
            staff: Vec::new(),
            signatures: Vec::new(),
        };

        // A form that has to change keeps the digests of the signatures made
        // of the one before.
        assert_eq!(
            report.digest(None),
            digest(&SHA256, SIGNED.as_bytes()).as_ref()
        );
        assert_eq!(report.digest(Some("Lab 2")), report.digest(None));
    }
}
