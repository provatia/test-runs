//! Exporting content as a content package: a test version with what it
//! pins, or a set of item versions with the stimuli they refer to, each
//! document as stored at its path, with the parts and assets of its root,
//! those of what is placed in the test's root under the directory it is
//! placed in. A file of a root an import created is declared by the resource
//! that declared it in the package, with that resource's metadata, unless it
//! is a document's version the import did not store. The metadata of an item
//! is completed with what its document states. When every document is a
//! version one import stored, the package's identifier and metadata name the
//! export.

use std::collections::{BTreeMap, BTreeSet};

use axum::body::{Body, Bytes};
use axum::extract::State;
use axum::http::header;
use axum::response::{IntoResponse, Response};
use futures_util::stream::{self, StreamExt};
use provatia_api::{MAX_BODY_READ_TIME, member};
use provatia_qti::Identifier;
use provatia_qti_package::{
    Limits, Manifest, PackageBuilder, PackageError, PackageFailure, PackagePath, Resource,
    ResourceType, name_moved_documents, package_path,
};
use provatia_service::log;
use provatia_service::transactions::uninterrupted;
use tokio::sync::{OwnedSemaphorePermit, mpsc};
use utoipa::ToSchema;
use uuid::Uuid;

use super::assets::{self, RootAsset};
use super::packages::PackageTurns;
use super::parts::{self, RootPart};
use super::versions::{self, ExportedVersion, VersionSize};
use super::{Location, modules, packages, pins, references, roots, topics};
use crate::api::blocking;
use crate::api::body::Members;
use crate::api::problem::{ApiCredentialProblems, ApiError, Invalid};
use crate::database::{Transaction, tenant_transaction};
use crate::id::{ContentKind, ItemId, RootId, TenantId, TestId};
use crate::storage::{AssetObject, Storage};
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;

/// The maximum number of item versions one export names, so that the work
/// an export does stays bounded.
const MAX_EXPORTED_ITEMS: usize = 1_000;

/// Versions to export, each a content object and the number of its version,
/// with the paths the exported test's root holds it at.
type ExportedPaths = Vec<((Uuid, i32), Vec<String>)>;

/// Where other roots than the one that an export takes a version from hold it,
/// by the content object and the number of the version: those whose import
/// found it unchanged, and the one that stored it.
type HeldUnchanged = BTreeMap<(Uuid, i32), Vec<Location>>;

/// The versions of an export that it takes from another root than the one that
/// stored them, each with the location there.
type Elsewhere = BTreeMap<(Uuid, i32), Location>;

/// A request to export a test version, with what it pins, or a set of item
/// versions.
#[derive(Debug)]
enum ExportContent {
    /// The test, and the number of its version.
    Test(TestId, i32),
    /// The item versions, from 1 to [`MAX_EXPORTED_ITEMS`].
    Items(Vec<ExportedItem>),
}

impl ExportContent {
    /// The versions to export, each a content object and the number of its
    /// version, in order: a test version first, with what it pins, or each
    /// item version once, and then each stimulus they refer to; with each of
    /// the paths the test's root holds one at that it pins, which items and
    /// their stimuli have none of.
    async fn versions(&self, transaction: &mut Transaction) -> Result<ExportedPaths, ApiError> {
        match self {
            ExportContent::Test(test, version) => {
                let mut pinned: BTreeMap<(Uuid, i32), Vec<String>> = BTreeMap::new();
                for (id, version, path) in pins::list_paths(transaction, *test, *version).await? {
                    pinned.entry((id, version)).or_default().push(path);
                }
                Ok(std::iter::once(((test.uuid(), *version), Vec::new()))
                    .chain(pinned)
                    .collect())
            }
            ExportContent::Items(items) => {
                let mut met = BTreeSet::new();
                let mut versions: Vec<(Uuid, i32)> = items
                    .iter()
                    .map(|entry| (entry.item.uuid(), entry.version))
                    .filter(|version| met.insert(*version))
                    .collect();
                let stimuli =
                    references::resolve_stimuli(transaction, &versions, self.field()).await?;
                versions.extend(stimuli);
                Ok(versions
                    .into_iter()
                    .map(|version| (version, Vec::new()))
                    .collect())
            }
        }
    }

    /// Refuses an export that names a version the tenant lacks, among those
    /// of `stored`.
    fn refuse_missing(&self, stored: &BTreeMap<(Uuid, i32), VersionSize>) -> Result<(), ApiError> {
        let is = |id: Uuid, version: i32, kind: ContentKind| {
            stored
                .get(&(id, version))
                .is_some_and(|stored| stored.kind == kind)
        };
        let missing: Vec<Invalid> = match self {
            ExportContent::Test(test, version) => (!is(test.uuid(), *version, ContentKind::Test))
                .then(|| {
                    Invalid::field(
                        "/test_version",
                        format!("the test {test} has no version {version}"),
                    )
                })
                .into_iter()
                .collect(),
            ExportContent::Items(items) => items
                .iter()
                .enumerate()
                .filter(|(_, entry)| !is(entry.item.uuid(), entry.version, ContentKind::Item))
                .map(|(index, entry)| {
                    Invalid::field(
                        provatia_api::json_pointer(&["items", &index.to_string()]),
                        format!("the item {} has no version {}", entry.item, entry.version),
                    )
                })
                .collect(),
        };
        if missing.is_empty() {
            Ok(())
        } else {
            Err(ApiError::invalid_request(missing))
        }
    }

