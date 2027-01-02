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

use provatia_qti_package::PackagePath;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::reading::{ReadPackage, StoredText};
use super::storing::{Storing, references, statements, test_pins};
use crate::api::blocking;
use crate::api::problem::ApiError;
use crate::content::presented::Presented;
use crate::content::{Location, assets, pins, versions};
use crate::database::Transaction;
use crate::id::{RootId, TestId};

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
    /// each and the number of its next version, and in `presented` what each
    /// presents. The transaction holds the objects, and the root holds the
    /// assets of the package.
    pub(super) async fn unchanged(
        &self,
        transaction: &mut Transaction,
        read: &ReadPackage,
        next: &[(Uuid, i32)],
        presented: &[Presented],
    ) -> Result<BTreeMap<usize, i32>, ApiError> {
        let mut latest = list_of_same(transaction, read, next, presented).await?;
        for place in self
            .beside_other_files(transaction, presented, &latest)
            .await?
        {
            latest.remove(&place);
        }
        without_other_references(transaction, read, next, &mut latest).await?;
        without_other_pins(transaction, read, next, &mut latest).await?;
        Ok(latest
            .into_iter()
            .map(|(place, latest)| (place, latest.version))
            .collect())
    }

    /// The places of the documents of `latest`, by what each presents
    /// (`presented`), that may load any file of their root, where the root of
    /// their latest version holds others than the package does.
    async fn beside_other_files(
        &self,
        transaction: &mut Transaction,
        presented: &[Presented],
        latest: &BTreeMap<usize, Latest>,
    ) -> Result<BTreeSet<usize>, ApiError> {
        let mut other = BTreeSet::new();
        let mut loading: BTreeMap<RootId, Vec<usize>> = BTreeMap::new();
        for (place, latest) in latest {
            if (presented.get(*place)).is_none_or(|it| it.others.is_none()) {
                continue;
            }
            if latest.directory.is_empty() {
                let of_root = loading.entry(latest.location.root).or_default();
                of_root.push(*place);
            } else {
                other.insert(*place);
            }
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

/// The latest version of the content object of each document of the package
/// `read`, by its place among them, where it has the document's text, presents
/// the same (`presented`), and was stored at the end of its path.
async fn list_of_same(
    transaction: &mut Transaction,
    read: &ReadPackage,
    next: &[(Uuid, i32)],
    presented: &[Presented],
) -> Result<BTreeMap<usize, Latest>, ApiError> {
    let known: Vec<(usize, StoredText, (Uuid, i32))> = read
        .documents
        .iter()
        .zip(next)
        .enumerate()
        .filter(|(_, (_, (_, version)))| *version > 1)
        .map(|(place, (document, (id, version)))| {
            (place, document.text.clone(), (*id, version - 1))
        })
        .collect();
    let digests = blocking::run(move || {
        let digest = |(place, text, version): (usize, StoredText, _)| {
            Ok((place, version, Sha256::digest(text.read()?).to_vec()))
        };
        let digests = known.into_iter().map(digest);
        digests.collect::<Result<Vec<_>, ApiError>>()
    })
    .await?;
    let mut latest = BTreeMap::new();
    let (places, versions): (Vec<usize>, Vec<_>) = digests
        .into_iter()
        .filter_map(|(place, version, digest)| {
            Some((place, (version, digest, presented.get(place)?)))
        })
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
