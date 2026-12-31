//! The PostgreSQL database of a service, whose secrets are sealed under a key
//! of the service's configuration.

use std::error::Error;

use sqlx::PgPool;
use sqlx::migrate::Migrator;

use crate::key_replacement::Replaced;
use crate::schema::{self, MigrationError, SchemaError};
use crate::sealing::{SealingKey, SealingKeys};
use crate::secret_key::{self, SecretKeyError, SecretKeyVariables};
use crate::transactions::Connection;
use crate::{log, open_pool, refused_if};

/// The size of an instance's pool of connections, unless the service says
/// otherwise. A request, a follower, or a queue holds a connection for a
/// statement or a short transaction only, never while it waits for another
/// service. Several instances stay within the 100 connections PostgreSQL
/// allows by default (`max_connections`).
const POOL_SIZE: u32 = 10;

/// What a release of a service brings for its database.
#[derive(Debug)]
pub struct ServiceDatabase {
    /// The migrations of the database's schema.
    pub migrator: Migrator,
    /// The command that applies them, which a refusal names.
    pub migrate: &'static str,
    /// The variables of the key the database's secrets are sealed under,
    /// which the table `sealing_key` records.
    pub keys: SecretKeyVariables,
}

impl ServiceDatabase {
    /// Applies the migrations that the database at `url` lacks.
    ///
    /// # Errors
    ///
    /// Returns why the database cannot be reached, or is refused, or a
    /// migration failed.
    pub async fn migrate(&self, url: &str) -> Result<(), Box<dyn Error>> {
        let pool = connect(url, 1).await?;
        schema::migrate(&pool, &self.migrator)
            .await
            .map_err(|error| refused_if(MigrationError::is_refusal, error))
    }

    /// A pool of connections to the database at `url`, which holds every
    /// migration of this release.
    ///
    /// # Errors
    ///
    /// Refuses a database that lacks a migration, holds one as it stood before
    /// an edit, or holds one of a later release that does not declare this one
    /// compatible, or returns why the database cannot be read.
    pub async fn open(&self, url: &str) -> Result<PgPool, Box<dyn Error>> {
        self.open_with(url, POOL_SIZE).await
    }

    /// [`Self::open`], of at most `pool_size` connections.
    ///
    /// # Errors
    ///
    /// As [`Self::open`].
    pub async fn open_with(&self, url: &str, pool_size: u32) -> Result<PgPool, Box<dyn Error>> {
        let pool = connect(url, pool_size).await?;
        schema::check(&pool, &self.migrator, self.migrate)
            .await
            .map_err(|error| refused_if(SchemaError::is_refusal, error))?;
        Ok(pool)
    }

    /// [`Self::open`], of a database whose secrets are sealed under one of
    /// `keys`: under the first, which it records, when none is recorded yet.
    ///
    /// # Errors
    ///
    /// As [`Self::open`], and refuses a database whose secrets are sealed
    /// under another key.
    pub async fn open_sealed(
        &self,
        url: &str,
        keys: &SealingKeys,
    ) -> Result<PgPool, Box<dyn Error>> {
        let pool = self.open(url).await?;
        self.keys
            .check(&mut *Connection::take(&pool).await?, keys)
            .await
            .map_err(|error| refused_if(SecretKeyError::is_refusal, error))?;
        Ok(pool)
    }

    /// Seals the secrets of the database at `url` again under the first of
    /// `keys`, with `replace`, which is given a pool of connections to it and
    /// the key replaced, the second; and then records the first in its place.
    ///
    /// # Errors
    ///
    /// As [`Self::open_sealed`], and refuses `keys` without a second, or
    /// returns the error of `replace`.
    pub async fn replace_key(
        &self,
        url: &str,
        keys: &SealingKeys,
        replace: impl AsyncFnOnce(&PgPool, &SealingKey) -> Result<Replaced, sqlx::Error>,
    ) -> Result<Replaced, Box<dyn Error>> {
        let second = self.keys.replaced(keys)?;
        let pool = self.open_sealed(url, keys).await?;
        let replaced = replace(&pool, second).await?;
        secret_key::record(&mut *pool.acquire().await?, keys.first()).await?;
        Ok(replaced)
    }
}

/// A pool of at most `pool_size` connections to the database at `url`,
/// whichever migrations it holds.
async fn connect(url: &str, pool_size: u32) -> Result<PgPool, Box<dyn Error>> {
    Ok(open_pool(url, pool_size)
        .await
        .map_err(|error| format!("cannot connect to the database: {}", log::chain(&error)))?)
}