    /// Refuses an export of `paths` that holds two versions of one content
    /// object: they declare one QTI identifier, by which an import finds the
    /// object a document is a version of, so it takes one of each.
    fn refuse_two_versions(
        &self,
        paths: &ExportedPaths,
        sizes: &BTreeMap<(Uuid, i32), VersionSize>,
    ) -> Result<(), ApiError> {
        let mut first: BTreeMap<Uuid, usize> = BTreeMap::new();
        let mut refused = Vec::new();
        for (index, ((id, version), held)) in paths.iter().enumerate() {
            let Some(size) = sizes.get(&(*id, *version)) else {
                continue;
            };
            let earlier = *first.entry(*id).or_insert(index);
            if earlier == index {
                continue;
            }
            let ((_, other), other_held) = &paths[earlier];
            let at = |held: &[String]| match held.first() {
                Some(path) => format!(" at {path}"),
                None => String::new(),
            };
            refused.push(Invalid::field(
                self.field(),
                format!(
                    "holds the {} {} in version {other}{} and in version {version}{}, and a package holds one document of a QTI identifier",
                    size.kind.name(),
                    size.qti_identifier,
                    at(other_held),
                    at(held),
                ),
            ));
        }
        if refused.is_empty() {
            Ok(())
        } else {
            Err(ApiError::invalid_request(refused))
        }
    }

    /// The JSON pointer of the member of the request that names the
    /// content.
    fn field(&self) -> &'static str {
        match self {
            ExportContent::Test(..) => "/test_version",
            ExportContent::Items(_) => "/items",
        }
    }

    /// What `body` asks to export: a test and its version, or items.
    fn read(body: Result<Members, ApiError>) -> Result<Self, ApiError> {
        let mut members = body?;
        let test = members.optional("test", member::identifier::<TestId>);
        let test_version = members.optional("test_version", member::positive_integer);
        let items = members.optional_each("items", 1..=MAX_EXPORTED_ITEMS, |entry| {
            let item = entry.required("item", member::identifier::<ItemId>);
            let version = entry.required("version", member::positive_integer);
            item.zip(version)
                .map(|(item, version)| ExportedItem { item, version })
        });
        let exported = match (test, test_version, items) {
            (Some(test), Some(version), None) => Some(ExportContent::Test(test, version)),
            (None, None, Some(items)) => Some(ExportContent::Items(items)),
            _ if members.has_faults() => None,
            _ => {
                members.fault(
                    "",
                    "names a test and its test_version, or items, and not both",
                );
                None
            }
        };
        members.finish(exported)
    }
}

/// The schema is written by hand, since the body is one of two sets of
/// members.
impl utoipa::PartialSchema for ExportContent {
    fn schema() -> utoipa::openapi::RefOr<utoipa::openapi::schema::Schema> {
        use utoipa::openapi::schema::{
            ArrayBuilder, ObjectBuilder, OneOfBuilder, RefBuilder, Type,
        };

        let test = ObjectBuilder::new()
            .property("test", <TestId as utoipa::PartialSchema>::schema())
            .required("test")
            .property(
                "test_version",
                ObjectBuilder::new()
                    .schema_type(Type::Integer)
                    .minimum(Some(1))
                    .description(Some("The number of the test version.")),
            )
            .required("test_version")
            .description(Some(
                "A test version, with the sections, items, and stimuli it pins.",
            ));
        let items = ObjectBuilder::new()
            .property(
                "items",
                ArrayBuilder::new()
                    .items(RefBuilder::new().ref_location_from_schema_name(ExportedItem::name()))
                    .min_items(Some(1))
                    .max_items(Some(MAX_EXPORTED_ITEMS)),
            )
            .required("items")
            .description(Some(
                "A set of item versions, with the stimuli they refer to.",
            ));
        OneOfBuilder::new()
            .item(test)
            .item(items)
            .description(Some(
                "What to export: a test version, or a set of item versions.",
            ))
            .into()
    }
}

impl ToSchema for ExportContent {
    fn schemas(
        schemas: &mut Vec<(
            String,
            utoipa::openapi::RefOr<utoipa::openapi::schema::Schema>,
        )>,
    ) {
        schemas.push((
            ExportedItem::name().into_owned(),
            <ExportedItem as utoipa::PartialSchema>::schema(),
        ));
    }
}

/// An item version to export.
#[derive(Debug, ToSchema)]
struct ExportedItem {
    /// The item.
    item: ItemId,
    /// The number of its version.
    #[schema(minimum = 1)]
    version: i32,
}

