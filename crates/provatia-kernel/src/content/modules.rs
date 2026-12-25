//! The modules of the portable custom interactions of item versions: the
//! assets each module an item version names is loaded from, named from the top
//! of the version's root as interpretation INT-026 of the conformance suite
//! reads a package, resolved when the version is stored and kept with it. A
//! package import takes the locations the package's reading resolved; an item
//! created through the API has its module resolution files read from the
//! assets of its root before the transaction that stores it, since no
//! transaction is held across a request to the object store.

use std::collections::{BTreeMap, BTreeSet};

use provatia_qti::{AssessmentItem, Identifier};
use provatia_qti_package::{ModuleLocations, ModuleResolution, PackagePath, package_path};
use uuid::Uuid;

use super::{Location, packages, parts, roots};
use crate::api::blocking;
use crate::api::problem::{ApiError, Code, Invalid};
use crate::database::{Transaction, tenant_transaction};
use crate::id::{ItemId, RootId, TenantId};
use crate::storage::{AssetObject, Storage};
use crate::tenancy::authentication::Credential;

/// The size of a module resolution file an item created through the API
/// names: 1 MiB, far above the few lines of JSON that locate an
/// interaction's modules, so that the files of one item are held in memory
/// together.
const MAX_RESOLUTION_FILE_BYTES: i64 = 1 << 20;

/// The assets of an item version's root a module is loaded from first and
/// when that fails; one of them at least is given.
#[derive(Debug)]
pub(crate) struct StoredLocations {
    /// The asset loaded first.
    pub(crate) primary: Option<StoredLocation>,
    /// The asset loaded when the primary fails.
    pub(crate) fallback: Option<StoredLocation>,
}

/// An asset of an item version's root that a module is loaded from.
#[derive(Debug)]
pub(crate) struct StoredLocation {
    /// The asset's path within the root.
    pub(crate) path: String,
    /// The seconds a delivery engine waits for the asset, 0 for no limit.
    pub(crate) wait_seconds: u32,
}

/// The locations of each module that the portable custom interactions of
/// `item`, submitted at `location`, name, among the assets of its root.
///
/// # Errors
///
/// Refuses a root the tenant does not have, a module resolution file that
/// is none or is larger than [`MAX_RESOLUTION_FILE_BYTES`], and an item
/// naming a module that no asset of the root resolves (`invalid_content`).
pub(super) async fn read_submitted(
    credential: &Credential,
    storage: &Storage,
    location: &Location,
    item: &AssessmentItem,
) -> Result<BTreeMap<Identifier, ModuleLocations>, ApiError> {
    let wanted = ModuleResolution::resolution_files(item);
    if wanted.is_empty() {
        return Ok(BTreeMap::new());
    }
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    roots::require_root(&mut transaction, location.root).await?;
    let objects = list_objects(&mut transaction, location, &wanted).await?;
    transaction.commit().await?;
    let oversized = objects
        .iter()
        .filter(|(_, (_, size))| *size > MAX_RESOLUTION_FILE_BYTES)
        .map(|(path, _)| {
            Invalid::file(
                path.as_str(),
                None,
                "a module resolution file is larger than 1 MiB",
            )
        })
        .collect::<Vec<_>>();
    if !oversized.is_empty() {
        return Err(ApiError::new(
            Code::InvalidContent,
            "the item names module resolution files larger than 1 MiB; errors lists them",
        )
        .with_errors(oversized));
    }
    let mut resolution_files = BTreeMap::new();
    for (path, (object, _)) in objects {
        let bytes = storage.load_asset_bytes(credential.tenant, &object).await?;
        resolution_files.insert(path, bytes.into());
    }
    let read = item.clone();
    let resolution =
        blocking::run(move || Ok(ModuleResolution::read(&read, &resolution_files))).await?;
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    let held: BTreeSet<PackagePath> = list_objects(&mut transaction, location, &resolution.files())
        .await?
        .into_keys()
        .collect();
    transaction.commit().await?;
    let path = package_path(&location.path).ok_or_else(|| {
        ApiError::internal("a submitted document's path is not a package path", [])
    })?;
    resolution
        .resolve(&path, |file| held.contains(file))
        .map_err(|error| {
            packages::file_problems(
                "the item's portable custom interactions name modules that do not resolve within its root; errors lists each problem by file",
                error,
            )
        })
}

/// Stores each of `modules`: an item version, named by the item and its
/// number, with a module it names and the module's locations.
pub(super) async fn insert(
    transaction: &mut Transaction,
    tenant: TenantId,
    modules: impl IntoIterator<Item = ((Uuid, i32), (&Identifier, &ModuleLocations))>,
) -> Result<(), sqlx::Error> {
    let mut items = Vec::new();
    let mut versions = Vec::new();
    let mut names = Vec::new();
    let mut primaries = Vec::new();
    let mut primary_waits = Vec::new();
    let mut fallbacks = Vec::new();
    let mut fallback_waits = Vec::new();
    for ((item, version), (module, locations)) in modules {
        items.push(item);
        versions.push(version);
        names.push(module.as_str());
        let (primary, fallback) = (locations.primary.as_ref(), locations.fallback.as_ref());
        primaries.push(primary.map(|location| location.file.as_str()));
        primary_waits.push(primary.map(|location| i64::from(location.wait_seconds)));
        fallbacks.push(fallback.map(|location| location.file.as_str()));
        fallback_waits.push(fallback.map(|location| i64::from(location.wait_seconds)));
    }
    if names.is_empty() {
        return Ok(());
    }
    sqlx::query(
        "INSERT INTO item_modules (tenant_id, item_id, item_version, module,
             primary_path, primary_wait_seconds, fallback_path, fallback_wait_seconds)
         SELECT $1, named.*
         FROM unnest($2::uuid[], $3::integer[], $4::text[], $5::text[], $6::bigint[], $7::text[], $8::bigint[]) AS named",
    )
    .bind(tenant.uuid())
    .bind(&items)
    .bind(&versions)
    .bind(&names)
    .bind(&primaries)
    .bind(&primary_waits)
    .bind(&fallbacks)
    .bind(&fallback_waits)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

