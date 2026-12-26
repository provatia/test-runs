//! Leases on the work that one kernel instance of an installation does at a
//! time for every instance: reading the gauges of the operational metrics,
//! removing the objects no row names, and deleting what has expired.
//! A lease is a row of the table `leases` of `main`, held until a moment of
//! the clock of `main`, as a claim on a queued row is (`crate::queue`);
//! another instance takes it once it has ended, as when its holder stopped.
//! Work done at an interval records when its last run ended, so that the
//! installation runs it once an interval whatever its number of instances.

use std::panic::AssertUnwindSafe;
use std::time::Duration;

use futures_util::FutureExt;
use provatia_service::log;
use provatia_service::transactions::unless_server_gone;
use serde_json::json;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::database::{Database, directory_transaction};

/// How long a lease holds once taken or extended: three reads of the gauges,
/// so that another instance reads them within 20 s of the holder's last
/// read when the holder stops. Chosen, not measured.
const LEASE: Duration = Duration::from_secs(15);

/// How long after it took or extended a lease its holder extends it while a
/// run of the work lasts: a third of [`LEASE`], so that the lease ends only
/// when `main` answers nothing for 10 s. Chosen, not measured.
const EXTENSION_INTERVAL: Duration = Duration::from_secs(5);

/// How long an instance waits to take the lease for a run again after a
/// failure to, as when the database does not answer, so that one such
/// failure does not put a run off for a whole interval. Chosen, not
/// measured.
const RETRY_INTERVAL: Duration = Duration::from_mins(10);

/// Work that one instance of an installation does at a time.
#[derive(Debug, Clone, Copy)]
pub enum LeasedWork {
    /// Reading the gauges of the operational metrics.
    Gauges,
    /// Removing the objects of the object store that no row names.
    ObjectStoreCollection,
    /// Deleting the idempotency keys, candidate session tokens, and events
    /// that have expired.
    Expiry,
}

impl LeasedWork {
    /// The work's name in the table `leases`.
    fn name(self) -> &'static str {
        match self {
            Self::Gauges => "gauges",
            Self::ObjectStoreCollection => "object_store_collection",
            Self::Expiry => "expiry",
        }
    }
}

/// Does `run`, the work `work` of the installation whose tenant directory is
/// on `main`, once `interval` has passed since its last run ended, in
/// whichever instance, for as long as this is polled. A run goes on while
/// `main` does not answer, and is dropped where it stands once another
/// instance holds the lease on the work, so each of its steps must be whole by
/// itself, and harmless when two instances take it at once.
pub async fn run_every<R: Future<Output = ()> + Send>(
    work: LeasedWork,
    main: &Database,
    interval: Duration,
    run: impl Fn() -> R,
) -> ! {
    let lease = InstallationLease::new(work);
    loop {
        lease.next_run(main, interval).await;
        tokio::select! {
            // A panic, which printed why, ends the run and not those after it.
            _ = AssertUnwindSafe(run()).catch_unwind() => {}
            () = lease.lost(main) => {}
        }
        lease.end_run(main).await;
    }
}

/// A lease on `work`, which this instance holds or seeks.
#[derive(Debug)]
pub struct InstallationLease {
    work: LeasedWork,
    /// The holder the table records, one for each lease an instance seeks.
    holder: Uuid,
}

impl InstallationLease {
    /// A lease on `work`, which [`InstallationLease::hold`] takes.
    #[must_use]
    pub fn new(work: LeasedWork) -> Self {
        Self {
            work,
            holder: Uuid::new_v4(),
        }
    }