#[utoipa::path(
    post,
    path = "/exports",
    operation_id = "export_content",
    tag = "content",
    summary = "Export content as a package",
    description = "Writes a test version, with the sections, items, and stimuli it pins, or a set of item versions, \
                   with the stimuli they refer to in the version a test created now would pin, \
                   as a QTI 3 content package: each document byte for byte as stored at its path, with the parts \
                   and assets of its root, and those of an item or a section placed in the test's root under the \
                   directory it is placed in: of several, the shortest, and the first of those as short. A \
                   reference of a test or a section names the document where the package holds it. A file of a root \
                   an import created is declared by the resource that declared it in the package, with its \
                   metadata, unless it is a document's version the import did not store; when every document is a \
                   version one import stored, the package's identifier and metadata name the export. The QTI \
                   metadata of an item's resource gains what the item's document states and the package it was \
                   imported with did not. The topic of an item is a classification of the purpose `discipline` in \
                   the LOM metadata of its resource. A document that an import found unchanged is taken from the \
                   root of that import where it stored another document of the export.",
    request_body(content = ExportContent, content_type = "application/json"),
    responses(
        (status = 200, description = "The content package", body = Vec<u8>, content_type = "application/zip"),
        (status = 422, description = "The body names a version the tenant lacks, an item that refers to a stimulus its root lacks, content whose roots hold different files at one path, content whose files exceed the 128 MiB an import takes, whose package would be longer than those 128 MiB, or whose documents take more memory than an import may: `invalid_request`; or a file of its roots is one that no content package may hold: `invalid_content`"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["content:read"])),
)]
pub(crate) async fn export(
    credential: Credential,
    State(PackageTurns(packages)): State<PackageTurns>,
    State(storage): State<Storage>,
    body: Result<Members, ApiError>,
) -> Result<Response, ApiError> {
    credential.require(Scope::ContentRead)?;
    let exported = ExportContent::read(body)?;
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    let paths = exported.versions(&mut transaction).await?;
    let versions: Vec<(Uuid, i32)> = paths.iter().map(|(version, _)| *version).collect();
    let mut sizes: BTreeMap<(Uuid, i32), VersionSize> =
        versions::list_sizes(&mut transaction, &versions)
            .await?
            .into_iter()
            .map(|size| (size.stored.key(), size))
            .collect();
    exported.refuse_missing(&sizes)?;
    exported.refuse_two_versions(&paths, &sizes)?;
    let roots: BTreeSet<RootId> = sizes.values().map(VersionSize::root).collect();
    let roots: Vec<RootId> = roots.into_iter().collect();
    let mut unchanged = roots::list_unchanged_at(&mut transaction, &roots, &versions).await?;
    let elsewhere = elsewhere(&sizes, &unchanged);
    for (version, location) in &elsewhere {
        if let Some(size) = sizes.get_mut(version) {
            let stored = std::mem::replace(&mut size.stored.location, location.clone());
            unchanged.entry(*version).or_default().push(stored);
        }
    }
    let layout = Layout::of(&paths, &sizes, &unchanged)?;
    let length = file_bytes(&mut transaction, &layout, &sizes).await?;
    transaction.commit().await?;
    // Room and the turn are awaited in no transaction. Versions never change, but
    // one may be deleted meanwhile, which its read finds.
    // The archive written of the files is hardly longer than they are.
    let held = packages.room_for(2 * length).await?;
    let turn = packages.take().await?;
    // Writing the package goes on when the client leaves, so the turn does too.
    let archive = uninterrupted(async move {
        let _turn = turn;
        let of = (&credential, &storage);
        let limits = packages::limits(length);
        let versions = (versions.as_slice(), elsewhere);
        archive(of, &exported, versions, sizes, layout, limits).await
    })
    .await?;
    let headers = [
        (header::CONTENT_TYPE, "application/zip".to_owned()),
        (header::CONTENT_LENGTH, archive.len().to_string()),
    ];
    Ok((headers, archive_body(archive, held)).into_response())
}

/// The body of `archive`, an export, with `held`, the room it takes,
/// which is given back once the client has received it or has left, or
/// [`MAX_BODY_READ_TIME`] after its sending began. The body then ends before
/// the length the response states, which ends the connection.
fn archive_body(archive: Bytes, held: OwnedSemaphorePermit) -> Body {
    let (sender, receiver) = mpsc::channel(1);
    #[expect(clippy::disallowed_methods, reason = "it reads no database")]
    tokio::spawn(async move {
        let sending = async {
            for chunk in archive.chunks(packages::CHUNK_BYTES) {
                // A copy, so that a chunk not received yet holds itself alone.
                if sender
                    .send(Ok(Bytes::copy_from_slice(chunk)))
                    .await
                    .is_err()
                {
                    return;
                }
            }
        };
        let _late = tokio::time::timeout(MAX_BODY_READ_TIME, sending).await;
        drop((archive, held));
    });
    packages::received_body(receiver)
}

/// The location from which the export takes each version of `sizes` that is not
/// exported from the root that stored it: that of a root which holds it
/// unchanged, as `unchanged` says, and which stored another version of the
/// export, when the root that stored it stored no other. The files that it
/// names are the same in both, and the package so holds those of one.
fn elsewhere(sizes: &BTreeMap<(Uuid, i32), VersionSize>, unchanged: &HeldUnchanged) -> Elsewhere {
    let mut exported: BTreeSet<RootId> = sizes
        .iter()
        .filter(|(version, _)| !unchanged.contains_key(version))
        .map(|(_, size)| size.root())
        .collect();
    loop {
        let mut elsewhere = BTreeMap::new();
        let mut alone = None;
        for (version, size) in sizes {
            if exported.contains(&size.root()) {
                continue;
            }
            let held = unchanged.get(version).into_iter().flatten();
            match { held }.find(|location| exported.contains(&location.root)) {
                Some(location) => drop(elsewhere.insert(*version, location.clone())),
                None => alone = Some(size.root()),
            }
        }
        let Some(root) = alone else {
            return elsewhere;
        };
        exported.insert(root);
    }
}

