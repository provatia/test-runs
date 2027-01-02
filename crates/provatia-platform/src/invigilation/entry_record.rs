//! The record of an entry: one list, in order of time, of what the
//! assessment platform recorded of it and of the kernel's activity trail of
//! each of its attempts, from which a disputed attempt is reconstructed.

use axum::Json;
use axum::extract::State;
use futures_util::{StreamExt, TryStreamExt, stream};
use provatia_api::json_pointer;
use provatia_kernel_client::{
    AttemptId, EventActor, QtiIdentifier, QtiValue, SuspensionReason, TrailEntry, TrailKind,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgConnection;
use sqlx::types::Json as Stored;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::incidents::{self, Incident, IncidentQuery};
use super::interventions::liftings::{self, Lifting};
use super::interventions::{self, Cause, Intervention};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::authorized;
use crate::api::kernel;
use crate::api::path_id::PathIds;
use crate::api::problem::{ApiError, ENTRY_NOT_ASSIGNED, KernelProblems};
use crate::examinations::closing;
use crate::examinations::endpoints::found;
use crate::examinations::entries;
use crate::examinations::entries::endpoints::no_entry;
use crate::examinations::moves::{self, Move};
use crate::examinations::offered_test::numbering_of;
use crate::examinations::withdrawals::{self, Withdrawal};
use crate::id::{EntryId, ExaminationId};
use crate::kernel::{REQUESTS_AT_ONCE, if_held};
use crate::records::event_type::EventType;
use crate::records::{self, Actor, AuditQuery, RecordedAdmission, RecordedAudit};
use crate::staff::assignments;
use crate::state::ApiState;

/// Something that happened to an entry.
#[derive(Debug, Serialize, ToSchema)]
struct Happening {
    /// When, by the clock of the assessment platform, or of the kernel for
    /// what its activity trail records: two that are less apart than the
    /// clocks are may stand in either order.
    #[serde(with = "time::serde::rfc3339")]
    occurred_at: OffsetDateTime,
    /// What: `entry.waiting` for an access code that made the entry wait,
    /// `entry.admitted`, `entry.refused`, `incident.recorded`,
    /// `entry.additional_time_set` for the additional time of a timed unit,
    /// `entry.score_given` for a score from elsewhere, `entry.withdrawn`,
    /// `entry.reinstated`, `entry.moved`, `attempt.termination_lifted`,
    /// `examination.closed` for a close on request that ended the attempt, or a
    /// kind of the kernel's activity trail, such as `item_viewed`.
    #[serde(rename = "type")]
    kind: String,
    /// Who: the identifier of a staff member or of a platform credential;
    /// `candidate`, also for the admission in an examination that admits
    /// automatically; `assessment_platform` for what it did by itself, such
    /// as a refusal at the end of admission or a termination by the close; or
    /// `kernel`, as when a time limit elapses.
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
    /// The seconds granted, or, for `entry.additional_time_set`, those that
    /// the entry adds to the unit from then on, unless it adds none of its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    seconds: Option<u32>,
    /// For `entry.additional_time_set`, the seconds that the entry added to
    /// the unit until then, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    former_seconds: Option<u32>,
    /// The identifier of the test outcome that a score was given of.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    outcome: Option<String>,
    /// That score, unless it says that the candidate has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    score: Option<f64>,
    /// The title, as it was then, of the examination from which the entry took
    /// that score along, if from one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    taken_along_from: Option<String>,
    /// Why the attempt was suspended, if for a reason, such as `break` for one
    /// that its candidate took or that whoever resumed everyone gave back to
    /// them, or, for a resumption, `break` where it ended a break, and
    /// `outage` at the end of an outage of the kernel.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<String>, required = false, nullable = false)]
    reason: Option<SuspensionReason>,
    /// Since when nothing had been heard of the candidate until then, where
    /// that was more than 90 seconds: for `reconnected`, and for the
    /// suspension or the completion that came before one.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    last_heard_at: Option<OffsetDateTime>,
    /// Why the entry was withdrawn, reinstated, or given a score, if the
    /// request said so, or its attempt terminated or that lifted.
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
            former_seconds: None,
            outcome: None,
            score: None,
            taken_along_from: None,
            reason: None,
            last_heard_at: None,
            stated_reason: None,
            incident: None,
            moved: None,
        }
    }

    /// Each unit to which `record`, of [`entries::SET_ADDITIONAL_TIME`], gave
    /// other seconds.
    fn of_additional_time(record: RecordedAudit) -> impl Iterator<Item = Self> {
        let (at, actor) = (record.recorded_at, record.actor);
        let of_units = json_pointer(&[entries::ADDITIONAL_SECONDS, ""]);
        let seconds = |held: Option<Value>| held.and_then(|held| u32::deserialize(held).ok());
        (record.changes.into_iter().flatten()).map(move |change| Self {
            unit: change.field.strip_prefix(&of_units).map(str::to_owned),
            seconds: seconds(change.after),
            former_seconds: seconds(change.before),
            ..Self::new(
                at,
                "entry.additional_time_set".to_owned(),
                actor.to_string(),
            )
        })
    }

    /// `entry` of the trail of `attempt`, which a client of the kernel made
    /// for `asked_by`, or for nobody it recorded.
    fn of_trail(attempt: &AttemptId, entry: TrailEntry, asked_by: Option<Actor>) -> Self {
        let actor = match entry.actor {
            EventActor::Candidate => Actor::Candidate.to_string(),
            EventActor::Kernel => "kernel".to_owned(),
            EventActor::Credential { .. } => {
                asked_by.unwrap_or(Actor::AssessmentPlatform).to_string()
            }
        };
        Self {
            attempt: Some(attempt.clone()),
            item: entry.item,
            unit: entry.unit.as_ref().map(QtiIdentifier::to_string),
            seconds: entry.seconds,
            reason: entry.reason,
            last_heard_at: entry.last_heard_at,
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

impl From<Lifting> for Happening {
    fn from(lifting: Lifting) -> Self {
        Self {
            attempt: Some(lifting.attempt),
            stated_reason: Some(lifting.reason),
            ..Self::new(
                lifting.lifted_at,
                EventType::AttemptTerminationLifted.to_string(),
                lifting.actor.to_string(),
            )
        }
    }
}

impl From<Move> for Happening {
    fn from(moved: Move) -> Self {
        let happening = Self::new(
            moved.moved_at,
            "entry.moved".to_owned(),
            moved.actor.to_string(),
        );
        Self {
            attempt: moved.completed_attempt.clone(),
            moved: Some(moved),
            ..happening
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
    /// The entry's number, by which a page that names no candidate shows it,
    /// drawn at random with its first access code.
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
                   that made it wait, its admissions and refusals, each change of its additional time, each score from \
                   elsewhere that it was given, its incidents, those of its room and of the whole \
                   examination, its withdrawals and reinstatements, the lifting of a termination, its move to another \
                   examination or from one, each with the reason, and the entries of the kernel's activity trail of \
                   each of its attempts, in which an intervention names who asked for it. The termination that \
                   completed the attempt of a move is left out, and that of a close on request is \
                   `examination.closed`, with who closed the examination.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        ("entry" = EntryId, Path, description = "The entry"),
    ),
    responses(
        (status = 200, description = "The record", body = EntryRecord),
        (status = 403, description = ENTRY_NOT_ASSIGNED),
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
    let admissions = records::list_admissions(&mut transaction, entry).await?;
    let timed = list_additional_times(&mut transaction, entry).await?;
    let scored = list_scores(&mut transaction, entry).await?;
    let mut incidents = incidents::list(
        &mut transaction,
        &IncidentQuery {
            examination,
            entry: Some(entry),
            rooms: None,
            page: None,
        },
    )
    .await?;
    let room = held.room.as_deref();
    incidents.extend(incidents::list_shared(&mut transaction, examination, room).await?);
    let attempts: Vec<AttemptId> = entries::list_attempts_of(&mut transaction, entry)
        .await?
        .into_iter()
        .map(|attempt| attempt.id)
        .collect();
    let asked = interventions::list(&mut transaction, entry).await?;
    let withdrawn = withdrawals::list(&mut transaction, &[entry]).await?;
    let lifted = liftings::list(&mut transaction, &[entry]).await?;
    let moved = moves::list_of_entry(&mut transaction, entry).await?;
    let closed_by = closing::load_asked(&mut transaction, examination)
        .await?
        .map(|asked| asked.actor);
    let client = if attempts.is_empty() {
        None
    } else {
        Some(kernel::client_in(&state, &mut transaction, organization).await?)
    };
    transaction.commit().await?;
    let mut happenings: Vec<Happening> = admissions.into_iter().map(Happening::from).collect();
    happenings.extend(incidents.into_iter().map(Happening::from));
    happenings.extend(withdrawn.into_iter().map(Happening::from));
    happenings.extend(lifted.into_iter().map(Happening::from));
    happenings.extend(timed.into_iter().chain(scored));
    // The kernel's trail says "terminated" of an attempt a move completed,
    // which the move stands for (`specs/platform/entries` "Moving an entry
    // whose attempt is open").
    let completed_by_move: Vec<&AttemptId> = asked
        .iter()
        .filter(|intervention| intervention.cause == Some(Cause::Move))
        .map(|intervention| &intervention.attempt)
        .collect();
    let terminated = trail_kind(TrailKind::Terminated);
    happenings.extend(moved.into_iter().map(Happening::from));
    if let Some(client) = client {
        let trails: Vec<Vec<Happening>> = stream::iter(attempts)
            .map(async |attempt| {
                let trail = if_held(interventions::trail(&client, &attempt).await)?;
                let trail = trail.unwrap_or_default();
                let told = of_attempt(&attempt, trail, &asked, closed_by);
                Ok::<_, provatia_kernel_client::RequestError>(told)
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
        entry_number: held.number,
        happenings,
    }))
}

/// Each unit of which the additional time of `entry` was changed.
async fn list_additional_times(
    transaction: &mut PgConnection,
    entry: EntryId,
) -> Result<Vec<Happening>, sqlx::Error> {
    let query = AuditQuery {
        action: Some(entries::SET_ADDITIONAL_TIME),
        resource: Some(&entry.to_string()),
        ..AuditQuery::default()
    };
    let changed = records::list(transaction, &query, None).await?;
    Ok(changed
        .into_iter()
        .flat_map(Happening::of_additional_time)
        .collect())
}

/// Each score from elsewhere that `entry` was given.
async fn list_scores(
    transaction: &mut PgConnection,
    entry: EntryId,
) -> Result<Vec<Happening>, sqlx::Error> {
    type Given = (
        OffsetDateTime,
        String,
        String,
        Stored<QtiValue>,
        Option<String>,
        Option<String>,
    );
    let given: Vec<Given> = sqlx::query_as(
        "SELECT given_at, given_by, outcome, value, reason, taken_along_from FROM entry_scores
         WHERE entry_id = $1",
    )
    .bind(entry)
    .fetch_all(transaction)
    .await?;
    let happening = |(at, by, outcome, value, stated_reason, from): Given| Happening {
        outcome: Some(outcome),
        score: value.number(),
        taken_along_from: from,
        stated_reason,
        ..Happening::new(at, "entry.score_given".to_owned(), by)
    };
    Ok(given.into_iter().map(happening).collect())
}

/// The entries `trail` of the activity trail of `attempt`, each made for
/// who asked for it among the interventions `asked` of the entry. A
/// termination that none of these asked for is the close of the examination
/// that `closed_by` asked for, which may not be recorded yet.
fn of_attempt(
    attempt: &AttemptId,
    trail: Vec<TrailEntry>,
    asked: &[Intervention],
    closed_by: Option<Actor>,
) -> Vec<Happening> {
    let made = interventions::carried_out(&trail, asked);
    trail
        .into_iter()
        .map(|entry| {
            let asked = made.get(&entry.sequence);
            let asked_by = asked.map(|asked| asked.actor);
            if asked_by.is_none() && entry.kind == TrailKind::Terminated {
                Happening {
                    kind: EventType::ExaminationClosed.to_string(),
                    ..Happening::of_trail(attempt, entry, closed_by)
                }
            } else {
                Happening {
                    stated_reason: asked.and_then(|asked| asked.stated_reason.clone()),
                    ..Happening::of_trail(attempt, entry, asked_by)
                }
            }
        })
        .collect()
}
