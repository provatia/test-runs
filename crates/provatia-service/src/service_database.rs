//! The PostgreSQL database of a service that has one, whose secrets are
//! sealed under a key of the service's configuration, as the LTI tool and the
//! assessment platform have.

use std::error::Error;

use sqlx::PgPool;
use sqlx::migrate::Migrator;

use crate::key_replacement::Replaced;
use crate::schema::{self, SchemaError};
use crate::sealing::{SealingKey, SealingKeys};
use crate::secret_key::{self, SecretKeyError, SecretKeyVariables};
use crate::{connect_options, log, pool_options, refused_if};

/// The size of an instance's pool of connections. A request, a follower, or a
/// queue holds a connection for a statement or a short transaction only,
/// never while it waits for another service. Several instances stay within
/// the 100 connections PostgreSQL allows by default (`max_connections`).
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
    /// Returns why the database cannot be reached, or a migration failed.
    pub async fn migrate(&self, url: &str) -> Result<(), Box<dyn Error>> {
        let pool = connect(url).await?;
        self.migrator
            .run(&pool)
            .await
            .map_err(|error| format!("migration failed: {}", log::chain(&error)))?;
        Ok(())
    }

    /// A pool of connections to the database at `url`, which holds every
    /// migration of this release.
    ///
    /// # Errors
    ///
    /// Refuses a database that lacks a migration, or holds one as it stood
    /// before an edit, or returns why the database cannot be read.
    pub async fn open(&self, url: &str) -> Result<PgPool, Box<dyn Error>> {
        let pool = connect(url).await?;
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
            .check(&mut *pool.acquire().await?, keys)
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

/// A pool of connections to the database at `url`, whichever migrations it
/// holds, with the bounds of [`connect_options`] and [`pool_options`].
async fn connect(url: &str) -> Result<PgPool, Box<dyn Error>> {
    let connected = async {
        pool_options()
            .max_connections(POOL_SIZE)
            .connect_with(connect_options(url)?)
            .await
    };
    Ok(connected.await.map_err(|error: sqlx::Error| {
        format!("cannot connect to the database: {}", log::chain(&error))
    })?)
}
