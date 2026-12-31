//! The object store, which holds the bytes of assets and candidate files: a
//! directory of the local filesystem, or a bucket of an S3-compatible
//! service.
//!
//! Every write takes a key no other write uses, so that an object is never
//! written twice and one that no row names can be removed without racing a
//! request (`crate::collection`). An asset's bytes are at
//! `tenants/<tenant>/objects/<digest in hexadecimal>/<object>`, the object
//! being a UUIDv7 of the write; assets of one tenant with the same bytes
//! share the object a row names first. An upload, whose digest is known
//! only once it is read, is staged at `tenants/<tenant>/uploads/<UUIDv7>` as
//! it arrives, and then moved to an object of its own or removed. A
//! candidate file is written as it arrives under its attempt, at
//! `tenants/<tenant>/attempts/<attempt>/files/<file>`, so that every object
//! of an attempt lies under its prefix.
//!
//! The first instance of an installation stores an empty object at
//! `installations/<UUIDv7>`, and the database records that identifier.
//! A directory that is not mounted, and the bucket of another installation,
//! answer as this one's do, and lack that object.

use std::ops::Range;
use std::path::PathBuf;
use std::pin::pin;
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use std::{fmt, fs, io};

use axum::body::{Body, Bytes};
use futures_util::stream::{self, BoxStream};
use futures_util::{Stream, StreamExt, TryStreamExt};
use object_store::aws::{AmazonS3, AmazonS3Builder};
use object_store::local::LocalFileSystem;
use object_store::path::Path;
use object_store::{
    BackoffConfig, ClientOptions, GetOptions, GetResult, ObjectMeta, ObjectStore as Store,
    ObjectStoreExt, PutPayload, RetryConfig, WriteMultipart,
};
use provatia_service::transactions::Connection;
use sqlx::PgPool;
use thiserror::Error;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::configuration::{OBJECT_STORE_URL, ObjectStore, S3Bucket};
use crate::id::{AttemptId, FileId, TenantId};

/// The size of the parts an upload is staged in, in bytes: 5 MiB, the least
/// a part but the last of an S3 multipart upload may hold (Amazon S3 User
/// Guide, "Amazon S3 multipart upload limits"). An upload holds one at most,
/// since it begins to fill the next once that is stored.
pub(crate) const UPLOAD_PART_BYTES: usize = 5 * 1024 * 1024;
/// The longest a request to an S3-compatible service takes to connect, and a
/// read, a listing, a removal, or the beginning of an upload to be answered: as
/// long as a request waits for a connection to a database.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(10);
/// The longest an S3-compatible service takes to store an asset or a part of
/// one, to copy one, or to send one that the kernel holds whole: 2 minutes, in
/// which the 8 parts of 5 MiB that an import sends at once need 2.8 Mbit/s,
/// so that one held up by a silent service soon leaves its turn to the next.
/// The parts of candidates' files, which thousands may send at once, have
/// [`TOTAL_TIMEOUT`].
const TRANSFER_TIMEOUT: Duration = Duration::from_mins(2);
/// How a request that an S3-compatible service refuses or fails is repeated:
/// for 5 s, so that its cause is logged before [`ANSWER_TIMEOUT`] ends it.
const REPEATS: RetryConfig = RetryConfig {
    backoff: BackoffConfig {
        init_backoff: Duration::from_millis(100),
        max_backoff: Duration::from_secs(1),
        base: 2.0,
    },
    max_retries: 10,
    retry_timeout: Duration::from_secs(5),
};
/// The longest a request to an S3-compatible service takes in all, its body
/// included: 600 s, in which an asset of 100 MB, the largest, reaches the
/// reference device of `specs/player/performance` at its 1.6 Mbit/s, since
/// an asset is read from the store as the candidate's browser receives it.
pub(crate) const TOTAL_TIMEOUT: Duration = Duration::from_secs(600);
/// How long a request has to commit the row that names an object, beyond the
/// time it may take to write it: 5 minutes. Chosen, not measured.
const NAMING_TIME: Duration = Duration::from_mins(5);

/// Where the object store holds an asset's bytes: their SHA-256 digest, and
/// the object of the write that stored them, as the columns `digest` and
/// `object_id` of an asset hold them.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub(crate) struct AssetObject {
    /// The SHA-256 digest of the bytes.
    pub(crate) digest: Vec<u8>,
    /// The write's object.
    #[sqlx(rename = "object_id")]
    pub(crate) object: Uuid,
}

impl AssetObject {
    /// A new object for the bytes with `digest`, which no write has used.
    pub(crate) fn new(digest: Vec<u8>) -> Self {
        Self {
            digest,
            object: Uuid::now_v7(),
        }
    }
}

