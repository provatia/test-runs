//! Reading a content package that an import receives: its documents, its
//! parts, and its assets, and the refusal of what the kernel does not
//! import.

use std::collections::{BTreeMap, BTreeSet};

use axum::body::Bytes;
use provatia_api::fingerprint;
use provatia_qti::{Identifier, xml};
use provatia_qti_package::{
    Limits, MANIFEST, Package, PackageError, PackageFailure, PackagePath, PackagedFile,
    ResourceType, resolve_href,
};
use provatia_qti_runtime::{IMAGE_HEADER_BYTES, ImageFile, ItemImages, image_files};
use provatia_service::log;
use serde_json::json;

use super::{CHUNK_BYTES, MAX_HELD_PACKAGE_BYTES};
use crate::api::problem::{ApiError, Code, Invalid};
use crate::content::assets::Passing;
use crate::content::documents::score_by;
use crate::content::item_summary::ItemSummary;
use crate::content::{parts, test_content, topics, versions};
use crate::id::ContentKind;

/// The resource types the kernel imports: documents, the parts of items,
/// and web content.
const IMPORTED: [ResourceType; 9] = [
    ResourceType::Test,
    ResourceType::Section,
    ResourceType::Item,
    ResourceType::Stimulus,
    ResourceType::ResponseProcessingTemplate,
    ResourceType::ResponseProcessing,
    ResourceType::Fragment,
    ResourceType::OutcomeDeclaration,
    ResourceType::WebContent,
];

/// The resource types whose files are parts of the documents that include
/// them or name them as templates.
const PART_TYPES: [ResourceType; 4] = [
    ResourceType::ResponseProcessingTemplate,
    ResourceType::ResponseProcessing,
    ResourceType::Fragment,
    ResourceType::OutcomeDeclaration,
];

/// The limits of reading a package of `length` bytes, its archive or its
/// files: the documents take what it leaves of [`MAX_HELD_PACKAGE_BYTES`],
/// at least half.
pub(in crate::content) fn limits(length: usize) -> Limits {
    let documents = MAX_HELD_PACKAGE_BYTES.saturating_sub(length);
    Limits {
        document_memory_bytes: u64::try_from(documents).unwrap_or(u64::MAX),
        ..Limits::default()
    }
}

/// The problem of files at fault, as `error` lists them: each problem in a
/// file as an entry naming the file, and any other in the detail, which is
/// `detail` when every problem is in a file.
pub(in crate::content) fn file_problems(detail: &str, error: PackageError) -> ApiError {
    let omitted = error.omitted();
    let (in_files, others): (Vec<_>, Vec<_>) = error
        .into_iter()
        .partition(|rejection| rejection.file.is_some());
    let detail = if others.is_empty() {
        detail.to_owned()
    } else {
        others
            .into_iter()
            .map(|rejection| log::chain(&rejection.failure))
            .collect::<Vec<_>>()
            .join("; ")
    };
    ApiError::new(Code::InvalidContent, detail)
        .with_errors(in_files.into_iter().filter_map(|rejection| {
            let file = rejection.file?;
            Some(match &rejection.failure {
                PackageFailure::Invalid(diagnostic) => Invalid::file_diagnostic(file, diagnostic),
                failure => Invalid::file(file, None, log::chain(failure)),
            })
        }))
        .with_omitted(omitted)
}

/// A package read without error that holds only resources the kernel
/// imports: its documents, its parts, and its assets, as the kernel stores
/// them, and the fingerprint of the request that sent it. The bytes of each
/// file are read from the package as the file is stored, so that an import
/// holds those of the files it stores at once alone.
pub(super) struct ReadPackage {
    /// The package, which holds the archive.
    pub(super) package: Package,
    /// The QTI documents, in the order they are stored.
    pub(super) documents: Vec<PackagedDocument>,
    /// The parts, each its path and its file.
    pub(super) parts: Vec<(PackagePath, PackagedFile)>,
    /// The assets.
    pub(super) assets: Vec<PackagedAsset>,
    /// The fingerprint of the request, for its idempotency key.
    pub(super) fingerprint: Vec<u8>,
}

