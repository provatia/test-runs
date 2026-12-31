//! The worker each instance runs on the queue of work no request triggers
//! ([`queue`]), which knows, of each kind of work, when it is due, and what
//! carries it out. It processes `MAX_ROWS_OF_ANY_KIND` rows at once, one more
//! of the kinds that wait for no long work, and one more whose claim is
//! renewed, since it takes longer than `RENEWAL_INTERVAL`. Each kind's
//! processing is written to be repeated, and to be cut off
//! `PROCESSING_TIMEOUT` after its row was claimed, but for one that begins
//! anew each time, whose claim is renewed: what it had done by then stays
//! done. A row whose processing fails, or is cut off, is held back; so
//! is one whose organisation is suspended in the kernel, which is no failure
//! to report.

use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use futures_util::{Stream, StreamExt, stream};
use provatia_service::log;
use provatia_service::transactions::unless_server_gone;
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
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
use crate::kernel::{Kernel, Tenant, TenantError, with_cause};
use crate::marking::settlements;
use crate::metrics;
use crate::queue::{self, Claim, Kind, PROCESSING_TIMEOUT, RENEWAL_INTERVAL};
use crate::records::unconfirmed;
use crate::results::{ranks, releases, rescorings, right_answers};
use crate::score_reports;

/// How often a worker that found no due row looks again. Chosen, not
/// measured.
const POLL_INTERVAL: Duration = Duration::from_secs(15);

/// How long after a renewal that failed a claim is renewed again. Chosen, not
/// measured.
const RENEWAL_RETRY_WAIT: Duration = Duration::from_secs(5);

/// The rows of any kind a worker processes at once. Two, since more would let
/// the 8 requests to the kernel that each row makes at once take more than
/// half the connections a kernel instance holds to its database. Chosen, not
/// measured.
const MAX_ROWS_OF_ANY_KIND: usize = 2;

/// The rows a worker processes beside [`MAX_ROWS_OF_ANY_KIND`] that only the
/// kinds take that wait for no long work, so that one of them is claimed
/// within [`POLL_INTERVAL`] of when it is due. Those ask the kernel for one
/// thing at a time, but for the attempts a close on request terminates.
const MAX_PROMPT_ROWS: usize = 1;

/// The rows whose claim was renewed that leave their place to another, so that
/// one computation of minutes holds up no other work. Another that takes as
/// long meanwhile keeps its place, so that the kernel is asked for no more at
/// once. Chosen, not measured.
const MAX_LONG_ROWS: usize = 1;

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

