//! The queue of work no request triggers, a row for each organisation and
//! kind of work of which some is left, and the worker each instance runs on
//! it. The transaction that creates work queues it, due when the work is. A
//! worker claims a due row for `LEASE`, with `FOR NO KEY UPDATE SKIP
//! LOCKED`, so that one instance processes it at a time, processes it, and
//! queues it again at the next time some of the work is due, or deletes it
//! when none is left, so that an organisation without work costs the queue
//! one run in the 90 days an event is kept. It processes `MAX_ROWS_AT_ONCE`
//! rows at once, and keeps a place among them for the kinds that wait for no
//! long work (`PROMPT`). Of one organisation it claims at most one row of
//! those kinds and one of the others, so that long work, of the organisation
//! or of any other, holds up no close
//! (`specs/platform/examinations` "Closes beside long work"). A lease that
//! ends before its row is processed, as when its instance stops, lets a
//! worker of any instance claim the row again, so every row is processed at
//! least once, and each kind's processing is written to be repeated, and to
//! be cut off `BACKGROUND_TIMEOUT` after its row was claimed: what it had
//! done by then stays done. A row whose processing fails, or is cut off, is
//! due again after a wait that doubles with each failure in a row, from
//! `FIRST_WAIT` up to `MAX_WAIT`, which work queued meanwhile does not
//! shorten; so is one whose organisation is suspended in the kernel, which is
//! no failure to report. Each time is the instance's clock, never
//! PostgreSQL's, as the kernel's queues measure theirs. The module owns the
//! table `queued_work`.

use std::panic::AssertUnwindSafe;
use std::sync::Arc;
use std::time::Duration;

use futures_util::FutureExt;
use provatia_service::log;
use provatia_service::sealing::SealingKeys;
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use tokio::task::{AbortHandle, JoinSet};
use uuid::Uuid;

use crate::candidates::{erasures, photos};
use crate::cohort_scoring;
use crate::content::{self, previews};
use crate::database::{
    BACKGROUND_TIMEOUT, Database, directory_transaction, in_background, organization_transaction,
};
use crate::examinations::kernel_requests::{self, Asked};
use crate::examinations::{changes, closing, deletion, publication};
use crate::expiry;
use crate::id::OrganizationId;
use crate::invigilation::interventions;
use crate::kernel::{Kernel, TenantError};
use crate::marking::{corrections, marks, settlements};
use crate::metrics;
use crate::records::unconfirmed;
use crate::results::{choices, ranks, rescorings};
use crate::score_reports;

/// How often a worker that found no due row looks again. Chosen, not
/// measured.
const POLL_INTERVAL: Duration = Duration::from_secs(15);

/// The rows of any kind a worker processes at once. Two, since more would let
/// the 8 requests to the kernel that each row makes at once take more than
/// half the connections a kernel instance holds to its database. Chosen, not
/// measured.
const MAX_ROWS_OF_ANY_KIND: usize = 2;

/// The rows a worker processes at once: beside [`MAX_ROWS_OF_ANY_KIND`], one
/// that only the kinds [`PROMPT`] take, so that one of them is claimed within
/// [`POLL_INTERVAL`] of when it is due. Those ask the kernel for one thing at
/// a time, but for the attempts a close on request terminates.
const MAX_ROWS_AT_ONCE: usize = MAX_ROWS_OF_ANY_KIND + 1;

/// The kinds that wait for no long work: those that end an examination or act
/// in an attempt, and the computation of ranks, which takes seconds at
/// 100,000 entries and asks the kernel nothing.
const PROMPT: [&str; 4] = [
    Kind::Closes.name(),
    Kind::Ends.name(),
    Kind::Interventions.name(),
    Kind::Ranks.name(),
];

/// How long a claim holds a row, past which a worker of any instance claims
/// it again, as the kernel's queues hold theirs (`docs/kernel.md`,
/// "Queues"): longer than [`BACKGROUND_TIMEOUT`], so that two workers never
/// process one row.
const LEASE: time::Duration = time::Duration::seconds(60);

/// The wait before a row whose processing failed once is claimed again:
/// [`POLL_INTERVAL`], since a worker that finds nothing due looks again only
/// then. Chosen, not measured.
const FIRST_WAIT: time::Duration = time::Duration::seconds(15);

/// The longest wait before a row whose processing keeps failing is claimed
/// again. Chosen, not measured.
const MAX_WAIT: time::Duration = time::Duration::minutes(4);

