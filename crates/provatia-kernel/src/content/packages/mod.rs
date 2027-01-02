//! Importing a content package: one root holding the package's tests,
//! sections, items, and stimuli, each as the package holds it, and its assets
//! at their paths in the package, with its manifest, stored in one
//! transaction. An item that a response processing template of the package
//! scores holds the template's rules in the place of its reference to it. Each
//! document becomes a new version of the content object of its kind with its
//! QTI identifier when the tenant has one, unless it is as the latest version
//! is, and a new content object otherwise. Each item version keeps the module
//! locations that reading the package resolved.

mod presented;
mod reading;
mod storing;
mod unchanged;

use std::collections::{BTreeMap, BTreeSet};
use std::io;

use axum::Json;
use axum::body::{Body, Bytes};
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use futures_util::stream::{self, StreamExt, TryStreamExt};
use provatia_api::{
    MAX_BODY_READ_TIME, MAX_PACKAGE_BYTES, held_length, read_limited, require_media_type,
};
use provatia_qti_package::PackagedFile;
use provatia_service::transactions::uninterrupted;
use serde::Serialize;
use tokio::sync::mpsc;
use utoipa::ToSchema;
use uuid::Uuid;

use self::reading::{PackagedAsset, ReadPackage, read_package};
pub(super) use self::reading::{
    file_problems, limits, refuse_unpackable, refuse_unpackable_styles,
};
use self::storing::Storing;
use super::assets::{self, Asset, MAX_ASSET_BYTES};
use super::objects::{self, ContentObject};
use super::{roots, versions};
use crate::api::blocking;
use crate::api::idempotency::{Claim, IdempotencyKey};
use crate::api::problem::{ApiCredentialProblems, ApiError};
use crate::database::{Transaction, tenant_transaction};
use crate::id::{ContentId, ContentKind, RootId, TenantId};
use crate::storage::{AssetObject, Naming, Storage, UPLOAD_PART_BYTES};
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;
use crate::turns::Turns;

/// The bytes of packages an instance holds at once: 256 MiB, what an export
/// of the largest size takes, its files and the archive it writes of up to
/// [`MAX_PACKAGE_BYTES`] each. An import takes the declared length of its
/// body before it reads it; one beyond them waits.
const MAX_HELD_PACKAGE_BYTES: usize = 2 * MAX_PACKAGE_BYTES;

/// The turns of the packages an instance imports and exports, of which it
/// holds the models and the files of one at a time, and at most
/// [`MAX_HELD_PACKAGE_BYTES`].
#[derive(Debug, Clone)]
pub(crate) struct PackageTurns(pub(super) Turns);

impl Default for PackageTurns {
    fn default() -> Self {
        Self(Turns::new(MAX_HELD_PACKAGE_BYTES))
    }
}

/// The assets an import stores in the object store at once, and an export
/// reads from it. Of each, an import holds at most a part and three chunks,
/// one being written, one that waits, and one being expanded: 64 MiB in all.
pub(super) const ASSETS_AT_ONCE: usize = 8;

/// The bytes of the manifests that an export reads at once: 8 MiB, those of
/// many imports, or one that is longer.
const MAX_MANIFESTS_BYTES: u64 = 8 * 1024 * 1024;

/// The bytes of an asset expanded at once, and of an export sent: 1 MiB.
pub(super) const CHUNK_BYTES: usize = 1 << 20;

/// What an import placed in its root, each content object as of the version
/// the import stored, or found unchanged.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct Import {
    /// The root that holds the package's content.
    root: RootId,
    /// The tests, by path, each with what its version pins.
    tests: Vec<ContentObject>,
    /// The sections, by path.
    sections: Vec<ContentObject>,
    /// The items, by path.
    items: Vec<ContentObject>,
    /// The stimuli, by path.
    stimuli: Vec<ContentObject>,
    /// The assets, by path.
    assets: Vec<Asset>,
    /// The content objects that the package holds as their latest version is,
    /// of which the import stored none.
    unchanged: Vec<ContentId>,
    /// The content objects of which the import stored a version with the
    /// document and the files of an earlier one, which a later version had
    /// replaced.
    restored: Vec<Restored>,
}

