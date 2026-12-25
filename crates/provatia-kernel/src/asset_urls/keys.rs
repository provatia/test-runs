//! Each instance's cache of the keys that sign the tenants' asset URL
//! grants. A tenant's key never changes, so an entry is never stale, and the
//! asset route checks a grant's signature before any other database work;
//! `docs/kernel.md#caches` gives the cache's size and eviction.

use std::future::Future;
use std::sync::Arc;

use quick_cache::sync::Cache;

use crate::id::TenantId;

/// The tenants whose asset keys an instance keeps.
const MAX_ASSET_KEYS: usize = 4096;

/// The asset keys an instance keeps, by tenant.
#[derive(Debug)]
pub(crate) struct AssetKeys(Cache<TenantId, Arc<[u8]>>);

impl AssetKeys {
    /// The asset key of `tenant`, read by `read` when the instance does not
    /// hold it.
    ///
    /// # Errors
    ///
    /// Returns the failure of `read`, which is not kept.
    pub(crate) async fn key<E>(
        &self,
        tenant: TenantId,
        read: impl Future<Output = Result<Vec<u8>, E>>,
    ) -> Result<Arc<[u8]>, E> {
        self.0
            .get_or_insert_async(&tenant, async { read.await.map(Arc::from) })
            .await
    }
}

impl Default for AssetKeys {
    fn default() -> Self {
        Self(Cache::new(MAX_ASSET_KEYS))
    }
}