/// How long after its processing the work of deleting an organisation's
/// expired records is due again at the earliest: with [`POLL_INTERVAL`], a
/// record is deleted within 16 minutes of its expiry, inside the hour
/// `specs/platform/operations` "Expired records" allows. Chosen, not
/// measured.
const EXPIRED_RECORDS_INTERVAL: time::Duration = time::Duration::minutes(15);

/// How long after its processing work that waits for the kernel is due
/// again at the earliest: for it to remove the data of an ended preview's
/// delivery, which its test of one item waits for, or that of an erased
/// candidate, or to answer a deletion of content. Chosen, not measured.
const KERNEL_INTERVAL: time::Duration = time::Duration::minutes(1);

/// How long after its processing the work of an organisation's examinations
/// is due again at the earliest: with [`POLL_INTERVAL`], an examination is
/// closed within the 60 seconds `specs/platform/examinations` "Closing"
/// allows, the 30 seconds of a request to the kernel included (design
/// decision "Work that no request triggers is a queue of the organisation").
const EXAMINATIONS_INTERVAL: time::Duration = time::Duration::seconds(15);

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

impl Kind {
    /// How long after its processing the work is due again at the earliest.
    const fn interval(self) -> time::Duration {
        match self {
            Self::ExpiredRecords | Self::Photos => EXPIRED_RECORDS_INTERVAL,
            Self::Previews | Self::Erasures | Self::ContentDeletions => KERNEL_INTERVAL,
            Self::Closes
            | Self::Deletions
            | Self::Ends
            | Self::Interventions
            | Self::Rescorings
            | Self::Marks
            | Self::Corrections
            | Self::Publications
            | Self::UnconfirmedRecords
            | Self::CohortScores
            | Self::Releases
            | Self::Reports
            | Self::Ranks => EXAMINATIONS_INTERVAL,
        }
    }

    /// When the first of the work that is left to the organisation
    /// `transaction` acts for is due, or `None` when none is.
    async fn load_due(
        self,
        transaction: &mut PgConnection,
    ) -> Result<Option<OffsetDateTime>, sqlx::Error> {
        match self {
            Self::ExpiredRecords => expiry::load_due(transaction).await.map(Some),
            Self::Previews => previews::load_due(transaction).await,
            Self::Erasures => erasures::load_due(transaction).await,
            Self::ContentDeletions => content::deletion::load_due(transaction).await,
            Self::Closes => closing::load_due(transaction).await,
            Self::Deletions => deletion::load_due(transaction).await,
            Self::Ends => kernel_requests::load_due(transaction, Asked::End).await,
            Self::Interventions => interventions::load_due(transaction).await,
            Self::Rescorings => rescorings::load_due(transaction).await,
            Self::Marks => marks::load_due(transaction).await,
            Self::Corrections => corrections::load_due(transaction).await,
            Self::Publications => publication::load_due(transaction).await,
            Self::UnconfirmedRecords => unconfirmed::load_due(transaction).await,
            Self::CohortScores => cohort_scoring::load_due(transaction).await,
            Self::Releases => choices::load_due(transaction).await,
            Self::Reports => score_reports::load_due(transaction).await,
            Self::Ranks => ranks::load_due(transaction).await,
            Self::Photos => photos::load_due(transaction).await,
        }
    }
}

/// A claim on a due row, which ends at the time it holds.
#[derive(Debug)]
pub struct Claim {
    /// The organisation whose work the row is.
    pub organization: OrganizationId,
    /// The work.
    pub kind: Kind,
    /// When the claim ends, as stored.
    held: OffsetDateTime,
}

/// What the worker processes the queue with.
#[derive(Debug)]
pub struct Work {
    /// The database.
    pub database: Database,
    /// The kernel, which most kinds of work ask.
    pub kernel: Kernel,
    /// The key that opens each organisation's API credential.
    pub secret_keys: SealingKeys,
}

/// The worker of an instance, which processes due rows until it is dropped.
#[derive(Debug)]
pub struct Worker(AbortHandle);

