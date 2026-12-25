//! Storing a package that was read in a new root, in one transaction: its
//! documents as versions of their content objects, its parts, its assets,
//! and what its tests pin.

use std::collections::{BTreeMap, BTreeSet};

use axum::body::Bytes;
use provatia_qti::Identifier;
use provatia_qti_package::{
    MANIFEST, ModuleLocations, Package, PackagePath, PackagedFile, PackagedTest,
};
use serde_json::json;
use uuid::Uuid;

use super::batches;
use super::reading::{PackagedDocument, ReadPackage};
use crate::api::blocking;
use crate::api::problem::ApiError;
use crate::content::assets::{self, NewAsset};
use crate::content::pins::{self, PinnedItem, Pins};
use crate::content::roots::PathHolder;
use crate::content::versions::{self, NewObject, NewVersion, NumberedVersion};
use crate::content::{Location, modules, parts, roots, section_files, test_content, topics};
use crate::database::Transaction;
use crate::database::locks::{self, LockKey, LockMode};
use crate::events::{EventActor, NewEvent};
use crate::id::{AssetId, ContentId, ContentKind, ItemId, RootId, TenantId, TestId};
use crate::storage::AssetObject;

/// The bytes of the rows that one statement of an import stores: 8 MiB, or
/// one row of more, such as a document of up to 100 MB. A package of fewer
/// bytes is stored by as many statements whatever its number of files.
const MAX_STATEMENT_BYTES: u64 = 8 * 1024 * 1024;

/// What a row takes of [`MAX_STATEMENT_BYTES`] beside its texts: more than
/// its identifiers, its digest, and its numbers together.
const ROW_BYTES: u64 = 128;

/// The storing of a package in a new root.
pub(super) struct Storing {
    pub(super) tenant: TenantId,
    pub(super) actor: EventActor,
    pub(super) root: RootId,
}

impl Storing {
    /// Stores the package `read`: the root, its manifest, its parts, its
    /// assets, whose bytes `objects` holds by digest, its documents, and
    /// what its tests pin. Returns the events that record the documents, in
    /// their order.
    pub(super) async fn store(
        &self,
        transaction: &mut Transaction,
        read: &ReadPackage,
        objects: &BTreeMap<Vec<u8>, AssetObject>,
    ) -> Result<Vec<NewEvent>, ApiError> {
        let (tenant, root) = (self.tenant, self.root);
        roots::insert(transaction, tenant, root).await?;
        let manifest = stored_texts(&read.package, [MANIFEST]).await?.concat();
        insert_import(transaction, tenant, root, &manifest).await?;
        let assets = new_assets(read, objects)?;
        for batch in statements(&assets, |asset| asset.path.len()) {
            assets::insert(transaction, tenant, root, batch).await?;
        }
        let versions = self.number_documents(transaction, &read.documents).await?;
        let parts = read
            .parts
            .iter()
            .map(|(path, _)| (path.as_str(), PathHolder::Part));
        let assets = assets
            .iter()
            .map(|asset| (asset.path, PathHolder::Asset(asset.id)));
        let documents = read.documents.iter().zip(&versions);
        let documents =
            documents.map(|(document, (id, _))| (document.path.as_str(), PathHolder::Content(*id)));
        let holders: Vec<(&str, PathHolder)> = parts.chain(assets).chain(documents).collect();
        for batch in statements(&holders, |(path, _)| path.len()) {
            roots::insert_paths(transaction, tenant, root, batch).await?;
        }
        self.store_parts(transaction, read).await?;
        self.store_versions(transaction, read, &versions).await?;
        let topics: Vec<(Uuid, &str)> = read
            .documents
            .iter()
            .zip(&versions)
            .filter_map(|(document, (id, _))| Some((*id, document.topic.as_deref()?)))
            .collect();
        let events = read
            .documents
            .iter()
            .zip(&versions)
            .map(|(document, (id, version))| {
                let id = ContentId {
                    kind: document.kind,
                    uuid: *id,
                };
                versions::versioned_event(self.actor, id, *version)
            })
            .collect();
        let stored: BTreeMap<PackagePath, (Uuid, i32)> = read
            .documents
            .iter()
            .map(|document| document.path.clone())
            .zip(versions)
            .collect();
        self.store_modules(transaction, &read.package, &stored)
            .await?;
        self.store_pins(transaction, &read.package, &stored).await?;
        // Last, since no other request gives a topic until this one ends.
        let batches = statements(&topics, |(_, topic)| 2 * topic.len());
        topics::give_missing(transaction, tenant, &batches).await?;
        Ok(events)
    }