/// The deadline of the transaction that names what a request wrote. A request
/// past it commits nothing, so that an object that no row names, last written
/// longer ago, will never be named (`specs/kernel/operations` "Object store
/// collection").
#[derive(Debug, Clone, Copy)]
pub(crate) struct Naming(tokio::time::Instant);

impl Naming {
    /// The deadline of a request that begins to write now and may take
    /// `writing` to do so: [`NAMING_TIME`] after that.
    pub(crate) fn begin(writing: Duration) -> Self {
        Self(tokio::time::Instant::now() + writing + NAMING_TIME)
    }

    /// The result of `naming`, the transaction that names what the request
    /// wrote, or [`NamingLate`] once the deadline passes, which drops it: a
    /// transaction dropped before its commit is sent is rolled back, and the
    /// margin the object store collection leaves covers a commit sent
    /// before the deadline.
    ///
    /// # Errors
    ///
    /// Returns the transaction's error, or [`NamingLate`].
    pub(crate) async fn within<T, E: From<NamingLate>>(
        self,
        naming: impl Future<Output = Result<T, E>>,
    ) -> Result<T, E> {
        tokio::time::timeout_at(self.0, naming)
            .await
            .unwrap_or_else(|_| Err(NamingLate.into()))
    }
}

/// A request whose transaction did not name what it wrote before the
/// deadline of [`Naming`], and so committed nothing, unless a commit it had
/// sent ends after.
#[derive(Debug)]
pub(crate) struct NamingLate;

/// An object of a tenant whose last write is older than a moment, which
/// the object store collection finds.
#[derive(Debug)]
pub(crate) struct Written {
    path: Path,
    /// What its key says it holds.
    pub(crate) kind: WrittenKind,
}

/// What an object holds, by its key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum WrittenKind {
    /// An asset's bytes.
    Asset(AssetObject),
    /// An upload staged.
    Upload,
    /// A candidate file's bytes.
    File(FileId),
}

/// The configured object store.
#[derive(Clone)]
pub struct Storage {
    store: Arc<dyn Store>,
    /// The directory of a filesystem object store, or `None` for a bucket.
    directory: Option<Arc<Directory>>,
}

/// The directory of a filesystem object store.
struct Directory {
    path: PathBuf,
    /// The key of the object named after the installation.
    installation: Path,
}

impl Storage {
    /// Opens the configured object store, once it has answered and is found
    /// to be that of the installation whose database `database` is.
    ///
    /// # Errors
    ///
    /// Returns why it cannot be opened, as when its directory does not
    /// exist, its service does not answer or has no such bucket, or it is
    /// another than the installation's.
    pub async fn open(store: &ObjectStore, database: &PgPool) -> Result<Self, StorageOpenError> {
        let (opened, location) = match store {
            ObjectStore::Filesystem(directory) => (
                Self::open_directory(directory, database).await,
                directory.display().to_string(),
            ),
            ObjectStore::S3(bucket) => (
                Self::open_bucket(bucket, database).await,
                format!("{}/{}", bucket.endpoint, bucket.bucket),
            ),
        };
        opened.map_err(|fault| StorageOpenError { location, fault })
    }

    /// Opens `directory`.
    async fn open_directory(
        directory: &std::path::Path,
        database: &PgPool,
    ) -> Result<Self, StorageFault> {
        let store = on_disk(directory)?;
        let installation = check_installation(&store, database).await?;
        Ok(Self {
            store: Arc::new(store),
            directory: Some(Arc::new(Directory {
                path: directory.to_owned(),
                installation,
            })),
        })
    }

    /// Opens `bucket` once its service has listed it, since a service without
    /// the bucket answers a read as it does for an absent object, and may
    /// answer a write as it does for a credential without the right.
    async fn open_bucket(bucket: &S3Bucket, database: &PgPool) -> Result<Self, StorageFault> {
        let store = s3(bucket)?;
        within(
            ANSWER_TIMEOUT,
            store.list_with_delimiter(Some(&Path::from(INSTALLATIONS))),
        )
        .await?;
        check_installation(&store, database).await?;
        Ok(Self {
            store: Arc::new(store),
            directory: None,
        })
    }

    /// Fails where the directory is no longer mounted, and so lacks the object
    /// named after the installation: a write would make the directories of its
    /// key on the disk under the mount point, and a removal would find nothing
    /// there and pass for done.
    async fn check_mounted(&self) -> Result<(), object_store::Error> {
        let Some(directory) = &self.directory else {
            return Ok(());
        };
        match within(ANSWER_TIMEOUT, self.store.head(&directory.installation)).await {
            Ok(_) => Ok(()),
            // The store is missing, and no object that a request names.
            Err(error @ object_store::Error::NotFound { .. }) => {
                Err(object_store::Error::Generic {
                    store: "LocalFileSystem",
                    source: error.into(),
                })
            }
            Err(error) => Err(error),
        }
    }

