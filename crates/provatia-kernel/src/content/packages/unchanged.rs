//! Which documents of a package the tenant holds already, so that an import
//! stores no version of them.
//!
//! A document is unchanged when the latest version of its content object has
//! the same text, was stored at the path that the package has it at, or at the
//! end of that path below a directory, as an export places it, and finds the
//! same by each reference: files of the same bytes, items, sections, and
//! stimuli that are unchanged themselves, and for a test, what that version
//! pins.

use std::collections::{BTreeMap, BTreeSet};

use provatia_qti_package::{AssetReference, PackagePath, PackagedFile};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::reading::{PackagedDocument, ReadPackage};
use super::storing::{Storing, references, statements, test_pins};
use crate::api::blocking;
use crate::api::problem::ApiError;
use crate::content::{Location, assets, pins, versions};
use crate::database::Transaction;
use crate::id::{ContentKind, RootId, TestId};

/// The latest version of a content object, of the text of a document of the
/// package.
struct Latest {
    /// The number of the version.
    version: i32,
    /// Where it was stored.
    location: Location,
    /// The directory of the package below which the package holds the document
    /// at the path of `location`, with its slash; empty for the package itself.
    directory: String,
}

/// A reference of the package: the place of the document that refers, that of
/// the one it refers to, and where the latest version of the first finds the
/// second.
type Referring = (usize, usize, Option<(RootId, String)>);

impl Latest {
    /// Where the version finds what the document finds at `path` of the
    /// package, or `None` for what lies beside the directory.
    fn finds(&self, path: &PackagePath) -> Option<(RootId, String)> {
        let path = path.as_str().strip_prefix(&self.directory)?;
        Some((self.location.root, path.to_owned()))
    }
}

impl Storing {
    /// The number of the version that each document of the package `read` is
    /// already, by its place among them, given in `next` the content object of
    /// each and the number of its next version. The transaction holds the
    /// objects, and the root holds the assets of the package.
    pub(super) async fn unchanged(
        &self,
        transaction: &mut Transaction,
        read: &ReadPackage,
        next: &[(Uuid, i32)],
    ) -> Result<BTreeMap<usize, i32>, ApiError> {
        let mut latest = list_of_same_text(transaction, read, next).await?;
        for place in self.with_other_files(transaction, read, &latest).await? {
            latest.remove(&place);
        }
        without_other_references(transaction, read, next, &mut latest).await?;
        without_other_pins(transaction, read, next, &mut latest).await?;
        Ok(latest
            .into_iter()
            .map(|(place, latest)| (place, latest.version))
            .collect())
    }

    /// The places of the documents of `latest` that name a file, or whose
    /// stylesheets or modules may load one, of other bytes or of another media
    /// type than their latest version does.
    async fn with_other_files(
        &self,
        transaction: &mut Transaction,
        read: &ReadPackage,
        latest: &BTreeMap<usize, Latest>,
    ) -> Result<BTreeSet<usize>, ApiError> {
        let mut other = BTreeSet::new();
        let mut named: Vec<(i32, &str, (RootId, String))> = Vec::new();
        // The documents that may load any file of their root, by the root of
        // their latest version.
        let mut loading: BTreeMap<RootId, Vec<usize>> = BTreeMap::new();
        for (place, latest) in latest {
            let Some(document) = read.documents.get(*place) else {
                continue;
            };
            let Some(files) = Files::of(read, document) else {
                if latest.directory.is_empty() {
                    let of_root = loading.entry(latest.location.root).or_default();
                    of_root.push(*place);
                } else {
                    other.insert(*place);
                }
                continue;
            };
            for path in files.0 {
                match (i32::try_from(*place), latest.finds(path)) {
                    (Ok(number), Some(found)) => named.push((number, path.as_str(), found)),
                    _ => drop(other.insert(*place)),
                }
            }
        }
        let text = |(_, path, (_, found)): &(i32, &str, (RootId, String))| path.len() + found.len();
        for batch in statements(&named, text) {
            let places = assets::list_differing(transaction, self.root, batch).await?;
            other.extend(places.into_iter().filter_map(|it| usize::try_from(it).ok()));
        }
        let roots: Vec<RootId> = loading.keys().copied().collect();
        let same = assets::list_roots_of_same(transaction, self.root, &roots).await?;
        for (root, places) in loading {
            if !same.contains(&root) {
                other.extend(places);
            }
        }
        Ok(other)
    }
}

/// The files of the package that a document names, and those that the
/// stylesheets among them load.
struct Files<'p>(BTreeSet<&'p PackagePath>);

impl<'p> Files<'p> {
    /// Those of `document` of the package `read`, or `None` for one that names
    /// a module or a web page, which may load any file of the package.
    fn of(read: &'p ReadPackage, document: &PackagedDocument) -> Option<Self> {
        let package = &read.package;
        let path = &document.path;
        let named: &[AssetReference] = match document.kind {
            ContentKind::Item => {
                let item = package.items().get(path)?;
                if !item.modules.is_empty() {
                    return None;
                }
                &item.assets
            }
            ContentKind::Section => &package.sections().get(path)?.assets,
            ContentKind::Stimulus => &package.stimuli().get(path)?.assets,
            ContentKind::Test => {
                let mut tests = package.tests().iter();
                &tests.find(|test| test.source.path == *path)?.assets
            }
        };
        let mut files = BTreeSet::new();
        let mut pending: Vec<&PackagePath> = named.iter().map(|asset| &asset.path).collect();
        while let Some(file) = pending.pop() {
            if !files.insert(file) {
                continue;
            }
            match package.stylesheets().get(file) {
                Some(loaded) => pending.extend(loaded),
                None if assets::loads_others(file.as_str()) => return None,
                None => {}
            }
        }
        Some(Self(files))
    }
}

