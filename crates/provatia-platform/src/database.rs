//! The assessment platform's PostgreSQL database: what this release brings
//! for it, the outbox that notifies the changes committed on it, and the two
//! ways a transaction is opened on it.
//!
//! The migrations define two roles, and every transaction on the directory or
//! on the data of the organisations takes one: an organisation's, whose rows
//! row-level security limits to the organisation the transaction names, and
//! the directory's, which reads and writes what a request that names no
//! organisation looks up and reads no organisation's data.

use provatia_service::ServiceDatabase;
use provatia_service::notifications::Outbox;
use provatia_service::transactions::Transaction;
use sqlx::{AssertSqlSafe, PgConnection, PgExecutor, PgPool};
use time::OffsetDateTime;

use crate::configuration::SECRET_KEYS;
use crate::id::OrganizationId;
use crate::notifications::Subject;

/// The assessment platform's database, as this release holds it.
pub static DATABASE: ServiceDatabase = ServiceDatabase {
    migrator: sqlx::migrate!("./migrations"),
    migrate: "provatia-platform migrate",
    keys: SECRET_KEYS,
};

/// The database as a change reaches it: the pool of connections to it, and
/// the outbox that notifies the changes committed on it, so that a waiting
/// request of any instance wakes. Copies share both.
#[derive(Debug, Clone)]
pub struct Database {
    pool: PgPool,
    outbox: Outbox<Subject>,
}

impl Database {
    /// The database of `pool`, with an outbox of its own.
    ///
    /// # Errors
    ///
    /// Returns the database's error when the outbox's connection cannot be
    /// opened.
    pub async fn open(pool: PgPool) -> Result<Self, sqlx::Error> {
        let outbox = Outbox::open(&pool).await?;
        Ok(Self { pool, outbox })
    }

    /// The pool of connections to the database.
    #[must_use]
    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// Notifies a change to each of `subjects`, the subjects of a
    /// transaction that has committed.
    pub fn notify_committed(&self, subjects: Vec<Subject>) {
        self.outbox.send(subjects);
    }

    /// Waits until every change notified so far is sent, as an instance does
    /// before it exits, so that the requests waiting on the others wake.
    pub async fn notifications_sent(&self) {
        self.outbox.flushed().await;
    }
}

/// The assessment platform's time, which is PostgreSQL's clock, so that all
/// instances share it, for what no statement compares or writes by itself.
pub(crate) async fn read_time(
    executor: impl PgExecutor<'_>,
) -> Result<OffsetDateTime, sqlx::Error> {
    sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(executor)
        .await
}

/// Opens a transaction that acts for `organization`, as [`act_for`] makes
/// it, in one round trip. It, [`organization_snapshot`], and [`act_for`] are
/// the only ways the assessment platform reaches an organisation's data.
///
/// # Errors
///
/// Returns the database's error when the transaction cannot be opened.
pub async fn organization_transaction(
    pool: &PgPool,
    organization: OrganizationId,
) -> Result<Transaction, sqlx::Error> {
    let statement = format!("BEGIN; {}", acting_for(organization));
    Transaction::begin(pool, AssertSqlSafe(statement)).await
}

/// Opens a transaction as [`organization_transaction`] does, for reading
/// alone, each statement of which sees the database as the first one did,
/// whatever commits meanwhile: an answer made from several is of one moment.
///
/// # Errors
///
/// Returns the database's error when the transaction cannot be opened.
pub(crate) async fn organization_snapshot(
    pool: &PgPool,
    organization: OrganizationId,
) -> Result<Transaction, sqlx::Error> {
    let statement = format!(
        "BEGIN ISOLATION LEVEL REPEATABLE READ, READ ONLY; {}",
        acting_for(organization)
    );
    Transaction::begin(pool, AssertSqlSafe(statement)).await
}

/// Makes the rest of `transaction` act for `organization`: it takes the
/// role `provatia_platform_organization` and names the organisation in the
/// setting `provatia_platform.organization`, so that row-level security
/// limits every statement to that organisation's rows. A transaction of
/// the directory that creates an organisation then writes the
/// organisation's own rows.
///
/// # Errors
///
/// Returns the database's error when the role or the setting cannot be
/// taken.
pub async fn act_for(
    transaction: &mut PgConnection,
    organization: OrganizationId,
) -> Result<(), sqlx::Error> {
    sqlx::raw_sql(AssertSqlSafe(acting_for(organization)))
        .execute(transaction)
        .await?;
    Ok(())
}

/// The statements that make a transaction act for `organization`. `SET`
/// takes no parameter, and the text of a UUID holds no quote.
fn acting_for(organization: OrganizationId) -> String {
    format!(
        "SET LOCAL ROLE provatia_platform_organization; \
         SET LOCAL provatia_platform.organization = '{}'",
        organization.uuid()
    )
}

/// Opens a transaction as the role `provatia_platform_directory`, which
/// reads and writes the organisation directory and what else a request that
/// names no organisation looks up, and reads no organisation's data, in one
/// round trip.
///
/// # Errors
///
/// Returns the database's error when the transaction cannot be opened.
pub async fn directory_transaction(pool: &PgPool) -> Result<Transaction, sqlx::Error> {
    Transaction::begin(pool, "BEGIN; SET LOCAL ROLE provatia_platform_directory").await
}

/// Makes `transaction` act as the role `provatia_platform_directory` until
/// it ends, as a transaction that has acted for an organisation does to
/// change the directory.
///
/// # Errors
///
/// Returns the database's error when the role cannot be taken.
pub async fn act_for_directory(transaction: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query("SET LOCAL ROLE provatia_platform_directory")
        .execute(transaction)
        .await?;
    Ok(())
}