    /// What the store begins to answer for the object at `path`, which a row
    /// names. A directory that is no longer mounted lacks every object, and is
    /// answered as a store that is lost.
    async fn get(
        &self,
        path: &Path,
        options: GetOptions,
    ) -> Result<GetResult, object_store::Error> {
        let answered = within(ANSWER_TIMEOUT, self.store.get_opts(path, options)).await;
        if let Err(object_store::Error::NotFound { .. }) = answered {
            self.check_mounted().await?;
        }
        answered
    }

    /// Stores the bytes of an asset of `tenant` as `object`.
    ///
    /// # Errors
    ///
    /// Returns the object store's error.
    pub(crate) async fn insert(
        &self,
        tenant: TenantId,
        object: &AssetObject,
        bytes: Bytes,
    ) -> Result<(), object_store::Error> {
        self.check_mounted().await?;
        let path = object_path(tenant, object);
        let stored = self.store.put(&path, PutPayload::from(bytes));
        within(TRANSFER_TIMEOUT, stored).await.map(|_| ())
    }

    /// Begins staging an upload of `tenant` under a key of its own, which
    /// the second member names.
    ///
    /// # Errors
    ///
    /// Returns the object store's error.
    pub(crate) async fn begin_upload(
        &self,
        tenant: TenantId,
    ) -> Result<(Upload, Staged), object_store::Error> {
        let path = tenant_path(tenant)
            .join("uploads")
            .join(Uuid::now_v7().to_string());
        let upload = self.begin(&path, TRANSFER_TIMEOUT).await?;
        Ok((upload, Staged(path)))
    }

    /// Begins writing the bytes of an asset of `tenant` as `object`.
    ///
    /// # Errors
    ///
    /// Returns the object store's error.
    pub(crate) async fn begin_asset(
        &self,
        tenant: TenantId,
        object: &AssetObject,
    ) -> Result<Upload, object_store::Error> {
        let path = object_path(tenant, object);
        self.begin(&path, TRANSFER_TIMEOUT).await
    }

    /// Begins writing the bytes of the candidate file `file` of `attempt`
    /// of `tenant`.
    ///
    /// # Errors
    ///
    /// Returns the object store's error.
    pub(crate) async fn begin_file(
        &self,
        tenant: TenantId,
        attempt: AttemptId,
        file: FileId,
    ) -> Result<Upload, object_store::Error> {
        let path = file_path(tenant, attempt, file);
        self.begin(&path, TOTAL_TIMEOUT).await
    }

    /// Stores the staged upload `staged` of `tenant` as the bytes of an
    /// asset, as `object`.
    ///
    /// # Errors
    ///
    /// Returns the object store's error.
    pub(crate) async fn keep(
        &self,
        tenant: TenantId,
        staged: &Staged,
        object: &AssetObject,
    ) -> Result<(), object_store::Error> {
        let path = object_path(tenant, object);
        within(TRANSFER_TIMEOUT, self.store.rename(&staged.0, &path)).await
    }

    /// Removes the staged upload `staged`.
    ///
    /// # Errors
    ///
    /// Returns the object store's error.
    pub(crate) async fn discard(&self, staged: &Staged) -> Result<(), object_store::Error> {
        within(ANSWER_TIMEOUT, self.store.delete(&staged.0)).await
    }

    /// Removes the bytes of the candidate file `file` of `attempt` of
    /// `tenant`.
    ///
    /// # Errors
    ///
    /// Returns the object store's error.
    pub(crate) async fn delete_file(
        &self,
        tenant: TenantId,
        attempt: AttemptId,
        file: FileId,
    ) -> Result<(), object_store::Error> {
        let path = file_path(tenant, attempt, file);
        within(ANSWER_TIMEOUT, self.store.delete(&path)).await
    }

