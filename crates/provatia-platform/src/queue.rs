//! The queue of work no request triggers, a row for each organisation and
//! kind of work of which some is left. The transaction that creates work
//! queues it, due when the work is. A worker of any instance
//! ([`worker`](crate::worker)) claims a due row for `LEASE`, with `FOR NO KEY
//! UPDATE SKIP LOCKED`, so that one instance processes it at a time, and
//! queues it again at the next time some of the work is due, or deletes it
//! when none is left, so that an organisation without work costs the queue
//! one run in the 90 days an event is kept. Of one organisation at most one
//! row of the kinds that wait for no long work (`PROMPT`) is claimed at
//! once, and one of the others beside that of its cohort scores, so that long
//! work, of the organisation or of any other, holds up no close
//! (`specs/platform/examinations` "Closes beside long work"). A lease that
//! ends before its row is processed, as when its instance stops, lets a worker
//! claim the row again, so every row is processed at least once. A row whose
//! processing fails is due again after a wait that doubles with each failure
//! in a row, from `FIRST_WAIT` up to
//! [`LONGEST_RETRY_WAIT`], which work queued meanwhile does not shorten. Each
//! time is PostgreSQL's clock, so that all instances agree when a row is due
//! and when its lease ends. The module owns the table `queued_work`.

use std::time::Duration;

use provatia_service::LONGEST_RETRY_WAIT;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;

use crate::database::organization_transaction;
use crate::id::OrganizationId;

/// The kinds that wait for no long work: those that end an examination or act
/// in an attempt, and the computation of ranks, which takes seconds at
/// 100,000 entries and asks the kernel nothing.
const PROMPT: [Kind; 4] = [Kind::Closes, Kind::Ends, Kind::Interventions, Kind::Ranks];

/// How long a claim holds a row, past which a worker of any instance claims
/// it again, as the kernel's queues hold theirs (`docs/kernel.md`,
/// "Queues").
const LEASE: Duration = Duration::from_secs(60);

/// How long the processing of a row may take from its claim, or from the last
/// time [`renew`] put the claim's end off, past which it fails, to be
/// repeated: less than [`LEASE`], so that two workers never process one row,
/// and the row is still the worker's to hold back.
pub(crate) const PROCESSING_TIMEOUT: Duration = LEASE.saturating_sub(Duration::from_secs(10));

/// How long after its claim, or the last renewal, a claim that is renewed is
/// renewed again: half the lease, so that the rest of it is left to ask again
/// where the database does not answer.
pub(crate) const RENEWAL_INTERVAL: Duration = Duration::from_secs(LEASE.as_secs() / 2);

/// The wait before a row whose processing failed once is claimed again: as
/// long as a worker that finds nothing due waits before it looks again.
/// Chosen, not measured.
const FIRST_WAIT: time::Duration = time::Duration::seconds(15);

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
        /// Sending the kernel the scores that the marks and the corrections
        /// of the organisation's responses give.
        Marks = "marks",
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
        /// Releasing the results of the organisation that await it of the
        /// assessment platform, as those kept at a close.
        Releases = "releases",
        /// Checking the score reports of the organisation's queued entries
        /// against their results.
        Reports = "reports",
        /// Computing the ranks of the organisation's examinations.
        Ranks = "ranks",
        /// Counting how often each question of the organisation's
        /// examinations was answered right.
        RightAnswers = "right_answers",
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
    /// When it may end besides, by each renewal since whose commit was not
    /// answered.
    #[sqlx(skip)]
    asked: Vec<OffsetDateTime>,
}

impl Claim {
    /// When the row was claimed, before anything of it was processed, or when
    /// the claim was last renewed.
    pub(crate) fn began_at(&self) -> OffsetDateTime {
        self.held - LEASE
    }

    /// Every time that the row may hold as the end of this claim.
    fn ends(&self) -> Vec<OffsetDateTime> {
        [&[self.held], self.asked.as_slice()].concat()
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
    insert_due(transaction, kind, Some(due_at), Duration::ZERO).await
}

/// Queues the work `kind` as [`insert`] does, due `delay` from now.
pub(crate) async fn insert_after(
    transaction: &mut PgConnection,
    kind: Kind,
    delay: Duration,
) -> Result<(), sqlx::Error> {
    insert_due(transaction, kind, None, delay).await
}

/// Queues the work `kind` as [`insert`] does, due at `due_at` or, without
/// one, `delay` from now.
async fn insert_due(
    transaction: &mut PgConnection,
    kind: Kind,
    due_at: Option<OffsetDateTime>,
    delay: Duration,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "WITH due AS MATERIALIZED (
             SELECT coalesce($2, clock_timestamp() + make_interval(secs => $3)) AS due_at
         ), queued AS (
             SELECT FROM queued_work, due
             WHERE kind = $1 AND queued_work.due_at <= due.due_at FOR KEY SHARE OF queued_work
         )
         INSERT INTO queued_work (organization_id, kind, due_at)
         SELECT provatia_current_organization(), $1, due_at FROM due
         WHERE NOT EXISTS (SELECT FROM queued)
         ON CONFLICT (organization_id, kind)
         DO UPDATE SET due_at = CASE WHEN queued_work.failures = 0
             THEN least(queued_work.due_at, EXCLUDED.due_at)
             ELSE queued_work.due_at END",
    )
    .bind(kind)
    .bind(due_at)
    .bind(delay.as_secs_f64())
    .execute(transaction)
    .await?;
    Ok(())
}

