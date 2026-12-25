//! The queue of work no request triggers, a row for each organisation and
//! kind of work of which some is left. The transaction that creates work
//! queues it, due when the work is. A worker of any instance
//! ([`worker`](crate::worker)) claims a due row for `LEASE`, with `FOR NO KEY
//! UPDATE SKIP LOCKED`, so that one instance processes it at a time, and
//! queues it again at the next time some of the work is due, or deletes it
//! when none is left, so that an organisation without work costs the queue
//! one run in the 90 days an event is kept. Of one organisation at most one
//! row of the kinds that wait for no long work (`PROMPT`) is claimed at
//! once, and one of the others, so that long work, of the organisation or of
//! any other, holds up no close (`specs/platform/examinations` "Closes beside
//! long work"). A lease that ends before its row is processed, as when its
//! instance stops, lets a worker claim the row again, so every row is
//! processed at least once. A row whose processing fails is due again after a
//! wait that doubles with each failure in a row, from `FIRST_WAIT` up to
//! `MAX_WAIT`, which work queued meanwhile does not shorten. Each time is the
//! instance's clock, never PostgreSQL's, as the kernel's queues measure
//! theirs. The module owns the table `queued_work`.

use std::time::Duration;

use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;

use crate::database::organization_transaction;
use crate::id::OrganizationId;

/// The kinds that wait for no long work: those that end an examination or act
/// in an attempt, and the computation of ranks, which takes seconds at
/// 100,000 entries and asks the kernel nothing.
const PROMPT: [Kind; 4] = [Kind::Closes, Kind::Ends, Kind::Interventions, Kind::Ranks];

/// How long the processing of a row may take from its claim, past which it
/// fails, to be repeated: less than [`LEASE`], so that two workers never
/// process one row, and the row is still the worker's to hold back.
pub(crate) const PROCESSING_TIMEOUT: Duration = Duration::from_secs(50);

/// How long a claim holds a row, past which a worker of any instance claims
/// it again, as the kernel's queues hold theirs (`docs/kernel.md`,
/// "Queues").
const LEASE: time::Duration = time::Duration::seconds(60);

/// The wait before a row whose processing failed once is claimed again: as
/// long as a worker that finds nothing due waits before it looks again.
/// Chosen, not measured.
const FIRST_WAIT: time::Duration = time::Duration::seconds(15);

/// The longest wait before a row whose processing keeps failing is claimed
/// again. Chosen, not measured.
const MAX_WAIT: time::Duration = time::Duration::minutes(4);

provatia_api::named_values! {
    /// A kind of work.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Kind("a kind of work", "A kind of work no request triggers.") {
        /// Deleting the organisation's expired records.
        ExpiredRecords = "expired_records",
        /// Removing the organisation's previews that ended or began long ago.
        Previews = "previews",
        /// Asking the kernel for the organisation's erasures.
        Erasures = "erasures",
        /// Settling the organisation's deletions of content.
        ContentDeletions = "content_deletions",
        /// Ending the admission of the organisation's examinations, closing
        /// them, and settling the closes asked for.
        Closes = "closes",
        /// Deleting the organisation's closed examinations whose retention has
        /// passed, and settling the deletions asked for.
        Deletions = "deletions",
        /// Settling the changes of the ends of the organisation's examinations.
        Ends = "ends",
        /// Settling the interventions in the organisation's attempts.
        Interventions = "interventions",
        /// Settling the rescorings of the organisation's examinations.
        Rescorings = "rescorings",
        /// Settling the pending marks of the organisation's responses.
        Marks = "marks",
        /// Settling the pending corrections of the organisation's scores.
        Corrections = "corrections",
        /// Deleting the deliveries the organisation's publications left.
        Publications = "publications",
        /// Moving into the audit trail the organisation's records of requests
        /// whose answer was lost.
        UnconfirmedRecords = "unconfirmed_records",
        /// Sending the kernel the scores from elsewhere that changed after an
        /// attempt of their entry was completed.
        GivenScores = "given_scores",
        /// Computing the cohort scores of the organisation's examinations.
        CohortScores = "cohort_scores",
        /// Releasing the results kept at the close of the organisation's
        /// examinations whose candidates may cancel them.
        Releases = "releases",
        /// Checking the score reports of the organisation's queued entries
        /// against their results.
        Reports = "reports",
        /// Computing the ranks of the organisation's examinations.
        Ranks = "ranks",
        /// Erasing the photos of the organisation's candidates whose
        /// retention has passed.
        Photos = "photos",
    }
}

/// A claim on a due row, which ends at the time it holds.
#[derive(Debug, sqlx::FromRow)]
pub struct Claim {
    /// The organisation whose work the row is.
    #[sqlx(rename = "organization_id")]
    pub organization: OrganizationId,
    /// The work.
    pub kind: Kind,
    /// When the claim ends, as stored.
    #[sqlx(rename = "claimed_until")]
    held: OffsetDateTime,
}

impl Claim {
    /// When the row was claimed, before anything of it was processed.
    pub(crate) fn began_at(&self) -> OffsetDateTime {
        self.held - LEASE
    }

    /// Until when the row may be processed: [`PROCESSING_TIMEOUT`] after it
    /// was claimed, however long the claim took to commit.
    pub(crate) fn ends_at(&self) -> OffsetDateTime {
        self.began_at() + PROCESSING_TIMEOUT
    }
}