    /// The content object and the number of the version that each of
    /// `documents` is stored as: the next version of the object of its kind
    /// with its QTI identifier, or the first of a new object, which is
    /// stored.
    async fn number_documents(
        &self,
        transaction: &mut Transaction,
        documents: &[PackagedDocument],
    ) -> Result<Vec<(Uuid, i32)>, ApiError> {
        // Imports that version the same content objects take their QTI
        // identifiers together, which orders them, so that two of them
        // cannot each wait for the other.
        let identifiers: Vec<LockKey<'_>> = documents
            .iter()
            .map(|document| {
                LockKey::QtiIdentifier(self.tenant, document.kind.noun(), &document.qti_identifier)
            })
            .collect();
        locks::lock(transaction, &identifiers, LockMode::Exclusive).await?;
        let declared: Vec<(ContentKind, &Identifier)> = documents
            .iter()
            .map(|document| (document.kind, &document.qti_identifier))
            .collect();
        let found = versions::list_by_qti_identifiers(transaction, &declared).await?;
        let ids: Vec<Uuid> = found.values().copied().collect();
        locks::lock_content_objects(transaction, &ids, LockMode::Shared).await?;
        // An object a deletion removed before it was locked has no version,
        // and is created anew.
        let numbers = versions::take_numbers(transaction, &ids).await?;
        let mut new = Vec::new();
        let mut versions = Vec::with_capacity(documents.len());
        for document in documents {
            let declared = (document.kind.noun(), document.qti_identifier.to_string());
            let next = found
                .get(&declared)
                .and_then(|id| Some((*id, *numbers.get(id)?)));
            versions.push(next.unwrap_or_else(|| {
                let id = ContentId::generate(document.kind);
                new.push(NewObject {
                    id,
                    qti_identifier: &document.qti_identifier,
                    title: &document.title,
                    item: document.item.as_ref(),
                });
                (id.uuid, 1)
            }));
        }
        let text =
            |object: &NewObject<'_>| object.qti_identifier.as_str().len() + object.title.len();
        for batch in statements(&new, text) {
            versions::insert_objects(transaction, self.tenant, batch).await?;
        }
        Ok(versions)
    }

    /// Stores the parts of the package `read`, whose paths the root holds.
    async fn store_parts(
        &self,
        transaction: &mut Transaction,
        read: &ReadPackage,
    ) -> Result<(), ApiError> {
        let size = |(path, file): &(PackagePath, PackagedFile)| stored_size(path, file);
        for batch in batches(&read.parts, MAX_STATEMENT_BYTES, size) {
            let files: Vec<PackagedFile> = batch.iter().map(|(_, file)| file.clone()).collect();
            let expanded: Vec<Bytes> =
                blocking::run(move || Ok(files.iter().map(PackagedFile::bytes).collect())).await?;
            let parts: Vec<(&str, Bytes)> = batch
                .iter()
                .map(|(path, _)| path.as_str())
                .zip(expanded)
                .collect();
            parts::insert(transaction, self.tenant, self.root, &parts).await?;
        }
        Ok(())
    }

    /// Stores each document of the package `read` as the version of the
    /// content object `versions` gives it, in their order.
    async fn store_versions(
        &self,
        transaction: &mut Transaction,
        read: &ReadPackage,
        versions: &[(Uuid, i32)],
    ) -> Result<(), ApiError> {
        let documents: Vec<(&PackagedDocument, (Uuid, i32))> = read
            .documents
            .iter()
            .zip(versions.iter().copied())
            .collect();
        let size = |(document, _): &(&PackagedDocument, (Uuid, i32))| {
            let file = read.package.file(document.path.as_str());
            file.map_or(0, |file| stored_size(&document.path, file))
        };
        for batch in batches(&documents, MAX_STATEMENT_BYTES, size) {
            let paths = batch.iter().map(|(document, _)| document.path.as_str());
            let texts = stored_texts(&read.package, paths).await?;
            let stored: Vec<NumberedVersion<'_>> = batch
                .iter()
                .zip(&texts)
                .map(|((document, (id, version)), text)| NumberedVersion {
                    id: *id,
                    version: *version,
                    path: document.path.as_str(),
                    new: NewVersion {
                        title: &document.title,
                        item: document.item.clone(),
                        scorers: document.scorers.clone(),
                        document: text,
                        references: references(&read.package, &document.path),
                        imported: true,
                    },
                })
                .collect();
            versions::insert_versions(transaction, self.tenant, self.root, &stored).await?;
        }
        Ok(())
    }