/// The latest version of the content object of each document of the package
/// `read`, by its place among them, where it has the document's text and was
/// stored at the end of its path. A document that reads parts is none of
/// them, since those of its latest version are not compared.
async fn list_of_same_text(
    transaction: &mut Transaction,
    read: &ReadPackage,
    next: &[(Uuid, i32)],
) -> Result<BTreeMap<usize, Latest>, ApiError> {
    let known: Vec<(usize, PackagedFile, (Uuid, i32))> = read
        .documents
        .iter()
        .zip(next)
        .enumerate()
        .filter(|(_, (document, (_, version)))| *version > 1 && !document.reads_parts)
        .filter_map(|(place, (document, (id, version)))| {
            let file = read.package.file(document.path.as_str())?.clone();
            Some((place, file, (*id, version - 1)))
        })
        .collect();
    let digests = blocking::run(move || {
        let digest = |(place, file, version): (usize, PackagedFile, _)| {
            (place, version, Sha256::digest(file.bytes()).to_vec())
        };
        Ok(known.into_iter().map(digest).collect::<Vec<_>>())
    })
    .await?;
    let mut latest = BTreeMap::new();
    let (places, versions): (Vec<usize>, Vec<_>) = digests
        .into_iter()
        .map(|(place, version, digest)| (place, (version, digest)))
        .unzip();
    let located = versions::list_of_text(transaction, &versions).await?;
    for (place, location) in places.into_iter().zip(located) {
        let (Some(document), Some((version, location))) = (read.documents.get(place), location)
        else {
            continue;
        };
        let directory = document.path.as_str().strip_suffix(&location.path);
        if let Some(directory) = directory.filter(|it| it.is_empty() || it.ends_with('/')) {
            let directory = directory.to_owned();
            let held = Latest {
                version,
                location,
                directory,
            };
            latest.insert(place, held);
        }
    }
    Ok(latest)
}

/// Takes from `latest` each item and section that refers to a document of the
/// package `read` that is not in it, or that finds another version there than
/// its own latest version does.
async fn without_other_references(
    transaction: &mut Transaction,
    read: &ReadPackage,
    next: &[(Uuid, i32)],
    latest: &mut BTreeMap<usize, Latest>,
) -> Result<(), ApiError> {
    let places: BTreeMap<&str, usize> = read
        .documents
        .iter()
        .enumerate()
        .map(|(place, document)| (document.path.as_str(), place))
        .collect();
    let mut references_of: Vec<Referring> = Vec::new();
    for (place, held) in &*latest {
        let Some(document) = read.documents.get(*place) else {
            continue;
        };
        for path in references(&read.package, &document.path) {
            if let Some(named) = places.get(path.as_str()) {
                references_of.push((*place, *named, held.finds(path)));
            }
        }
    }
    let found: Vec<(RootId, &str)> = references_of
        .iter()
        .filter_map(|(_, _, found)| found.as_ref())
        .map(|(root, path)| (*root, path.as_str()))
        .collect();
    let mut held = BTreeMap::new();
    for batch in statements(&found, |(_, path)| path.len()) {
        for version in versions::list_by_paths(transaction, batch).await? {
            held.insert((version.held_root, version.held_path), version.stored.key());
        }
    }
    // One that changed changes those that refer to it, at any depth.
    loop {
        let others: BTreeSet<usize> = references_of
            .iter()
            .filter(|(place, _, _)| latest.contains_key(place))
            .filter(|(_, named, found)| {
                let now = latest.get(named).zip(next.get(*named));
                let now = now.map(|(latest, (id, _))| (*id, latest.version));
                let before = found.as_ref().and_then(|found| held.get(found));
                now.is_none() || now != before.copied()
            })
            .map(|(place, _, _)| *place)
            .collect();
        if others.is_empty() {
            return Ok(());
        }
        latest.retain(|place, _| !others.contains(place));
    }
}

/// Takes from `latest` each test of the package `read` that pins another
/// version than its latest version does.
async fn without_other_pins(
    transaction: &mut Transaction,
    read: &ReadPackage,
    next: &[(Uuid, i32)],
    latest: &mut BTreeMap<usize, Latest>,
) -> Result<(), ApiError> {
    let stored: BTreeMap<PackagePath, (Uuid, i32)> = read
        .documents
        .iter()
        .zip(next)
        .enumerate()
        .map(|(place, (document, (id, version)))| {
            let version = latest.get(&place).map_or(*version, |held| held.version);
            (document.path.clone(), (*id, version))
        })
        .collect();
    let packaged: BTreeMap<&PackagePath, _> = read
        .package
        .tests()
        .iter()
        .map(|test| (&test.source.path, test))
        .collect();
    let mut tests = Vec::new();
    for (place, held) in &*latest {
        let document = read.documents.get(*place).map(|document| &document.path);
        let test = document.and_then(|path| packaged.get(path));
        if let Some((test, (id, _))) = test.zip(next.get(*place)) {
            let now = test_pins(&read.package, test, &stored)?.references();
            tests.push((*place, (TestId::from(*id), held.version), now));
        }
    }
    let versions: Vec<(TestId, i32)> = tests.iter().map(|(_, version, _)| *version).collect();
    let before = pins::list_references(transaction, &versions).await?;
    for (place, (test, _), now) in tests {
        if before.get(&test) != Some(&now) {
            latest.remove(&place);
        }
    }
    Ok(())
}
