//! The breaks the candidates of an examination took, which its report lists
//! (`specs/platform/invigilation` "Breaks in the record and the report").
//! They are read from the kernel's activity trail of an attempt as it is
//! completed, when each has ended. The module owns the table
//! `entry_breaks`.

use std::fmt;

use provatia_kernel_client::{
    AttemptId, Client, SuspensionReason, TrailActor, TrailEntry, TrailKind,
};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use super::interventions;
use crate::database::{in_background, organization_transaction};
use crate::id::{EntryId, ExaminationId, OrganizationId};
use crate::kernel::TenantError;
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

/// A break a candidate took.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Break {
    /// When it started.
    pub started_at: OffsetDateTime,
    /// When it ended.
    pub ended_at: OffsetDateTime,
    /// What ended it.
    pub ended_by: EndedBy,
}

/// A break of an entry of an examination.
#[derive(Debug)]
pub(crate) struct EntryBreak {
    /// The entry.
    pub entry: EntryId,
    /// The attempt.
    pub attempt: AttemptId,
    /// The break.
    pub taken: Break,
}

/// The breaks of `attempt`, a completed attempt of `entry` of the
/// organisation `organization`, as the kernel's trail holds them, read with
/// `client`.
///
/// # Errors
///
/// Returns the failure of the database, or of a request to the kernel.
pub(crate) async fn read(
    pool: &PgPool,
    client: &Client,
    organization: OrganizationId,
    (entry, attempt): (EntryId, &AttemptId),
) -> Result<Vec<Break>, TenantError> {
    let trail = interventions::trail(client, attempt).await?;
    let asked = in_background(async {
        let mut transaction = organization_transaction(pool, organization).await?;
        let asked = interventions::list(&mut transaction, entry).await?;
        transaction.commit().await?;
        Ok::<_, sqlx::Error>(asked)
    })
    .await?;
    let asked_by = interventions::asked_by(attempt, &trail, &asked);
    Ok(taken(&trail, |entry| {
        asked_by
            .get(&entry.sequence)
            .copied()
            .unwrap_or(Actor::AssessmentPlatform)
    }))
}

/// The breaks `trail` holds. Each ends with the resumption, the suspension
/// by a client, or the completion that follows it; `asked_by` says who asked
/// for one that a client made.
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
                    TrailActor::Candidate => EndedBy::Actor(Actor::Candidate),
                    TrailActor::Kernel => EndedBy::Kernel,
                    TrailActor::Credential { .. } => EndedBy::Actor(asked_by(entry)),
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
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn insert(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    attempts: &[(EntryId, &AttemptId, &[Break])],
) -> Result<(), sqlx::Error> {
    let mut entries: Vec<Uuid> = Vec::new();
    let mut identifiers: Vec<&str> = Vec::new();
    let mut started: Vec<OffsetDateTime> = Vec::new();
    let mut ended: Vec<OffsetDateTime> = Vec::new();
    let mut ended_by: Vec<&str> = Vec::new();
    let mut ended_by_id: Vec<Option<Uuid>> = Vec::new();
    for (entry, attempt, breaks) in attempts {
        for taken in *breaks {
            entries.push(entry.uuid());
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
    .bind(organization.uuid())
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

/// The breaks taken in `examination`, of the organisation `transaction`
/// acts for, in no order.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn list(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Vec<EntryBreak>, sqlx::Error> {
    type Row = (
        Uuid,
        String,
        OffsetDateTime,
        OffsetDateTime,
        String,
        Option<Uuid>,
    );
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT taken.entry_id, taken.attempt_id, taken.started_at, taken.ended_at,
                taken.ended_by, taken.ended_by_id
         FROM entry_breaks AS taken
         JOIN entries AS entry USING (organization_id, entry_id)
         WHERE entry.examination_id = $1",
    )
    .bind(examination.uuid())
    .fetch_all(transaction)
    .await?;
    rows.into_iter()
        .map(|(entry, attempt, started_at, ended_at, ended_by, id)| {
            Ok(EntryBreak {
                entry: EntryId::from(entry),
                attempt: AttemptId::from(attempt),
                taken: Break {
                    started_at,
                    ended_at,
                    ended_by: if ended_by == "kernel" {
                        EndedBy::Kernel
                    } else {
                        EndedBy::Actor(Actor::read(&ended_by, id)?)
                    },
                },
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use provatia_kernel_client::CredentialId;

    use super::*;
    use crate::id::StaffMemberId;

    fn at(minutes: i64) -> OffsetDateTime {
        OffsetDateTime::UNIX_EPOCH + time::Duration::minutes(minutes)
    }

    /// The entry of a trail made at `minutes`, for a break where `of_break`.
    fn entry(minutes: i64, kind: TrailKind, actor: TrailActor, of_break: bool) -> TrailEntry {
        TrailEntry {
            sequence: minutes,
            kind,
            actor,
            occurred_at: at(minutes),
            item: None,
            unit: None,
            seconds: None,
            reason: of_break.then_some(SuspensionReason::Break),
        }
    }

    #[test]
    fn a_break_lasts_until_the_attempt_goes_on_is_held_or_completed() {
        let credential = || TrailActor::Credential {
            credential: CredentialId::from("crd_1".to_owned()),
        };
        let staff = Actor::StaffMember(StaffMemberId::generate());
        let trail = [
            entry(1, TrailKind::Suspended, TrailActor::Candidate, true),
            entry(2, TrailKind::Resumed, TrailActor::Kernel, true),
            entry(3, TrailKind::Suspended, credential(), false),
            entry(4, TrailKind::Resumed, credential(), false),
            entry(5, TrailKind::Suspended, TrailActor::Candidate, true),
            entry(6, TrailKind::TimeGranted, credential(), false),
            entry(7, TrailKind::Suspended, credential(), false),
            entry(8, TrailKind::Resumed, credential(), false),
            entry(9, TrailKind::Suspended, TrailActor::Candidate, true),
            entry(10, TrailKind::AttemptCompleted, TrailActor::Kernel, false),
        ];

        let breaks = taken(&trail, |_| staff);

        let lasting = |started: i64, ended: i64, ended_by| Break {
            started_at: at(started),
            ended_at: at(ended),
            ended_by,
        };
        assert_eq!(
            breaks,
            [
                lasting(1, 2, EndedBy::Kernel),
                lasting(5, 7, EndedBy::Actor(staff)),
                lasting(9, 10, EndedBy::Kernel),
            ]
        );
    }
}