/// A content object that an import gave the document and the files of an
/// earlier version.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct Restored {
    /// The content object.
    content: ContentId,
    /// The number of the latest earlier version with them.
    #[schema(minimum = 1)]
    version: i32,
}

#[utoipa::path(
    post,
    path = "/packages",
    operation_id = "import_package",
    tag = "content",
    summary = "Import a content package",
    description = "Creates a root holding the package's tests, sections, items, and stimuli, each as the package \
                   holds it, and its assets, each in the media type its extension gives, at their paths in the \
                   package. An item that a response processing template of the package scores holds the template's \
                   rules in the place of its reference to it. A document becomes a new version of the content object of \
                   its kind with its QTI identifier, or a new content object when the tenant has none. One that is as \
                   the latest version is, with the files and the documents it refers to, becomes none, and the root \
                   holds that version at its path. An item without a topic is given the first entry of the first \
                   classification of the purpose `discipline` in the LOM metadata of its resource. Everything is \
                   stored, or nothing is.",
    params(
        ("Idempotency-Key" = Option<String>, Header, nullable = false, description = "Makes a repeated request create nothing; see the API conventions"),
    ),
    request_body(content = Vec<u8>, content_type = "application/zip", description = "A QTI 3.0 content package"),
    responses(
        (status = 201, description = "What the import created, or what the first request with the idempotency key created", body = Import),
        (status = 413, description = "The package is longer than 128 MiB: `body_too_large`; or has not arrived within 10 minutes: `body_too_slow`"),
        (status = 415, description = "The body is not `application/zip`: `unsupported_media_type`"),
        (status = 422, description = "The package is invalid: `invalid_content`"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["content:write"])),
)]
pub(crate) async fn import(
    credential: Credential,
    State(PackageTurns(packages)): State<PackageTurns>,
    State(storage): State<Storage>,
    idempotency_key: IdempotencyKey,
    headers: HeaderMap,
    body: Body,
) -> Result<(StatusCode, Json<Import>), ApiError> {
    credential.require(Scope::ContentWrite)?;
    require_media_type(
        &headers,
        "application/zip",
        "a content package is sent as application/zip",
    )?;
    // The body is received before the import takes its turn, so that a slow
    // client holds up no other, within the bytes the instance holds of
    // packages.
    let received = packages
        .room_for(held_length(&body, MAX_PACKAGE_BYTES))
        .await?;
    let body = read_limited(body, MAX_PACKAGE_BYTES, MAX_BODY_READ_TIME).await?;
    let turn = packages.take().await?;
    // Reading the package goes on when the client leaves, so the turn does
    // too; and a client that asks again with the same idempotency key, its
    // own timeout being shorter than the import, finds the import made.
    let import = uninterrupted(async move {
        let _held = (received, turn);
        store(&credential, &storage, &idempotency_key, body).await
    })
    .await?;
    Ok((StatusCode::CREATED, Json(import)))
}

/// Imports the package `body` holds for the client of `credential`, its
/// assets stored in `storage`, unless the request repeats one with its
/// idempotency key.
async fn store(
    credential: &Credential,
    storage: &Storage,
    idempotency_key: &IdempotencyKey,
    body: Bytes,
) -> Result<Import, ApiError> {
    let read = blocking::run(move || read_package(&body)).await?;
    // No transaction may span the requests that store the assets, so they
    // are stored first, unless the request repeats one that stored them or
    // an asset of the tenant holds the same bytes. An import whose commit
    // fails leaves objects that no row names, which the collection removes.
    let digests: Vec<&[u8]> = read
        .assets
        .iter()
        .map(|asset| asset.digest.as_slice())
        .collect();
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    let earlier = idempotency_key
        .earlier(&mut transaction, &read.fingerprint)
        .await?;
    let held = assets::load_objects_by_digest(&mut transaction, &digests).await?;
    transaction.commit().await?;
    let naming = Naming::begin(MAX_BODY_READ_TIME);
    let mut written = Vec::new();
    if earlier.is_none() {
        let held: BTreeSet<&[u8]> = held.iter().map(|object| object.digest.as_slice()).collect();
        let missing: BTreeMap<&[u8], &PackagedAsset> = read
            .assets
            .iter()
            .map(|asset| (asset.digest.as_slice(), asset))
            .filter(|(digest, _)| !held.contains(digest))
            .collect();
        let missing: Vec<&PackagedAsset> = missing.into_values().collect();
        written = store_assets(storage, credential.tenant, &missing).await?;
    }
    naming
        .within(name(credential, idempotency_key, &read, written, &digests))
        .await
}

