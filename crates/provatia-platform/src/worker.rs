//! The worker each instance runs on the queue of work no request triggers
//! ([`queue`]), which knows, of each kind of work, when it is due, and what
//! carries it out. It processes `MAX_ROWS_AT_ONCE` rows at once, and keeps a
//! place among them for the kinds that wait for no long work. Each kind's
//! processing is written to be repeated, and to be cut off
//! `PROCESSING_TIMEOUT` after its row was claimed: what it had done by then
//! stays done. A row whose processing fails, or is cut off, is held back; so
//! is one whose organisation is suspended in the kernel, which is no failure
//! to report.

use std::panic::AssertUnwindSafe;
use std::time::Duration;

use futures_util::FutureExt;
use provatia_service::log;
use provatia_service::transactions::unless_server_gone;
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use tokio::task::JoinSet;
use tokio::time::Instant;

use crate::candidates::{erasures, photos};
use crate::cohort_scoring;
use crate::content::{self, previews};
use crate::database::{Database, directory_transaction, read_time};
use crate::examinations::entries::given_scores;
use crate::examinations::kernel_requests::{self, Asked};
use crate::examinations::{changes, closing, deletion, publication};
use crate::expiry;
use crate::invigilation::interventions;
use crate::kernel::{Kernel, Tenant, TenantError};
use crate::marking::settlements;
use crate::metrics;
use crate::queue::{self, Claim, Kind, PROCESSING_TIMEOUT};
use crate::records::unconfirmed;
use crate::results::{ranks, releases, rescorings, right_answers};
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
/// that only the kinds take that wait for no long work, so that one of them is
/// claimed within [`POLL_INTERVAL`] of when it is due. Those ask the kernel
/// for one thing at a time, but for the attempts a close on request
/// terminates.
const MAX_ROWS_AT_ONCE: usize = MAX_ROWS_OF_ANY_KIND + 1;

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

/// How long after its processing the work `kind` is due again at the
/// earliest.
const fn interval(kind: Kind) -> time::Duration {
    match kind {
        Kind::ExpiredRecords | Kind::Photos => EXPIRED_RECORDS_INTERVAL,
        Kind::Previews | Kind::Erasures | Kind::ContentDeletions => KERNEL_INTERVAL,
        Kind::Closes
        | Kind::Deletions
        | Kind::Ends
        | Kind::Interventions
        | Kind::Rescorings
        | Kind::Marks
        | Kind::Publications
        | Kind::UnconfirmedRecords
        | Kind::GivenScores
        | Kind::CohortScores
        | Kind::Releases
        | Kind::Reports
        | Kind::Ranks
        | Kind::RightAnswers => EXAMINATIONS_INTERVAL,
    }
}

/// When the first of the work of `claim` that is left to the organisation
/// `transaction` acts for is due, or `None` when none is.
async fn load_due(
    transaction: &mut PgConnection,
    claim: &Claim,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    match claim.kind {
        Kind::ExpiredRecords => expiry::load_due(transaction).await.map(Some),
        Kind::Previews => previews::load_due(transaction).await,
        Kind::Erasures => erasures::load_due(transaction).await,
        Kind::ContentDeletions => content::deletion::load_due(transaction).await,
        Kind::Closes => closing::load_due(transaction, claim.began_at()).await,
        Kind::Deletions => deletion::load_due(transaction).await,
        Kind::Ends => kernel_requests::load_due(transaction, &[Asked::End]).await,
        Kind::Interventions => interventions::load_due(transaction).await,
        Kind::Rescorings => rescorings::load_due(transaction).await,
        Kind::Marks => settlements::load_due(transaction).await,
        Kind::Publications => publication::load_due(transaction).await,
        Kind::UnconfirmedRecords => unconfirmed::load_due(transaction).await,
        Kind::GivenScores => given_scores::load_due(transaction).await,
        Kind::CohortScores => cohort_scoring::load_due(transaction).await,
        Kind::Releases => releases::load_due(transaction).await,
        Kind::Reports => score_reports::load_due(transaction).await,
        Kind::Ranks => ranks::load_due(transaction).await,
        Kind::RightAnswers => right_answers::load_due(transaction).await,
        Kind::Photos => photos::load_due(transaction).await,
    }
}

/// Processes the due rows of the queue on `database`, whose organisations'
/// tenants `kernel` holds, up to [`MAX_ROWS_AT_ONCE`] at once, until aborted,
/// which aborts each.
pub async fn process_due(database: Database, kernel: Kernel) {
    let mut processing = JoinSet::new();
    loop {
        if processing.len() == MAX_ROWS_AT_ONCE {
            // A panic has printed why, and its row is claimed again once the
            // lease ends.
            let _ = processing.join_next().await;
        }
        let prompt = processing.len() >= MAX_ROWS_OF_ANY_KIND;
        // Before the claim, however long it takes to commit.
        let ends_at = Instant::now() + PROCESSING_TIMEOUT;
        match unless_server_gone(claim(database.pool(), prompt)).await {
            Ok(Some(claim)) => {
                let tenant = Tenant::new(database.clone(), kernel.clone(), claim.organization);
                processing.spawn(async move { process(&tenant, &claim, ends_at).await });
                continue;
            }
            Ok(None) => {}
            Err(error) => {
                metrics::record_queue_failure("queued_work");
                log::warning(
                    "the queue cannot be read",
                    [("error", json!(log::chain(&error)))],
                );
            }
        }
        // A row whose processing ends may leave another of its organisation
        // due.
        tokio::select! {
            () = tokio::time::sleep(POLL_INTERVAL) => {}
            Some(_) = processing.join_next() => {}
        }
    }
}

