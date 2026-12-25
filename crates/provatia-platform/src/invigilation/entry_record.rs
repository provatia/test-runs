//! The record of an entry: one list, in order of time, of what the
//! assessment platform recorded of it and of the kernel's activity trail of
//! each of its attempts, from which a disputed attempt is reconstructed.

use axum::Json;
use axum::extract::State;
use futures_util::{StreamExt, TryStreamExt, stream};
use provatia_kernel_client::{
    AttemptId, QtiIdentifier, SuspensionReason, TrailActor, TrailEntry, TrailKind,
};
use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::incidents::{self, Incident, IncidentQuery};
use super::interventions::{self, Cause, Intervention};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::authorized;
use crate::api::kernel;
use crate::api::path_id::PathIds;
use crate::api::problem::{ApiError, InvigilationReadAssignedProblems, KernelProblems, Problem};
use crate::examinations::endpoints::found;
use crate::examinations::entries;
use crate::examinations::entries::endpoints::no_entry;
use crate::examinations::moves::{self, Move};
use crate::examinations::offered_test::numbering_of;
use crate::examinations::withdrawals::{self, Withdrawal};
use crate::id::{EntryId, ExaminationId};
use crate::kernel::REQUESTS_AT_ONCE;
use crate::records::event_type::EventType;
use crate::records::{self, Actor, RecordedAdmission};
use crate::staff::assignments;
use crate::state::ApiState;

/// Something that happened to an entry.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct Happening {
    /// When, by the clock of the assessment platform, or of the kernel for
    /// what its activity trail records.
    #[serde(with = "time::serde::rfc3339")]
    occurred_at: OffsetDateTime,
    /// What: `entry.waiting` for an access code that made the entry wait,
    /// `entry.admitted`, `entry.refused`, `incident.recorded`,
    /// `entry.withdrawn`, `entry.reinstated`, `entry.moved`, or a kind of the
    /// kernel's activity trail, such as `item_viewed`.
    #[serde(rename = "type")]
    kind: String,
    /// Who: the identifier of a staff member or of a platform credential,
    /// `candidate`, `assessment_platform`, or `kernel`, as when a time limit
    /// elapses.
    actor: String,
    /// The attempt it concerns, in the kernel, if one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = crate::id::AttemptId, required = false)]
    attempt: Option<AttemptId>,
    /// The key of the item the candidate viewed, answered, submitted, moved
    /// to, or was at as a break started.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    item: Option<String>,
    /// That item's number in the examination's test, unless each attempt may
    /// be given its items in an order of its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 1)]
    number: Option<u32>,
    /// The QTI identifier of the timed unit or the adaptive section it
    /// concerns.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    unit: Option<String>,
    /// The seconds granted.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    seconds: Option<u32>,
    /// Why the attempt was suspended, if for a reason, or `break` for a
    /// resumption that ended a break.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<String>, required = false, nullable = false)]
    reason: Option<SuspensionReason>,
    /// Why the entry was withdrawn or reinstated, if the request said so.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    stated_reason: Option<String>,
    /// The incident.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    incident: Option<Incident>,
    /// The move of the entry to another examination, or to it from one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    moved: Option<Move>,
}

impl Happening {
    /// What `kind` names, by `actor` at `occurred_at`, with nothing else.
    fn new(occurred_at: OffsetDateTime, kind: String, actor: String) -> Self {
        Self {
            occurred_at,
            kind,
            actor,
            attempt: None,
            item: None,
            number: None,
            unit: None,
            seconds: None,
            reason: None,
            stated_reason: None,
            incident: None,
            moved: None,
        }
    }

    /// `entry` of the trail of `attempt`, which a client of the kernel made
    /// for `asked_by`, or for nobody it recorded.
    fn of_trail(attempt: &AttemptId, entry: TrailEntry, asked_by: Option<Actor>) -> Self {
        let actor = match entry.actor {
            TrailActor::Candidate => Actor::Candidate.to_string(),
            TrailActor::Kernel => "kernel".to_owned(),
            TrailActor::Credential { .. } => {
                asked_by.unwrap_or(Actor::AssessmentPlatform).to_string()
            }
        };
        Self {
            attempt: Some(attempt.clone()),
            item: entry.item,
            unit: entry.unit.as_ref().map(QtiIdentifier::to_string),
            seconds: entry.seconds,
            reason: entry.reason,
            ..Self::new(entry.occurred_at, trail_kind(entry.kind), actor)
        }
    }
}

impl From<RecordedAdmission> for Happening {
    fn from(admission: RecordedAdmission) -> Self {
        Self {
            attempt: admission.attempt,
            ..Self::new(
                admission.occurred_at,
                admission.kind.to_string(),
                admission.actor.to_string(),
            )
        }
    }
}

impl From<Incident> for Happening {
    fn from(incident: Incident) -> Self {
        let happening = Self::new(
            incident.occurred_at,
            EventType::IncidentRecorded.to_string(),
            incident.recorder.to_string(),
        );
        Self {
            attempt: incident.attempt.clone(),
            incident: Some(incident),
            ..happening
        }
    }
}

impl From<Withdrawal> for Happening {
    fn from(withdrawal: Withdrawal) -> Self {
        Self {
            stated_reason: withdrawal.reason,
            ..Self::new(
                withdrawal.occurred_at,
                withdrawal.kind.to_string(),
                withdrawal.actor.to_string(),
            )
        }
    }
}

/// The name the kernel's API gives `kind`.
fn trail_kind(kind: TrailKind) -> String {
    serde_json::to_value(kind)
        .ok()
        .and_then(|name| name.as_str().map(str::to_owned))
        .expect("a kind of the trail is written as its name")
}

