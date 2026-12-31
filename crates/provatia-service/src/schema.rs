//! The migrations of a release: applied to a database, and the check that
//! the release may serve one: that it holds every migration the release
//! embeds, as the release embeds it, and of later migrations only those that
//! declare the release compatible, by the row each inserts into
//! `schema_compatibility`. A release whose migrations only add declares the
//! release before it compatible, which goes on beside it during an upgrade,
//! and again when the upgrade fails.

use sqlx::PgPool;
use sqlx::migrate::{MigrateError, Migrator};
use thiserror::Error;

use crate::transactions::Connection;

/// PostgreSQL's name of the one encoding that holds every character.
const ENCODING: &str = "UTF8";

/// Applies to the database of `pool` the migrations of `migrator` that it
/// lacks.
///
/// # Errors
///
/// Refuses the database as [`check_migratable`] does, or returns why the
/// migrations are not applied.
pub async fn migrate(pool: &PgPool, migrator: &Migrator) -> Result<(), MigrationError> {
    check_migratable(pool, migrator).await?;
    Ok(migrator.run(pool).await?)
}

/// Checks that the database of `pool` takes the migrations of `migrator`.
///
/// # Errors
///
/// Refuses a database of another encoding than UTF-8, or one that holds a
/// migration that the release lacks, or one as it stood before an edit, or
/// returns why the database cannot be read.
pub async fn check_migratable(pool: &PgPool, migrator: &Migrator) -> Result<(), MigrationError> {
    let encoding: String = sqlx::query_scalar("SHOW server_encoding")
        .fetch_one(pool)
        .await
        .map_err(MigrateError::Execute)?;
    if encoding != ENCODING {
        return Err(MigrationError::Encoding(encoding));
    }
    for (version, checksum) in applied(pool).await.map_err(MigrateError::Execute)? {
        let mut embedded = migrator.iter();
        match embedded.find(|migration| migration.version == version) {
            None => return Err(MigrationError::Unknown(version)),
            Some(migration) if *migration.checksum != *checksum => {
                return Err(MigrationError::Edited(version));
            }
            Some(_) => {}
        }
    }
    Ok(())
}

/// Why `migrate` did not bring a database to a release. The migrations applied
/// before a failure stay applied.
#[derive(Debug, Error)]
pub enum MigrationError {
    /// The database has the encoding given, which it keeps for good.
    #[error(
        "the database has the encoding {0}, which does not hold every character; create it again with TEMPLATE template0 ENCODING 'UTF8'"
    )]
    Encoding(String),
    /// The database holds the migration given, which the release lacks.
    #[error(
        "the database holds migration {0}, which this release lacks; install the release that has it"
    )]
    Unknown(i64),
    /// The database holds the migration given as it stood before an edit.
    #[error("the database holds migration {0} as it stood before an edit")]
    Edited(i64),
    /// A migration failed, or the database did not answer.
    #[error("migration failed")]
    Failed(#[from] MigrateError),
}

impl MigrationError {
    /// Whether the database is refused, unchanged, and so must change before
    /// a command can succeed.
    #[must_use]
    pub const fn is_refusal(&self) -> bool {
        !matches!(self, Self::Failed(_))
    }
}

/// SQLSTATE `undefined_table`, which a database answers when no migration
/// has created the record of the migrations applied.
const UNDEFINED_TABLE: &str = "42P01";

/// The version and the checksum of each migration that the database of `pool`
/// holds.
async fn applied(pool: &PgPool) -> Result<Vec<(i64, Vec<u8>)>, sqlx::Error> {
    let applied = sqlx::query_as(
        "SELECT version, checksum FROM _sqlx_migrations WHERE success ORDER BY version",
    );
    match applied.fetch_all(&mut *Connection::take(pool).await?).await {
        Err(sqlx::Error::Database(error)) if error.code().as_deref() == Some(UNDEFINED_TABLE) => {
            Ok(Vec::new())
        }
        applied => applied,
    }
}

/// Checks that the database of `pool` holds every migration of `migrator`,
/// which `migrate`, the command a refusal names, applies, and no later one
/// that this release may not serve.
///
/// # Errors
///
/// Returns why the record of the migrations applied cannot be read, or the
/// first migration the database lacks or holds as it stood before an edit, or
/// the first later one that does not declare this release compatible.
pub async fn check(
    pool: &PgPool,
    migrator: &Migrator,
    migrate: &'static str,
) -> Result<(), SchemaError> {
    let applied = applied(pool).await.map_err(SchemaError::Read)?;
    for migration in migrator.iter() {
        let version = migration.version;
        match applied.iter().find(|(applied, _)| *applied == version) {
            None => return Err(SchemaError::Lacking { version, migrate }),
            Some((_, checksum)) if **checksum != *migration.checksum => {
                return Err(SchemaError::Edited { version });
            }
            Some(_) => {}
        }
    }
    let last = migrator.iter().map(|migration| migration.version).max();
    let mut connection = Connection::take(pool).await.map_err(SchemaError::Read)?;
    let incompatible: Option<i64> = sqlx::query_scalar(
        "SELECT min(applied.version) FROM _sqlx_migrations AS applied
         LEFT JOIN schema_compatibility AS declared USING (version)
         WHERE applied.success AND applied.version > $1
           AND (declared.oldest_compatible_version IS NULL
                OR declared.oldest_compatible_version > $1)",
    )
    .bind(last)
    .fetch_one(&mut *connection)
    .await
    .map_err(SchemaError::Read)?;
    match incompatible {
        Some(version) => Err(SchemaError::Incompatible { version }),
        None => Ok(()),
    }
}

/// A database this release may not serve, or whose schema cannot be read.
#[derive(Debug, Error)]
pub enum SchemaError {
    /// The record of the migrations applied cannot be read.
    #[error("cannot read the migrations the database holds")]
    Read(#[source] sqlx::Error),
    /// The database lacks a migration.
    #[error(
        "the database lacks migration {version} of this release; apply the migrations with {migrate}"
    )]
    Lacking {
        /// The number of the migration.
        version: i64,
        /// The command that applies it.
        migrate: &'static str,
    },
    /// The database applied the migration `version` as it stood before an
    /// edit, so its schema is not the one this release's migrations build.
    #[error(
        "the database holds migration {version} as it stood before an edit, so its schema is not the one this release's migrations build"
    )]
    Edited {
        /// The number of the migration.
        version: i64,
    },
    /// The database holds the migration `version` of a later release, which
    /// does not declare this one compatible.
    #[error(
        "the database holds migration {version} of a later release, which does not declare this one compatible"
    )]
    Incompatible {
        /// The number of the migration.
        version: i64,
    },
}

impl SchemaError {
    /// Whether the database is refused, and so must change before a command
    /// can succeed.
    #[must_use]
    pub const fn is_refusal(&self) -> bool {
        !matches!(self, Self::Read(_))
    }
}