/// Stores the bytes of each of `assets` in `storage` as an object of its
/// own, [`ASSETS_AT_ONCE`] at once, and returns the objects.
async fn store_assets(
    storage: &Storage,
    tenant: TenantId,
    assets: &[&PackagedAsset],
) -> Result<Vec<AssetObject>, ApiError> {
    let files: Vec<(AssetObject, PackagedFile)> = assets
        .iter()
        .map(|asset| (AssetObject::new(asset.digest.clone()), asset.file.clone()))
        .collect();
    stream::iter(files)
        .map(|(object, file)| store_asset(storage, tenant, object, file))
        .buffer_unordered(ASSETS_AT_ONCE)
        .try_collect()
        .await
}

/// Stores the bytes of `file`, expanded off the asynchronous runtime's
/// workers, as `object`, which is returned: one of more than a part is sent
/// part by part as it is expanded.
async fn store_asset(
    storage: &Storage,
    tenant: TenantId,
    object: AssetObject,
    file: PackagedFile,
) -> Result<AssetObject, ApiError> {
    if usize::try_from(file.size()).is_ok_and(|size| size <= UPLOAD_PART_BYTES) {
        let bytes = blocking::run(move || Ok(file.bytes())).await?;
        storage.insert(tenant, &object, bytes).await?;
        return Ok(object);
    }
    let upload = storage.begin_asset(tenant, &object).await?;
    let (sender, receiver) = mpsc::channel(1);
    let expanding = blocking::run(move || {
        let read = file.read_chunks(CHUNK_BYTES, |chunk| {
            sender
                .blocking_send(Ok(chunk))
                .map_err(|_| io::ErrorKind::BrokenPipe.into())
        });
        if let Err(error) = read {
            // Nothing receives it once the upload has failed, whose error is
            // returned.
            let _ = sender.blocking_send(Err(error));
        }
        Ok(())
    });
    let mut body = received_body(receiver);
    let (written, expanded) = tokio::join!(
        async {
            let bounds = (MAX_ASSET_BYTES, MAX_BODY_READ_TIME);
            let written = assets::write(upload, &mut body, bounds, |_| ()).await;
            // The expansion ends once nothing receives it.
            drop(body);
            written
        },
        expanding
    );
    expanded?;
    written?;
    Ok(object)
}

/// The body whose chunks `receiver` receives.
pub(super) fn received_body(receiver: mpsc::Receiver<io::Result<Bytes>>) -> Body {
    Body::from_stream(stream::unfold(receiver, async |mut receiver| {
        Some((receiver.recv().await?, receiver))
    }))
}

/// `rows` in their order, in slices that each hold at most `max_bytes`, as
/// `bytes` counts those of a row, or one row of more.
pub(super) fn batches<T>(rows: &[T], max_bytes: u64, bytes: impl Fn(&T) -> u64) -> Vec<&[T]> {
    let mut batches = Vec::new();
    let mut rest = rows;
    while !rest.is_empty() {
        let mut held: u64 = 0;
        let fitting = rest
            .iter()
            .take_while(|row| {
                held = held.saturating_add(bytes(row));
                held <= max_bytes
            })
            .count();
        let (batch, others) = rest.split_at(fitting.max(1));
        batches.push(batch);
        rest = others;
    }
    batches
}

