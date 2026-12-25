//! The report of a closed examination: its attendance list, what happened
//! in it in the order of time, and the signatures of its staff, each with
//! whether the report still holds what was signed. A signature records the
//! SHA-256 digest of the report as it stood, without its names and its
//! signatures, which every reader's report shares whatever the rooms they
//! read. The module owns the table `report_signatures`.

use std::collections::HashSet;

use aws_lc_rs::digest::{SHA256, digest};
use axum::Json;
use axum::extract::State;
use provatia_api::fingerprint;
use provatia_kernel_client::AttemptId;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::breaks::{self, EntryBreak};
use super::incidents::{self, Incident, IncidentQuery};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, act_once, authorize, authorized, held_scopes};
use crate::api::idempotency::IdempotencyKey;
use crate::api::path_id::PathId;
use crate::api::problem::{
    ApiError, Code, InvigilationReadExaminationProblems, Problem, ServiceProblems,
    SignatureProblems,
};
use crate::examinations::endpoints::found;
use crate::examinations::entries::EntryState;
use crate::examinations::moves::{self, Move};
use crate::examinations::withdrawals;
use crate::examinations::{self, Examination, ExaminationState};
use crate::id::{EntryId, ExaminationId, StaffMemberId};
use crate::records::{Actor, AuditRecord};
use crate::staff::assignments::{self, Coverage};
use crate::state::ApiState;

/// The report of an examination, as a reader reads it.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct Report {
    /// The examination.
    examination: ExaminationId,
    /// Its title.
    title: String,
    /// Its entries, in the order of their numbers.
    attendance: Vec<Attended>,
    /// What happened, in the order of time.
    happenings: Vec<Occurrence>,
    /// The signatures of its staff, in the order they were made.
    signatures: Vec<Signature>,
}

/// An entry of the attendance list.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct Attended {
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
    /// When each of its attempts started and was completed, in order.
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

/// When an attempt started and was completed.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct AttemptTimes {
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
}

/// The examination an entry was moved to.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct MovedTo {
    /// The examination.
    examination: ExaminationId,
    /// Its title.
    title: String,
}

/// Something that happened in the examination.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct Occurrence {
    /// What: `start_code.released`, `attempt.suspended`, `attempt.resumed`,
    /// `attempt.time_granted`, `attempt.terminated`, `break.taken`,
    /// `incident.recorded`, `entry.withdrawn`, `entry.reinstated`, or
    /// `entry.moved`.
    #[serde(rename = "type")]
    kind: &'static str,
    /// When; for a break, when it started.
    #[serde(with = "time::serde::rfc3339")]
    occurred_at: OffsetDateTime,
    /// Who: the identifier of a staff member or of a platform credential,
    /// `assessment_platform` for a suspension it made itself, or `candidate`
    /// for a break.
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
    /// When the break ended.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    ended_at: Option<OffsetDateTime>,
    /// What ended the break: `candidate`; `kernel`, at the limit of breaks or
    /// at an end of the attempt; the identifier of the staff member or of the
    /// platform credential who resumed, suspended, or terminated the
    /// attempt; or `assessment_platform`, as at the close.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    ended_by: Option<String>,
    /// Why the entry was withdrawn or reinstated, if the request said so.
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
    /// Whether the report still holds what was signed.
    current: bool,
}

/// The report of `examination`, closed, of the organisation `transaction`
/// acts for, every entry and happening of it, with names where `named`, and
/// its digest.
async fn whole(
    transaction: &mut PgConnection,
    examination: &Examination,
    named: bool,
) -> Result<(Report, [u8; 32]), ApiError> {
    let attendance = attendance(transaction, examination.id, named).await?;
    let happenings = happenings(transaction, examination.id).await?;
    let unnamed: Vec<Attended> = attendance
        .iter()
        .cloned()
        .map(|attended| Attended {
            name: None,
            reference: None,
            ..attended
        })
        .collect();
    let held = serde_json::to_vec(&(&unnamed, &happenings))
        .expect("a report is written as JSON, its maps' keys strings");
    let mut held_digest = [0; 32];
    held_digest.copy_from_slice(digest(&SHA256, &held).as_ref());
    let signatures = signatures(transaction, examination.id, &held_digest).await?;
    Ok((
        Report {
            examination: examination.id,
            title: examination.title.clone(),
            attendance,
            happenings,
            signatures,
        },
        held_digest,
    ))
}

