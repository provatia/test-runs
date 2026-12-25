//! The schema of a database: the migrations that build it, which
//! `provatia-kernel migrate` applies, and the check that a kernel may serve it.
//!
//! The schema version of a database is the number of the last migration
//! applied to it, and a kernel's is that of the last migration it embeds. A
//! kernel serves a database of its own schema version, migrated by the
//! migrations it embeds as they stand, and one of a later version whose
//! every later migration declares, by the row it inserts into
//! `schema_compatibility`, that the kernel's version may serve it. A
//! release whose migrations only add declares the schema version of the
//! release before it, so that instances of both serve the database while
//! an upgrade replaces them.

use sqlx::PgPool;
use sqlx::migrate::{MigrateError, Migrator};
use thiserror::Error;

use crate::configuration::DatabaseName;

/// The migrations of the kernel's schema, embedded at build time.
static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

/// SQLSTATE `undefined_table`, which a database answers when no migration
/// has created the record of the migrations applied.
const UNDEFINED_TABLE: &str = "42P01";

/// Applies to the database of `pool` the migrations it lacks, and returns
/// how many it applied.
pub(super) async fn migrate(pool: &PgPool) -> Result<usize, MigrationFailure> {
    let before = applied_version(pool)
        .await
        .map_err(MigrationFailure::Read)?;
    MIGRATOR
        .run(pool)
        .await
        .map_err(MigrationFailure::Migration)?;
    Ok(MIGRATOR
        .iter()
        .filter(|migration| before.is_none_or(|version| migration.version > version))
        .count())
}

/// Checks that this kernel may serve the database of `pool`: that its
/// schema version is the kernel's, or later and declared compatible with
/// the kernel's, and that the migrations the kernel embeds were applied as
/// they stand.
pub(super) async fn check(pool: &PgPool) -> Result<(), SchemaFailure> {
    let kernel = version();
    let database = applied_version(pool)
        .await
        .map_err(SchemaFailure::Read)?
        .unwrap_or(0);
    if database < kernel {
        return Err(SchemaFailure::Older { database, kernel });
    }
    let applied: Vec<(i64, Vec<u8>)> = sqlx::query_as(
        "SELECT version, checksum FROM _sqlx_migrations WHERE success AND version <= $1",
    )
    .bind(kernel)
    .fetch_all(pool)
    .await
    .map_err(SchemaFailure::Read)?;
    if let Some((version, _)) = applied.iter().find(|(version, checksum)| {
        MIGRATOR
            .iter()
            .find(|migration| migration.version == *version)
            .is_none_or(|migration| *migration.checksum != **checksum)
    }) {
        return Err(SchemaFailure::Edited { version: *version });
    }
    let incompatible: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM _sqlx_migrations AS applied
         LEFT JOIN schema_compatibility AS declared USING (version)
         WHERE applied.success AND applied.version > $1
           AND (declared.oldest_compatible_version IS NULL
                OR declared.oldest_compatible_version > $1)",
    )
    .bind(kernel)
    .fetch_one(pool)
    .await
    .map_err(SchemaFailure::Read)?;
    if incompatible > 0 {
        return Err(SchemaFailure::Incompatible { database, kernel });
    }
    Ok(())
}

/// A configured database whose migration failed. The migrations applied
/// before the failure stay applied.
#[derive(Debug, Error)]
#[error("database {database}")]
pub struct MigrationError {
    /// The configured name of the database whose migration failed.
    pub database: DatabaseName,
    /// Whether its record could not be read or a migration failed.
    #[source]
    pub failure: MigrationFailure,
}

/// Reading the record of the migrations applied, or applying one.
#[derive(Debug, Error)]
pub enum MigrationFailure {
    /// The record of the migrations applied cannot be read.
    #[error("cannot read the migrations applied")]
    Read(#[source] sqlx::Error),
    /// A migration failed, or one applied earlier was edited since.
    #[error("migration failed")]
    Migration(#[source] MigrateError),
}

/// A configured database that this kernel may not serve, which stops a
/// command other than `provatia-kernel migrate` before it does anything.
#[derive(Debug, Error)]
#[error("database {database}")]
pub struct SchemaError {
    /// The configured name of the database the kernel may not serve.
    pub database: DatabaseName,
    /// Why the kernel may not serve it.
    #[source]
    pub failure: SchemaFailure,
}

impl SchemaError {
    /// Whether the command was refused, having changed nothing, and so what
    /// it was given or found must change before it can succeed.
    #[must_use]
    pub fn is_refusal(&self) -> bool {
        !matches!(self.failure, SchemaFailure::Read(_))
    }
}

/// A database whose schema cannot be read, is older than the kernel's, is
/// later and not declared compatible with it, or was migrated by a
/// migration the kernel embeds as it stood before an edit.
#[derive(Debug, Error)]
pub enum SchemaFailure {
    /// The record of the migrations applied cannot be read.
    #[error("cannot read its schema version")]
    Read(#[source] sqlx::Error),
    /// The database lacks migrations the kernel embeds, which
    /// `provatia-kernel migrate` applies.
    #[error(
        "its schema version is {database}, older than this kernel's schema version {kernel}; apply the migrations with provatia-kernel migrate"
    )]
    Older {
        /// The database's schema version, 0 before any migration.
        database: i64,
        /// The kernel's schema version.
        kernel: i64,
    },
    /// The database holds a migration of a later release that does not
    /// declare the kernel's schema version compatible.
    #[error(
        "its schema version is {database}, later than this kernel's schema version {kernel}, and its migrations do not declare this kernel compatible"
    )]
    Incompatible {
        /// The database's schema version.
        database: i64,
        /// The kernel's schema version.
        kernel: i64,
    },
    /// The database applied the migration `version` as it stood before an
    /// edit, or one the kernel does not embed: its schema is not the one
    /// the kernel's migrations build.
    #[error(
        "its migration {version} is not the one this kernel embeds, so its schema is not the one this kernel's migrations build"
    )]
    Edited {
        /// The number of the migration.
        version: i64,
    },
}

/// The schema version of this kernel: the number of the last migration it
/// embeds.
fn version() -> i64 {
    MIGRATOR
        .iter()
        .map(|migration| migration.version)
        .max()
        .unwrap_or(0)
}

/// The schema version of the database of `pool`, or `None` before its
/// first migration.
async fn applied_version(pool: &PgPool) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query_scalar("SELECT max(version) FROM _sqlx_migrations WHERE success")
        .fetch_one(pool)
        .await
        .or_else(|error| match &error {
            sqlx::Error::Database(database)
                if database.code().as_deref() == Some(UNDEFINED_TABLE) =>
            {
                Ok(None)
            }
            _ => Err(error),
        })
}
