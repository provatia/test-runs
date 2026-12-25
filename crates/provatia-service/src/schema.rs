//! The check that a release may serve a database: that the database holds
//! every migration the release embeds, as the release embeds it. A later
//! migration does not keep a release from serving.

use sqlx::PgPool;
use sqlx::migrate::Migrator;
use thiserror::Error;

/// SQLSTATE `undefined_table`, which a database answers when no migration
/// has created the record of the migrations applied.
const UNDEFINED_TABLE: &str = "42P01";

/// Checks that the database of `pool` holds every migration of `migrator`,
/// which `migrate`, the command a refusal names, applies.
///
/// # Errors
///
/// Returns why the record of the migrations applied cannot be read, or the
/// first migration the database lacks or holds as it stood before an edit.
pub async fn check(
    pool: &PgPool,
    migrator: &Migrator,
    migrate: &'static str,
) -> Result<(), SchemaError> {
    let applied: Vec<(i64, Vec<u8>)> =
        match sqlx::query_as("SELECT version, checksum FROM _sqlx_migrations WHERE success")
            .fetch_all(pool)
            .await
        {
            Ok(applied) => applied,
            Err(sqlx::Error::Database(error))
                if error.code().as_deref() == Some(UNDEFINED_TABLE) =>
            {
                Vec::new()
            }
            Err(error) => return Err(SchemaError::Read(error)),
        };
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
    Ok(())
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
}

impl SchemaError {
    /// Whether the database is refused, and so must change before a command
    /// can succeed.
    #[must_use]
    pub const fn is_refusal(&self) -> bool {
        !matches!(self, Self::Read(_))
    }
}