/// The report as a reader covering `covered` reads it: the entries and the
/// happenings of entries it covers alone (`specs/platform/access` "Lists
/// within the assignments").
fn as_read(mut report: Report, covered: &Coverage) -> Report {
    let shown: HashSet<EntryId> = report
        .attendance
        .iter()
        .filter(|attended| covered.covers(attended.room.as_deref()))
        .map(|attended| attended.entry)
        .collect();
    report
        .attendance
        .retain(|attended| shown.contains(&attended.entry));
    report
        .happenings
        .retain(|happening| happening.entry.is_none_or(|entry| shown.contains(&entry)));
    report
}

/// The columns of an entry of the attendance list.
type AttendedRow = (
    Uuid,
    Option<i32>,
    Option<String>,
    String,
    String,
    String,
    serde_json::Value,
    Option<Uuid>,
    Option<String>,
);

/// The attendance list of `examination`, with names where `named`.
async fn attendance(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    named: bool,
) -> Result<Vec<Attended>, ApiError> {
    let rows: Vec<AttendedRow> = sqlx::query_as(
        "SELECT entry.entry_id, entry.number, entry.room, entry.state, record.name,
                record.reference,
                coalesce(jsonb_agg(jsonb_build_object(
                    'attempt', attempt.attempt_id, 'started_at', attempt.started_at,
                    'completed_at', attempt.completed_at) ORDER BY attempt.started_at)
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
         WHERE entry.examination_id = $1
         GROUP BY entry.organization_id, entry.entry_id, record.organization_id,
                  record.candidate_record_id, move.to_examination_id, move.to_title
         ORDER BY entry.number NULLS LAST, entry.entry_id",
    )
    .bind(examination.uuid())
    .fetch_all(transaction)
    .await?;
    rows.into_iter()
        .map(
            |(entry, number, room, state, name, reference, attempts, moved, title)| {
                Ok(Attended {
                    entry: EntryId::from(entry),
                    number,
                    room,
                    state: state
                        .parse()
                        .map_err(|_| sqlx::Error::Decode("an entry's state".into()))?,
                    attempts: serde_json::from_value(attempts)
                        .map_err(|error| sqlx::Error::Decode(error.into()))?,
                    moved_to: moved.zip(title).map(|(examination, title)| MovedTo {
                        examination: ExaminationId::from(examination),
                        title,
                    }),
                    name: named.then_some(name),
                    reference: named.then_some(reference),
                })
            },
        )
        .collect()
}

/// The columns of an intervention of the report.
type InterventionRow = (
    String,
    OffsetDateTime,
    String,
    Option<Uuid>,
    Uuid,
    String,
    Option<String>,
    Option<i32>,
);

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

/// What happened in `examination`, in the order of time: the releases of
/// its start code, the interventions, but the completion of a moved entry's
/// attempt, which its move stands for, the incidents, the breaks, the
/// withdrawals and reinstatements, and the moves.
async fn happenings(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Vec<Occurrence>, ApiError> {
    let mut happenings = Vec::new();
    let released: Vec<(OffsetDateTime, String, Option<Uuid>)> = sqlx::query_as(
        "SELECT recorded_at, actor, actor_id FROM audit_records
         WHERE resource = $1 AND action = 'examination.release_start_code'",
    )
    .bind(examination.to_string())
    .fetch_all(&mut *transaction)
    .await?;
    for (at, actor, id) in released {
        happenings.push(blank("start_code.released", at, Actor::read(&actor, id)?));
    }
    let interventions: Vec<InterventionRow> = sqlx::query_as(
        "SELECT intervention.kind, intervention.recorded_at, intervention.actor,
                intervention.actor_id, intervention.entry_id, intervention.attempt_id,
                intervention.unit, intervention.seconds
         FROM interventions AS intervention
         JOIN entries AS entry USING (organization_id, entry_id)
         WHERE entry.examination_id = $1 AND intervention.recorded_at IS NOT NULL
           AND intervention.cause IS DISTINCT FROM 'move'",
    )
    .bind(examination.uuid())
    .fetch_all(&mut *transaction)
    .await?;
    for (kind, at, actor, id, entry, attempt, unit, seconds) in interventions {
        let kind = match kind.as_str() {
            "suspension" => "attempt.suspended",
            "resumption" => "attempt.resumed",
            "time_grant" => "attempt.time_granted",
            _ => "attempt.terminated",
        };
        happenings.push(Occurrence {
            entry: Some(EntryId::from(entry)),
            attempt: Some(AttemptId::from(attempt)),
            unit,
            seconds,
            ..blank(kind, at, Actor::read(&actor, id)?)
        });
    }
    let query = IncidentQuery {
        examination,
        entry: None,
        rooms: None,
        page: None,
    };
    for incident in incidents::list(transaction, &query).await? {
        let (at, actor) = (incident.occurred_at, incident.recorder);
        happenings.push(Occurrence {
            entry: Some(incident.entry),
            incident: Some(incident),
            ..blank("incident.recorded", at, actor)
        });
    }
    for EntryBreak {
        entry,
        attempt,
        taken,
    } in breaks::list(transaction, examination).await?
    {
        happenings.push(Occurrence {
            entry: Some(entry),
            attempt: Some(attempt),
            ended_at: Some(taken.ended_at),
            ended_by: Some(taken.ended_by.to_string()),
            ..blank("break.taken", taken.started_at, Actor::Candidate)
        });
    }
    for withdrawal in withdrawals::list(transaction, examination, None).await? {
        let (kind, at) = (withdrawal.kind.name(), withdrawal.occurred_at);
        happenings.push(Occurrence {
            entry: Some(withdrawal.entry),
            stated_reason: withdrawal.reason,
            ..blank(kind, at, withdrawal.actor)
        });
    }
    for moved in moves::list(transaction, examination).await? {
        happenings.push(Occurrence {
            entry: Some(moved.entry),
            attempt: moved.completed_attempt.clone(),
            moved: Some(moved.clone()),
            ..blank("entry.moved", moved.moved_at, moved.actor)
        });
    }
    happenings.sort_by(|one, other| {
        (one.occurred_at, one.kind, one.entry).cmp(&(other.occurred_at, other.kind, other.entry))
    });
    Ok(happenings)
}

/// The signatures of the report of `examination`, each current where it
/// signed `held`.
async fn signatures(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    held: &[u8; 32],
) -> Result<Vec<Signature>, sqlx::Error> {
    let rows: Vec<(Uuid, String, OffsetDateTime, Vec<u8>)> = sqlx::query_as(
        "SELECT staff_member_id, signer_name, signed_at, digest
         FROM report_signatures
         WHERE examination_id = $1
         ORDER BY signed_at, staff_member_id",
    )
    .bind(examination.uuid())
    .fetch_all(transaction)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(staff_member, name, signed_at, signed)| Signature {
            staff_member: StaffMemberId::from(staff_member),
            name,
            signed_at,
            current: signed == held,
        })
        .collect())
}