    /// Stores the module locations of the items of `package`, whose
    /// versions `stored` holds by path.
    async fn store_modules(
        &self,
        transaction: &mut Transaction,
        package: &Package,
        stored: &BTreeMap<PackagePath, (Uuid, i32)>,
    ) -> Result<(), ApiError> {
        let mut named = Vec::new();
        for (path, item) in package.items() {
            let version = stored_version(stored, path)?;
            named.extend(item.modules.iter().map(|module| (version, module)));
        }
        let text = |(_, (module, locations)): &((Uuid, i32), (&Identifier, &ModuleLocations))| {
            [&locations.primary, &locations.fallback]
                .into_iter()
                .flatten()
                .map(|location| location.file.as_str().len())
                .sum::<usize>()
                + module.as_str().len()
        };
        for batch in statements(&named, text) {
            modules::insert(transaction, self.tenant, batch.iter().copied()).await?;
        }
        Ok(())
    }

    /// Stores what each test of `package` pins among the versions `stored`
    /// holds by path.
    ///
    /// # Errors
    ///
    /// Refuses a test whose adaptive sections name a file that their CAT
    /// engines cannot be sent.
    async fn store_pins(
        &self,
        transaction: &mut Transaction,
        package: &Package,
        stored: &BTreeMap<PackagePath, (Uuid, i32)>,
    ) -> Result<(), ApiError> {
        let mut tests = Vec::new();
        let mut items = Vec::new();
        let mut documents = Vec::new();
        let mut adaptive = Vec::new();
        for packaged in package.tests() {
            let path = &packaged.source.path;
            let (id, version) = stored_version(stored, path)?;
            let test = (TestId::from(id), version);
            tests.push(test);
            let pins = test_pins(package, packaged, stored)?;
            items.extend(pins.items.into_iter().map(|item| (test, item)));
            documents.extend(pins.documents.into_iter().map(|pinned| (test, pinned)));
            adaptive.extend(test_content::adaptive_sections_among(
                &self.at(path.as_str()),
                &packaged.test,
                |path| {
                    let section = package.sections().get(path)?;
                    Some((self.at(path), &section.section))
                },
            ));
        }
        for batch in statements(&items, |(_, (path, item))| {
            path.len() + item.reference.as_str().len()
        }) {
            pins::insert_items(transaction, self.tenant, batch).await?;
        }
        for batch in statements(&documents, |(_, (path, _))| path.len()) {
            pins::insert_documents(transaction, self.tenant, batch).await?;
        }
        pins::update_scorers(transaction, &tests, &items).await?;
        section_files::refuse_unsendable_files(transaction, &adaptive).await
    }

    /// The location of `path` in the root.
    fn at(&self, path: &str) -> Location {
        Location {
            root: self.root,
            path: path.to_owned(),
        }
    }
}

/// The assets of the package `read` as rows, with new identifiers, their
/// bytes held by `objects`, by digest.
fn new_assets<'r>(
    read: &'r ReadPackage,
    objects: &'r BTreeMap<Vec<u8>, AssetObject>,
) -> Result<Vec<NewAsset<'r>>, ApiError> {
    read.assets
        .iter()
        .map(|asset| {
            let object = objects.get(&asset.digest).ok_or_else(|| {
                ApiError::internal("an asset of a package has no object of its bytes", [])
            })?;
            Ok(NewAsset {
                id: AssetId::generate(),
                path: &asset.path,
                object,
                media_type: assets::media_type(&asset.path),
                // A file of a package is at most 100 MB.
                size: i64::try_from(asset.file.size()).unwrap_or(i64::MAX),
                image: asset.image.as_ref(),
            })
        })
        .collect()
}

/// What the row holding `file`, the file at `path`, takes of
/// [`MAX_STATEMENT_BYTES`].
fn stored_size(path: &PackagePath, file: &PackagedFile) -> u64 {
    let path = u64::try_from(path.as_str().len()).unwrap_or(u64::MAX);
    file.size().saturating_add(path).saturating_add(ROW_BYTES)
}