/// A QTI document of a package, as the kernel stores it.
pub(super) struct PackagedDocument {
    /// The kind of content the document is.
    pub(super) kind: ContentKind,
    /// Its path in the package.
    pub(super) path: PackagePath,
    /// The QTI identifier it declares.
    pub(super) qti_identifier: Identifier,
    /// The title it declares.
    pub(super) title: String,
    /// What a list says of it, when it is an item.
    pub(super) item: Option<ItemSummary>,
    /// Who, other than processing, scores an outcome it declares.
    pub(super) scorers: Vec<&'static str>,
    /// The topic its resource states, when it is an item.
    pub(super) topic: Option<String>,
}

/// Reads the package `body`, refusing one that does not parse, holds a
/// resource the kernel does not import, holds two documents of one kind
/// with one QTI identifier, holds an item that is invalid scored by the
/// template of the package it names, or holds a document whose parts hold
/// more than [`parts::MAX_PART_BYTES`], and hashes its assets.
pub(super) fn read_package(body: &Bytes) -> Result<ReadPackage, ApiError> {
    let package = Package::read(body, limits(body.len())).map_err(|error| {
        file_problems(
            "the package cannot be read; errors lists each problem by file",
            error,
        )
    })?;
    refuse_unimported_resources(&package)?;
    let documents = package_documents(&package)?;
    refuse_repeated_identifiers(&documents)?;
    let PackageFiles { parts, assets } = package_files(&package, &documents)?;
    Ok(ReadPackage {
        fingerprint: fingerprint("import package", &[body]),
        documents,
        parts,
        assets,
        package,
    })
}

/// Refuses a package with a resource of a type outside [`IMPORTED`].
fn refuse_unimported_resources(package: &Package) -> Result<(), ApiError> {
    let imported = IMPORTED.map(ResourceType::token).join(", ");
    let errors: Vec<Invalid> = package
        .manifest()
        .resources
        .iter()
        .filter(|resource| !IMPORTED.contains(&resource.resource_type))
        .map(|resource| {
            Invalid::file(
                MANIFEST,
                None,
                format!(
                    "resource {} has the type {}; the kernel imports the types {imported}",
                    resource.identifier, resource.resource_type
                ),
            )
        })
        .collect();
    if errors.is_empty() {
        Ok(())
    } else {
        Err(ApiError::new(
            Code::InvalidContent,
            "the package holds resources the kernel does not import",
        )
        .with_errors(errors))
    }
}

