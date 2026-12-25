//! The tool's PostgreSQL database, and the two roles through which every
//! transaction reaches it: one acting for a registration, which row-level
//! security limits to its rows, and the directory, which looks up what
//! comes before a registration is known (`migrations/0001_registrations.sql`).

use provatia_service::schema::{self, SchemaError};
use provatia_service::sealing::{SealingKey, SealingKeys};
use provatia_service::secret_key::{self, SecretKeyError};
use provatia_service::transactions::Transaction;
use provatia_service::{connect_options, pool_options};
use sqlx::migrate::{MigrateError, Migrator};
use sqlx::{AssertSqlSafe, PgConnection, PgPool};

use crate::configuration::SECRET_KEYS;
use crate::id::RegistrationId;

/// The size of an instance's connection pool. A request, a follower, or a
/// publication holds a connection for a statement or a short transaction
/// only, never while it waits for the kernel or a learning platform.
/// Several instances stay within the 100 connections PostgreSQL allows by
/// default (`max_connections`).
const POOL_SIZE: u32 = 10;

static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

/// Connects to the database at `url` with a pool of 10 connections, and
/// the limits `provatia_service` sets on connecting, statements, and lock
/// waits.
///
/// # Errors
///
/// Returns why `url` is not a PostgreSQL URL, or the database cannot be
/// reached.
pub async fn connect(url: &str) -> Result<PgPool, sqlx::Error> {
    pool_options()
        .max_connections(POOL_SIZE)
        .connect_with(connect_options(url)?)
        .await
}

/// Applies the migrations the database lacks.
///
/// # Errors
///
/// Returns why a migration failed.
pub async fn migrate(pool: &PgPool) -> Result<(), MigrateError> {
    MIGRATOR.run(pool).await
}

/// Checks that the database of `pool` holds every migration of this
/// release, as this release embeds it.
///
/// # Errors
///
/// Returns why the record of the migrations applied cannot be read, or the
/// first migration the database lacks or holds as it stood before an edit.
pub async fn check_schema(pool: &PgPool) -> Result<(), SchemaError> {
    schema::check(pool, &MIGRATOR, "provatia-lti-tool migrate").await
}

/// Records the first of `keys` as the key the database's secrets are sealed
/// under, unless one is recorded, and checks that the one recorded is among
/// `keys`.
///
/// # Errors
///
/// Returns why the record cannot be read or written, or that another key
/// is recorded.
pub async fn check_sealing_key(pool: &PgPool, keys: &SealingKeys) -> Result<(), SecretKeyError> {
    let mut transaction = directory_transaction(pool).await?;
    SECRET_KEYS.check(&mut transaction, keys).await?;
    transaction.commit().await?;
    Ok(())
}

/// Records `key` in the place of the key it replaces, under which nothing
/// is sealed any more.
///
/// # Errors
///
/// Returns the database's error.
pub async fn update_sealing_key(pool: &PgPool, key: &SealingKey) -> Result<(), sqlx::Error> {
    let mut transaction = directory_transaction(pool).await?;
    secret_key::record(&mut transaction, key).await?;
    transaction.commit().await
}

/// The identifier of the next row of `table`, whose column `column`
/// numbers its rows, for a secret that is sealed for its row before the row
/// is stored.
pub(crate) async fn next_id(
    transaction: &mut PgConnection,
    (table, column): (&str, &str),
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("SELECT nextval(pg_get_serial_sequence($1, $2))")
        .bind(table)
        .bind(column)
        .fetch_one(transaction)
        .await
}

/// Opens a transaction that acts for `registration`, as [`act_for`] makes
/// it, in one round trip.
///
/// # Errors
///
/// Returns the database's error when the transaction cannot be opened.
pub async fn registration_transaction(
    pool: &PgPool,
    registration: RegistrationId,
) -> Result<Transaction, sqlx::Error> {
    let statement = format!("BEGIN; {}", acting_for(registration));
    Transaction::begin(pool, AssertSqlSafe(statement)).await
}

/// Makes the rest of `transaction` act for `registration`: it takes the
/// role `provatia_lti_registration` and names the registration in the
/// setting `provatia_lti.registration`, so that row-level security limits
/// every statement to the registration's rows, and to its tenant's
/// attempts.
///
/// # Errors
///
/// Returns the database's error when the role or the setting cannot be
/// taken.
pub async fn act_for(
    transaction: &mut PgConnection,
    registration: RegistrationId,
) -> Result<(), sqlx::Error> {
    sqlx::raw_sql(AssertSqlSafe(acting_for(registration)))
        .execute(transaction)
        .await?;
    Ok(())
}

/// The statements that make a transaction act for `registration`. `SET`
/// takes no parameter, and the text of an integer holds no quote.
fn acting_for(registration: RegistrationId) -> String {
    format!(
        "SET LOCAL ROLE provatia_lti_registration; \
         SET LOCAL provatia_lti.registration = '{}'",
        registration.0
    )
}

/// Opens a transaction as the role `provatia_lti_directory`, which looks up
/// what comes before a registration is known and reads no registration's
/// data, in one round trip.
///
/// # Errors
///
/// Returns the database's error when the transaction cannot be opened.
pub async fn directory_transaction(pool: &PgPool) -> Result<Transaction, sqlx::Error> {
    Transaction::begin(pool, "BEGIN; SET LOCAL ROLE provatia_lti_directory").await
}