/// Records that the package whose manifest is `manifest` created `root`.
async fn insert_import(
    transaction: &mut Transaction,
    tenant: TenantId,
    root: RootId,
    manifest: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO package_imports (tenant_id, root_id, manifest) VALUES ($1, $2, $3)")
        .bind(tenant.uuid())
        .bind(root.uuid())
        .bind(manifest)
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

/// What the test `packaged` of `package` pins among the versions `stored`
/// holds by path: the item of each item reference of the test and of the
/// section documents it refers to, at any depth, those section documents,
/// and the stimuli of the items.
fn test_pins(
    package: &Package,
    packaged: &PackagedTest,
    stored: &BTreeMap<PackagePath, (Uuid, i32)>,
) -> Result<Pins, ApiError> {
    let mut item_paths: Vec<(&Identifier, &PackagePath)> = packaged.item_paths.iter().collect();
    let mut documents = BTreeMap::new();
    let mut met = BTreeSet::new();
    let mut pending: Vec<&PackagePath> = packaged.section_paths.values().collect();
    while let Some(path) = pending.pop() {
        if !met.insert(path) {
            continue;
        }
        let section = package
            .sections()
            .get(path)
            .ok_or_else(|| unresolved("section", path))?;
        documents.insert(path.as_str().to_owned(), stored_version(stored, path)?);
        item_paths.extend(&section.item_paths);
        pending.extend(section.section_paths.values());
    }
    let mut pins = Pins::default();
    for (reference, path) in item_paths {
        let (item, version) = stored_version(stored, path)?;
        let pinned = PinnedItem {
            reference: reference.clone(),
            item: ItemId::from(item),
            version,
        };
        pins.items.push((path.as_str().to_owned(), pinned));
        let packaged = package
            .items()
            .get(path)
            .ok_or_else(|| unresolved("item", path))?;
        for stimulus in packaged.stimulus_paths.values() {
            documents.insert(
                stimulus.as_str().to_owned(),
                stored_version(stored, stimulus)?,
            );
        }
    }
    pins.documents = documents;
    Ok(pins)
}

/// The paths of the content that the document of `package` at `path` refers
/// to: the stimuli of an item, and the items and sections of a section
/// document.
fn references(package: &Package, path: &PackagePath) -> BTreeSet<String> {
    let item = package.items().get(path);
    let section = package.sections().get(path);
    let stimuli = item
        .into_iter()
        .flat_map(|item| item.stimulus_paths.values());
    let members = section.into_iter().flat_map(|section| {
        section
            .item_paths
            .values()
            .chain(section.section_paths.values())
    });
    let paths = stimuli.chain(members);
    paths.map(|path| path.as_str().to_owned()).collect()
}

/// The content object and the version stored for the document at `path`.
fn stored_version(
    stored: &BTreeMap<PackagePath, (Uuid, i32)>,
    path: &PackagePath,
) -> Result<(Uuid, i32), ApiError> {
    stored
        .get(path)
        .copied()
        .ok_or_else(|| unresolved("document", path))
}

/// The failure of a reference of a package that reading resolved to the
/// `kind` at `path`, which the package does not hold.
fn unresolved(kind: &str, path: &PackagePath) -> ApiError {
    ApiError::internal(
        "a reference of a package that reading resolved names nothing the package holds",
        [("kind", json!(kind)), ("path", json!(path.as_str()))],
    )
}

/// The text of each of `documents`, files of a package by their paths, which
/// reading the package read as text, expanded off the asynchronous runtime's
/// workers.
async fn stored_texts(
    package: &Package,
    documents: impl IntoIterator<Item = &str>,
) -> Result<Vec<String>, ApiError> {
    let files: Vec<(String, Option<PackagedFile>)> = documents
        .into_iter()
        .map(|path| (path.to_owned(), package.file(path).cloned()))
        .collect();
    blocking::run(move || {
        files
            .into_iter()
            .map(|(path, file)| {
                file.and_then(|file| String::from_utf8(file.bytes().into()).ok())
                    .ok_or_else(|| {
                        ApiError::internal(
                            "a file a package read as text is not text",
                            [("file", json!(path))],
                        )
                    })
            })
            .collect()
    })
    .await
}

/// The slices of `rows` that one statement each stores, `text` giving the
/// length of a row's texts.
fn statements<T>(rows: &[T], text: impl Fn(&T) -> usize) -> Vec<&[T]> {
    batches(rows, MAX_STATEMENT_BYTES, |row| {
        u64::try_from(text(row))
            .unwrap_or(u64::MAX)
            .saturating_add(ROW_BYTES)
    })
}