/// Claims a due row, as [`queue::update_claim`] does, in a transaction of its
/// own.
async fn claim(pool: &PgPool, prompt: bool) -> Result<Option<Claim>, sqlx::Error> {
    let mut transaction = directory_transaction(pool).await?;
    let claimed = queue::update_claim(&mut transaction, prompt).await?;
    transaction.commit().await?;
    Ok(claimed)
}

/// Processes the row `claim` holds, of `tenant`, and queues it again when some
/// of its work is left, or holds it back when its processing fails, which is
/// logged and counted, or when the kernel refuses it since the organisation is
/// suspended, which is neither.
async fn process(tenant: &Tenant, claim: &Claim, ends_at: Instant) {
    let pool = tenant.database.pool();
    let work = Box::pin(carry_out(tenant, claim.kind));
    let finished = match ended(work, ends_at).await {
        Ok(()) => {
            let load_due =
                async |transaction: &mut PgConnection| load_due(transaction, claim).await;
            let interval = interval(claim.kind);
            unless_server_gone(queue::update_finished(pool, claim, interval, load_due)).await
        }
        // The follower logs that the organisation is suspended.
        Err(None) => unless_server_gone(queue::update_failure(pool, claim)).await,
        Err(Some(cause)) => {
            record_failure(claim, "a queued row was not processed", &cause);
            unless_server_gone(queue::update_failure(pool, claim)).await
        }
    };
    if let Err(error) = finished {
        // The claim ends at its lease, after which the row is claimed again.
        record_failure(
            claim,
            "a queued row's claim cannot be ended",
            &log::chain(&error),
        );
    }
}

/// Counts, and logs as `message`, that the row `claim` holds is to be
/// processed again because of `cause`.
fn record_failure(claim: &Claim, message: &str, cause: &str) {
    metrics::record_queue_failure(claim.kind.name());
    log::warning(
        message,
        [
            ("organization", json!(claim.organization.to_string())),
            ("kind", json!(claim.kind.name())),
            ("error", json!(cause)),
        ],
    );
}

/// Carries out `work`, and returns why it failed, or `None` in place of a cause
/// when the kernel refused it since the organisation is suspended. A panic is
/// a failure, and so is work that has not ended by `ends_at`, so that it ends
/// within the lease of its row, and no row keeps another from its processing
/// for longer.
async fn ended(
    work: impl Future<Output = Result<(), TenantError>>,
    ends_at: Instant,
) -> Result<(), Option<String>> {
    match tokio::time::timeout_at(ends_at, AssertUnwindSafe(work).catch_unwind()).await {
        Ok(Ok(Ok(()))) => Ok(()),
        Ok(Ok(Err(error))) if error.is_suspension() => Err(None),
        Ok(Ok(Err(error))) => Err(Some(log::chain(&error))),
        // The panic has printed why.
        Ok(Err(_)) => Err(Some("the processing ended in a panic".to_owned())),
        Err(_) => Err(Some(format!(
            "the processing did not end within {} s of the claim",
            PROCESSING_TIMEOUT.as_secs()
        ))),
    }
}

/// Carries out what is due of the work `kind` of `tenant`.
async fn carry_out(tenant: &Tenant, kind: Kind) -> Result<(), TenantError> {
    let (pool, organization) = (tenant.database.pool(), tenant.organization);
    match kind {
        Kind::ExpiredRecords => Ok(expiry::delete_expired(pool, organization).await?),
        Kind::Previews => previews::remove_due(tenant).await,
        Kind::Erasures => erasures::ask_each(tenant).await,
        Kind::ContentDeletions => content::deletion::settle_each(tenant).await,
        Kind::Closes => closing::close_due(tenant).await,
        Kind::Deletions => deletion::delete_due(tenant).await,
        Kind::Ends => changes::settle_each(tenant).await,
        Kind::Interventions => interventions::settle_each(tenant).await,
        Kind::Rescorings => rescorings::settle_each(tenant).await,
        Kind::Marks => settlements::send_due(tenant).await,
        Kind::Publications => publication::remove_due(tenant).await,
        Kind::UnconfirmedRecords => Ok(unconfirmed::settle_each(pool, organization).await?),
        Kind::GivenScores => given_scores::send_due(tenant).await,
        Kind::CohortScores => cohort_scoring::compute_due(tenant).await,
        Kind::Releases => releases::release_due(tenant).await,
        Kind::Reports => score_reports::settle_each(tenant).await,
        Kind::Ranks => Ok(ranks::compute_due(pool, organization, read_time(pool).await?).await?),
        Kind::RightAnswers => right_answers::count_due(tenant).await,
        Kind::Photos => Ok(photos::erase_due(pool, organization, read_time(pool).await?).await?),
    }
}

#[cfg(test)]
mod tests {
    use std::future::{pending, poll_fn};

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn work_that_hangs_is_cut_off_50_seconds_after_the_claim() {
        let started = Instant::now();

        let cause = ended(pending(), started + PROCESSING_TIMEOUT).await;

        assert_eq!(started.elapsed().as_secs(), 50);
        let cause = cause.expect_err("the work hangs");
        assert_eq!(
            cause.as_deref(),
            Some("the processing did not end within 50 s of the claim")
        );
    }

    #[tokio::test]
    async fn work_that_panics_fails_as_any_other() {
        let work = poll_fn(|_| panic!("a defect"));

        let cause = ended(work, Instant::now() + PROCESSING_TIMEOUT).await;

        let cause = cause.expect_err("the work panics");
        assert_eq!(cause.as_deref(), Some("the processing ended in a panic"));
    }
}