/// Claims, in `transaction`, which acts for the organisation directory, the
/// row due earliest, for `LEASE`, or none when no such row is due: of the
/// kinds `PROMPT` alone when `prompt`, and never of an organisation
/// another row of which is claimed, where both are of those kinds or neither
/// is, unless that is of its cohort scores, whose claim may be renewed for
/// minutes. A row another transaction is claiming is skipped, so that two
/// workers claim two rows, and one claimed since it was found is not claimed
/// again: PostgreSQL asks the row itself anew once it is locked, and not what
/// a subquery read of it. Two workers that claim at the same moment may each
/// claim such a row of one organisation.
///
/// # Errors
///
/// Returns the database's error.
pub async fn update_claim(
    transaction: &mut PgConnection,
    prompt: bool,
) -> Result<Option<Claim>, sqlx::Error> {
    sqlx::query_as(
        "UPDATE queued_work SET claimed_until = now() + make_interval(secs => $1)
         WHERE (organization_id, kind) = (
             SELECT organization_id, kind FROM queued_work due
             WHERE due_at <= now()
                 AND (due.claimed_until IS NULL OR due.claimed_until <= now())
                 AND (kind = ANY($2) OR NOT $3)
                 AND NOT EXISTS (
                     SELECT FROM queued_work claimed
                     WHERE claimed.organization_id = due.organization_id
                         AND claimed.claimed_until > now()
                         AND (claimed.kind = due.kind
                             OR claimed.kind <> 'cohort_scores'
                             AND (claimed.kind = ANY($2)) = (due.kind = ANY($2))))
             ORDER BY due_at
             LIMIT 1
             FOR NO KEY UPDATE SKIP LOCKED)
         RETURNING organization_id, kind, claimed_until",
    )
    .bind(LEASE.as_secs_f64())
    .bind(PROMPT)
    .bind(prompt)
    .fetch_optional(transaction)
    .await
}

/// Has `claim` hold its row for `LEASE` from now. Returns whether it still held
/// it: once it has not, another worker may process the row. A renewal that
/// fails may have been stored all the same, and the next goes on from either.
///
/// # Errors
///
/// Returns the database's error.
pub async fn renew(pool: &PgPool, claim: &mut Claim) -> Result<bool, sqlx::Error> {
    let mut transaction = organization_transaction(pool, claim.organization).await?;
    let held: Option<OffsetDateTime> = sqlx::query_scalar(
        "UPDATE queued_work SET claimed_until = now() + make_interval(secs => $3)
         WHERE kind = $1 AND claimed_until = ANY($2) AND claimed_until > now()
         RETURNING claimed_until",
    )
    .bind(claim.kind)
    .bind(claim.ends())
    .bind(LEASE.as_secs_f64())
    .fetch_optional(&mut *transaction)
    .await?;
    claim.asked.extend(held);
    transaction.commit().await?;
    if let Some(held) = held {
        claim.held = held;
        claim.asked.clear();
    }
    Ok(held.is_some())
}

/// Queues the row `claim` holds again, with no failure counted, at the time
/// `load_due` gives, the next at which some of its work is due, and `interval`
/// from now at the earliest, or deletes it when none is left, while the claim
/// holds it.
///
/// # Errors
///
/// Returns the database's error.
pub async fn update_finished(
    pool: &PgPool,
    claim: &Claim,
    interval: time::Duration,
    load_due: impl AsyncFnOnce(&mut PgConnection) -> Result<Option<OffsetDateTime>, sqlx::Error>,
) -> Result<(), sqlx::Error> {
    let mut transaction = organization_transaction(pool, claim.organization).await?;
    // Waits for the transactions that have found the row queued, whose work
    // the next statement then finds.
    let held: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM queued_work WHERE kind = $1 AND claimed_until = ANY($2) FOR UPDATE",
    )
    .bind(claim.kind)
    .bind(claim.ends())
    .fetch_optional(&mut *transaction)
    .await?;
    if held.is_none() {
        return Ok(());
    }
    if let Some(due_at) = load_due(&mut transaction).await? {
        sqlx::query(
            "UPDATE queued_work
             SET due_at = greatest($2, now() + make_interval(secs => $3)),
                 claimed_until = NULL,
                 failures = 0
             WHERE kind = $1",
        )
        .bind(claim.kind)
        .bind(due_at)
        .bind(interval.as_seconds_f64())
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
/// and makes the row due after `FIRST_WAIT` doubled for each earlier time in a
/// row, at most [`LONGEST_RETRY_WAIT`], while the claim holds it.
///
/// # Errors
///
/// Returns the database's error.
pub async fn update_failure(pool: &PgPool, claim: &Claim) -> Result<(), sqlx::Error> {
    let mut transaction = organization_transaction(pool, claim.organization).await?;
    sqlx::query(
        "UPDATE queued_work
         SET failures = failures + 1,
             claimed_until = NULL,
             due_at = now() + least(
                 make_interval(secs => $3) * power(2, least(failures, 30)),
                 make_interval(secs => $4))
         WHERE kind = $1 AND claimed_until = ANY($2)",
    )
    .bind(claim.kind)
    .bind(claim.ends())
    .bind(FIRST_WAIT.as_seconds_f64())
    .bind(LONGEST_RETRY_WAIT.as_seconds_f64())
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await
}