    /// Removes every object under `attempt` of `tenant`: the bytes of its
    /// candidate files, and of any upload to it that no row names.
    ///
    /// # Errors
    ///
    /// Returns the object store's error; the objects removed before it stay
    /// removed.
    pub(crate) async fn delete_files(
        &self,
        tenant: TenantId,
        attempt: AttemptId,
    ) -> Result<(), object_store::Error> {
        self.check_mounted().await?;
        let path = files_path(tenant, attempt);
        let listed = self.store.list_with_delimiter(Some(&path));
        let listed = match within(ANSWER_TIMEOUT, listed).await {
            Ok(listed) => listed.objects,
            Err(object_store::Error::NotFound { .. }) => Vec::new(),
            Err(error) => return Err(error),
        };
        for object in listed {
            match within(ANSWER_TIMEOUT, self.store.delete(&object.location)).await {
                Ok(()) | Err(object_store::Error::NotFound { .. }) => {}
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }

    /// The candidate file `file` of `attempt` of `tenant`, its bytes read as
    /// they are sent, as [`Storage::load`] reads an asset's.
    ///
    /// # Errors
    ///
    /// Returns the object store's error.
    pub(crate) async fn load_file(
        &self,
        tenant: TenantId,
        attempt: AttemptId,
        file: FileId,
    ) -> Result<StoredAsset, object_store::Error> {
        let path = file_path(tenant, attempt, file);
        let object = self.get(&path, GetOptions::new()).await?;
        Ok(StoredAsset {
            size: object.meta.size,
            body: Body::from_stream(object.into_stream()),
        })
    }

    /// The bytes of the asset of `tenant` in `object`, whole.
    ///
    /// # Errors
    ///
    /// Returns the object store's error.
    pub(crate) async fn load_asset_bytes(
        &self,
        tenant: TenantId,
        object: &AssetObject,
    ) -> Result<Bytes, object_store::Error> {
        let path = object_path(tenant, object);
        let object = self.get(&path, GetOptions::new()).await?;
        within(TRANSFER_TIMEOUT, object.bytes()).await
    }

    /// The asset of `tenant` in `object`: its size in bytes, and its bytes
    /// as they are read, so that serving an asset, which may be as large as
    /// a package, holds no more of it in memory than one chunk.
    ///
    /// # Errors
    ///
    /// Returns the object store's error, which is `NotFound` for no such
    /// object.
    pub(crate) async fn load(
        &self,
        tenant: TenantId,
        object: &AssetObject,
    ) -> Result<StoredAsset, object_store::Error> {
        let path = object_path(tenant, object);
        let object = self.get(&path, GetOptions::new()).await?;
        Ok(StoredAsset {
            size: object.meta.size,
            body: Body::from_stream(object.into_stream()),
        })
    }

    /// The bytes of `range` of the asset of `tenant` in `object`, which lies
    /// within it, as [`Storage::load`] reads them.
    ///
    /// # Errors
    ///
    /// Returns the object store's error, which is `NotFound` for no such
    /// object.
    pub(crate) async fn load_range(
        &self,
        tenant: TenantId,
        object: &AssetObject,
        range: Range<u64>,
    ) -> Result<StoredAsset, object_store::Error> {
        let options = GetOptions::new().with_range(Some(range));
        let path = object_path(tenant, object);
        let object = self.get(&path, options).await?;
        Ok(StoredAsset {
            size: object.range.end - object.range.start,
            body: Body::from_stream(object.into_stream()),
        })
    }

    /// The objects of `tenant` last written before `before`, each with what
    /// its key says it holds, as the store lists them, up to 1,000 keys a
    /// request for an S3 bucket; an object of a key the kernel does not
    /// write is left out.
    pub(crate) fn written_before(
        &self,
        tenant: TenantId,
        before: OffsetDateTime,
    ) -> impl Stream<Item = Result<Written, object_store::Error>> + use<> {
        let prefix = tenant_path(tenant);
        let before = before.unix_timestamp_nanos() / 1000;
        each_within(ANSWER_TIMEOUT, self.store.list(Some(&prefix))).filter_map(move |listed| {
            let written = match listed {
                Ok(meta) => written(&prefix, before, meta).map(Ok),
                // An object removed since it was listed was written by
                // nothing that remains.
                Err(object_store::Error::NotFound { .. }) => None,
                Err(error) => Some(Err(error)),
            };
            std::future::ready(written)
        })
    }

    /// Removes `written`, which may be gone already.
    ///
    /// # Errors
    ///
    /// Returns the object store's error.
    pub(crate) async fn remove(&self, written: &Written) -> Result<(), object_store::Error> {
        match within(ANSWER_TIMEOUT, self.store.delete(&written.path)).await {
            Ok(()) | Err(object_store::Error::NotFound { .. }) => Ok(()),
            Err(error) => Err(error),
        }
    }

    /// Removes every object of `tenant`, and from a filesystem object store
    /// its directory, with the parts of uploads never completed; returns how
    /// many objects it removed. A bucket is asked to remove 1,000 at once.
    ///
    /// # Errors
    ///
    /// Returns the object store's error; the objects removed before it stay
    /// removed.
    pub(crate) async fn delete_tenant(
        &self,
        tenant: TenantId,
    ) -> Result<usize, object_store::Error> {
        self.check_mounted().await?;
        let prefix = tenant_path(tenant);
        let objects = self
            .store
            .list(Some(&prefix))
            .map_ok(|object| object.location)
            .boxed();
        let deleted = each_within(ANSWER_TIMEOUT, self.store.delete_stream(objects));
        let mut deleted = pin!(deleted);
        let mut objects = 0;
        while let Some(object) = deleted.next().await {
            match object {
                Ok(_) => objects += 1,
                // Its writer or another deletion removed it meanwhile.
                Err(object_store::Error::NotFound { .. }) => {}
                Err(error) => return Err(error),
            }
        }
        if let Some(directory) = &self.directory {
            let tenant = directory.path.join(prefix.as_ref());
            tokio::task::spawn_blocking(move || match fs::remove_dir_all(&tenant) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => {
                    Err(object_store::Error::Generic {
                        store: "LocalFileSystem",
                        source: Box::new(error),
                    })
                }
                _ => Ok(()),
            })
            .await
            .map_err(|error| object_store::Error::JoinError { source: error })??;
        }
        Ok(objects)
    }

    /// Removes the parts of the uploads of `tenant` to a filesystem object
    /// store that were last written before `before` and never completed, as
    /// when the instance writing one stopped, and returns how many it
    /// removed. `LocalFileSystem` writes an upload to a file named for its
    /// object followed by `#` and a number, which it renames once complete
    /// and which listing leaves out (`object_store` 0.14, `LocalFileSystem`).
    /// A bucket keeps such parts for a multipart upload, which its lifecycle
    /// rule aborts (`docs/installing.md`, "Object store"), so this removes
    /// none from a bucket.
    ///
    /// # Errors
    ///
    /// Returns the filesystem's error.
    pub(crate) async fn remove_unfinished(
        &self,
        tenant: TenantId,
        before: SystemTime,
    ) -> Result<usize, io::Error> {
        let Some(directory) = &self.directory else {
            return Ok(0);
        };
        let tenant = directory.path.join(tenant_path(tenant).as_ref());
        tokio::task::spawn_blocking(move || remove_unfinished_under(&tenant, before))
            .await
            .map_err(io::Error::other)?
    }

    /// Begins a multipart upload of the object at `path`, each part of which
    /// is stored within `limit`.
    async fn begin(&self, path: &Path, limit: Duration) -> Result<Upload, object_store::Error> {
        self.check_mounted().await?;
        let upload = within(ANSWER_TIMEOUT, self.store.put_multipart(path)).await?;
        Ok(Upload {
            path: path.clone(),
            writer: WriteMultipart::new_with_chunk_size(upload, UPLOAD_PART_BYTES),
            limit,
        })
    }
}

#[cfg(test)]
impl Storage {
    /// An object store in the memory of the process.
    pub(crate) fn in_memory() -> Self {
        Self {
            store: Arc::new(object_store::memory::InMemory::new()),
            directory: None,
        }
    }
}

impl fmt::Debug for Storage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Storage({})", self.store)
    }
}

