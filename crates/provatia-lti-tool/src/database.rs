//! The tool's PostgreSQL database, and the two roles through which every
//! transaction reaches it: one acting for a registration, which row-level
//! security limits to its rows, and the directory, which looks up what
//! comes before a registration is known (`migrations/0001_registrations.sql`).

use provatia_service::ServiceDatabase;
use provatia_service::transactions::Transaction;
use sqlx::{AssertSqlSafe, PgConnection, PgPool};

use crate::configuration::SECRET_KEYS;
use crate::id::RegistrationId;

/// The tool's database, as this release holds it.
pub static DATABASE: ServiceDatabase = ServiceDatabase {
    migrator: sqlx::migrate!("./migrations"),
    migrate: "provatia-lti-tool migrate",
    keys: SECRET_KEYS,
};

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
