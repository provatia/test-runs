//! The schema of a database: the migrations that build it, which
//! `provatia-kernel migrate` applies, and the check that a kernel may serve it.
//!
//! A kernel serves a database that holds each migration it embeds, as it
//! embeds it, and of later migrations only those that declare the kernel
//! compatible, by the row each inserts into `schema_compatibility`. A release
//! whose migrations only add declares the release before it compatible, so
//! that instances of both serve the database while an upgrade replaces them.

use provatia_service::schema;
use sqlx::PgPool;
use sqlx::migrate::{MigrateError, Migrator};
use thiserror::Error;

use crate::configuration::DatabaseName;

/// The migrations of the kernel's schema, embedded at build time.
static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

/// Applies to the database of `pool` the migrations it lacks.
pub(super) async fn migrate(pool: &PgPool) -> Result<(), MigrateError> {
    MIGRATOR.run(pool).await
}

/// Checks that this kernel may serve the database of `pool`.
pub(super) async fn check(pool: &PgPool) -> Result<(), SchemaFailure> {
    schema::check(pool, &MIGRATOR, "provatia-kernel migrate").await?;
    let last = MIGRATOR.iter().map(|migration| migration.version).max();
    let incompatible: Option<i64> = sqlx::query_scalar(
        "SELECT min(applied.version) FROM _sqlx_migrations AS applied
         LEFT JOIN schema_compatibility AS declared USING (version)
         WHERE applied.success AND applied.version > $1
           AND (declared.oldest_compatible_version IS NULL
                OR declared.oldest_compatible_version > $1)",
    )
    .bind(last)
    .fetch_one(pool)
    .await
    .map_err(schema::SchemaError::Read)?;
    match incompatible {
        Some(version) => Err(SchemaFailure::Incompatible { version }),
        None => Ok(()),
    }
}

/// A configured database whose migration failed, or that holds a migration
/// edited since it was applied. The migrations applied before the failure
/// stay applied.
#[derive(Debug, Error)]
#[error("the migration of database {database} failed")]
pub struct MigrationError {
    /// The configured name of the database.
    pub database: DatabaseName,
    /// What failed.
    #[source]
    pub error: MigrateError,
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
        match &self.failure {
            SchemaFailure::Release(error) => error.is_refusal(),
            SchemaFailure::Incompatible { .. } => true,
        }
    }
}

/// Why this kernel may not serve a database.
#[derive(Debug, Error)]
pub enum SchemaFailure {
    /// The database lacks a migration of the release, holds one as it stood
    /// before an edit, or cannot be read.
    #[error(transparent)]
    Release(#[from] schema::SchemaError),
    /// The database holds the migration `version` of a later release, which
    /// does not declare this kernel compatible.
    #[error(
        "the database holds migration {version} of a later release, which does not declare this kernel compatible"
    )]
    Incompatible {
        /// The number of the migration.
        version: i64,
    },
}
