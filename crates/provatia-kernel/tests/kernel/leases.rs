//! The leases on the work one kernel instance of an installation does at a
//! time for every instance.

use std::future::pending;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use provatia_kernel::collection::COLLECTION_INTERVAL;
use provatia_kernel::leases::{self, InstallationLease, LeasedWork};
use time::OffsetDateTime;

use crate::support::{Installation, poll};

/// A day, the interval `specs/kernel/operations` "Collection across tenants
/// and instances" sets.
const INTERVAL: Duration = Duration::from_hours(24);

/// The interval is a day, longer than a test may wait, so the test takes the
/// lease as each of two instances does. The database's clock, which an hour
/// is between, is the one that counts the interval.
///
/// kernel/operations#Collection by several instances
#[tokio::test]
async fn work_done_at_an_interval_runs_once_an_interval_whatever_the_instances() {
    assert_eq!(COLLECTION_INTERVAL, INTERVAL);
    let installation = Installation::with_clock_off("1 hour").await;
    let databases = installation.databases().await;
    let main = databases.directory();
    let first = InstallationLease::new(LeasedWork::ObjectStoreCollection);
    let second = InstallationLease::new(LeasedWork::ObjectStoreCollection);
    assert_eq!(
        first
            .begin(main, INTERVAL)
            .await
            .expect("the lease is read"),
        None,
        "the first run begins"
    );
    let held = second
        .begin(main, INTERVAL)
        .await
        .expect("the lease is read");
    assert!(
        held.is_some_and(|wait| wait > Duration::ZERO),
        "no run begins while one is held: {held:?}"
    );
    first.end(main).await.expect("the run's end is recorded");
    for lease in [&first, &second] {
        let wait = lease
            .begin(main, INTERVAL)
            .await
            .expect("the lease is read")
            .expect("no run begins within the interval");
        assert!(
            wait > INTERVAL.saturating_sub(Duration::from_secs(60)) && wait <= INTERVAL,
            "the next run begins once the interval has passed: {wait:?}"
        );
    }
    // Only the interval ends the lease, and a test waits for no fixed time.
    sqlx::query("UPDATE leases SET ran_at = now() - $1")
        .bind(INTERVAL)
        .execute(main.pool())
        .await
        .expect("the interval passes");
    assert_eq!(
        second
            .begin(main, INTERVAL)
            .await
            .expect("the lease is read"),
        None,
        "another instance begins the next run"
    );
}

/// Counts itself among the runs that ended once dropped.
struct Run<'a>(&'a AtomicUsize);

impl Drop for Run<'_> {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

/// A run that fails is followed by the next, an interval later. While one
/// lasts, the holder extends its lease, also after a failure to, so that no
/// other instance begins one; it drops the run once another holds the lease
/// all the same, and begins the next when that lease has ended.
#[tokio::test]
async fn a_run_lasts_as_long_as_no_other_instance_holds_its_lease() {
    let installation = Installation::new().await;
    let databases = installation.databases().await;
    let main = databases.directory();
    let (begun, ended) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let (started, interval) = (Instant::now(), Duration::from_secs(1));
    let runs = leases::run_every(LeasedWork::Expiry, main, interval, || async {
        let _run = Run(&ended);
        let before = begun.fetch_add(1, Ordering::SeqCst);
        assert!(before > 0, "the first run fails");
        pending::<()>().await;
    });
    let reaches = async |count: &AtomicUsize, expected: usize| {
        let read = async || count.load(Ordering::SeqCst);
        poll(read, |count| *count == expected).await == expected
    };
    let held_until = async || -> OffsetDateTime {
        sqlx::query_scalar("SELECT held_until FROM leases")
            .fetch_one(main.pool())
            .await
            .expect("the lease is read")
    };
    let change = async |statement: &'static str| {
        sqlx::query(statement)
            .execute(main.pool())
            .await
            .expect("the lease is changed");
    };
    let watched = async {
        assert!(
            reaches(&begun, 2).await,
            "a run follows the one that failed"
        );
        assert!(started.elapsed() >= interval, "the interval lies between");
        let taken = held_until().await;

        // The lease is first extended 5 s after it was taken.
        change("ALTER TABLE leases RENAME TO held_leases").await;
        tokio::time::sleep(Duration::from_secs(6)).await;
        change("ALTER TABLE held_leases RENAME TO leases").await;
        let extended = poll(held_until, |until| *until > taken).await;
        assert!(extended > taken, "the lease is extended");
        assert_eq!(ended.load(Ordering::SeqCst), 1, "the run goes on");

        change(
            "UPDATE leases SET holder = gen_random_uuid(), held_until = now() + interval '9 seconds'",
        )
        .await;
        assert!(reaches(&ended, 2).await, "the run is dropped");
        assert!(reaches(&begun, 3).await, "the next begins");
    };
    tokio::select! {
        never = runs => never,
        () = watched => {}
    }
}