/// The module locations of the item versions `items` and `versions` name
/// together, by item version and module, each as the paths within the
/// version's root of the assets the module is loaded from first and when
/// that fails, with their waits; a version without modules is left out.
pub(super) async fn list(
    transaction: &mut Transaction,
    items: &[Uuid],
    versions: &[i32],
) -> Result<BTreeMap<(ItemId, i32), BTreeMap<Identifier, StoredLocations>>, ApiError> {
    type Row = (
        Uuid,
        i32,
        String,
        Option<String>,
        Option<i64>,
        Option<String>,
        Option<i64>,
    );
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT item_id, item_version, module, primary_path, primary_wait_seconds, fallback_path,
                fallback_wait_seconds
         FROM item_modules
         JOIN unnest($1::uuid[], $2::integer[]) AS listed (item_id, item_version)
              USING (item_id, item_version)",
    )
    .bind(items)
    .bind(versions)
    .fetch_all(&mut **transaction)
    .await?;
    let mut listed: BTreeMap<_, BTreeMap<_, _>> = BTreeMap::new();
    for (item, version, module, primary, primary_wait, fallback, fallback_wait) in rows {
        let module = module.parse().map_err(|_| {
            ApiError::unusable_stored("content", "a stored module is not a QTI identifier")
        })?;
        let locations = StoredLocations {
            primary: stored_location(primary, primary_wait)?,
            fallback: stored_location(fallback, fallback_wait)?,
        };
        listed
            .entry((ItemId::from(item), version))
            .or_default()
            .insert(module, locations);
    }
    Ok(listed)
}

/// The files the modules of `versions`, item versions each named by the
/// item and the number of its version, are loaded from and the module
/// resolution files that locate them, each by the root that stored the
/// version and the path within it, whether or not the root holds a
/// resolution file there.
pub(super) async fn list_files(
    transaction: &mut Transaction,
    versions: &[(Uuid, i32)],
) -> Result<BTreeSet<(RootId, String)>, ApiError> {
    let (items, numbers): (Vec<Uuid>, Vec<i32>) = versions.iter().copied().unzip();
    let rows: Vec<(Uuid, String, String, Vec<String>)> = sqlx::query_as(
        "SELECT v.root_id, v.path, v.document,
                array_remove(array_agg(m.primary_path) || array_agg(m.fallback_path), NULL)
         FROM unnest($1::uuid[], $2::integer[]) AS listed (item_id, item_version)
         JOIN item_modules m USING (item_id, item_version)
         JOIN content_versions v
           ON v.tenant_id = m.tenant_id AND v.content_id = m.item_id AND v.version = m.item_version
         GROUP BY v.tenant_id, v.content_id, v.version",
    )
    .bind(&items)
    .bind(&numbers)
    .fetch_all(&mut **transaction)
    .await?;
    let mut files = BTreeSet::new();
    let mut documents = Vec::new();
    for (root, path, document, modules) in rows {
        let root = RootId::from(root);
        files.extend(modules.into_iter().map(|file| (root, file)));
        documents.push((Location { root, path }, document));
    }
    let roots: Vec<RootId> = documents
        .iter()
        .map(|(location, _)| location.root)
        .collect();
    let read: Vec<AssessmentItem> = parts::read_stored(transaction, documents).await?;
    for (root, item) in roots.into_iter().zip(read) {
        let resolution_files = ModuleResolution::resolution_files(&item);
        files.extend(
            resolution_files
                .into_iter()
                .map(|file| (root, file.as_str().to_owned())),
        );
    }
    Ok(files)
}

/// Deletes the module locations of every version of the content object
/// `id`.
pub(super) async fn delete_of(transaction: &mut Transaction, id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM item_modules WHERE item_id = $1")
        .bind(id)
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

/// The location a row stores as `path` and `wait_seconds`, which are both
/// stored or both absent.
fn stored_location(
    path: Option<String>,
    wait_seconds: Option<i64>,
) -> Result<Option<StoredLocation>, ApiError> {
    match (path, wait_seconds) {
        (Some(path), Some(wait_seconds)) => {
            let wait_seconds = u32::try_from(wait_seconds).map_err(|_| {
                ApiError::unusable_stored("content", "a stored module wait is out of range")
            })?;
            Ok(Some(StoredLocation { path, wait_seconds }))
        }
        (None, None) => Ok(None),
        _ => Err(ApiError::unusable_stored(
            "content",
            "a stored module location lacks its path or its wait",
        )),
    }
}

/// Where the object store holds the asset at each of `paths` of the root of
/// `location` that holds one, and its size in bytes, by path.
async fn list_objects(
    transaction: &mut Transaction,
    location: &Location,
    paths: &BTreeSet<PackagePath>,
) -> Result<BTreeMap<PackagePath, (AssetObject, i64)>, sqlx::Error> {
    let wanted: Vec<&str> = paths.iter().map(PackagePath::as_str).collect();
    let rows: Vec<(String, Vec<u8>, Uuid, i64)> = sqlx::query_as(
        "SELECT path, digest, object_id, size FROM assets WHERE root_id = $1 AND path = ANY($2)",
    )
    .bind(location.root.uuid())
    .bind(&wanted)
    .fetch_all(&mut **transaction)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|(path, digest, object, size)| {
            Some((
                paths.get(path.as_str())?.clone(),
                (AssetObject { digest, object }, size),
            ))
        })
        .collect())
}