/// The archive of `versions`, those `exported` names, of which some are taken
/// from [`elsewhere`], of `sizes`, at the paths of `layout`, for the client of
/// `credential`, its assets read from `storage`, and what describes it held
/// within `limits`.
async fn archive(
    (credential, storage): (&Credential, &Storage),
    exported: &ExportContent,
    (versions, elsewhere): (&[(Uuid, i32)], Elsewhere),
    mut sizes: BTreeMap<(Uuid, i32), VersionSize>,
    layout: Layout,
    limits: Limits,
) -> Result<Bytes, ApiError> {
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    let mut stored = load_documents(&mut transaction, versions).await?;
    // Two items may be taken from one other root.
    let mut taken: BTreeMap<RootId, RootId> = BTreeMap::new();
    for (version, location) in elsewhere {
        if let Some(document) = stored.get_mut(&version) {
            taken.insert(document.version.location.root, location.root);
            document.version.location = location;
            document.imported = true;
        }
    }
    sizes.retain(|version, _| stored.contains_key(version));
    exported.refuse_missing(&sizes)?;
    let documents = versions
        .iter()
        .map(|version| {
            stored.remove(version).ok_or_else(|| {
                ApiError::unusable_stored("content", "a pinned version is not stored")
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let placed = layout.placed(&sizes);
    let mut module_files = modules::list_files(&mut transaction, &placed).await?;
    // An item with a module is unchanged at one path in both roots alone.
    let moved: Vec<(RootId, String)> = module_files
        .iter()
        .filter_map(|(root, path)| Some((*taken.get(root)?, path.clone())))
        .collect();
    module_files.extend(moved);
    let roots: Vec<RootId> = layout.directories.keys().copied().collect();
    let manifests = load_manifests(&mut transaction, &roots, &documents, limits).await?;
    let root_parts = parts::list_by_roots(&mut transaction, &roots).await?;
    let root_assets = assets::list_by_roots(&mut transaction, &roots).await?;
    transaction.commit().await?;

    let asset_files = load_assets(storage, credential.tenant, root_assets).await?;
    let field = exported.field();
    let archive = blocking::run(move || {
        let files = Files::new(
            field,
            &layout,
            &module_files,
            documents,
            manifests,
            root_parts,
            asset_files,
        )?;
        write(files)
    })
    .await?;
    within_import(archive.len())?;
    Ok(archive)
}

/// What the manifest of each of `roots` that an import created says of the
/// export of `documents`. The manifests are read a part at a time, so that an
/// export of a few items of many imports holds little of each.
///
/// # Errors
///
/// Refuses an export whose own manifest will pass `limits`, before more of it
/// is held.
async fn load_manifests(
    transaction: &mut Transaction,
    roots: &[RootId],
    documents: &[ExportedVersion],
    limits: Limits,
) -> Result<BTreeMap<RootId, Manifest>, ApiError> {
    let mut imported: BTreeMap<RootId, BTreeMap<String, ResourceType>> = BTreeMap::new();
    for document in documents.iter().filter(|document| document.imported) {
        let location = &document.version.location;
        let paths = imported.entry(location.root).or_default();
        paths.insert(location.path.clone(), resource_type(document.kind));
    }
    let whole = one_import(roots, documents).is_some();
    let mut left = limits.document_memory_bytes;
    let mut manifests = BTreeMap::new();
    for batch in packages::manifest_batches(transaction, roots).await? {
        for (root, text) in packages::list_manifests(transaction, &batch).await? {
            let imported = imported.remove(&root).unwrap_or_default();
            let (manifest, bytes) = blocking::run(move || {
                let mut manifest = Manifest::read(&text)
                    .map_err(|error| ApiError::unusable_stored("manifest", &log::chain(&error)))?;
                if !whole {
                    // The metadata of the import's package, which this is not.
                    manifest.metadata.curriculum_standards = None;
                    manifest.metadata.lom = None;
                }
                let resources = &mut manifest.resources;
                resources.retain(|resource| describes(resource, &imported));
                resources.shrink_to_fit();
                let bytes = manifest.reading_bytes();
                Ok((manifest, bytes))
            })
            .await?;
            left = left.checked_sub(bytes).ok_or_else(|| {
                too_much_memory(&PackageFailure::TooMuchMemory {
                    limit_bytes: limits.document_memory_bytes,
                })
            })?;
            manifests.insert(root, manifest);
        }
    }
    Ok(manifests)
}

/// The root of `roots`, those of `documents`, when one import stored every
/// version of them, so that the export is a package of that import's name
/// and metadata.
fn one_import(roots: &[RootId], documents: &[ExportedVersion]) -> Option<RootId> {
    match roots {
        [root] if documents.iter().all(|document| document.imported) => Some(*root),
        _ => None,
    }
}

/// Whether `resource`, which an import's manifest declares, describes a file
/// of the export. Every part and asset of the import's root is one, but of
/// its documents those of `imported` alone, each a path with the type of its
/// resource: the metadata of a document describes the version that the
/// import stored.
fn describes(resource: &Resource, imported: &BTreeMap<String, ResourceType>) -> bool {
    let main = resource.main_file();
    !is_document(resource)
        || main.is_some_and(|main| imported.get(main.as_str()) == Some(&resource.resource_type))
}

/// Whether `resource` is that of a document, which its main file is.
fn is_document(resource: &Resource) -> bool {
    ContentKind::ALL
        .map(resource_type)
        .contains(&resource.resource_type)
}

/// Each of `assets` with its bytes, read from `storage`
/// [`packages::ASSETS_AT_ONCE`] at once, those that several assets share
/// once.
async fn load_assets(
    storage: &Storage,
    tenant: TenantId,
    assets: Vec<RootAsset>,
) -> Result<Vec<(RootAsset, Bytes)>, ApiError> {
    let objects: BTreeMap<Uuid, AssetObject> = assets
        .iter()
        .map(|asset| (asset.object.object, asset.object.clone()))
        .collect();
    let mut reads = stream::iter(objects)
        .map(|(id, object)| async move {
            let bytes = storage.load_asset_bytes(tenant, &object).await?;
            Ok::<_, ApiError>((id, bytes))
        })
        .buffer_unordered(packages::ASSETS_AT_ONCE);
    let mut read = BTreeMap::new();
    while let Some(object) = reads.next().await {
        let (id, bytes) = object?;
        read.insert(id, bytes);
    }
    // Every object named was read.
    Ok(assets
        .into_iter()
        .filter_map(|asset| {
            let bytes = read.get(&asset.object.object)?.clone();
            Some((asset, bytes))
        })
        .collect())
}

/// Where an export puts the files of each root: at their paths in the
/// root, or, for a root that stored what the exported test's root holds in
/// the directory of a placement, under the shortest such directory, the
/// first of several. A version that placements hold at several paths is thus
/// one document of the package, at a path no longer than any of those.
#[derive(Default)]
struct Layout {
    /// The directory that holds the files of each root, the top of the
    /// package named by an empty one.
    directories: BTreeMap<RootId, String>,
    /// The paths that the references of the documents of each root name in
    /// its directory, where the document named is in another, with the path
    /// it is at. An import creates no root with placements, so the parts
    /// of a root, which an import alone stores, name none of them.
    moved: BTreeMap<RootId, BTreeMap<PackagePath, PackagePath>>,
}

impl Layout {
    /// The layout of the export of the versions of `sizes`, each held at
    /// its `paths`, or at the path of its location, and by other roots as
    /// `unchanged` says.
    fn of(
        paths: &ExportedPaths,
        sizes: &BTreeMap<(Uuid, i32), VersionSize>,
        unchanged: &HeldUnchanged,
    ) -> Result<Self, ApiError> {
        let mut layout = Self::default();
        // The root whose files each directory holds for the test.
        let mut roots: BTreeMap<String, RootId> = BTreeMap::new();
        // One deleted meanwhile has no size.
        let located = || {
            paths.iter().filter_map(|(version, held)| {
                let at = unchanged.get(version).map_or(&[][..], Vec::as_slice);
                Some((held, &sizes.get(version)?.stored.location, at))
            })
        };
        // First those that say by themselves which root each directory holds.
        let (alone, shared): (Vec<_>, Vec<_>) = located().partition(|(_, _, at)| at.is_empty());
        for (held, stored, at) in alone.into_iter().chain(shared) {
            if held.is_empty() {
                roots.insert(String::new(), stored.root);
                layout.directories.insert(stored.root, String::new());
            }
            for path in held {
                let own = directory_of(path, &stored.path);
                let is_of_another = at.iter().any(|other| {
                    let directory = directory_of(path, &other.path);
                    directory.is_ok_and(|directory| {
                        own.is_err() || roots.get(&directory) == Some(&other.root)
                    })
                });
                if is_of_another {
                    continue;
                }
                let directory = own?;
                roots.insert(directory.clone(), stored.root);
                let chosen = layout.directories.entry(stored.root);
                let chosen = chosen.or_insert_with(|| directory.clone());
                if (directory.len(), &directory) < (chosen.len(), &*chosen) {
                    *chosen = directory;
                }
            }
        }
        for (held, stored, unchanged_at) in located() {
            let at = stored_package_path(&layout.path(stored.root, &stored.path))?;
            for other in unchanged_at {
                let named = stored_package_path(&layout.path(other.root, &other.path))?;
                if named != at {
                    let moved = layout.moved.entry(other.root).or_default();
                    moved.insert(named, at.clone());
                }
            }
            for path in held {
                // Each directory that holds the path, from the top, holds
                // what a document of its root names.
                let directories = std::iter::once((String::new(), path.as_str())).chain(
                    path.match_indices('/')
                        .map(|(slash, _)| (path[..slash].to_owned(), &path[slash + 1..])),
                );
                for (directory, named) in directories {
                    let Some(root) = roots.get(&directory) else {
                        continue;
                    };
                    let named = stored_package_path(&layout.path(*root, named))?;
                    if named != at {
                        layout
                            .moved
                            .entry(*root)
                            .or_default()
                            .insert(named, at.clone());
                    }
                }
            }
        }
        Ok(layout)
    }

    /// The versions of `sizes` that a directory of a placement holds.
    fn placed(&self, sizes: &BTreeMap<(Uuid, i32), VersionSize>) -> Vec<(Uuid, i32)> {
        sizes
            .iter()
            .filter(|(_, size)| !self.directory(size.stored.location.root).is_empty())
            .map(|(version, _)| *version)
            .collect()
    }

    /// The directory that holds the files of `root`.
    fn directory(&self, root: RootId) -> &str {
        self.directories.get(&root).map_or("", String::as_str)
    }

    /// The path in the package of the file at `path` of `root`.
    fn path(&self, root: RootId, path: &str) -> String {
        under(self.directory(root), path)
    }

    /// `text`, that of the document at `path` of `root`, each of whose
    /// references names a document where the package holds it; `None` when they
    /// do already.
    fn renamed(&self, root: RootId, path: &str, text: &str) -> Result<Option<String>, ApiError> {
        let Some(moved) = self.moved.get(&root) else {
            return Ok(None);
        };
        let path = stored_package_path(&self.path(root, path))?;
        name_moved_documents(text, &path, |_, named| moved.get(named).cloned())
            .map(Some)
            .map_err(|error| ApiError::unusable_stored("content", &log::chain(&error)))
    }
}

/// The directory in which the test's root holds at `held` what was stored
/// at `stored`, empty for the root itself.
fn directory_of(held: &str, stored: &str) -> Result<String, ApiError> {
    held.strip_suffix(stored)
        .filter(|directory| directory.is_empty() || directory.ends_with('/'))
        .map(|directory| directory.trim_end_matches('/').to_owned())
        .ok_or_else(|| {
            ApiError::unusable_stored(
                "content",
                "the path of a pinned version does not end with the path it was stored at",
            )
        })
}

/// The bytes of the files of the export: its documents, with the parts and
/// assets of their roots.
///
/// # Errors
///
/// Refuses files of more bytes than an import takes as an archive, before
/// any is read.
async fn file_bytes(
    transaction: &mut Transaction,
    layout: &Layout,
    sizes: &BTreeMap<(Uuid, i32), VersionSize>,
) -> Result<usize, ApiError> {
    let roots: Vec<RootId> = layout.directories.keys().copied().collect();
    let total = sizes.values().map(|size| size.bytes).sum::<i64>()
        + parts::total_bytes(transaction, &roots).await?
        + assets::total_bytes(transaction, &roots).await?;
    let limit = provatia_api::MAX_PACKAGE_BYTES;
    usize::try_from(total)
        .ok()
        .filter(|total| *total <= limit)
        .ok_or_else(|| {
            ApiError::invalid_request(vec![Invalid::field(
                "",
                format!(
                    "names documents whose files, with the parts and assets of their roots, hold {total} bytes, more than the {limit} bytes an import takes"
                ),
            )])
        })
}

/// Refuses an export whose archive holds `length` bytes, more than an
/// import takes, so that every package an export returns can be imported.
fn within_import(length: usize) -> Result<(), ApiError> {
    if length <= provatia_api::MAX_PACKAGE_BYTES {
        Ok(())
    } else {
        Err(ApiError::invalid_request(vec![Invalid::field(
            "",
            format!(
                "names content whose package is {length} bytes long, longer than the {} bytes an import takes",
                provatia_api::MAX_PACKAGE_BYTES
            ),
        )]))
    }
}

/// The stored documents of `versions`, by content object and the number of
/// its version.
async fn load_documents(
    transaction: &mut Transaction,
    versions: &[(Uuid, i32)],
) -> Result<BTreeMap<(Uuid, i32), ExportedVersion>, ApiError> {
    Ok(versions::list_exported(transaction, versions)
        .await?
        .into_iter()
        .map(|(id, stored)| ((id, stored.version.version), stored))
        .collect())
}

/// The files of an export, each at its package path, with the manifest of
/// each root an import created.
struct Files {
    /// The QTI identifier of the first document, which names a package no
    /// import's identifier names.
    identifier: Identifier,
    /// The root of every document, when every one is a version the import
    /// that created that root stored.
    one_import: Option<RootId>,
    /// The files of each root in each directory that holds them, by path.
    by_directory: BTreeMap<(RootId, String), BTreeMap<PackagePath, ExportedFile>>,
    /// What the manifest of each root an import created says of the export.
    manifests: BTreeMap<RootId, Manifest>,
}

/// A file of an export.
struct ExportedFile {
    /// Its bytes, as stored.
    bytes: Bytes,
    /// What it is in its root, which decides the resource that declares
    /// it.
    origin: Origin,
}

/// What a file of an export is in its root.
#[derive(Debug)]
enum Origin {
    /// A version of a document.
    Document {
        /// The document's kind, which gives the type of its resource.
        kind: ContentKind,
        /// Its topic, when it is an item that has one.
        topic: Option<String>,
    },
    /// A part of its root, declared as a fragment.
    Part,
    /// An asset of its root, declared as web content.
    Asset,
}

impl Files {
    /// The files of `documents`, the first naming the export, and the parts
    /// and assets of their roots, where `layout` puts them, with what the
    /// `manifests` of the roots imports created say of them. The package
    /// also holds
    /// `module_files`, the files placed items load their modules from, each
    /// by its root and its path, at that path, as a module location is
    /// named from the top of a package.
    ///
    /// # Errors
    ///
    /// Refuses roots that hold different files at one path, or a file at a
    /// path that no package has, at `field`, the JSON pointer of the member of
    /// the request that names the content.
    fn new(
        field: &'static str,
        layout: &Layout,
        module_files: &BTreeSet<(RootId, String)>,
        documents: Vec<ExportedVersion>,
        manifests: BTreeMap<RootId, Manifest>,
        root_parts: Vec<RootPart>,
        root_assets: Vec<(RootAsset, Bytes)>,
    ) -> Result<Self, ApiError> {
        let identifier = documents
            .first()
            .and_then(|first| first.qti_identifier.parse().ok())
            .ok_or_else(|| {
                ApiError::unusable_stored("content", "an exported document has no QTI identifier")
            })?;
        let roots: Vec<RootId> = layout.directories.keys().copied().collect();
        let one_import = one_import(&roots, &documents);
        let mut paths = PackagePaths::new(field, layout, &documents);
        let mut exported = Self {
            identifier,
            one_import,
            by_directory: BTreeMap::new(),
            manifests,
        };
        for document in documents {
            let location = document.version.location;
            let origin = Origin::Document {
                kind: document.kind,
                topic: document.topic,
            };
            let text = document.version.document;
            let renamed = match document.kind {
                ContentKind::Stimulus => None,
                _ => layout.renamed(location.root, &location.path, &text)?,
            };
            let bytes = Bytes::from(renamed.unwrap_or(text));
            let directory = layout.directory(location.root);
            exported.add(
                &mut paths,
                (location.root, directory),
                &location.path,
                bytes,
                origin,
            );
        }
        for part in root_parts {
            let directory = (part.root, layout.directory(part.root));
            let bytes = Bytes::from(part.bytes);
            exported.add(&mut paths, directory, &part.path, bytes, Origin::Part);
        }
        for (asset, bytes) in root_assets {
            let mut directories = BTreeSet::from([layout.directory(asset.root)]);
            if module_files.contains(&(asset.root, asset.path.clone())) {
                directories.insert("");
            }
            for directory in directories {
                let directory = (asset.root, directory);
                let bytes = bytes.clone();
                exported.add(&mut paths, directory, &asset.path, bytes, Origin::Asset);
            }
        }
        paths.finish()?;
        Ok(exported)
    }

    /// Adds the file of `bytes`, which is `origin`, at `path` of a root,
    /// under a directory that holds the root's files.
    fn add(
        &mut self,
        paths: &mut PackagePaths,
        (root, directory): (RootId, &str),
        path: &str,
        bytes: Bytes,
        origin: Origin,
    ) {
        if let Some(path) = paths.take(&under(directory, path), root, &bytes) {
            let directory = (root, directory.to_owned());
            let files = self.by_directory.entry(directory).or_default();
            files.insert(path, ExportedFile { bytes, origin });
        }
    }
}

/// The package path of the file at `path` of a root whose files `directory`
/// holds, the top of the package when it is empty.
fn under(directory: &str, path: &str) -> String {
    if directory.is_empty() {
        path.to_owned()
    } else {
        format!("{directory}/{path}")
    }
}

/// The package of `exported`, as a ZIP archive.
fn write(exported: Files) -> Result<Bytes, ApiError> {
    let import = exported
        .one_import
        .and_then(|root| exported.manifests.get(&root));
    let mut builder = match import {
        Some(manifest) => {
            let identifier = manifest.identifier.as_str().parse().map_err(|_| {
                ApiError::unusable_stored("package", "a manifest's identifier is not an identifier")
            })?;
            let mut builder = PackageBuilder::new(identifier);
            builder.package_metadata(manifest.metadata.clone());
            builder
        }
        None => PackageBuilder::new(exported.identifier.clone()),
    };
    for ((root, directory), files) in &exported.by_directory {
        let declared = match exported.manifests.get(root) {
            Some(manifest) => {
                let resources = resources_under(directory, &manifest.resources);
                add_declared(&mut builder, resources, files)
            }
            None => BTreeSet::new(),
        };
        for (path, file) in files.iter().filter(|(path, _)| !declared.contains(*path)) {
            let resource_type = match &file.origin {
                Origin::Document { kind, .. } => resource_type(*kind),
                Origin::Part => ResourceType::Fragment,
                Origin::Asset => ResourceType::WebContent,
            };
            builder.typed_file(path.clone(), resource_type, file.bytes.clone());
        }
        for (path, file) in files {
            if let Origin::Document {
                topic: Some(topic), ..
            } = &file.origin
                && let Some(metadata) = builder.resource_metadata(path)
                && topics::of_resource(metadata).map(|stated| topics::key(&stated))
                    != Some(topics::key(topic))
            {
                metadata.set_discipline(topic);
            }
        }
    }
    let files = exported.by_directory.values().flat_map(BTreeMap::values);
    let length = files.map(|file| file.bytes.len()).sum();
    // The builder holds what the package takes of the manifests.
    drop(exported);
    builder.build(packages::limits(length)).map_err(unbuilt)
}

/// The refusal of an export whose package was not built for `error`: its
/// documents take more memory than an export may, or its files break a rule of
/// a package.
fn unbuilt(error: PackageError) -> ApiError {
    let too_large = error
        .rejections()
        .iter()
        .map(|rejection| &rejection.failure)
        .find(|failure| matches!(failure, PackageFailure::TooMuchMemory { .. }));
    if let Some(failure) = too_large {
        return too_much_memory(failure);
    }
    let detail = "no package can hold the files of the export; errors lists each problem by file";
    packages::file_problems(detail, error)
}

/// The refusal of an export that would take more memory than one may, as
/// `failure` says.
fn too_much_memory(failure: &PackageFailure) -> ApiError {
    let detail = format!("names more content than one export holds: {failure}");
    ApiError::invalid_request(vec![Invalid::field("", detail)])
}

/// `resources`, those an import's manifest declares, with their files under
/// `directory`, but for a file whose path would be too long there, which the
/// export does not hold.
fn resources_under(directory: &str, resources: &[Resource]) -> Vec<Resource> {
    let moved = |path: &PackagePath| package_path(&under(directory, path.as_str()));
    let mut resources = resources.to_vec();
    for resource in &mut resources {
        resource.href = resource.href.as_ref().and_then(moved);
        resource.files.retain_mut(|file| {
            let path = moved(&file.path);
            path.map(|path| file.path = path).is_some()
        });
    }
    resources
}

/// Adds to `builder` each of `resources`, those an import's manifest
/// declares, that declares files of `files`, those of the import's root,
/// with the files it declares among them, returning their paths. Each file
/// is declared once, by the resource of the document whose file it is when
/// it is one.
fn add_declared(
    builder: &mut PackageBuilder,
    resources: Vec<Resource>,
    files: &BTreeMap<PackagePath, ExportedFile>,
) -> BTreeSet<PackagePath> {
    // The documents of a root are in one of the directories that hold its files.
    let here = |main: &PackagePath| files.contains_key(main);
    let kept: Vec<Resource> = resources
        .into_iter()
        .filter(|resource| !is_document(resource) || resource.main_file().is_some_and(here))
        .collect();
    let mut declared: BTreeSet<PackagePath> = kept
        .iter()
        .filter(|resource| is_document(resource))
        .filter_map(|resource| resource.main_file().cloned())
        .collect();
    let main_files = declared.clone();
    for mut resource in kept {
        let own_main = resource.main_file().cloned();
        resource.files.retain(|file| {
            let path = &file.path;
            if !files.contains_key(path) {
                false
            } else if main_files.contains(path) {
                own_main.as_ref() == Some(path)
            } else {
                declared.insert(path.clone())
            }
        });
        if resource.files.is_empty() {
            continue;
        }
        if resource
            .href
            .as_ref()
            .is_some_and(|href| !resource.files.iter().any(|file| &file.path == href))
        {
            resource.href = None;
        }
        let bytes: Vec<(PackagePath, Bytes)> = resource
            .files
            .iter()
            .filter_map(|file| Some((file.path.clone(), files.get(&file.path)?.bytes.clone())))
            .collect();
        builder.resource(resource, bytes);
    }
    declared
}

/// The type of the resource of a document of `kind`.
fn resource_type(kind: ContentKind) -> ResourceType {
    match kind {
        ContentKind::Test => ResourceType::Test,
        ContentKind::Section => ResourceType::Section,
        ContentKind::Item => ResourceType::Item,
        ContentKind::Stimulus => ResourceType::Stimulus,
    }
}

/// The paths of an export, each with the root whose file it holds and the
/// file's bytes, and a refusal of each path that no package has or at which
/// two roots hold different files, at the member of the request that names
/// the content.
struct PackagePaths {
    taken: BTreeMap<String, (RootId, Bytes)>,
    refused: Vec<Invalid>,
    /// The JSON pointer of the member of the request that names the
    /// content.
    field: &'static str,
    /// The first exported document of each root, as a problem names the
    /// root by it.
    documents: BTreeMap<RootId, String>,
}

impl PackagePaths {
    /// The paths of the export of `documents`, which `layout` puts in the
    /// package, none taken.
    fn new(field: &'static str, layout: &Layout, documents: &[ExportedVersion]) -> Self {
        let mut first = BTreeMap::new();
        for document in documents {
            let location = &document.version.location;
            first.entry(location.root).or_insert_with(|| {
                format!(
                    "the {} {} at {}",
                    document.kind.name(),
                    document.qti_identifier,
                    layout.path(location.root, &location.path)
                )
            });
        }
        Self {
            taken: BTreeMap::new(),
            refused: Vec::new(),
            field,
            documents: first,
        }
    }

    /// Takes `path` for `bytes`, a file of `root`, returning the package
    /// path, or `None` when the path is refused, or taken for the same bytes
    /// of another root, which the package then holds once.
    fn take(&mut self, path: &str, root: RootId, bytes: &Bytes) -> Option<PackagePath> {
        // Each root of an export holds a document of it.
        let of = |root| self.documents.get(root).map_or("", String::as_str);
        let refused = match self.taken.get(path) {
            Some((held, _)) if *held == root => return package_path(path),
            Some((_, held)) if held == bytes => return None,
            Some((held, _)) => format!(
                "holds {} and {}, whose roots have different files at {path}, and a package holds one file at a path",
                of(held),
                of(&root),
            ),
            None => match package_path(path) {
                Some(package_path) => {
                    self.taken.insert(path.to_owned(), (root, bytes.clone()));
                    return Some(package_path);
                }
                None => format!(
                    "holds {}, whose root has a file that would be at {path}, longer than the 1,024 bytes of a path of a package",
                    of(&root),
                ),
            },
        };
        self.refused.push(Invalid::field(self.field, refused));
        None
    }

    /// Refuses an export of which a path was refused.
    fn finish(self) -> Result<(), ApiError> {
        if self.refused.is_empty() {
            Ok(())
        } else {
            Err(ApiError::invalid_request(self.refused))
        }
    }
}

/// The package path that `path`, that of a stored file in an export, is.
fn stored_package_path(path: &str) -> Result<PackagePath, ApiError> {
    package_path(path)
        .ok_or_else(|| ApiError::unusable_stored("content", "a stored path is not a package path"))
}

#[cfg(test)]
mod tests {
    use axum::body::to_bytes;
    use uuid::Uuid;

    use super::*;
    use crate::content::Location;
    use crate::content::documents::Measure;
    use crate::content::versions::StoredVersion;
    use crate::turns::Turns;

    /// kernel/content-repository#Root held in two directories
    #[test]
    fn the_files_of_a_root_are_in_the_shortest_of_its_directories() {
        let root = RootId::generate();
        let long = format!("{}.xml", "m".repeat(980));
        let held = [("deep/in/another", "q.xml"), ("near", long.as_str())];
        let mut paths = ExportedPaths::new();
        let mut sizes = BTreeMap::new();
        for (directory, path) in held {
            let stored = StoredVersion {
                id: Uuid::now_v7(),
                version: 1,
                location: Location {
                    root,
                    path: path.to_owned(),
                },
                measure: Measure::of("<a/>"),
            };
            paths.push((stored.key(), vec![format!("{directory}/{path}")]));
            let size = VersionSize {
                kind: ContentKind::Item,
                qti_identifier: "mars".to_owned(),
                bytes: 1,
                stored,
            };
            sizes.insert(size.stored.key(), size);
        }
        let layout = Layout::of(&paths, &sizes, &HeldUnchanged::new());
        let layout = layout.expect("each path is one of a package");
        assert_eq!(layout.directory(root), "near");
    }

    /// kernel/content-repository#Export a client does not receive
    #[tokio::test(start_paused = true)]
    async fn an_export_is_counted_until_it_is_received_or_for_ten_minutes() {
        let archive = Bytes::from(vec![7; 3 * packages::CHUNK_BYTES + 1]);
        let turns = Turns::new(1);
        let body = async || {
            let held = turns.room_for(1).await;
            archive_body(archive.clone(), held.expect("there is room in time"))
        };
        let received = to_bytes(body().await, usize::MAX).await;
        assert_eq!(received.expect("the body is whole"), archive);

        let unreceived = body().await;
        assert!(turns.room_for(1).await.is_err(), "the export takes it");
        tokio::time::sleep(MAX_BODY_READ_TIME).await;
        assert!(turns.room_for(1).await.is_ok());
        let received = to_bytes(unreceived, usize::MAX).await;
        assert!(received.expect("the body ends").len() < archive.len());
    }
}