/// The QTI documents of `package`, each as the package holds it, in the
/// order they are stored: stimuli, items, sections, and tests, each kind by
/// path, a test in the order the manifest declares it.
///
/// # Errors
///
/// Refuses an item that is invalid once a template of the package gives its
/// response processing.
fn package_documents(package: &Package) -> Result<Vec<PackagedDocument>, ApiError> {
    let mut documents = Vec::new();
    for (path, packaged) in package.stimuli() {
        documents.push(PackagedDocument {
            kind: ContentKind::Stimulus,
            path: path.clone(),
            qti_identifier: packaged.identifier.clone(),
            title: packaged.title.clone(),
            item: None,
            scorers: Vec::new(),
            topic: None,
        });
    }
    let mut image_problems = Vec::new();
    // Items may share an image, which is expanded to identify it.
    let mut identified: BTreeMap<PackagePath, Option<ImageFile>> = BTreeMap::new();
    let topics = stated_topics(package);
    for (path, packaged) in package.items() {
        let mut scored = package.item(path.as_str()).ok_or_else(|| {
            ApiError::internal(
                "an item of a package is not read again",
                [("item", json!(path.as_str()))],
            )
        })?;
        if let Some(template) = &packaged.template {
            let template = package.templates().get(template).ok_or_else(|| {
                ApiError::internal(
                    "an item of a package names a template the package does not hold",
                    [("item", json!(path.as_str()))],
                )
            })?;
            score_by(&mut scored, &template.processing).map_err(|diagnostics| {
                ApiError::new(
                    Code::InvalidContent,
                    "an item is invalid scored by the template of the package it names",
                )
                .with_errors(
                    diagnostics
                        .into_iter()
                        .map(|diagnostic| Invalid::file_diagnostic(path.as_str(), &diagnostic)),
                )
            })?;
        }
        let images: ItemImages = image_files(&scored)
            .into_iter()
            .filter_map(|href| {
                let target = resolve_href(path.as_str(), href)?;
                let file = package.file(target.as_str())?;
                let image = identified
                    .entry(target)
                    .or_insert_with(|| ImageFile::identify(&file.head(IMAGE_HEADER_BYTES)));
                Some((href.to_owned(), image.clone()?))
            })
            .collect();
        let item = ItemSummary::of(&scored);
        let scorers = versions::scorers(&scored.outcome_declarations);
        image_problems.extend(test_content::image_problem(path.as_str(), scored, &images));
        documents.push(PackagedDocument {
            kind: ContentKind::Item,
            path: path.clone(),
            qti_identifier: packaged.identifier.clone(),
            title: packaged.title.clone(),
            item: Some(item),
            scorers,
            topic: topics.get(path).cloned(),
        });
    }
    for (path, packaged) in package.sections() {
        let section = &packaged.section;
        documents.push(PackagedDocument {
            kind: ContentKind::Section,
            path: path.clone(),
            qti_identifier: section.identifier.clone(),
            title: section.title.clone(),
            item: None,
            scorers: Vec::new(),
            topic: None,
        });
    }
    for packaged in package.tests() {
        let test = &packaged.test;
        documents.push(PackagedDocument {
            kind: ContentKind::Test,
            path: packaged.source.path.clone(),
            qti_identifier: test.identifier.clone(),
            title: test.title.clone(),
            item: None,
            scorers: versions::scorers(&test.outcome_declarations),
            topic: None,
        });
    }
    if !image_problems.is_empty() {
        return Err(ApiError::new(
            Code::InvalidContent,
            "items of the package would not be delivered for their images; errors lists each",
        )
        .with_errors(image_problems));
    }
    Ok(documents)
}

/// The topic that the resource of each item of `package` states, if any, by
/// the item's path.
fn stated_topics(package: &Package) -> BTreeMap<&PackagePath, String> {
    package
        .manifest()
        .resources
        .iter()
        .filter(|resource| resource.resource_type == ResourceType::Item)
        .filter_map(|resource| {
            let topic = topics::of_resource(resource.metadata.as_ref()?)?;
            Some((resource.main_file()?, topic))
        })
        .collect()
}

/// Refuses documents of which two of one kind declare one QTI identifier,
/// naming the file of each after the first.
fn refuse_repeated_identifiers(documents: &[PackagedDocument]) -> Result<(), ApiError> {
    let mut declared = BTreeSet::new();
    let errors: Vec<Invalid> = documents
        .iter()
        .filter(|document| !declared.insert((document.kind.noun(), &document.qti_identifier)))
        .map(|document| {
            Invalid::file(
                document.path.as_str(),
                None,
                format!(
                    "another {} of the package declares the QTI identifier {}",
                    document.kind.noun(),
                    document.qti_identifier
                ),
            )
        })
        .collect();
    if errors.is_empty() {
        Ok(())
    } else {
        Err(ApiError::new(
            Code::InvalidContent,
            "documents of one kind in the package declare one QTI identifier; errors lists each",
        )
        .with_errors(errors))
    }
}

/// An asset of the package, with its bytes' digest.
pub(super) struct PackagedAsset {
    /// Its path in the package.
    pub(super) path: String,
    /// Its file, as the package holds it.
    pub(super) file: PackagedFile,
    /// The SHA-256 digest of its bytes, by which assets of equal bytes
    /// share one stored object.
    pub(super) digest: Vec<u8>,
    /// The image its bytes hold, if any.
    pub(super) image: Option<ImageFile>,
}