/// Stores the package `read` in a new root, its assets, of `digests`, with
/// the objects committed assets hold, or else those `written`, and returns
/// what the import placed; a repeat of the request with its idempotency key
/// returns what the first one placed.
async fn name(
    credential: &Credential,
    idempotency_key: &IdempotencyKey,
    read: &ReadPackage,
    written: Vec<AssetObject>,
    digests: &[&[u8]],
) -> Result<Import, ApiError> {
    let root = RootId::generate();
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    let root = match idempotency_key
        .claim(
            &mut transaction,
            credential.tenant,
            &read.fingerprint,
            root.uuid(),
        )
        .await?
    {
        Claim::New => {
            roots::hold_roots(&mut transaction, credential.tenant).await?;
            // The object of an asset committed since is named, and the one
            // written is left to the collection.
            let held = assets::load_objects_by_digest(&mut transaction, digests).await?;
            let objects: BTreeMap<Vec<u8>, AssetObject> = written
                .into_iter()
                .chain(held)
                .map(|object| (object.digest.clone(), object))
                .collect();
            if digests.iter().any(|digest| !objects.contains_key(*digest)) {
                return Err(assets::bytes_deleted());
            }
            let storing = Storing {
                tenant: credential.tenant,
                root,
            };
            storing.store(&mut transaction, read, &objects).await?;
            root
        }
        Claim::Repeat(earlier) => RootId::from(earlier),
    };
    let mut import = Import {
        root,
        tests: Vec::new(),
        sections: Vec::new(),
        items: Vec::new(),
        stimuli: Vec::new(),
        assets: assets::list_by_root(&mut transaction, root).await?,
        unchanged: roots::list_unchanged(&mut transaction, root).await?,
        restored: versions::list_restored(&mut transaction, root)
            .await?
            .into_iter()
            .map(|(content, version)| Restored { content, version })
            .collect(),
    };
    for object in objects::list_imported(&mut transaction, root).await? {
        let of_kind = match object.id.kind {
            ContentKind::Test => &mut import.tests,
            ContentKind::Section => &mut import.sections,
            ContentKind::Item => &mut import.items,
            ContentKind::Stimulus => &mut import.stimuli,
        };
        of_kind.push(object);
    }
    transaction.commit().await?;
    Ok(import)
}

/// Those of `roots` that an import created, in batches that
/// [`list_manifests`] is to be asked for, one after the other: together they
/// would take as much memory as that many imports.
pub(super) async fn manifest_batches(
    transaction: &mut Transaction,
    roots: &[RootId],
) -> Result<Vec<Vec<RootId>>, sqlx::Error> {
    let roots: Vec<Uuid> = roots.iter().map(|root| root.uuid()).collect();
    let imports: Vec<(Uuid, i64)> = sqlx::query_as(
        "SELECT root_id, octet_length(manifest)::bigint FROM package_imports
         WHERE root_id = ANY($1)",
    )
    .bind(&roots)
    .fetch_all(&mut **transaction)
    .await?;
    let bytes = |(_, bytes): &(Uuid, i64)| u64::try_from(*bytes).unwrap_or(u64::MAX);
    let batches = batches(&imports, MAX_MANIFESTS_BYTES, bytes).into_iter();
    Ok(batches
        .map(|batch| batch.iter().map(|(root, _)| RootId::from(*root)).collect())
        .collect())
}

/// The manifest of the package each of `roots` that an import created was
/// imported from, as the package held it, with its root.
pub(super) async fn list_manifests(
    transaction: &mut Transaction,
    roots: &[RootId],
) -> Result<Vec<(RootId, String)>, sqlx::Error> {
    let roots: Vec<Uuid> = roots.iter().map(|root| root.uuid()).collect();
    let imports: Vec<(Uuid, String)> =
        sqlx::query_as("SELECT root_id, manifest FROM package_imports WHERE root_id = ANY($1)")
            .bind(&roots)
            .fetch_all(&mut **transaction)
            .await?;
    Ok(imports
        .into_iter()
        .map(|(root, manifest)| (RootId::from(root), manifest))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_stored_in_their_order_by_statements_of_bounded_bytes() {
        let sizes: [u64; 6] = [3, 4, 1, 9, 2, 2];
        let batches = batches(&sizes, 7, |size| *size);
        assert_eq!(
            batches,
            [&[3, 4][..], &[1], &[9], &[2, 2]],
            "a row beyond the bound has a statement of its own"
        );
        assert_eq!(
            super::batches(&[], 7, |size: &u64| *size),
            [] as [&[u64]; 0]
        );
    }
}