/// How long the processing of a row of the work `kind` may take in all: past
/// [`PROCESSING_TIMEOUT`] only where a repeat begins with nothing done, and so
/// would never end what takes longer.
const fn longest(kind: Kind) -> Duration {
    match kind {
        Kind::CohortScores => cohort_scoring::LONGEST_COMPUTATION,
        _ => PROCESSING_TIMEOUT,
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
/// tenants `kernel` holds, as many at once as there are places, until aborted,
/// which aborts each.
pub async fn process_due(database: Database, kernel: Kernel) {
    let places = |count| Arc::new(Semaphore::new(count));
    let (of_any_kind, of_prompt) = (places(MAX_ROWS_OF_ANY_KIND), places(MAX_PROMPT_ROWS));
    let of_long = places(MAX_LONG_ROWS);
    let mut processing = JoinSet::new();
    loop {
        // A panic has printed why, and its row is claimed again once the
        // lease ends.
        while processing.try_join_next().is_some() {}
        let (place, prompt) = tokio::select! {
            biased;
            Ok(place) = Arc::clone(&of_any_kind).acquire_owned() => (place, false),
            Ok(place) = Arc::clone(&of_prompt).acquire_owned() => (place, true),
        };
        // Before the claim, however long it takes to commit.
        let begins_at = Instant::now();
        match unless_server_gone(claim(database.pool(), prompt)).await {
            Ok(Some(mut claim)) => {
                let tenant = Tenant::new(database.clone(), kernel.clone(), claim.organization);
                let of_long = Arc::clone(&of_long);
                processing.spawn(async move {
                    process(&tenant, &mut claim, begins_at, (place, &of_long)).await;
                });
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
        drop(place);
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

/// Processes the row that `claim` holds since `begins_at`, of `tenant`, and
/// queues it again when some of its work is left, or holds it back when its
/// processing fails, which is logged and counted, or when the kernel refuses
/// it since the organisation is suspended, which is neither. It holds `place`
/// meanwhile, or one `of_long` once its claim is renewed.
async fn process(
    tenant: &Tenant,
    claim: &mut Claim,
    begins_at: Instant,
    (mut place, of_long): (OwnedSemaphorePermit, &Arc<Semaphore>),
) {
    let pool = tenant.database.pool();
    let work = unless_server_gone(Box::pin(carry_out(tenant, claim.kind)));
    let longest = longest(claim.kind);
    let renewals = stream::unfold((&mut *claim, &mut place), |(claim, place)| async move {
        let renewed = unless_server_gone(queue::renew(pool, claim)).await;
        let is_held = renewed.inspect_err(|error| {
            let cause = log::chain(error);
            record_failure(claim, "a queued row's claim cannot be renewed", &cause);
        });
        move_to(place, of_long);
        Some((is_held.ok(), (claim, place)))
    });
    let finished = match ended(work, begins_at, longest, renewals).await {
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

/// Leaves `place` to another row for one of `places`, unless all are taken.
fn move_to(place: &mut OwnedSemaphorePermit, places: &Arc<Semaphore>) {
    if let Ok(free) = Arc::clone(places).try_acquire_owned() {
        *place = free;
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

/// Carries out `work`, of a row claimed at `begins_at`, as [`with_cause`]
/// does, for which work that has not ended after `longest` has failed too, so
/// that no row keeps another from its processing for longer. Work that may
/// take more than [`PROCESSING_TIMEOUT`] has the claim renewed by the next of
/// `renewals`, which tells whether the row is still held, and `None` where it
/// cannot tell. The next is then asked for again until [`PROCESSING_TIMEOUT`]
/// has passed since the last renewal, so that the work ends within the lease
/// of its row.
async fn ended(
    work: impl Future<Output = Result<(), TenantError>>,
    begins_at: Instant,
    longest: Duration,
    renewals: impl Stream<Item = Option<bool>>,
) -> Result<(), Option<String>> {
    let mut work = pin!(with_cause(work));
    let mut renewals = pin!(renewals);
    let last = begins_at + longest;
    let mut ends_at = last.min(begins_at + PROCESSING_TIMEOUT);
    let mut renews_at = begins_at + RENEWAL_INTERVAL;
    loop {
        let until = if ends_at < last {
            ends_at.min(renews_at)
        } else {
            ends_at
        };
        if let Ok(ended) = tokio::time::timeout_at(until, &mut work).await {
            return ended;
        }
        if until < ends_at {
            // Before the renewal, however long it takes to commit.
            let asked_at = Instant::now();
            match tokio::time::timeout_at(ends_at, renewals.next()).await {
                Ok(Some(Some(true))) => {
                    ends_at = last.min(asked_at + PROCESSING_TIMEOUT);
                    renews_at = asked_at + RENEWAL_INTERVAL;
                    continue;
                }
                Ok(Some(None)) => {
                    renews_at = Instant::now() + RENEWAL_RETRY_WAIT;
                    continue;
                }
                Ok(Some(Some(false))) => {
                    return Err(Some("another worker may hold the row".to_owned()));
                }
                _ => {}
            }
        }
        return Err(Some(format!(
            "the processing did not end within {} s of the claim",
            begins_at.elapsed().as_secs()
        )));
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
    use std::future::pending;

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn work_that_hangs_is_cut_off_50_seconds_after_the_claim() {
        let started = Instant::now();

        let longest = longest(Kind::Marks);
        let cause = ended(pending(), started, longest, stream::repeat(Some(true))).await;

        assert_eq!(started.elapsed().as_secs(), 50);
        let cause = cause.expect_err("the work hangs");
        assert_eq!(
            cause.as_deref(),
            Some("the processing did not end within 50 s of the claim")
        );
    }

    #[test]
    fn one_row_of_long_work_leaves_its_place_and_the_next_keeps_its_own() {
        let [of_any_kind, of_long] = [2, 1].map(|count| Arc::new(Semaphore::new(count)));
        let place = || Arc::clone(&of_any_kind).try_acquire_owned();
        let mut first = place().expect("a free place");
        let mut second = place().expect("a free place");

        move_to(&mut first, &of_long);
        move_to(&mut second, &of_long);

        assert_eq!(of_any_kind.available_permits(), 1);
        drop(first);
        assert_eq!(of_long.available_permits(), 1);
    }

    /// platform/cohort-scoring#Computation that takes minutes
    #[tokio::test(start_paused = true)]
    async fn a_computation_of_cohort_scores_goes_on_while_its_claim_is_renewed() {
        let started = Instant::now();
        let computation = async || {
            tokio::time::sleep(Duration::from_mins(10)).await;
            Ok(())
        };
        let longest = longest(Kind::CohortScores);
        let mut renewed = 0;

        let renewals = stream::repeat(Some(true)).inspect(|_| renewed += 1);
        let done = ended(computation(), started, longest, renewals).await;

        assert_eq!((done, renewed), (Ok(()), 19));
        let started = Instant::now();
        let taken = ended(computation(), started, longest, stream::repeat(Some(false))).await;
        assert_eq!(started.elapsed(), RENEWAL_INTERVAL);
        let cause = taken.expect_err("the row is held no more");
        assert_eq!(cause.as_deref(), Some("another worker may hold the row"));
    }

    /// Of each three renewals two find no connection.
    ///
    /// platform/cohort-scoring#Database that does not answer during a computation
    #[tokio::test(start_paused = true)]
    async fn a_computation_is_cut_off_only_once_no_renewal_came_through_for_50_seconds() {
        let started = Instant::now();
        let computation = async || {
            tokio::time::sleep(Duration::from_mins(10)).await;
            Ok(())
        };
        let longest = longest(Kind::CohortScores);

        let renewals = stream::iter([None, None, Some(true)]).cycle();
        let done = ended(computation(), started, longest, renewals).await;

        assert_eq!(done, Ok(()));
        let started = Instant::now();
        let cut_off = ended(computation(), started, longest, stream::repeat(None)).await;
        assert_eq!(started.elapsed(), PROCESSING_TIMEOUT);
        cut_off.expect_err("another worker may process the row");
    }
}
