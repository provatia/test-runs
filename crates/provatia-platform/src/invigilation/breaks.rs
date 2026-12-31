//! The breaks the candidates of an examination took, which its report lists
//! (`specs/platform/invigilation` "Breaks in the record and the report").
//! They are read from the kernel's activity trail of an attempt as it is
//! completed, when each has ended. The module owns the table
//! `entry_breaks`.

use std::fmt;

use provatia_kernel_client::{AttemptId, EventActor, SuspensionReason, TrailEntry, TrailKind};
use sqlx::postgres::PgRow;
use sqlx::{FromRow, PgConnection, Row};
use time::OffsetDateTime;
use uuid::Uuid;

use super::interventions;
use crate::id::{EntryId, OrganizationId};
use crate::kernel::{Tenant, TenantError};
use crate::records::Actor;

/// What ended a break.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EndedBy {
    /// The kernel, at the limit of breaks or at an end of the attempt.
    Kernel,
    /// Its candidate, or who intervened in the attempt.
    Actor(Actor),
}

impl fmt::Display for EndedBy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Kernel => f.write_str("kernel"),
            Self::Actor(actor) => actor.fmt(f),
        }
    }
}

impl FromRow<'_, PgRow> for EndedBy {
    /// What the columns `actor` and `actor_id` hold.
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        match row.try_get("actor")? {
            "kernel" => Ok(Self::Kernel),
            _ => Actor::from_row(row).map(Self::Actor),
        }
    }
}

/// A break a candidate took.
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::FromRow)]
pub(crate) struct Break {
    pub(crate) started_at: OffsetDateTime,
    pub(crate) ended_at: OffsetDateTime,
    /// What ended it.
    #[sqlx(flatten)]
    pub(crate) ended_by: EndedBy,
}

/// A break of an entry of an examination.
#[derive(Debug, sqlx::FromRow)]
pub(crate) struct EntryBreak {
    #[sqlx(rename = "entry_id")]
    pub(crate) entry: EntryId,
    #[sqlx(rename = "attempt_id", try_from = "String")]
    pub(crate) attempt: AttemptId,
    #[sqlx(flatten)]
    pub(crate) taken: Break,
}

/// The breaks of `attempt`, a completed attempt of `entry` of `tenant`, as the
/// kernel's trail holds them.
///
/// # Errors
///
/// Returns the failure of the database, or of a request to the kernel.
pub(crate) async fn read(
    tenant: &Tenant,
    (entry, attempt): (EntryId, &AttemptId),
) -> Result<Vec<Break>, TenantError> {
    let trail = interventions::trail(tenant.client().await?, attempt).await?;
    let list = async |transaction: &mut _| interventions::list(transaction, entry).await;
    let asked = tenant.read(list).await?;
    let made = interventions::carried_out(&trail, &asked);
    Ok(taken(&trail, |entry| {
        made.get(&entry.sequence)
            .map_or(Actor::AssessmentPlatform, |made| made.actor)
    }))
}

/// The breaks `trail` holds. Each ends with the resumption, the suspension
/// by a client, or the completion that follows it, and one that a client gives
/// back is another; `asked_by` says who asked for what a client made.
fn taken(trail: &[TrailEntry], asked_by: impl Fn(&TrailEntry) -> Actor) -> Vec<Break> {
    let mut breaks = Vec::new();
    let mut started: Option<OffsetDateTime> = None;
    for entry in trail {
        if !matches!(
            entry.kind,
            TrailKind::Suspended
                | TrailKind::Resumed
                | TrailKind::Terminated
                | TrailKind::AttemptCompleted
        ) {
            continue;
        }
        if let Some(started_at) = started.take() {
            breaks.push(Break {
                started_at,
                ended_at: entry.occurred_at,
                ended_by: match entry.actor {
                    EventActor::Candidate => EndedBy::Actor(Actor::Candidate),
                    EventActor::Kernel => EndedBy::Kernel,
                    EventActor::Credential { .. } => EndedBy::Actor(asked_by(entry)),
                },
            });
        }
        if entry.kind == TrailKind::Suspended && entry.reason == Some(SuspensionReason::Break) {
            started = Some(entry.occurred_at);
        }
    }
    breaks
}