/// An upload being written, part by part.
pub(crate) struct Upload {
    path: Path,
    writer: WriteMultipart,
    /// The longest a part takes to be stored.
    limit: Duration,
}

impl Upload {
    /// Adds a copy of `bytes` to the upload, waiting, once they fill a part,
    /// until it is stored. They are copied since a slice of what a connection
    /// read, however short, keeps all of the buffer that it was read into.
    ///
    /// # Errors
    ///
    /// Returns the object store's error of the part.
    pub(crate) async fn write(&mut self, bytes: &[u8]) -> Result<(), object_store::Error> {
        self.writer.write(bytes);
        within(self.limit, self.writer.wait_for_capacity(0)).await
    }

    /// Completes the upload, whose object then holds every byte written.
    ///
    /// # Errors
    ///
    /// Returns the object store's error.
    pub(crate) async fn finish(self) -> Result<(), object_store::Error> {
        within(self.limit, self.writer.finish()).await.map(|_| ())
    }

    /// Abandons the upload, removing the parts sent.
    ///
    /// # Errors
    ///
    /// Returns the object store's error.
    pub(crate) async fn abort(self) -> Result<(), object_store::Error> {
        within(ANSWER_TIMEOUT, self.writer.abort()).await
    }
}

impl fmt::Debug for Upload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Upload({})", self.path)
    }
}

/// The key of an upload staged under a key of its own.
#[derive(Debug)]
pub(crate) struct Staged(Path);

/// An asset's bytes in the object store.
#[derive(Debug)]
pub(crate) struct StoredAsset {
    /// The number of bytes.
    pub(crate) size: u64,
    /// The bytes, read as the body is sent.
    pub(crate) body: Body,
}

/// The bytes of a file held in memory, served as an asset is.
impl From<Bytes> for StoredAsset {
    fn from(bytes: Bytes) -> Self {
        Self {
            // A length beyond `u64` cannot be held in memory.
            size: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
            body: Body::from(bytes),
        }
    }
}

/// Why the configured object store cannot be opened.
#[derive(Debug, Error)]
#[error("cannot open the object store at {location}")]
pub struct StorageOpenError {
    /// Where the object store is.
    pub location: String,
    /// What keeps it closed.
    #[source]
    pub fault: StorageFault,
}

