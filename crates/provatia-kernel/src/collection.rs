//! The object store collection: deleting the roots that hold no content and
//! were last added to long ago, whose assets nothing presents
//! (`specs/kernel/content-repository` "Roots without content"), and removing
//! the objects that no stored row names, such as the bytes of an import whose
//! commit failed, an upload staged and never kept, or a candidate file whose
//! save was not recorded (`specs/kernel/operations` "Object store
//! collection").
//!
//! Every write takes a key of its own, and a request names what it wrote
//! within `NAMING_DEADLINE` of starting to write it or names nothing, so
//! an object that no row names and that was last written more than
//! [`COLLECTION_AGE`] ago will never be named: removing it races with no
//! request. A request that stores bytes an asset already holds names that
//! asset's object, which is never removed while the asset's row names it.

use std::collections::{BTreeSet, HashSet};
use std::pin::pin;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use futures_util::TryStreamExt;
use futures_util::stream::TryChunksError;
use provatia_service::log;
use provatia_service::transactions::unless_server_gone;
use serde_json::json;
use thiserror::Error;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::content::roots;
use crate::database::{Database, tenant_transaction};
use crate::id::TenantId;
use crate::leases::{self, LeasedWork};
use crate::storage::{NAMING_DEADLINE, Storage, Written, WrittenKind};
use crate::tenancy::{Directory, TenantLookupError, tenants};
use crate::tenant_deletion;

/// The margin beyond [`NAMING_DEADLINE`] before an object no row names is
/// removed: time for a commit sent before the deadline to end, which the
/// statement timeout bounds at 30 s, and for a difference between the
/// kernel's clock and the object store's. Chosen, not measured.
const COLLECTION_MARGIN: Duration = Duration::from_mins(30);

/// How long after its last write an object that no row names is removed:
/// `NAMING_DEADLINE` and `COLLECTION_MARGIN`, 45 minutes.
pub const COLLECTION_AGE: Duration = NAMING_DEADLINE.saturating_add(COLLECTION_MARGIN);

/// How long after a root and the last asset in it were created the root is
/// deleted while it holds no content: a client may upload files to a root
/// long before the document that shows them. Chosen, not measured.
pub const EMPTY_ROOT_AGE: Duration = Duration::from_hours(30 * 24);

/// How often the instance holding the lease collects the object store, so
/// that an object no row names is removed within this of [`COLLECTION_AGE`]:
/// a collection lists every object stored, and what it removes costs its
/// storage alone meanwhile. Chosen, not measured.
pub const COLLECTION_INTERVAL: Duration = Duration::from_hours(24);

/// The objects whose rows one statement looks for.
const CHECKED_AT_ONCE: usize = 1000;

/// What a collection removed.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Collected {
    /// The roots without content.
    pub roots: usize,
    /// The objects no row named.
    pub objects: usize,
    /// The parts of uploads to a filesystem object store never completed.
    pub unfinished: usize,
}

/// Deletes the roots of the tenants of `directory` that hold no content and
/// were last added to [`EMPTY_ROOT_AGE`] ago, as of the moment at which
/// `written_before` was [`COLLECTION_AGE`] ago, and removes from `storage`
/// every object of a tenant that no row names and that was last written
/// before `written_before`, and the parts of uploads to a filesystem object
/// store last written before then and never completed.
///
/// A tenant whose objects could not be collected is logged and leaves them to
/// the next collection, and the objects of the others are collected.
///
/// # Errors
///
/// Returns why the tenants, or those whose objects the store holds, could
/// not be listed.
pub async fn collect(
    directory: &Directory,
    storage: &Storage,
    written_before: OffsetDateTime,
) -> Result<Collected, CollectionError> {
    let mut collected = Collected::default();
    let mut tenants: BTreeSet<Uuid> = storage
        .tenants()
        .await?
        .into_iter()
        .map(TenantId::uuid)
        .collect();
    tenants.extend(tenants::list_identifiers(directory).await?);
    for tenant in tenants.into_iter().map(TenantId::from) {
        let collecting = collect_tenant(directory, storage, tenant, written_before);
        match unless_server_gone(collecting).await {
            Ok(of_tenant) => {
                collected.roots += of_tenant.roots;
                collected.objects += of_tenant.objects;
                collected.unfinished += of_tenant.unfinished;
            }
            Err(error) => log::error(
                "the objects of a tenant were not collected",
                [
                    ("tenant", json!(tenant)),
                    ("error", json!(log::chain(&error))),
                ],
            ),
        }
    }
    Ok(collected)
}

/// The collection's failure: listing or removing an object, finding a
/// tenant's database, or reading its rows.
#[derive(Debug, Error)]
pub enum CollectionError {
    /// The object store failed.
    #[error("the object store failed")]
    ObjectStore(#[source] object_store::Error),
    /// The directory of a filesystem object store could not be read.
    #[error("the object store's directory could not be read")]
    Filesystem(#[source] std::io::Error),
    /// A tenant's database could not be found.
    #[error("a tenant's database could not be found")]
    Lookup(#[source] TenantLookupError),
    /// A database failed.
    #[error("the database failed")]
    Database(#[source] sqlx::Error),
}

impl From<object_store::Error> for CollectionError {
    fn from(error: object_store::Error) -> Self {
        Self::ObjectStore(error)
    }
}

impl From<sqlx::Error> for CollectionError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error)
    }
}

/// Collects `storage`, whose objects belong to the tenants of `directory`,
/// once every [`COLLECTION_INTERVAL`] across the installation, for as long as
/// it is polled, and logs what it removed, or why it did not.
pub(crate) async fn keep_collecting(directory: Arc<Directory>, storage: Storage) {
    let main = directory.databases().directory();
    let work = LeasedWork::ObjectStoreCollection;
    leases::run_every(work, main, COLLECTION_INTERVAL, || async {
        #[expect(
            clippy::disallowed_methods,
            reason = "`docs/installing.md#clocks` says how far it may be off"
        )]
        let written_before = OffsetDateTime::now_utc() - COLLECTION_AGE;
        match unless_server_gone(collect(&directory, &storage, written_before)).await {
            Ok(collected) if collected != Collected::default() => log::info(
                "the object store was collected",
                [
                    ("roots", json!(collected.roots)),
                    ("objects", json!(collected.objects)),
                    ("unfinished", json!(collected.unfinished)),
                ],
            ),
            Ok(_) => {}
            Err(error) => log::error(
                "the object store was not collected",
                [("error", json!(log::chain(&error)))],
            ),
        }
    })
    .await;
}

