//! Requests that wait for an entry to change.

use std::time::Duration;

use sqlx::PgPool;

use super::wait_for_locks;

/// The time within which a request that waits longer is told of a change:
/// less than the 30 seconds that the shortest of their waits lasts.
const TOLD_WITHIN: Duration = Duration::from_secs(20);

/// What `waiting`, a request that waits for an entry to change, and `act`
/// return, which begins once the request reads the entry. The request is
/// told of what `act` does as it happens, and not at the end of its wait.
pub(crate) async fn told_of<T, U>(
    pool: &PgPool,
    waiting: impl Future<Output = T>,
    act: impl Future<Output = U>,
) -> (T, U) {
    let mut held = pool.begin().await.expect("a transaction");
    sqlx::raw_sql("LOCK TABLE entries IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *held)
        .await
        .expect("the entries are locked");
    let once_it_reads = async {
        wait_for_locks(pool, 1).await;
        held.rollback().await.expect("the entries are free");
        act.await
    };
    tokio::time::timeout(TOLD_WITHIN, async { tokio::join!(waiting, once_it_reads) })
        .await
        .expect("the request is told before its wait ends")
}