    /// Takes the lease for 15 s, `LEASE`, from now, or extends it when this
    /// instance holds it, on `main`, the database of the tenant directory;
    /// whether it holds the lease, which it does not while another holder's
    /// lease has not ended.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn hold(&self, main: &Database) -> Result<bool, sqlx::Error> {
        Ok(self.begin(main, Duration::ZERO).await?.is_none())
    }

    /// Takes the lease for a run of its work, on `main`, unless a run ended
    /// less than `interval` ago or another holder's lease has not ended;
    /// `None` when it took the lease, and otherwise how long until the
    /// next run may begin.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn begin(
        &self,
        main: &Database,
        interval: Duration,
    ) -> Result<Option<Duration>, sqlx::Error> {
        let mut transaction = directory_transaction(main).await?;
        let taken = sqlx::query(
            "INSERT INTO leases (name, holder, held_until) VALUES ($1, $2, now() + $3)
             ON CONFLICT (name) DO UPDATE SET holder = excluded.holder, held_until = excluded.held_until
             WHERE (leases.holder = excluded.holder OR leases.held_until <= now())
               AND (leases.ran_at IS NULL OR leases.ran_at <= now() - $4)",
        )
        .bind(self.work.name())
        .bind(self.holder)
        .bind(LEASE)
        .bind(interval)
        .execute(&mut *transaction)
        .await?
        .rows_affected();
        let wait = if taken > 0 {
            None
        } else {
            // PostgreSQL's `greatest` passes over the `NULL` of no run yet.
            let (due, now): (OffsetDateTime, OffsetDateTime) = sqlx::query_as(
                "SELECT greatest(held_until, ran_at + $2), now() FROM leases WHERE name = $1",
            )
            .bind(self.work.name())
            .bind(interval)
            .fetch_one(&mut *transaction)
            .await?;
            Some(Duration::try_from(due - now).unwrap_or(Duration::ZERO))
        };
        transaction.commit().await?;
        Ok(wait)
    }

    /// Records on `main` that the run of its work this instance holds the
    /// lease for has ended, now, and lets go of the lease; nothing when
    /// another instance holds it since.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn end(&self, main: &Database) -> Result<(), sqlx::Error> {
        let mut transaction = directory_transaction(main).await?;
        sqlx::query(
            "UPDATE leases SET ran_at = now(), held_until = now() WHERE name = $1 AND holder = $2",
        )
        .bind(self.work.name())
        .bind(self.holder)
        .execute(&mut *transaction)
        .await?;
        transaction.commit().await?;
        Ok(())
    }

    /// Waits until this instance holds the lease for the next run of its
    /// work, which begins once `interval` has passed since the last one
    /// ended, in whichever instance. A failure to take the lease is logged,
    /// and it is sought again after [`RETRY_INTERVAL`].
    async fn next_run(&self, main: &Database, interval: Duration) {
        loop {
            let wait = match unless_server_gone(self.begin(main, interval)).await {
                Ok(None) => return,
                Ok(Some(wait)) => wait,
                Err(error) => {
                    self.log_failure("the lease on work was not taken", &error);
                    RETRY_INTERVAL.min(interval)
                }
            };
            tokio::time::sleep(wait).await;
        }
    }

    /// Extends the lease, which this instance holds on `main`, every
    /// [`EXTENSION_INTERVAL`], and returns once another instance holds it. A failure to
    /// extend it is logged.
    async fn lost(&self, main: &Database) {
        loop {
            tokio::time::sleep(EXTENSION_INTERVAL).await;
            match unless_server_gone(self.hold(main)).await {
                Ok(true) => {}
                Ok(false) => return,
                Err(error) => self.log_failure("the lease on work was not extended", &error),
            }
        }
    }

    /// Ends the run [`InstallationLease::next_run`] began, as
    /// [`InstallationLease::end`] does, and logs a failure to.
    async fn end_run(&self, main: &Database) {
        if let Err(error) = unless_server_gone(self.end(main)).await {
            self.log_failure("the end of a run of leased work was not recorded", &error);
        }
    }

    fn log_failure(&self, message: &str, error: &sqlx::Error) {
        log::error(
            message,
            [
                ("work", json!(self.work.name())),
                ("error", json!(log::chain(error))),
            ],
        );
    }
}