/// [`collect`], for the objects of `tenant`.
async fn collect_tenant(
    directory: &Directory,
    storage: &Storage,
    tenant: TenantId,
    written_before: OffsetDateTime,
) -> Result<Collected, CollectionError> {
    let database = directory
        .database(tenant)
        .await
        .map_err(CollectionError::Lookup)?;
    // A request that outlasted the deletion of its tenant may have written an
    // object no row names. The objects of a tenant the directory knows
    // nothing of are another installation's, and stay.
    if database.is_none() && !tenant_deletion::is_deleted(directory, tenant).await? {
        return Ok(Collected::default());
    }
    let mut collected = Collected::default();
    if let Some(database) = &database {
        // Before the objects, so that the bytes of their assets go too.
        let added_before = written_before + COLLECTION_AGE - EMPTY_ROOT_AGE;
        collected.roots = delete_empty_roots(database, tenant, added_before).await?;
    }
    let written = storage.written_before(tenant, written_before);
    let mut written = pin!(written.try_chunks(CHECKED_AT_ONCE));
    while let Some(checked) = written
        .try_next()
        .await
        .map_err(|TryChunksError(_, error)| error)?
    {
        collected.objects += remove_unnamed(storage, (database.as_ref(), tenant), &checked).await?;
    }
    collected.unfinished = storage
        .remove_unfinished(tenant, SystemTime::from(written_before))
        .await
        .map_err(CollectionError::Filesystem)?;
    Ok(collected)
}

/// Deletes the roots of `tenant` that hold no content and were last added to
/// before `added_before`, each in a transaction of its own; how many it
/// deleted.
async fn delete_empty_roots(
    database: &Database,
    tenant: TenantId,
    added_before: OffsetDateTime,
) -> Result<usize, CollectionError> {
    let mut deleted = 0;
    let mut after = Uuid::nil();
    loop {
        let mut transaction = tenant_transaction(database, tenant).await?;
        let empty =
            roots::list_empty(&mut transaction, added_before, after, CHECKED_AT_ONCE).await?;
        transaction.commit().await?;
        for root in &empty {
            let mut transaction = tenant_transaction(database, tenant).await?;
            if roots::delete_empty(&mut transaction, (tenant, *root), added_before).await? {
                transaction.commit().await?;
                deleted += 1;
            }
        }
        match empty.last() {
            Some(last) if empty.len() == CHECKED_AT_ONCE => after = *last,
            _ => return Ok(deleted),
        }
    }
}

/// Removes those of `checked`, objects of `tenant`, that no row of
/// `database` names, all of them for a deleted tenant, which has none; how
/// many it removed.
async fn remove_unnamed(
    storage: &Storage,
    (database, tenant): (Option<&Database>, TenantId),
    checked: &[Written],
) -> Result<usize, CollectionError> {
    let (assets, files) = match database {
        Some(database) => named(database, tenant, checked).await?,
        None => Default::default(),
    };
    let mut removed = 0;
    for object in checked {
        let unnamed = match &object.kind {
            WrittenKind::Asset(asset) => !assets.contains(&(asset.digest.clone(), asset.object)),
            WrittenKind::Upload => true,
            WrittenKind::File(file) => !files.contains(&file.uuid()),
        };
        if unnamed {
            storage.remove(object).await?;
            removed += 1;
        }
    }
    Ok(removed)
}

/// Of `checked`, objects of `tenant`, the assets' objects and the candidate
/// files that a row of `database` names.
async fn named(
    database: &Database,
    tenant: TenantId,
    checked: &[Written],
) -> Result<(HashSet<(Vec<u8>, Uuid)>, HashSet<Uuid>), sqlx::Error> {
    let (digests, objects): (Vec<&[u8]>, Vec<Uuid>) = checked
        .iter()
        .filter_map(|object| match &object.kind {
            WrittenKind::Asset(asset) => Some((asset.digest.as_slice(), asset.object)),
            _ => None,
        })
        .unzip();
    let files: Vec<Uuid> = checked
        .iter()
        .filter_map(|object| match &object.kind {
            WrittenKind::File(file) => Some(file.uuid()),
            _ => None,
        })
        .collect();
    let mut transaction = tenant_transaction(database, tenant).await?;
    let assets: Vec<(Vec<u8>, Uuid)> = sqlx::query_as(
        "SELECT digest, object_id FROM assets
         WHERE (digest, object_id) IN (SELECT * FROM unnest($1::bytea[], $2::uuid[]))",
    )
    .bind(&digests)
    .bind(&objects)
    .fetch_all(&mut *transaction)
    .await?;
    let named_files: Vec<Uuid> =
        sqlx::query_scalar("SELECT file_id FROM candidate_files WHERE file_id = ANY($1)")
            .bind(&files)
            .fetch_all(&mut *transaction)
            .await?;
    transaction.commit().await?;
    Ok((
        assets.into_iter().collect(),
        named_files.into_iter().collect(),
    ))
}
