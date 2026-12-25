//! Tenancy: the tenant directory, which finds the database that holds a
//! tenant, the tenant's keys, and, in modules of their own, tenants, their API
//! credentials, the scopes these carry, and the authentication by them, and
//! what a tenant used.

pub(crate) mod authentication;
pub mod credentials;
pub mod scope;
pub mod tenants;
pub mod usage;

use std::collections::HashMap;
use std::sync::{PoisonError, RwLock};

use provatia_service::log;
use serde_json::json;
use thiserror::Error;

use crate::api::problem::ApiError;
use crate::configuration::DatabaseName;
use crate::database::{Database, Databases, Transaction, directory_transaction};
use crate::id::TenantId;

/// The tenant directory, which places each tenant on one configured
/// database, read from the database `main` and cached.
///
/// A tenant's placement never changes, so a cached placement is never
/// refreshed, and an instance goes on serving the tenants it has placed while
/// `main` does not answer. A tenant missing from the cache, such as one
/// created by another instance, is looked up in the directory when a request
/// first names it.
#[derive(Debug)]
pub struct Directory {
    databases: Databases,
    placements: RwLock<HashMap<TenantId, Database>>,
}

impl Directory {
    /// A directory over the configured databases, with nothing cached.
    #[must_use]
    pub fn new(databases: Databases) -> Self {
        Self {
            databases,
            placements: RwLock::new(HashMap::new()),
        }
    }

    /// The configured databases, which the directory places tenants on.
    #[must_use]
    pub fn databases(&self) -> &Databases {
        &self.databases
    }

    /// The database that holds `tenant`'s data, or `None` when the
    /// directory has no such tenant; that of a tenant deleted since this
    /// instance placed it, whose credentials authenticate nothing, stays.
    ///
    /// # Errors
    ///
    /// Fails when the directory names a database that is not configured, or
    /// a database fails.
    pub(crate) async fn database(
        &self,
        tenant: TenantId,
    ) -> Result<Option<Database>, TenantLookupError> {
        let cached = self
            .placements
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&tenant)
            .cloned();
        if let Some(database) = cached {
            return Ok(Some(database));
        }
        let database = self.look_up(tenant).await?;
        if let Some(database) = &database {
            self.placements
                .write()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(tenant, database.clone());
        }
        Ok(database)
    }

    /// The database that holds `tenant`'s data, as the directory says now,
    /// or `None` when it has no such tenant, as once the tenant was deleted,
    /// which [`Directory::database`] may not know.
    ///
    /// # Errors
    ///
    /// As [`Directory::database`].
    async fn look_up(&self, tenant: TenantId) -> Result<Option<Database>, TenantLookupError> {
        let mut directory = directory_transaction(self.databases.directory()).await?;
        let name: Option<DatabaseName> =
            sqlx::query_scalar("SELECT database_name FROM tenant_directory WHERE tenant_id = $1")
                .bind(tenant.uuid())
                .fetch_optional(&mut *directory)
                .await?;
        directory.commit().await?;
        name.map(|name| self.configured(&name).cloned()).transpose()
    }

    /// The database the directory names `name`.
    ///
    /// # Errors
    ///
    /// Fails when no configured database has that name.
    fn configured(&self, name: &DatabaseName) -> Result<&Database, TenantLookupError> {
        self.databases
            .named(name)
            .ok_or_else(|| TenantLookupError::UnknownDatabase(name.clone()))
    }
}

/// The key that signs the asset URL grants of the transaction's tenant.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn load_asset_key(transaction: &mut Transaction) -> Result<Vec<u8>, sqlx::Error> {
    sqlx::query_scalar("SELECT asset_key FROM tenants")
        .fetch_one(&mut **transaction)
        .await
}

/// The key that encrypts the event positions of the transaction's tenant.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn load_event_key(transaction: &mut Transaction) -> Result<Vec<u8>, sqlx::Error> {
    sqlx::query_scalar("SELECT event_key FROM tenants")
        .fetch_one(&mut **transaction)
        .await
}

/// A tenant whose database cannot be found. The request that needs it
/// fails until the directory or the configuration is repaired.
#[derive(Debug, Error)]
pub enum TenantLookupError {
    /// The directory places the tenant on a database that is not
    /// configured.
    #[error("the tenant directory names the unconfigured database {0}")]
    UnknownDatabase(DatabaseName),
    /// The database failed.
    #[error("the database failed")]
    Database(#[from] sqlx::Error),
}

impl From<TenantLookupError> for ApiError {
    /// A directory that names a database not configured is the operator's
    /// to repair.
    fn from(error: TenantLookupError) -> Self {
        match error {
            TenantLookupError::Database(error) => error.into(),
            TenantLookupError::UnknownDatabase(_) => ApiError::internal(
                "tenant directory lookup failed",
                [("error", json!(log::chain(&error)))],
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use axum::response::IntoResponse;

    use super::*;

    #[test]
    fn a_tenant_not_found_for_a_busy_database_is_answered_as_unavailable() {
        let busy = TenantLookupError::Database(sqlx::Error::PoolTimedOut);
        let problem = ApiError::from(busy).into_response();
        assert_eq!(problem.status(), StatusCode::SERVICE_UNAVAILABLE);
    }
}
