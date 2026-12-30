//! Storing a package that was read in a new root, in one transaction: each of
//! its documents that is not as the tenant has it already as a version of its
//! content object, its parts, its assets, and what its tests pin.

use std::collections::{BTreeMap, BTreeSet};

use axum::body::Bytes;
use provatia_qti::Identifier;
use provatia_qti_package::{
    MANIFEST, ModuleLocations, Package, PackagePath, PackagedFile, PackagedTest,
};
use serde_json::json;
use uuid::Uuid;

use super::batches;
use super::reading::{PackagedDocument, Reached, ReadPackage};
use crate::api::blocking;
use crate::api::problem::ApiError;
use crate::content::assets::{self, NewAsset};
use crate::content::pins::{self, PinnedItem, Pins};
use crate::content::roots::PathHolder;
use crate::content::versions::{self, NewObject, NewVersion, NumberedVersion};
use crate::content::{Location, modules, parts, roots, section_files, test_content, topics};
use crate::database::Transaction;
use crate::id::{ContentId, ItemId, RootId, TenantId, TestId};
use crate::storage::AssetObject;

/// The bytes of the rows that one statement of an import stores: 8 MiB, or
/// one row of more, such as a document of up to 100 MB. A package of fewer
/// bytes is stored by as many statements whatever its number of files.
const MAX_STATEMENT_BYTES: u64 = 8 * 1024 * 1024;

/// What a row takes of [`MAX_STATEMENT_BYTES`] beside its texts: more than
/// its identifiers, its digest, and its numbers together.
const ROW_BYTES: u64 = 128;

/// The version that each document of a package is, by path, and the paths of
/// those that the import stores.
type Stored<'p> = (
    &'p BTreeMap<PackagePath, (Uuid, i32)>,
    &'p BTreeSet<&'p PackagePath>,
);

/// The storing of a package in a new root.
pub(super) struct Storing {
    pub(super) tenant: TenantId,
    pub(super) root: RootId,
}

