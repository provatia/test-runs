//! The leases on the work one kernel instance of an installation does at a
//! time for every instance.

use std::time::Duration;

use provatia_kernel::collection::COLLECTION_INTERVAL;
use provatia_kernel::leases::{InstallationLease, LeasedWork};

use crate::support::Installation;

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