impl Worker {
    /// Starts processing the due rows of the queue on the database of
    /// `work`.
    #[must_use]
    pub fn start(work: Work) -> Self {
        Self(tokio::spawn(process_due(work)).abort_handle())
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.0.abort();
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
    .bind(kind.name())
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
///
/// # Panics
///
/// Panics if the database holds a kind of work this release does not name,
/// which its migrations' check refuses.
pub async fn update_claim(
    transaction: &mut PgConnection,
    now: OffsetDateTime,
    prompt: bool,
) -> Result<Option<Claim>, sqlx::Error> {
    let claimed: Option<(Uuid, String, OffsetDateTime)> = sqlx::query_as(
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
    .await?;
    Ok(claimed.map(|(organization, kind, held)| Claim {
        organization: OrganizationId::from(organization),
        kind: kind.parse().expect("the database holds a kind of work"),
        held,
    }))
}

/// Processes the due rows of the queue on the database of `work`, up to
/// [`MAX_ROWS_AT_ONCE`] at once, until aborted, which aborts each.
async fn process_due(work: Work) {
    let work = Arc::new(work);
    let mut processing = JoinSet::new();
    loop {
        if processing.len() == MAX_ROWS_AT_ONCE {
            // A panic has printed why, and its row is claimed again once the
            // lease ends.
            let _ = processing.join_next().await;
        }
        let prompt = processing.len() >= MAX_ROWS_OF_ANY_KIND;
        match in_background(claim(work.database.pool(), prompt)).await {
            Ok(Some(claim)) => {
                let work = Arc::clone(&work);
                processing.spawn(async move { process(&work, &claim).await });
                continue;
            }
            Ok(None) => {}
            Err(error) => log::warning(
                "the queue cannot be read",
                [("error", json!(log::chain(&error)))],
            ),
        }
        // A row whose processing ends may leave another of its organisation
        // due.
        tokio::select! {
            () = tokio::time::sleep(POLL_INTERVAL) => {}
            Some(_) = processing.join_next() => {}
        }
    }
}

/// Claims a due row, as [`update_claim`] does, in a transaction of its own.
async fn claim(pool: &PgPool, prompt: bool) -> Result<Option<Claim>, sqlx::Error> {
    let mut transaction = directory_transaction(pool).await?;
    let claimed = update_claim(&mut transaction, OffsetDateTime::now_utc(), prompt).await?;
    transaction.commit().await?;
    Ok(claimed)
}

/// Processes the row `claim` holds, and queues it again when some of its
/// work is left, or holds it back when its processing fails, which is
/// logged and counted, or when the kernel refuses it since the organisation
/// is suspended, which is neither. A panic is such a failure, and so is
/// processing that has not ended [`BACKGROUND_TIMEOUT`] after the row was
/// claimed, so that it ends within the lease, and no row keeps another from
/// its processing for longer.
async fn process(work: &Work, claim: &Claim) {
    let pool = work.database.pool();
    let carrying_out = AssertUnwindSafe(carry_out(work, claim)).catch_unwind();
    let left = time_left(claim, OffsetDateTime::now_utc());
    let failure = match tokio::time::timeout(left, carrying_out).await {
        Ok(Ok(Ok(()))) => Ok(()),
        Ok(Ok(Err(error))) if error.is_suspension() => Err(None),
        Ok(Ok(Err(error))) => Err(Some(log::chain(&error))),
        // The panic has printed why.
        Ok(Err(_)) => Err(Some("the processing ended in a panic".to_owned())),
        Err(_) => Err(Some(format!(
            "the processing did not end within {} s of the claim",
            BACKGROUND_TIMEOUT.as_secs()
        ))),
    };
    let finished = match failure {
        Ok(()) => in_background(update_finished(pool, claim)).await,
        // The follower logs that the organisation is suspended.
        Err(None) => in_background(update_failure(pool, claim)).await,
        Err(Some(cause)) => {
            metrics::record_queue_failure(claim.kind.name());
            log::warning(
                "a queued row was not processed",
                [
                    ("organization", json!(claim.organization.to_string())),
                    ("kind", json!(claim.kind.name())),
                    ("error", json!(cause)),
                ],
            );
            in_background(update_failure(pool, claim)).await
        }
    };
    if let Err(error) = finished {
        // The claim ends at its lease, after which the row is claimed again.
        log::warning(
            "a queued row's claim cannot be ended",
            [("error", json!(log::chain(&error)))],
        );
    }
}

/// The time left at `now` to process the row `claim` holds: until
/// [`BACKGROUND_TIMEOUT`] after it was claimed, however long the claim took
/// to commit, and none once that has passed.
fn time_left(claim: &Claim, now: OffsetDateTime) -> Duration {
    let ends = claim.held - LEASE + BACKGROUND_TIMEOUT;
    Duration::try_from(ends - now).unwrap_or(Duration::ZERO)
}

/// Carries out what is due of the work of the row `claim` holds.
async fn carry_out(work: &Work, claim: &Claim) -> Result<(), TenantError> {
    let Work {
        database,
        kernel,
        secret_keys: key,
    } = work;
    let pool = database.pool();
    let organization = claim.organization;
    match claim.kind {
        Kind::ExpiredRecords => Ok(expiry::delete_expired(pool, organization).await?),
        Kind::Previews => previews::remove_due(pool, kernel, key, organization).await,
        Kind::Erasures => erasures::ask_each(pool, kernel, key, organization).await,
        Kind::ContentDeletions => {
            content::deletion::settle_each(pool, kernel, key, organization).await
        }
        Kind::Closes => closing::close_due(database, kernel, key, organization).await,
        Kind::Deletions => deletion::delete_due(pool, kernel, key, organization).await,
        Kind::Ends => changes::settle_each(pool, kernel, key, organization).await,
        Kind::Interventions => interventions::settle_each(pool, kernel, key, organization).await,
        Kind::Rescorings => rescorings::settle_each(pool, kernel, key, organization).await,
        Kind::Marks => settlements::settle_each(pool, kernel, key, organization).await,
        Kind::Corrections => corrections::settle_each(pool, kernel, key, organization).await,
        Kind::Publications => publication::remove_due(pool, kernel, key, organization).await,
        Kind::UnconfirmedRecords => Ok(unconfirmed::settle_each(pool, organization).await?),
        Kind::CohortScores => cohort_scoring::compute_due(pool, kernel, key, organization).await,
        Kind::Releases => choices::release_at_close(database, kernel, key, organization).await,
        Kind::Reports => score_reports::settle_each(pool, kernel, key, organization).await,
        Kind::Ranks => Ok(ranks::compute_due(pool, organization, OffsetDateTime::now_utc()).await?),
        Kind::Photos => Ok(photos::erase_due(pool, organization, OffsetDateTime::now_utc()).await?),
    }
}

/// Queues the row `claim` holds again, with no failure counted, at the next
/// time some of its work is due, and at its kind's interval from now at the
/// earliest, or deletes it when none is left, while the claim holds it.
async fn update_finished(pool: &PgPool, claim: &Claim) -> Result<(), sqlx::Error> {
    let mut transaction = organization_transaction(pool, claim.organization).await?;
    // Waits for the transactions that have found the row queued, whose work
    // the next statement then finds.
    let held: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM queued_work WHERE kind = $1 AND claimed_until = $2 FOR UPDATE",
    )
    .bind(claim.kind.name())
    .bind(claim.held)
    .fetch_optional(&mut *transaction)
    .await?;
    if held.is_none() {
        return Ok(());
    }
    if let Some(due_at) = claim.kind.load_due(&mut transaction).await? {
        sqlx::query(
            "UPDATE queued_work SET due_at = $2, claimed_until = NULL, failures = 0
             WHERE kind = $1",
        )
        .bind(claim.kind.name())
        .bind(due_at.max(OffsetDateTime::now_utc() + claim.kind.interval()))
        .execute(&mut *transaction)
        .await?;
    } else {
        sqlx::query("DELETE FROM queued_work WHERE kind = $1")
            .bind(claim.kind.name())
            .execute(&mut *transaction)
            .await?;
    }
    transaction.commit().await
}

/// Counts in the row `claim` holds that it was not processed, ends the claim,
/// and makes the row due after [`FIRST_WAIT`] doubled for each earlier time in
/// a row, at most [`MAX_WAIT`], while the claim holds it.
async fn update_failure(pool: &PgPool, claim: &Claim) -> Result<(), sqlx::Error> {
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
    .bind(claim.kind.name())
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
    fn a_row_is_processed_until_the_background_timeout_after_its_claim() {
        let now = OffsetDateTime::now_utc();
        let claimed = |ago: time::Duration| Claim {
            organization: OrganizationId::generate(),
            kind: Kind::Photos,
            held: now - ago + LEASE,
        };
        assert_eq!(
            time_left(&claimed(time::Duration::ZERO), now),
            BACKGROUND_TIMEOUT
        );
        assert_eq!(
            time_left(&claimed(time::Duration::seconds(30)), now),
            BACKGROUND_TIMEOUT
                .checked_sub(Duration::from_secs(30))
                .expect("the timeout is longer than 30 seconds")
        );
        assert_eq!(time_left(&claimed(LEASE), now), Duration::ZERO);
    }
}