/// What keeps an object store closed.
#[derive(Debug, Error)]
pub enum StorageFault {
    /// The object store's error.
    #[error(transparent)]
    Store(#[from] object_store::Error),
    /// It lacks the object named after the installation, whose key this is.
    #[error(
        "it lacks {}, by which this installation knows its object store; \
         mount that store there, or give its address in {}",
        .0, OBJECT_STORE_URL
    )]
    Another(Path),
    /// The database that records the installation's identifier failed.
    #[error("the database failed")]
    Database(#[from] sqlx::Error),
}

/// Reads the installation's identifier.
const INSTALLATION: &str = "SELECT id FROM installation";

/// The key of the object named after the installation, once `store` is found to
/// hold it.
async fn check_installation(store: &dyn Store, database: &PgPool) -> Result<Path, StorageFault> {
    let recorded = sqlx::query_scalar(INSTALLATION)
        .fetch_optional(&mut *Connection::take(database).await?)
        .await?;
    let id = match recorded {
        Some(id) => id,
        None => name_installation(store, database).await?,
    };
    let path = installation_path(id);
    match within(ANSWER_TIMEOUT, store.head(&path)).await {
        Ok(_) => Ok(path),
        Err(object_store::Error::NotFound { .. }) => Err(StorageFault::Another(path)),
        Err(error) => Err(error.into()),
    }
}

