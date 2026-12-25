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
use std::time::{Duration, Instant, SystemTime};

use futures_util::TryStreamExt;
use provatia_service::log;
use serde_json::json;
use thiserror::Error;
use time::OffsetDateTime;
use tokio::task::AbortHandle;
use uuid::Uuid;

use crate::content::roots;
use crate::database::{Database, tenant_transaction, unless_server_gone};
use crate::id::TenantId;
use crate::leases::{InstallationLease, LeasedWork};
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

/// How long a collection goes on after renewing its lease before it renews
/// it again, checked before each object it lists or removes: a third of the
/// lease's 15 s, so that the lease ends only while one request to the object
/// store takes more than 10 s. Chosen, not measured.
const RENEWAL: Duration = Duration::from_secs(5);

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

/// The task that collects the object store while the instance holds the
/// lease on it. It stops when dropped.
#[derive(Debug)]
pub(crate) struct Collector(AbortHandle);

impl Collector {
    /// Starts collecting `storage`, whose objects belong to the tenants of
    /// `directory`, every [`COLLECTION_INTERVAL`].
    pub(crate) fn start(directory: Arc<Directory>, storage: Storage) -> Self {
        Self(tokio::spawn(keep_collecting(directory, storage)).abort_handle())
    }
}

impl Drop for Collector {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Deletes the roots of the tenants of `directory` that hold no content and
/// were last added to [`EMPTY_ROOT_AGE`] ago, as of the moment at which
/// `written_before` was [`COLLECTION_AGE`] ago, and removes from `storage`
/// every object of a tenant that no row names and that was last written
/// before `written_before`, and the parts of uploads to a filesystem object
/// store last written before then and never completed.
///
/// A tenant whose objects could not be collected is logged, and the
/// objects of the others are collected.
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
    collect_while(directory, storage, written_before, None).await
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

/// Collects the object store until aborted, once every
/// [`COLLECTION_INTERVAL`] across the installation.
async fn keep_collecting(directory: Arc<Directory>, storage: Storage) {
    let lease = InstallationLease::new(LeasedWork::ObjectStoreCollection);
    let main = directory.databases().directory();
    loop {
        lease.next_run(main, COLLECTION_INTERVAL).await;
        collect_logged(&directory, &storage, (&lease, main)).await;
        lease.end_run(main).await;
    }
}

/// Collects `storage` while this instance holds `lease` on `main`, and logs
/// what it removed, or why it did not.
async fn collect_logged(
    directory: &Directory,
    storage: &Storage,
    lease: (&InstallationLease, &Database),
) {
    let written_before = OffsetDateTime::now_utc() - COLLECTION_AGE;
    let collecting = collect_while(directory, storage, written_before, Some(lease));
    match unless_server_gone(collecting).await {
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
}

/// [`collect`], taking or renewing `lease`, if given, on `main` before
/// each tenant and once [`RENEWAL`] has passed since it last did, and
/// stopping once another instance holds it, or once the lease cannot be
/// renewed.
async fn collect_while(
    directory: &Directory,
    storage: &Storage,
    written_before: OffsetDateTime,
    lease: Option<(&InstallationLease, &Database)>,
) -> Result<Collected, CollectionError> {
    let mut collected = Collected::default();
    let mut renewal = Renewal::new(lease);
    let mut tenants: BTreeSet<Uuid> = storage
        .tenants()
        .await?
        .into_iter()
        .map(TenantId::uuid)
        .collect();
    tenants.extend(tenants::list_identifiers(directory).await?);
    for tenant in tenants.into_iter().map(TenantId::from) {
        if !renewal.renew().await? {
            break;
        }
        let collecting = collect_tenant(directory, storage, (tenant, written_before), &mut renewal);
        match unless_server_gone(collecting).await {
            Ok(Some(of_tenant)) => {
                collected.roots += of_tenant.roots;
                collected.objects += of_tenant.objects;
                collected.unfinished += of_tenant.unfinished;
            }
            Ok(None) => break,
            // A tenant's failure leaves its objects to the next collection,
            // and the other tenants' objects are collected.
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

/// [`collect_while`], for the objects of `tenant` last written before
/// `written_before`, renewing the lease as `renewal` does; `None` once
/// another instance holds it.
async fn collect_tenant(
    directory: &Directory,
    storage: &Storage,
    (tenant, written_before): (TenantId, OffsetDateTime),
    renewal: &mut Renewal<'_>,
) -> Result<Option<Collected>, CollectionError> {
    let database = directory
        .database(tenant)
        .await
        .map_err(CollectionError::Lookup)?;
    // A request that outlasted the deletion of its tenant may have written an
    // object no row names. The objects of a tenant the directory knows
    // nothing of are another installation's, and stay.
    if database.is_none() && !tenant_deletion::is_deleted(directory, tenant).await? {
        return Ok(Some(Collected::default()));
    }
    let mut collected = Collected::default();
    if let Some(database) = &database {
        // Before the objects, so that the bytes of their assets go too.
        let Some(roots) = delete_empty_roots(
            (database, tenant),
            written_before + COLLECTION_AGE - EMPTY_ROOT_AGE,
            renewal,
        )
        .await?
        else {
            return Ok(None);
        };
        collected.roots = roots;
    }
    let mut written = pin!(storage.written_before(tenant, written_before));
    let mut checked = Vec::with_capacity(CHECKED_AT_ONCE);
    while let Some(object) = written.try_next().await? {
        if !renewal.holds().await? {
            return Ok(None);
        }
        checked.push(object);
        if checked.len() == CHECKED_AT_ONCE {
            let Some(removed) =
                remove_unnamed(storage, (database.as_ref(), tenant), &checked, renewal).await?
            else {
                return Ok(None);
            };
            collected.objects += removed;
            checked.clear();
        }
    }
    if !checked.is_empty() {
        let Some(removed) =
            remove_unnamed(storage, (database.as_ref(), tenant), &checked, renewal).await?
        else {
            return Ok(None);
        };
        collected.objects += removed;
    }
    collected.unfinished = storage
        .remove_unfinished(tenant, SystemTime::from(written_before))
        .await
        .map_err(CollectionError::Filesystem)?;
    Ok(Some(collected))
}

/// Deletes the roots of `tenant` that hold no content and were last added to
/// before `added_before`, each in a transaction of its own, renewing the
/// lease as `renewal` does; how many it deleted, or `None` once another
/// instance holds the lease.
async fn delete_empty_roots(
    (database, tenant): (&Database, TenantId),
    added_before: OffsetDateTime,
    renewal: &mut Renewal<'_>,
) -> Result<Option<usize>, CollectionError> {
    let mut deleted = 0;
    let mut after = Uuid::nil();
    loop {
        let mut transaction = tenant_transaction(database, tenant).await?;
        let empty =
            roots::list_empty(&mut transaction, added_before, after, CHECKED_AT_ONCE).await?;
        transaction.commit().await?;
        for root in &empty {
            if !renewal.holds().await? {
                return Ok(None);
            }
            let mut transaction = tenant_transaction(database, tenant).await?;
            if roots::delete_empty(&mut transaction, (tenant, *root), added_before).await? {
                transaction.commit().await?;
                deleted += 1;
            }
        }
        match empty.last() {
            Some(last) if empty.len() == CHECKED_AT_ONCE => after = *last,
            _ => return Ok(Some(deleted)),
        }
    }
}

/// The lease of a collection, if it has one, on the database that holds it,
/// and when it was last taken or renewed.
struct Renewal<'a> {
    lease: Option<(&'a InstallationLease, &'a Database)>,
    renewed: Instant,
}

impl<'a> Renewal<'a> {
    /// The renewal of `lease`, if given, which [`Renewal::renew`] takes.
    fn new(lease: Option<(&'a InstallationLease, &'a Database)>) -> Self {
        Self {
            lease,
            renewed: Instant::now(),
        }
    }

    /// Whether this instance holds the lease, taking or renewing it.
    async fn renew(&mut self) -> Result<bool, sqlx::Error> {
        let Some((lease, main)) = self.lease else {
            return Ok(true);
        };
        let held = lease.hold(main).await?;
        self.renewed = Instant::now();
        Ok(held)
    }

    /// Whether this instance holds the lease, renewing it once [`RENEWAL`]
    /// has passed since it last did.
    async fn holds(&mut self) -> Result<bool, sqlx::Error> {
        if self.renewed.elapsed() < RENEWAL {
            Ok(true)
        } else {
            self.renew().await
        }
    }
}

/// Removes those of `checked`, objects of `tenant`, that no row of
/// `database` names, all of them for a deleted tenant, which has none,
/// renewing the lease as `renewal` does; how many it
/// removed, or `None` once another instance holds the lease.
async fn remove_unnamed(
    storage: &Storage,
    (database, tenant): (Option<&Database>, TenantId),
    checked: &[Written],
    renewal: &mut Renewal<'_>,
) -> Result<Option<usize>, CollectionError> {
    let (assets, files) = match database {
        Some(database) => named(database, tenant, checked).await?,
        None => Default::default(),
    };
    let mut removed = 0;
    for object in checked {
        if !renewal.holds().await? {
            return Ok(None);
        }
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
    Ok(Some(removed))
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
