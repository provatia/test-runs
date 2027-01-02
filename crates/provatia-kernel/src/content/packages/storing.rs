//! Storing a package that was read in a new root, in one transaction: each of
//! its documents that is not as the tenant has it already as a version of its
//! content object, its assets, and what its tests pin.

use std::collections::{BTreeMap, BTreeSet};

use provatia_api::capped;
use provatia_qti::Identifier;
use provatia_qti_package::{MANIFEST, ModuleLocations, Package, PackagePath, PackagedTest};
use serde_json::json;
use uuid::Uuid;

use super::batches;
use super::presented::presented;
use super::reading::{PackagedDocument, Reached, ReadPackage, StoredText};
use crate::api::blocking;
use crate::api::problem::{ApiError, IdentifierInUse};
use crate::content::assets::{self, NewAsset};
use crate::content::pins::{self, PinnedItem, Pins};
use crate::content::presented::Presented;
use crate::content::roots::PathHolder;
use crate::content::versions::{self, NewObject, NewVersion, NumberedVersion};
use crate::content::{Location, modules, roots, section_files, test_content, topics};
use crate::database::Transaction;
use crate::id::{ContentId, ContentKind, ItemId, RootId, TenantId, TestId};
use crate::storage::AssetObject;

/// The bytes of the rows that one statement of an import stores: 8 MiB, or
/// one row of more. A package of fewer bytes is stored by as many statements
/// whatever its number of files.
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

/// A document of a package, and what it presents.
type Presenting<'p> = (&'p PackagedDocument, Presented);

/// The storing of a package in a new root.
pub(super) struct Storing {
    pub(super) tenant: TenantId,
    pub(super) root: RootId,
}

impl Storing {
    /// Stores the package `read`: the root, its manifest, its assets, whose
    /// bytes `objects` holds by digest, its documents, and what its tests pin.
    pub(super) async fn store(
        &self,
        transaction: &mut Transaction,
        read: &ReadPackage,
        objects: &BTreeMap<Vec<u8>, AssetObject>,
    ) -> Result<(), ApiError> {
        let (tenant, root) = (self.tenant, self.root);
        roots::insert(transaction, tenant, root).await?;
        let manifest = StoredText::of(&read.package, MANIFEST, None)?;
        let manifest = stored_texts(vec![manifest]).await?.concat();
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
        let presented = presented(read, &next);
        let unchanged = self.unchanged(transaction, read, &next, &presented).await?;
        if !read.new_versions {
            refuse_in_use(transaction, &read.documents, &next, &unchanged).await?;
        }
        let versions = next.into_iter().enumerate().map(|(place, (id, next))| {
            let unchanged = unchanged.get(&place).copied();
            (id, unchanged.unwrap_or(next))
        });
        let versions: Vec<(Uuid, i32)> = versions.collect();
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
        let holders: Vec<(&str, PathHolder)> = assets.chain(documents).collect();
        for batch in statements(&holders, |(path, _)| path.len()) {
            roots::insert_paths(transaction, tenant, root, batch).await?;
        }
        let documents = read.documents.iter().zip(presented);
        let new: Vec<(Presenting<'_>, (Uuid, i32))> = documents
            .zip(versions.iter().copied())
            .enumerate()
            .filter(|(place, _)| !unchanged.contains_key(place))
            .map(|(_, stored)| stored)
            .collect();
        self.store_versions(transaction, &read.package, &new)
            .await?;
        let new = new.iter().map(|((document, _), _)| &document.path);
        let new: BTreeSet<&PackagePath> = new.collect();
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

    /// Stores each of `documents`, of `package`, with what it presents, as the
    /// version of the content object beside it.
    async fn store_versions(
        &self,
        transaction: &mut Transaction,
        package: &Package,
        documents: &[(Presenting<'_>, (Uuid, i32))],
    ) -> Result<(), ApiError> {
        let size = |((document, _), _): &(Presenting<'_>, (Uuid, i32))| {
            let text = document.path.as_str().len() + document.text.length();
            ROW_BYTES + u64::try_from(text).unwrap_or(u64::MAX - ROW_BYTES)
        };
        for batch in batches(documents, MAX_STATEMENT_BYTES, size) {
            let texts = batch.iter().map(|((document, _), _)| document.text.clone());
            let texts = stored_texts(texts.collect()).await?;
            let stored: Vec<NumberedVersion<'_>> = batch
                .iter()
                .zip(&texts)
                .map(
                    |(((document, presented), (id, version)), text)| NumberedVersion {
                        id: *id,
                        version: *version,
                        path: document.path.as_str(),
                        new: NewVersion {
                            title: &document.title,
                            item: document.item.clone(),
                            scorers: document.scorers.clone(),
                            document: text,
                            presented: presented.clone(),
                            measure: document.measure,
                            references: references(package, &document.path)
                                .into_iter()
                                .map(|path| path.as_str().to_owned())
                                .collect(),
                            imported: true,
                        },
                    },
                )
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

/// Refuses `documents` where one that is not among those `unchanged`, by its
/// place, would be a version after the first of the content object that `next`
/// gives it with the number of its next version. Those listed first are what
/// tells two packages apart best: a test is titled for what it examines, and a
/// question often for its number.
async fn refuse_in_use(
    transaction: &mut Transaction,
    documents: &[PackagedDocument],
    next: &[(Uuid, i32)],
    unchanged: &BTreeMap<usize, i32>,
) -> Result<(), ApiError> {
    let in_use = documents.iter().zip(next).enumerate();
    let mut in_use: Vec<_> = in_use
        .filter(|(place, (_, (_, next)))| *next > 1 && !unchanged.contains_key(place))
        .collect();
    in_use.sort_by_key(|(_, (document, _))| match document.kind {
        ContentKind::Test => 0,
        ContentKind::Section => 1,
        ContentKind::Item => 2,
        ContentKind::Stimulus => 3,
    });
    let (listed, omitted) = capped(in_use.into_iter().map(|(_, (document, (id, next)))| {
        let content = ContentId {
            kind: document.kind,
            uuid: *id,
        };
        (document, (content, next - 1))
    }));
    if listed.is_empty() {
        return Ok(());
    }
    let latest: Vec<(Uuid, i32)> = (listed
        .iter()
        .map(|(_, (content, version))| (content.uuid, *version)))
    .collect();
    let titles = versions::list_titles(transaction, &latest).await?;
    let mut titles: BTreeMap<Uuid, String> = titles
        .into_iter()
        .map(|(id, _, title)| (id, title))
        .collect();
    let count = listed.len() + omitted;
    let listed = listed
        .into_iter()
        .map(|(document, (content, version))| IdentifierInUse {
            file: document.path.as_str().to_owned(),
            qti_identifier: document.qti_identifier.to_string(),
            title: document.title.clone(),
            content,
            content_title: titles.remove(&content.uuid).unwrap_or_default(),
            version,
        });
    Err(ApiError::identifiers_in_use(listed.collect(), count))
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

/// Each of `texts`, read off the asynchronous runtime's workers.
async fn stored_texts(texts: Vec<StoredText>) -> Result<Vec<String>, ApiError> {
    blocking::run(move || texts.iter().map(StoredText::read).collect()).await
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