/// Gives a new installation its identifier: stores the object named after one,
/// which is written before the row that names it, as every object is, and
/// records it in the database. Where another instance was first, its identifier
/// is the installation's.
async fn name_installation(store: &dyn Store, database: &PgPool) -> Result<Uuid, StorageFault> {
    let own = Uuid::now_v7();
    let path = installation_path(own);
    within(ANSWER_TIMEOUT, store.put(&path, PutPayload::new())).await?;
    let mut connection = Connection::take(database).await?;
    sqlx::query("INSERT INTO installation (id) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(own)
        .execute(&mut *connection)
        .await?;
    let first = sqlx::query_scalar(INSTALLATION)
        .fetch_one(&mut *connection)
        .await?;
    drop(connection);
    if first != own {
        within(ANSWER_TIMEOUT, store.delete(&path)).await?;
    }
    Ok(first)
}

/// What `asked` of the object store comes to within `limit`, or the error
/// that it has not.
async fn within<T>(
    limit: Duration,
    asked: impl Future<Output = Result<T, object_store::Error>>,
) -> Result<T, object_store::Error> {
    tokio::time::timeout(limit, asked)
        .await
        .unwrap_or_else(|silent| {
            Err(object_store::Error::Generic {
                store: "object store",
                source: silent.into(),
            })
        })
}

/// The items of `asked` of the object store, with the error of [`within`]
/// where the next has not come within `limit`.
fn each_within<T>(
    limit: Duration,
    asked: BoxStream<'static, Result<T, object_store::Error>>,
) -> impl Stream<Item = Result<T, object_store::Error>> {
    stream::unfold(asked, move |mut asked| async move {
        let next = async { asked.next().await.transpose() };
        let next = within(limit, next).await.transpose()?;
        Some((next, asked))
    })
}

/// The client of `bucket`.
fn s3(bucket: &S3Bucket) -> Result<AmazonS3, object_store::Error> {
    let builder = AmazonS3Builder::new()
        .with_bucket_name(&bucket.bucket)
        .with_endpoint(&bucket.endpoint)
        .with_access_key_id(&bucket.access_key_id)
        .with_secret_access_key(&bucket.secret_access_key)
        .with_retry(REPEATS)
        .with_client_options(
            ClientOptions::new()
                .with_allow_http(bucket.endpoint.starts_with("http://"))
                .with_connect_timeout(ANSWER_TIMEOUT)
                .with_timeout(TOTAL_TIMEOUT),
        );
    match &bucket.region {
        Some(region) => builder.with_region(region),
        None => builder,
    }
    .build()
}

/// The first part of the key of the object named after an installation.
const INSTALLATIONS: &str = "installations";

/// The path of the object named after the installation `id`.
fn installation_path(id: Uuid) -> Path {
    Path::from(INSTALLATIONS).join(id.to_string())
}

/// The first part of the key of every object of a tenant.
const TENANTS: &str = "tenants";

/// The path under which every object of `tenant` is.
fn tenant_path(tenant: TenantId) -> Path {
    Path::from(TENANTS).join(tenant.to_string())
}

/// The path of `object`, an asset's bytes, of `tenant`.
fn object_path(tenant: TenantId, object: &AssetObject) -> Path {
    tenant_path(tenant)
        .join("objects")
        .join(base16ct::lower::encode_string(&object.digest))
        .join(object.object.to_string())
}

/// Removes the files under `directory` named as an upload never completed,
/// each with a `#` and a number after its object's name, that were last
/// modified before `before`, and returns how many it removed. A directory
/// that does not exist holds none.
fn remove_unfinished_under(directory: &std::path::Path, before: SystemTime) -> io::Result<usize> {
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(0),
        Err(error) => return Err(error),
    };
    let mut removed = 0;
    for entry in entries {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() {
            removed += remove_unfinished_under(&entry.path(), before)?;
            continue;
        }
        let name = entry.file_name();
        let unfinished = name
            .to_str()
            .and_then(|name| name.rsplit_once('#'))
            .is_some_and(|(_, number)| {
                !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
            });
        if kind.is_file() && unfinished && entry.metadata()?.modified()? < before {
            match fs::remove_file(entry.path()) {
                Ok(()) => removed += 1,
                // Completed or removed by its writer meanwhile.
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }
    }
    Ok(removed)
}

/// The path of the object of the candidate file `file` of `attempt` of
/// `tenant`.
fn file_path(tenant: TenantId, attempt: AttemptId, file: FileId) -> Path {
    files_path(tenant, attempt).join(file.to_string())
}

/// The path under which the objects of the candidate files of `attempt` of
/// `tenant` are.
fn files_path(tenant: TenantId, attempt: AttemptId) -> Path {
    tenant_path(tenant)
        .join("attempts")
        .join(attempt.to_string())
        .join("files")
}

/// What `meta`, an object listed under `prefix`, holds, if the kernel writes
/// objects of its key and it was last written before `before`, in
/// microseconds since the Unix epoch.
fn written(prefix: &Path, before: i128, meta: ObjectMeta) -> Option<Written> {
    if i128::from(meta.last_modified.timestamp_micros()) >= before {
        return None;
    }
    let parts: Vec<String> = meta
        .location
        .prefix_match(prefix)
        .map_or_else(Vec::new, |parts| {
            parts.map(|part| part.as_ref().to_owned()).collect()
        });
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    let kind = match parts.as_slice() {
        ["objects", digest, object] => base16ct::lower::decode_vec(digest)
            .ok()
            .zip(object.parse().ok())
            .map(|(digest, object)| WrittenKind::Asset(AssetObject { digest, object })),
        ["uploads", _] => Some(WrittenKind::Upload),
        ["attempts", _, "files", file] => file.parse().ok().map(WrittenKind::File),
        _ => None,
    }?;
    Some(Written {
        path: meta.location,
        kind,
    })
}

/// The store in `directory`. An object is on the disk before a row names it,
/// as the row is before the request is answered, so that a loss of power takes
/// neither; and a directory goes with its last object.
fn on_disk(directory: &std::path::Path) -> Result<LocalFileSystem, object_store::Error> {
    Ok(LocalFileSystem::new_with_prefix(directory)?
        .with_fsync(true)
        .with_automatic_cleanup(true))
}

#[cfg(test)]
mod tests {
    use std::net::SocketAddr;

    use axum::http::StatusCode;
    use axum::http::header::RETRY_AFTER;
    use axum::response::IntoResponse;
    use object_store::memory::InMemory;
    use object_store::throttle::{ThrottleConfig, ThrottledStore};
    use tokio::net::TcpListener;
    use tokio::time::Instant;

    use super::*;
    use crate::api::problem::ApiError;

    /// A commit that comes too late names nothing, whatever it would have
    /// answered.
    #[tokio::test(start_paused = true)]
    async fn a_transaction_that_has_not_committed_by_the_deadline_is_late() {
        let writing = Duration::from_mins(10);
        for (seconds, in_time) in [(15 * 60 - 1, true), (15 * 60 + 1, false)] {
            let naming = Naming::begin(writing);
            let named = naming.within(async {
                tokio::time::sleep(Duration::from_secs(seconds)).await;
                Ok::<_, NamingLate>(())
            });
            assert_eq!(named.await.is_ok(), in_time, "{seconds} s");
        }
    }

    /// What reaches the disk shows only once the power fails, so the test asks
    /// the store for its setting.
    #[test]
    fn a_store_in_a_directory_brings_each_object_to_the_disk() {
        let store = on_disk(&std::env::temp_dir()).expect("a store");
        assert!(format!("{store:?}").contains("fsync: true"), "{store:?}");
    }

    /// The bucket `assets` of the service at `address`.
    fn bucket(address: SocketAddr) -> S3Bucket {
        S3Bucket {
            endpoint: format!("http://{address}"),
            bucket: "assets".to_owned(),
            region: None,
            access_key_id: "id".to_owned(),
            secret_access_key: "key".to_owned(),
        }
    }

    /// kernel/operations#Object store unreachable
    #[tokio::test(start_paused = true)]
    async fn a_store_where_nothing_answers_is_not_opened_and_is_named() {
        let closed = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let address = closed.local_addr().expect("an address");
        drop(closed);
        // No database is asked before the store has answered.
        let main = PgPool::connect_lazy("postgres://unasked").expect("a pool");
        let refused = Storage::open(&ObjectStore::S3(bucket(address)), &main).await;
        assert_eq!(
            refused.expect_err("no store").to_string(),
            format!("cannot open the object store at http://{address}/assets")
        );
    }

    /// kernel/operations#Image while the object store is silent
    #[tokio::test(start_paused = true)]
    async fn a_read_of_a_silent_store_is_refused_after_10_seconds() {
        // The system takes the connections, which nothing accepts.
        let silent = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let storage = Storage {
            store: Arc::new(
                s3(&bucket(silent.local_addr().expect("an address"))).expect("a client"),
            ),
            directory: None,
        };
        let asked = Instant::now();
        let error = storage
            .load(TenantId::generate(), &AssetObject::new(Vec::new()))
            .await
            .expect_err("no asset");
        assert_eq!(asked.elapsed(), Duration::from_secs(10));
        let refused = ApiError::from(error).into_response();
        assert_eq!(refused.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(refused.headers()[RETRY_AFTER], "1");
    }

    /// How long `asked` of the object store takes to fail.
    async fn failed_after<T>(
        asked: impl Future<Output = Result<T, object_store::Error>>,
    ) -> Duration {
        let began = Instant::now();
        assert!(asked.await.is_err(), "the store is silent");
        began.elapsed()
    }

    /// kernel/operations#Import while the object store is silent
    #[tokio::test(start_paused = true)]
    async fn a_store_that_falls_silent_is_given_up_after_two_minutes() {
        let (tenant, object) = (TenantId::generate(), AssetObject::new(vec![1]));
        let bytes = Bytes::from_static(b"<svg/>");
        let held = InMemory::new();
        held.put(&object_path(tenant, &object), bytes.clone().into())
            .await
            .expect("an object");
        let hour = Duration::from_mins(60);
        let silence = ThrottleConfig {
            wait_put_per_call: hour,
            wait_delete_per_call: hour,
            wait_get_per_byte: hour,
            ..ThrottleConfig::default()
        };
        let storage = Storage {
            store: Arc::new(ThrottledStore::new(held, silence)),
            directory: None,
        };
        let begin = async || {
            let begun = storage.begin_asset(tenant, &object).await;
            begun.expect("an upload")
        };
        let limit = Duration::from_mins(2);

        let stored = storage.insert(tenant, &object, bytes.clone());
        assert_eq!(failed_after(stored).await, limit);
        let part = vec![0; UPLOAD_PART_BYTES];
        let mut upload = begin().await;
        assert_eq!(failed_after(upload.write(&part)).await, limit);
        let mut upload = begin().await;
        upload.write(&bytes).await.expect("less than a part waits");
        assert_eq!(failed_after(upload.finish()).await, limit);
        let staged = Staged(object_path(tenant, &object));
        let kept = storage.keep(tenant, &staged, &object);
        assert_eq!(failed_after(kept).await, limit);
        let read = storage.load_asset_bytes(tenant, &object);
        assert_eq!(failed_after(read).await, limit);
        let removed = storage.discard(&staged);
        assert_eq!(failed_after(removed).await, ANSWER_TIMEOUT);
    }

    /// kernel/operations#Collection while the object store is silent
    #[tokio::test(start_paused = true)]
    async fn a_listing_or_a_removal_that_a_silent_store_leaves_is_given_up_after_10_seconds() {
        let tenant = TenantId::generate();
        let hour = Duration::from_mins(60);
        let to_list = ThrottleConfig {
            wait_list_per_call: hour,
            ..ThrottleConfig::default()
        };
        let to_remove = ThrottleConfig {
            wait_delete_per_call: hour,
            ..ThrottleConfig::default()
        };
        let silent = async |silence| {
            let held = InMemory::new();
            let object = object_path(tenant, &AssetObject::new(vec![1]));
            let stored = held.put(&object, Bytes::from_static(b"<svg/>").into());
            stored.await.expect("an object");
            Storage {
                store: Arc::new(ThrottledStore::new(held, silence)),
                directory: None,
            }
        };
        #[expect(clippy::disallowed_methods, reason = "the store wrote by this clock")]
        let later = OffsetDateTime::now_utc() + hour;
        let first = async |storage: &Storage| {
            let mut written = pin!(storage.written_before(tenant, later));
            written.next().await.expect("an object is there")
        };
        let limit = Duration::from_secs(10);

        assert_eq!(failed_after(first(&silent(to_list).await)).await, limit);
        for silence in [to_list, to_remove] {
            let storage = silent(silence).await;
            assert_eq!(failed_after(storage.delete_tenant(tenant)).await, limit);
        }
        let storage = silent(to_remove).await;
        let written = first(&storage).await.expect("the store lists it");
        assert_eq!(failed_after(storage.remove(&written)).await, limit);
    }
}