/// Queues the work `kind` of the organisation `transaction` acts for, which
/// creates it there, due at `due_at`, unless it is queued and due by then,
/// or held back after a failure.
///
/// A row queued already is locked until the transaction ends, with the lock
/// a foreign key takes, which any number of transactions hold at once: the
/// worker that has processed the row takes one that excludes it before it
/// looks for work that is left, so that it finds what this transaction
/// creates.
///
/// # Errors
///
/// Returns the database's error.
pub async fn insert(
    transaction: &mut PgConnection,
    kind: Kind,
    due_at: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "WITH queued AS (
             SELECT FROM queued_work WHERE kind = $1 AND due_at <= $2 FOR KEY SHARE
         )
         INSERT INTO queued_work (organization_id, kind, due_at)
         SELECT provatia_current_organization(), $1, $2 WHERE NOT EXISTS (SELECT FROM queued)
         ON CONFLICT (organization_id, kind)
         DO UPDATE SET due_at = CASE WHEN queued_work.failures = 0
             THEN least(queued_work.due_at, EXCLUDED.due_at)
             ELSE queued_work.due_at END",
    )
    .bind(kind)
    .bind(due_at)
    .execute(transaction)
    .await?;
    Ok(())
}

/// Claims, in `transaction`, which acts for the organisation directory, the
/// row due earliest at `now`, for `LEASE`, or none when no such row is due:
/// of the kinds `PROMPT` alone when `prompt`, and never of an organisation
/// another row of which is claimed, where both are of those kinds or neither
/// is. A row another transaction is claiming is skipped, so that two workers
/// claim two rows. Two workers that claim at the same moment may each claim
/// such a row of one organisation.
///
/// # Errors
///
/// Returns the database's error.
pub async fn update_claim(
    transaction: &mut PgConnection,
    now: OffsetDateTime,
    prompt: bool,
) -> Result<Option<Claim>, sqlx::Error> {
    sqlx::query_as(
        "UPDATE queued_work SET claimed_until = $2
         WHERE (organization_id, kind) = (
             SELECT organization_id, kind FROM queued_work due
             WHERE due_at <= $1
                 AND (kind = ANY($3) OR NOT $4)
                 AND NOT EXISTS (
                     SELECT FROM queued_work claimed
                     WHERE claimed.organization_id = due.organization_id
                         AND claimed.claimed_until > $1
                         AND (claimed.kind = ANY($3)) = (due.kind = ANY($3)))
             ORDER BY due_at
             LIMIT 1
             FOR NO KEY UPDATE SKIP LOCKED)
         RETURNING organization_id, kind, claimed_until",
    )
    .bind(now)
    .bind(now + LEASE)
    .bind(PROMPT)
    .bind(prompt)
    .fetch_optional(transaction)
    .await
}

/// Queues the row `claim` holds again, with no failure counted, at the time
/// `load_due` gives, the next at which some of its work is due, or deletes
/// it when none is left, while the claim holds it.
pub(crate) async fn update_finished(
    pool: &PgPool,
    claim: &Claim,
    load_due: impl AsyncFnOnce(&mut PgConnection) -> Result<Option<OffsetDateTime>, sqlx::Error>,
) -> Result<(), sqlx::Error> {
    let mut transaction = organization_transaction(pool, claim.organization).await?;
    // Waits for the transactions that have found the row queued, whose work
    // the next statement then finds.
    let held: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM queued_work WHERE kind = $1 AND claimed_until = $2 FOR UPDATE",
    )
    .bind(claim.kind)
    .bind(claim.held)
    .fetch_optional(&mut *transaction)
    .await?;
    if held.is_none() {
        return Ok(());
    }
    if let Some(due_at) = load_due(&mut transaction).await? {
        sqlx::query(
            "UPDATE queued_work SET due_at = $2, claimed_until = NULL, failures = 0
             WHERE kind = $1",
        )
        .bind(claim.kind)
        .bind(due_at)
        .execute(&mut *transaction)
        .await?;
    } else {
        sqlx::query("DELETE FROM queued_work WHERE kind = $1")
            .bind(claim.kind)
            .execute(&mut *transaction)
            .await?;
    }
    transaction.commit().await
}

/// Counts in the row `claim` holds that it was not processed, ends the claim,
/// and makes the row due after [`FIRST_WAIT`] doubled for each earlier time in
/// a row, at most [`MAX_WAIT`], while the claim holds it.
pub(crate) async fn update_failure(pool: &PgPool, claim: &Claim) -> Result<(), sqlx::Error> {
    let mut transaction = organization_transaction(pool, claim.organization).await?;
    sqlx::query(
        "UPDATE queued_work
         SET failures = failures + 1,
             claimed_until = NULL,
             due_at = $3 + least(
                 make_interval(secs => $4) * power(2, least(failures, 30)),
                 make_interval(secs => $5))
         WHERE kind = $1 AND claimed_until = $2",
    )
    .bind(claim.kind)
    .bind(claim.held)
    .bind(OffsetDateTime::now_utc())
    .bind(FIRST_WAIT.as_seconds_f64())
    .bind(MAX_WAIT.as_seconds_f64())
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_may_be_processed_until_the_background_timeout_after_its_claim() {
        let claimed_at = OffsetDateTime::UNIX_EPOCH;
        let claim = Claim {
            organization: OrganizationId::generate(),
            kind: Kind::Photos,
            held: claimed_at + LEASE,
        };
        assert_eq!(claim.ends_at(), claimed_at + PROCESSING_TIMEOUT);
    }
}
