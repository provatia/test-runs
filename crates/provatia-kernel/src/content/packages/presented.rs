//! What each document of a package presents ([`crate::content::presented`]).

use std::collections::{BTreeMap, BTreeSet};

use provatia_api::fingerprint;
use provatia_qti_package::{AssetReference, PackagePath};
use uuid::Uuid;

use super::reading::{PackagedAsset, PackagedDocument, ReadPackage};
use crate::content::assets;
use crate::content::presented::{Files, Named, NamedFile, Presented};
use crate::id::ContentKind;

/// What each document of the package `read` presents, in their order, given in
/// `next` the content object of each and the number of its next version.
pub(super) fn presented(read: &ReadPackage, next: &[(Uuid, i32)]) -> Vec<Presented> {
    let packaged: BTreeMap<&str, &PackagedAsset> = read
        .assets
        .iter()
        .map(|asset| (asset.path.as_str(), asset))
        .collect();
    let stylesheets = read.package.stylesheets();
    let mut files = Files::new(|path: &str| {
        let asset = packaged.get(path)?;
        let loads = stylesheets.get(path);
        Some(NamedFile {
            digest: &asset.digest,
            media_type: assets::media_type(path),
            loads: loads.map(|loads| loads.iter().map(PackagePath::as_str).collect()),
        })
    });
    let open: BTreeSet<(&str, &[u8])> = read
        .assets
        .iter()
        .filter(|asset| !asset.withheld)
        .map(|asset| (asset.path.as_str(), asset.digest.as_slice()))
        .collect();
    let open: Vec<&[u8]> = open
        .into_iter()
        .flat_map(|(path, digest)| [path.as_bytes(), digest])
        .collect();
    let open = fingerprint("files of a module", &open);
    let documents = read.documents.iter().zip(next);
    let objects: BTreeMap<&PackagePath, Uuid> = documents
        .map(|(document, (id, _))| (&document.path, *id))
        .collect();
    read.documents
        .iter()
        .map(|document| named(read, document, &objects).presented(&mut files, &open))
        .collect()
}

/// What `document` of the package `read` names, whose documents are of
/// `objects`, by their paths.
fn named<'p>(
    read: &'p ReadPackage,
    document: &PackagedDocument,
    objects: &BTreeMap<&PackagePath, Uuid>,
) -> Named<'p> {
    let package = &read.package;
    let path = &document.path;
    let mut named = Named::default();
    let assets: Option<&[AssetReference]> = match document.kind {
        ContentKind::Item => package.items().get(path).map(|item| {
            let locations = item.modules.values();
            let locations = locations
                .flat_map(|it| [&it.primary, &it.fallback])
                .flatten();
            named.modules = locations.map(|location| location.file.as_str()).collect();
            let stimuli = item.stimulus_paths.iter();
            named.stimuli = stimuli
                .filter_map(|(reference, path)| Some((reference.as_str(), *objects.get(path)?)))
                .collect();
            &*item.assets
        }),
        ContentKind::Section => package.sections().get(path).map(|section| &*section.assets),
        ContentKind::Stimulus => package
            .stimuli()
            .get(path)
            .map(|stimulus| &*stimulus.assets),
        ContentKind::Test => {
            let mut tests = package.tests().iter();
            let test = tests.find(|test| test.source.path == *path);
            test.map(|test| &*test.assets)
        }
    };
    named.assets = assets
        .into_iter()
        .flatten()
        .map(|asset| (asset.href.as_str(), asset.path.as_str()))
        .collect();
    named
}