/// The files of a package beside its documents.
struct PackageFiles {
    parts: Vec<(PackagePath, PackagedFile)>,
    assets: Vec<PackagedAsset>,
}

/// The files of `package` beside its `documents`, each once, by path: its
/// parts, the files of its resources of [`PART_TYPES`] and the other files
/// its documents include, and its assets, every other file its manifest
/// declares, refusing a document whose parts hold more than
/// [`parts::MAX_PART_BYTES`].
fn package_files(
    package: &Package,
    documents: &[PackagedDocument],
) -> Result<PackageFiles, ApiError> {
    let resources = &package.manifest().resources;
    let documents_at: BTreeSet<&PackagePath> =
        documents.iter().map(|document| &document.path).collect();
    let mut parts: BTreeSet<PackagePath> = resources
        .iter()
        .filter(|resource| PART_TYPES.contains(&resource.resource_type))
        .flat_map(|resource| resource.files.iter().map(|file| file.path.clone()))
        .collect();
    let file = |path: &PackagePath| package.file(path.as_str()).map(PackagedFile::bytes);
    let tree = |path: &PackagePath| {
        let bytes = file(path)?;
        xml::parse(std::str::from_utf8(&bytes).ok()?).ok()
    };
    // The parts of each template, read once for the items that name it.
    let mut of_templates: BTreeMap<&PackagePath, BTreeSet<PackagePath>> = BTreeMap::new();
    let mut oversized = Vec::new();
    for document in documents {
        // Every document parsed when the package was read.
        let Some(document_tree) = tree(&document.path) else {
            continue;
        };
        let mut read_with = parts::included(&document_tree, &document.path, file).found;
        parts.extend(read_with.iter().cloned());
        let template = package
            .items()
            .get(&document.path)
            .and_then(|item| item.template.as_ref());
        if let Some(template) = template {
            let of_template = of_templates.entry(template).or_insert_with(|| {
                let mut named = tree(template).map_or_else(BTreeSet::new, |template_tree| {
                    parts::included(&template_tree, template, file).found
                });
                named.insert(template.clone());
                named
            });
            read_with.extend(of_template.iter().cloned());
        }
        let bytes: u64 = read_with
            .iter()
            .filter(|path| !documents_at.contains(path))
            .filter_map(|path| package.file(path.as_str()))
            .map(PackagedFile::size)
            .sum();
        if bytes > parts::MAX_PART_BYTES {
            let detail = parts::too_many_part_bytes();
            oversized.push(Invalid::file(document.path.as_str(), None, detail));
        }
    }
    if !oversized.is_empty() {
        return Err(ApiError::new(
            Code::InvalidContent,
            "documents of the package include or name parts too large to read; errors lists each",
        )
        .with_errors(oversized));
    }
    parts.retain(|path| !documents_at.contains(path));
    let declared: BTreeSet<&PackagePath> = resources
        .iter()
        .flat_map(|resource| resource.files.iter().map(|file| &file.path))
        .collect();
    // Reading the package rejected a manifest naming a file it lacks, so
    // every file is found.
    let assets = declared
        .into_iter()
        .filter(|path| !documents_at.contains(path) && !parts.contains(*path))
        .filter_map(|path| Some((path, package.file(path.as_str())?.clone())))
        .map(|(path, file)| {
            let mut passing = Passing::default();
            file.read_chunks(CHUNK_BYTES, |chunk| {
                passing.pass(&chunk);
                Ok(())
            })
            .map_err(|error| {
                ApiError::internal(
                    "a file of a package is not expanded again",
                    [("error", json!(log::chain(&error)))],
                )
            })?;
            let (digest, image) = passing.finish();
            Ok(PackagedAsset {
                path: path.as_str().to_owned(),
                digest,
                image,
                file,
            })
        })
        .collect::<Result<_, ApiError>>()?;
    let parts = parts
        .into_iter()
        .filter_map(|path| {
            let file = package.file(path.as_str())?.clone();
            Some((path, file))
        })
        .collect();
    Ok(PackageFiles { parts, assets })
}