/// The closed examination `examination`, of the organisation `transaction`
/// acts for, once `actor` may read or sign its report.
async fn closed_for(
    transaction: &mut PgConnection,
    actor: Actor,
    examination: ExaminationId,
) -> Result<(Examination, Coverage), ApiError> {
    let held = found(transaction, examination).await?;
    assignments::require_examination(transaction, actor, examination).await?;
    if held.state != ExaminationState::Closed {
        return Err(ApiError::new(
            Code::ExaminationNotClosed,
            format!("the examination {examination} is not closed, so it has no report yet"),
        ));
    }
    let covered = assignments::coverage(transaction, actor, examination).await?;
    Ok((held, covered))
}

#[utoipa::path(
    get,
    path = "/examinations/{examination}/report",
    operation_id = "get_report",
    tag = "invigilation",
    summary = "Read the report of an examination",
    description = "Returns the report of a closed examination: its attendance list, each entry with its number, \
                   room, state, the times of its attempts, and the examination it was moved to, with its \
                   candidate's name and reference to a request that also has `candidates:read`; the releases \
                   of its start code, the suspensions, resumptions, grants of time, terminations, incidents, \
                   withdrawals, reinstatements, moves, and breaks, in the order of time, each with its actor; and \
                   its staff's signatures, each with whether the report still holds what was signed. In an \
                   examination with rooms, an invigilator or a coordinator who is not an administrator reads the \
                   entries their assignments cover.",
    params(("examination" = ExaminationId, Path, description = "The examination")),
    responses(
        (status = 200, description = "The report", body = Report),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        InvigilationReadExaminationProblems,
        (status = 404, description = "No examination of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The examination is not closed: `examination_not_closed`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = ["invigilation:read"]), ("platform_credential" = ["invigilation:read"])),
)]
pub(crate) async fn get(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(examination): PathId<ExaminationId>,
) -> Result<Json<Report>, ApiError> {
    let actor = authenticated.actor();
    let (mut transaction, scopes) = authorized(
        state.pool(),
        authenticated.organization(),
        actor,
        Scope::InvigilationRead,
    )
    .await?;
    let (held, covered) = closed_for(&mut transaction, actor, examination).await?;
    let named = scopes.contains(&Scope::CandidatesRead);
    let (report, _) = whole(&mut transaction, &held, named).await?;
    transaction.commit().await?;
    Ok(Json(as_read(report, &covered)))
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/report/signatures",
    operation_id = "sign_report",
    tag = "invigilation",
    summary = "Sign the report of an examination",
    description = "Signs the report of a closed examination as the staff member of the staff session, recording \
                   the time and the SHA-256 digest of the report as it stands, without its names and its \
                   signatures, and returns the report. A staff member signs again only once the report has \
                   changed since their last signature, which stays: a signature of an unchanged report \
                   records nothing. No operation removes a signature.",
    params(("examination" = ExaminationId, Path, description = "The examination"), IdempotencyKey),
    responses(
        (status = 200, description = "The report, signed", body = Report),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        SignatureProblems,
        (status = 404, description = "No examination of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The examination is not closed: `examination_not_closed`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The `Idempotency-Key` header is invalid: `invalid_request`, or names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = ["invigilation:write"])),
)]
pub(crate) async fn sign(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    PathId(examination): PathId<ExaminationId>,
) -> Result<Json<Report>, ApiError> {
    let actor = authenticated.actor();
    let organization = authenticated.organization();
    authorize(state.pool(), organization, actor, Scope::InvigilationWrite).await?;
    let Actor::StaffMember(staff_member) = actor else {
        return Err(ApiError::new(
            Code::StaffMemberRequired,
            "a report is signed by a staff member, through a staff session",
        ));
    };
    let once = key.of(fingerprint("sign report", &[examination.uuid().as_bytes()]));
    let read = async |transaction: &mut PgConnection| {
        let (held, covered) = closed_for(transaction, actor, examination).await?;
        let named = held_scopes(transaction, actor)
            .await?
            .contains(&Scope::CandidatesRead);
        let (report, held_digest) = whole(transaction, &held, named).await?;
        Ok::<_, ApiError>((report, held_digest, covered))
    };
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
            let (mut report, held_digest, covered) = read(transaction).await?;
            // Signed again only once the report changed since the last
            // signature of the staff member.
            let signed = sqlx::query(
                "INSERT INTO report_signatures
                     (organization_id, examination_id, staff_member_id, signer_name, signed_at,
                      digest)
                 SELECT organization_id, $1, staff_member_id, display_name, now(), $3
                 FROM staff_members
                 WHERE staff_member_id = $2 AND $3 IS DISTINCT FROM (
                     SELECT digest FROM report_signatures
                     WHERE examination_id = $1 AND staff_member_id = $2
                     ORDER BY signed_at DESC LIMIT 1)",
            )
            .bind(examination.uuid())
            .bind(staff_member.uuid())
            .bind(held_digest.as_slice())
            .execute(&mut *transaction)
            .await?
            .rows_affected()
                > 0;
            if signed {
                report.signatures = signatures(transaction, examination, &held_digest).await?;
            }
            Ok(Changed::recorded_if(
                signed,
                Json(as_read(report, &covered)),
                AuditRecord::new("examination.sign_report", &examination),
            ))
        },
        async |transaction| {
            let (report, _, covered) = read(transaction).await?;
            Ok(Json(as_read(report, &covered)))
        },
    )
    .await
}