impl Storing {
    /// Stores the package `read`: the root, its manifest, its parts, its
    /// assets, whose bytes `objects` holds by digest, its documents, and
    /// what its tests pin.
    pub(super) async fn store(
        &self,
        transaction: &mut Transaction,
        read: &ReadPackage,
        objects: &BTreeMap<Vec<u8>, AssetObject>,
    ) -> Result<(), ApiError> {
        let (tenant, root) = (self.tenant, self.root);
        roots::insert(transaction, tenant, root).await?;
        let manifest = stored_texts(&read.package, [MANIFEST]).await?.concat();
        insert_import(transaction, tenant, root, &manifest).await?;
        let assets = new_assets(read, objects)?;
        let text = |asset: &NewAsset<'_>| {
            let loads = asset.loads.into_iter().flatten();
            asset.path.len() + loads.map(|file| file.as_str().len() + 1).sum::<usize>()
        };
        for batch in statements(&assets, text) {
            assets::insert(transaction, tenant, root, batch).await?;
        }
        let next = self.number_documents(transaction, &read.documents).await?;
        let unchanged = self.unchanged(transaction, read, &next).await?;
        let versions = next.into_iter().enumerate().map(|(place, (id, next))| {
            let unchanged = unchanged.get(&place).copied();
            (id, unchanged.unwrap_or(next))
        });
        let versions: Vec<(Uuid, i32)> = versions.collect();
        let parts = read
            .parts
            .iter()
            .map(|(path, _)| (path.as_str(), PathHolder::Part));
        let assets = assets.iter().map(|asset| {
            (
                asset.path,
                PathHolder::Asset(assets::id_at(root, asset.path)),
            )
        });
        let documents = read.documents.iter().zip(&versions).enumerate();
        let documents = documents.map(|(place, (document, (id, version)))| {
            let holder = if unchanged.contains_key(&place) {
                PathHolder::Unchanged(*id, *version)
            } else {
                PathHolder::Content(*id)
            };
            (document.path.as_str(), holder)
        });
        let holders: Vec<(&str, PathHolder)> = parts.chain(assets).chain(documents).collect();
        for batch in statements(&holders, |(path, _)| path.len()) {
            roots::insert_paths(transaction, tenant, root, batch).await?;
        }
        self.store_parts(transaction, read).await?;
        let new: Vec<(&PackagedDocument, (Uuid, i32))> = read
            .documents
            .iter()
            .zip(versions.iter().copied())
            .enumerate()
            .filter(|(place, _)| !unchanged.contains_key(place))
            .map(|(_, stored)| stored)
            .collect();
        self.store_versions(transaction, &read.package, &new)
            .await?;
        let new: BTreeSet<&PackagePath> = new.iter().map(|(document, _)| &document.path).collect();
        let topics: Vec<(Uuid, &str)> = read
            .documents
            .iter()
            .zip(&versions)
            .filter_map(|(document, (id, _))| Some((*id, document.topic.as_deref()?)))
            .collect();
        let stored: BTreeMap<PackagePath, (Uuid, i32)> = read
            .documents
            .iter()
            .map(|document| document.path.clone())
            .zip(versions)
            .collect();
        self.store_modules(transaction, &read.package, (&stored, &new))
            .await?;
        self.store_pins(transaction, &read.package, (&stored, &new))
            .await?;
        // Last, since no other request gives a topic until this one ends.
        let batches = statements(&topics, |(_, topic)| 2 * topic.len());
        topics::give_missing(transaction, tenant, &batches).await?;
        Ok(())
    }

    /// The content object of each of `documents`, in their order, that of its
    /// kind with its QTI identifier or a new one, which is stored, and the
    /// number of its next version.
    async fn number_documents(
        &self,
        transaction: &mut Transaction,
        documents: &[PackagedDocument],
    ) -> Result<Vec<(Uuid, i32)>, sqlx::Error> {
        let objects = documents.iter().map(|document| NewObject {
            id: ContentId::generate(document.kind),
            qti_identifier: &document.qti_identifier,
            title: &document.title,
            item: document.item.as_ref(),
        });
        let mut objects: Vec<(usize, NewObject<'_>)> = objects.enumerate().collect();
        // Every import takes its objects in this order, so that two of the
        // same objects cannot each wait for the other.
        objects.sort_unstable_by_key(|(_, object)| (object.id.kind, object.qti_identifier));
        let (places, objects): (Vec<usize>, Vec<NewObject<'_>>) = objects.into_iter().unzip();
        let text =
            |object: &NewObject<'_>| object.qti_identifier.as_str().len() + object.title.len();
        let mut stored = Vec::with_capacity(objects.len());
        for batch in statements(&objects, text) {
            stored.extend(versions::store_objects(transaction, self.tenant, batch).await?);
        }
        let versions: BTreeMap<usize, (Uuid, i32)> = places.into_iter().zip(stored).collect();
        Ok(versions.into_values().collect())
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

    /// Stores each of `documents`, of `package`, as the version of the content
    /// object beside it.
    async fn store_versions(
        &self,
        transaction: &mut Transaction,
        package: &Package,
        documents: &[(&PackagedDocument, (Uuid, i32))],
    ) -> Result<(), ApiError> {
        let size = |(document, _): &(&PackagedDocument, (Uuid, i32))| {
            let file = package.file(document.path.as_str());
            file.map_or(0, |file| stored_size(&document.path, file))
        };
        for batch in batches(documents, MAX_STATEMENT_BYTES, size) {
            let paths = batch.iter().map(|(document, _)| document.path.as_str());
            let texts = stored_texts(package, paths).await?;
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
                        measure: document.measure,
                        references: references(package, &document.path)
                            .into_iter()
                            .map(|path| path.as_str().to_owned())
                            .collect(),
                        imported: true,
                    },
                })
                .collect();
            versions::insert_versions(transaction, self.tenant, self.root, &stored).await?;
        }
        Ok(())
    }

    /// Stores the module locations of the items of `package` at the paths
    /// `new`, whose versions `stored` holds by path.
    async fn store_modules(
        &self,
        transaction: &mut Transaction,
        package: &Package,
        (stored, new): Stored<'_>,
    ) -> Result<(), ApiError> {
        let mut named = Vec::new();
        let items = package.items().iter();
        for (path, item) in items.filter(|(path, _)| new.contains(path)) {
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

    /// Stores what each test of `package` at the paths `new` pins among the
    /// versions `stored` holds by path.
    ///
    /// # Errors
    ///
    /// Refuses a test whose adaptive sections name a file that their CAT
    /// engines cannot be sent.
    async fn store_pins(
        &self,
        transaction: &mut Transaction,
        package: &Package,
        (stored, new): Stored<'_>,
    ) -> Result<(), ApiError> {
        let mut tests = Vec::new();
        let mut items = Vec::new();
        let mut documents = Vec::new();
        let mut adaptive = Vec::new();
        let packaged = package.tests().iter();
        for packaged in packaged.filter(|test| new.contains(&test.source.path)) {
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
        section_files::withhold(transaction, &adaptive).await
    }

    /// The location of `path` in the root.
    fn at(&self, path: &str) -> Location {
        Location {
            root: self.root,
            path: path.to_owned(),
        }
    }
}

/// The assets of the package `read` as rows, their bytes held by `objects`, by
/// digest.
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
                path: &asset.path,
                object,
                media_type: assets::media_type(&asset.path),
                // A file of a package is at most 100 MB.
                size: i64::try_from(asset.file.size()).unwrap_or(i64::MAX),
                image: asset.image.as_ref(),
                loads: read.package.stylesheets().get(asset.path.as_str()),
                withheld: asset.withheld,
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
pub(super) fn test_pins(
    package: &Package,
    packaged: &PackagedTest,
    stored: &BTreeMap<PackagePath, (Uuid, i32)>,
) -> Result<Pins, ApiError> {
    let reached = Reached::from(package, &packaged.item_paths, &packaged.section_paths);
    let documents = reached.stimuli(package).into_iter().chain(reached.sections);
    let items = reached.items.into_iter().map(|(reference, path)| {
        let (item, version) = stored_version(stored, path)?;
        let pinned = PinnedItem {
            reference: reference.clone(),
            item: ItemId::from(item),
            version,
        };
        Ok((path.as_str().to_owned(), pinned))
    });
    let documents =
        documents.map(|path| Ok((path.as_str().to_owned(), stored_version(stored, path)?)));
    Ok(Pins {
        items: items.collect::<Result<_, ApiError>>()?,
        documents: documents.collect::<Result<_, ApiError>>()?,
    })
}

/// The paths of the content that the document of `package` at `path` refers
/// to: the stimuli of an item, and the items and sections of a section
/// document.
pub(super) fn references<'p>(
    package: &'p Package,
    path: &PackagePath,
) -> BTreeSet<&'p PackagePath> {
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
    stimuli.chain(members).collect()
}

/// The content object and the version stored for the document at `path`.
fn stored_version(
    stored: &BTreeMap<PackagePath, (Uuid, i32)>,
    path: &PackagePath,
) -> Result<(Uuid, i32), ApiError> {
    stored.get(path).copied().ok_or_else(|| {
        ApiError::internal(
            "a reference of a package that reading resolved names nothing the package holds",
            [("path", json!(path.as_str()))],
        )
    })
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
pub(super) fn statements<T>(rows: &[T], text: impl Fn(&T) -> usize) -> Vec<&[T]> {
    batches(rows, MAX_STATEMENT_BYTES, |row| {
        u64::try_from(text(row))
            .unwrap_or(u64::MAX)
            .saturating_add(ROW_BYTES)
    })
}
