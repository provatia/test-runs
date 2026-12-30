//! The object store collection: deleting the roots that hold no content and
//! were last added to long ago, whose assets nothing presents
//! (`specs/kernel/content-repository` "Roots without content"), and removing
//! the objects that no stored row names, such as the bytes of an import whose
//! commit failed, an upload staged and never kept, or a candidate file whose
//! save was not recorded (`specs/kernel/operations` "Object store
//! collection").
//!
//! Every write takes a key of its own, and a request names what it wrote
//! before its `Naming` ends or names nothing, so an object that no row names
//! and that was last written more than [`COLLECTION_AGE`] ago will never be
//! named: removing it races with no request. A request that stores bytes an
//! asset already holds names that asset's object, which is never removed
//! while the asset's row names it.

use std::collections::HashSet;
use std::pin::pin;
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
use crate::database::{Database, directory_transaction, tenant_transaction};
use crate::id::TenantId;
use crate::leases::{self, LeasedWork};
use crate::storage::{Storage, Written, WrittenKind};

/// How long after its last write an object that no row names is removed: 1
/// hour. The longest a request has to name an object is 32 minutes, for a
/// candidate's file, which S3 dates by the beginning of its upload (Amazon S3
/// User Guide, "Working with object metadata", `Last-Modified`). The rest is
/// time for a commit sent before then to end, which the statement timeout
/// bounds at 30 s, and for a difference between the kernel's clock and the
/// object store's. Chosen, not measured.
pub const COLLECTION_AGE: Duration = Duration::from_hours(1);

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

/// Deletes the roots of every tenant of `database` that hold no content and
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
/// Returns the database's error when the tenants could not be listed.
pub async fn collect(
    database: &Database,
    storage: &Storage,
    written_before: OffsetDateTime,
) -> Result<Collected, sqlx::Error> {
    let mut collected = Collected::default();
    for tenant in list_tenants(database)
        .await?
        .into_iter()
        .map(TenantId::from)
    {
        let collecting = collect_tenant(database, storage, tenant, written_before);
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

/// The tenants whose objects are collected: each of `database`, and each that
/// was deleted, for which a request that outlasted the deletion may have
/// written an object. The objects of a tenant that is neither are another
/// installation's, and stay.
async fn list_tenants(database: &Database) -> Result<Vec<Uuid>, sqlx::Error> {
    let mut transaction = directory_transaction(database).await?;
    let tenants = sqlx::query_scalar(
        "SELECT tenant_id FROM tenants UNION SELECT tenant_id FROM deleted_tenants",
    )
    .fetch_all(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(tenants)
}

/// Why the objects of a tenant could not be collected.
#[derive(Debug, Error)]
enum CollectionError {
    /// The object store failed.
    #[error("the object store failed")]
    ObjectStore(#[source] object_store::Error),
    /// The directory of a filesystem object store could not be read.
    #[error("the object store's directory could not be read")]
    Filesystem(#[source] std::io::Error),
    /// The database failed.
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

/// Collects `storage`, whose objects belong to the tenants of `database`,
/// once every [`COLLECTION_INTERVAL`] across the installation, for as long as
/// it is polled, and logs what it removed, or why it did not.
pub(crate) async fn keep_collecting(database: Database, storage: Storage) {
    let work = LeasedWork::ObjectStoreCollection;
    leases::run_every(work, &database, COLLECTION_INTERVAL, || async {
        #[expect(
            clippy::disallowed_methods,
            reason = "`docs/installing.md#clocks` says how far it may be off"
        )]
        let written_before = OffsetDateTime::now_utc() - COLLECTION_AGE;
        match unless_server_gone(collect(&database, &storage, written_before)).await {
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
    database: &Database,
    storage: &Storage,
    tenant: TenantId,
    written_before: OffsetDateTime,
) -> Result<Collected, CollectionError> {
    // Before the objects, so that the bytes of their assets go too.
    let added_before = written_before + COLLECTION_AGE - EMPTY_ROOT_AGE;
    let mut collected = Collected {
        roots: delete_empty_roots(database, tenant, added_before).await?,
        ..Collected::default()
    };
    let written = storage.written_before(tenant, written_before);
    let mut written = pin!(written.try_chunks(CHECKED_AT_ONCE));
    while let Some(checked) = written
        .try_next()
        .await
        .map_err(|TryChunksError(_, error)| error)?
    {
        collected.objects += remove_unnamed(storage, (database, tenant), &checked).await?;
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
/// `database` names; how many it removed.
async fn remove_unnamed(
    storage: &Storage,
    (database, tenant): (&Database, TenantId),
    checked: &[Written],
) -> Result<usize, CollectionError> {
    let (assets, files) = named(database, tenant, checked).await?;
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