/// Stores the breaks of each of `attempts`, of an entry of the organisation
/// `organization`, which `transaction` acts for, but those it stores
/// already, as when a completion is applied again.
pub(crate) async fn insert(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    attempts: &[(EntryId, &AttemptId, &[Break])],
) -> Result<(), sqlx::Error> {
    let mut entries: Vec<EntryId> = Vec::new();
    let mut identifiers: Vec<&str> = Vec::new();
    let mut started: Vec<OffsetDateTime> = Vec::new();
    let mut ended: Vec<OffsetDateTime> = Vec::new();
    let mut ended_by: Vec<&str> = Vec::new();
    let mut ended_by_id: Vec<Option<Uuid>> = Vec::new();
    for (entry, attempt, breaks) in attempts {
        for taken in *breaks {
            entries.push(*entry);
            identifiers.push(attempt.as_str());
            started.push(taken.started_at);
            ended.push(taken.ended_at);
            let (kind, id) = match taken.ended_by {
                EndedBy::Kernel => ("kernel", None),
                EndedBy::Actor(actor) => (actor.kind(), actor.id()),
            };
            ended_by.push(kind);
            ended_by_id.push(id);
        }
    }
    if entries.is_empty() {
        return Ok(());
    }
    sqlx::query(
        "INSERT INTO entry_breaks
           (organization_id, entry_id, attempt_id, started_at, ended_at, ended_by, ended_by_id)
         SELECT $1, taken.* FROM unnest($2::uuid[], $3::text[], $4::timestamptz[],
                                        $5::timestamptz[], $6::text[], $7::uuid[]) AS taken
         ON CONFLICT DO NOTHING",
    )
    .bind(organization)
    .bind(entries)
    .bind(identifiers)
    .bind(started)
    .bind(ended)
    .bind(ended_by)
    .bind(ended_by_id)
    .execute(transaction)
    .await?;
    Ok(())
}

/// The breaks that the candidates of `entries` took, of the organisation
/// `transaction` acts for, in no order.
pub(crate) async fn list(
    transaction: &mut PgConnection,
    entries: &[EntryId],
) -> Result<Vec<EntryBreak>, sqlx::Error> {
    sqlx::query_as(
        "SELECT entry_id, attempt_id, started_at, ended_at, ended_by AS actor,
                ended_by_id AS actor_id
         FROM entry_breaks WHERE entry_id = ANY($1)",
    )
    .bind(entries)
    .fetch_all(transaction)
    .await
}

#[cfg(test)]
mod tests {
    use provatia_kernel_client::CredentialId;

    use super::*;
    use crate::id::StaffMemberId;

    fn at(minutes: u64) -> OffsetDateTime {
        OffsetDateTime::UNIX_EPOCH + std::time::Duration::from_mins(minutes)
    }

    /// The entry of a trail made at `minutes`, for a break where `of_break`.
    fn entry(minutes: u64, kind: TrailKind, actor: EventActor, of_break: bool) -> TrailEntry {
        TrailEntry {
            sequence: minutes,
            kind,
            actor,
            idempotency_key: None,
            occurred_at: at(minutes),
            item: None,
            unit: None,
            seconds: None,
            revision: None,
            reason: of_break.then_some(SuspensionReason::Break),
            last_heard_at: None,
        }
    }

    #[test]
    fn a_break_lasts_until_the_attempt_goes_on_is_held_or_completed_and_begins_again_given_back() {
        let credential = || EventActor::Credential {
            credential: CredentialId::from("crd_1".to_owned()),
        };
        let staff = Actor::StaffMember(StaffMemberId::generate());
        let trail = [
            entry(1, TrailKind::Suspended, EventActor::Candidate, true),
            entry(2, TrailKind::Resumed, EventActor::Kernel, true),
            entry(3, TrailKind::Suspended, credential(), false),
            entry(4, TrailKind::Resumed, credential(), false),
            entry(5, TrailKind::Suspended, EventActor::Candidate, true),
            entry(6, TrailKind::TimeGranted, credential(), false),
            entry(7, TrailKind::Suspended, credential(), false),
            entry(8, TrailKind::Suspended, credential(), true),
            entry(9, TrailKind::Resumed, EventActor::Candidate, true),
            entry(10, TrailKind::Suspended, EventActor::Candidate, true),
            entry(11, TrailKind::AttemptCompleted, EventActor::Kernel, false),
        ];

        let breaks = taken(&trail, |_| staff);

        let lasting = |started: u64, ended: u64, ended_by| Break {
            started_at: at(started),
            ended_at: at(ended),
            ended_by,
        };
        assert_eq!(
            breaks,
            [
                lasting(1, 2, EndedBy::Kernel),
                lasting(5, 7, EndedBy::Actor(staff)),
                lasting(8, 9, EndedBy::Actor(Actor::Candidate)),
                lasting(10, 11, EndedBy::Kernel),
            ]
        );
    }
}