/// The record of an entry.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct EntryRecord {
    /// The entry.
    entry: EntryId,
    /// The entry's number, drawn at random when its examination is
    /// published, by which a page that names no candidate shows it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 1, maximum = 999_999)]
    entry_number: Option<i32>,
    /// What happened to it, the earliest first.
    happenings: Vec<Happening>,
}

#[utoipa::path(
    get,
    path = "/examinations/{examination}/entries/{entry}/record",
    operation_id = "get_entry_record",
    tag = "invigilation",
    summary = "Retrieve the record of an entry",
    description = "What happened to the entry, in order of time, each with its time and its actor: the access codes \
                   that made it wait, its admissions and refusals, its incidents, its withdrawals and \
                   reinstatements, its move to another examination or from one, each with the reason, and the \
                   entries of the kernel's activity trail of each of its attempts, in which an intervention names \
                   who asked for it, but the termination that completed the attempt of a move.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        ("entry" = EntryId, Path, description = "The entry"),
    ),
    responses(
        (status = 200, description = "The record", body = EntryRecord),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        InvigilationReadAssignedProblems,
        (status = 404, description = "No entry of an examination of the organisation has the identifiers: `not_found`", body = Problem, content_type = "application/problem+json"),
        KernelProblems,
    ),
    security(("staff_session" = ["invigilation:read"]), ("platform_credential" = ["invigilation:read"])),
)]
pub(crate) async fn get(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathIds(examination, entry): PathIds<ExaminationId, EntryId>,
) -> Result<Json<EntryRecord>, ApiError> {
    let organization = authenticated.organization();
    let pool = state.pool();
    let actor = authenticated.actor();
    let (mut transaction, _) =
        authorized(pool, organization, actor, Scope::InvigilationRead).await?;
    let offered = found(&mut transaction, examination).await?;
    let held = entries::load(&mut transaction, entry)
        .await?
        .filter(|held| held.examination == examination)
        .ok_or_else(|| no_entry(examination, entry))?;
    assignments::require_entry(&mut transaction, actor, &held).await?;
    let entry_number = held.number;
    let admissions = records::list_admissions(&mut transaction, entry).await?;
    let incidents = incidents::list(
        &mut transaction,
        &IncidentQuery {
            examination,
            entry: Some(entry),
            rooms: None,
            page: None,
        },
    )
    .await?;
    let attempts: Vec<AttemptId> = entries::list_attempts_of_each(&mut transaction, &[entry])
        .await?
        .remove(&entry)
        .unwrap_or_default()
        .into_iter()
        .map(|attempt| attempt.id)
        .collect();
    let asked = interventions::list(&mut transaction, entry).await?;
    let withdrawn = withdrawals::list(&mut transaction, examination, Some(entry)).await?;
    let moved = moves::list_of_entry(&mut transaction, entry).await?;
    let client = if attempts.is_empty() {
        None
    } else {
        Some(kernel::client_in(&state, &mut transaction, organization).await?)
    };
    transaction.commit().await?;
    let mut happenings: Vec<Happening> = admissions.into_iter().map(Happening::from).collect();
    happenings.extend(incidents.into_iter().map(Happening::from));
    happenings.extend(withdrawn.into_iter().map(Happening::from));
    // The kernel's trail says "terminated" of an attempt a move completed,
    // which the move stands for (`specs/platform/examinations` "Moving an
    // entry whose attempt is open").
    let completed_by_move: Vec<&AttemptId> = asked
        .iter()
        .filter(|intervention| intervention.cause == Some(Cause::Move))
        .map(|intervention| &intervention.attempt)
        .collect();
    let terminated = trail_kind(TrailKind::Terminated);
    happenings.extend(moved.iter().map(|moved| Happening {
        attempt: moved.completed_attempt.clone(),
        moved: Some(moved.clone()),
        ..Happening::new(
            moved.moved_at,
            "entry.moved".to_owned(),
            moved.actor.to_string(),
        )
    }));
    if let Some(client) = client {
        let trails: Vec<Vec<Happening>> = stream::iter(attempts)
            .map(async |attempt| {
                let trail = interventions::trail(&client, &attempt).await?;
                Ok::<_, provatia_kernel_client::RequestError>(of_attempt(&attempt, trail, &asked))
            })
            .buffered(REQUESTS_AT_ONCE)
            .try_collect()
            .await
            .map_err(|error| kernel::failure(&error))?;
        let numbering = numbering_of(&state, &client, organization, &offered).await?;
        happenings.extend(
            trails
                .into_iter()
                .flatten()
                .filter(|happening| {
                    happening.kind != terminated
                        || happening
                            .attempt
                            .as_ref()
                            .is_none_or(|attempt| !completed_by_move.contains(&attempt))
                })
                .map(|happening| Happening {
                    number: happening.item.as_deref().and_then(|key| numbering.get(key)),
                    ..happening
                }),
        );
    }
    // A stable sort: what happened at one time stays in the order of its
    // source.
    happenings.sort_by_key(|happening| happening.occurred_at);
    Ok(Json(EntryRecord {
        entry,
        entry_number,
        happenings,
    }))
}

/// The entries `trail` of the activity trail of `attempt`, each made for
/// who asked for it among the interventions `asked` of the entry.
fn of_attempt(
    attempt: &AttemptId,
    trail: Vec<TrailEntry>,
    asked: &[Intervention],
) -> Vec<Happening> {
    let mut asked_by = interventions::asked_by(attempt, &trail, asked);
    trail
        .into_iter()
        .map(|entry| {
            let actor = asked_by.remove(&entry.sequence);
            Happening::of_trail(attempt, entry, actor)
        })
        .collect()
}
