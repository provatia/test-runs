//! Reading a content package that an import receives: its documents and its
//! assets, and the refusal of what the kernel does not import.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use axum::body::Bytes;
use provatia_api::{MAX_DOCUMENT_BYTES, fingerprint};
use provatia_qti::{AssessmentItem, Identifier, ResponseProcessing, excerpt, xml};
use provatia_qti_package::{
    Limits, MANIFEST, Package, PackageError, PackageFailure, PackagePath, PackagedFile,
    ResourceType, check_file, check_styles, identify_document, resolve_href, write_template_rules,
};
use provatia_qti_runtime::{IMAGE_HEADER_BYTES, ImageFile, ItemImages, image_files};
use provatia_service::log;
use serde_json::json;

use super::{CHUNK_BYTES, MAX_HELD_PACKAGE_BYTES, Relation};
use crate::api::problem::{ApiError, Code, Invalid};
use crate::content::assets::Passing;
use crate::content::documents::{self, Measure, Unreadable};
use crate::content::item_summary::ItemSummary;
use crate::content::{pins, references, test_content, topics, versions};
use crate::id::ContentKind;

/// The resource types whose files are for no candidate, such as the rules
/// of a template or usage data, which may tell an answer.
const WITHHELD_TYPES: [ResourceType; 9] = [
    ResourceType::ResponseProcessingTemplate,
    ResourceType::ResponseProcessing,
    ResourceType::OutcomeDeclaration,
    ResourceType::Fragment,
    ResourceType::ControlFile,
    ResourceType::ResourceMetadata,
    ResourceType::ResourceExtensionMetadata,
    ResourceType::UsageData,
    ResourceType::Extension,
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

/// Refuses `bytes` as the file at `path` where no package, and so no export,
/// may hold it. The first ten bytes are enough, but for a stylesheet.
pub(in crate::content) fn refuse_unpackable(path: &str, bytes: Bytes) -> Result<(), ApiError> {
    check_file(path, &bytes.into()).map_err(unpackable)
}

/// Refuses the document at `path` whose element is `root` where a style in it
/// keeps it from every package.
pub(in crate::content) fn refuse_unpackable_styles(
    path: &str,
    root: &xml::Element,
) -> Result<(), ApiError> {
    check_styles(path, root).map_err(unpackable)
}

/// The refusal of a file that no package may hold for `error`.
fn unpackable(error: PackageError) -> ApiError {
    let detail = "no content package may hold the file; errors says why";
    file_problems(detail, error)
}

/// A package that the kernel imports: its documents and its assets, as the
/// kernel stores them, and the fingerprint of the request that sent it. The
/// bytes of each file are read from the package as the file is stored, so that
/// an import holds those of the files it stores at once alone.
pub(super) struct ReadPackage {
    /// The package, which holds the archive.
    pub(super) package: Package,
    /// The QTI documents, in the order they are stored.
    pub(super) documents: Vec<PackagedDocument>,
    /// The assets.
    pub(super) assets: Vec<PackagedAsset>,
    /// Whether the documents are new versions of the content that has their
    /// QTI identifiers.
    pub(super) new_versions: bool,
    /// The fingerprint of the request, for its idempotency key.
    pub(super) fingerprint: Vec<u8>,
}

/// A QTI document of a package, as the kernel stores it.
pub(super) struct PackagedDocument {
    /// The kind of content the document is.
    pub(super) kind: ContentKind,
    /// Its path in the package.
    pub(super) path: PackagePath,
    /// Its text.
    pub(super) text: StoredText,
    /// The QTI identifier it declares.
    pub(super) qti_identifier: Identifier,
    /// The title it declares.
    pub(super) title: String,
    /// What it takes.
    pub(super) measure: Measure,
    /// What a list says of it, when it is an item.
    pub(super) item: Option<ItemSummary>,
    /// Who, other than processing, scores an outcome it declares.
    pub(super) scorers: Vec<&'static str>,
    /// The topic its resource states, when it is an item.
    pub(super) topic: Option<String>,
}

/// The text of a document of a package as the kernel stores it: that of its
/// file, in which the rules of the template of the package that an item names
/// stand in the place of its reference to it, and its identifier with the
/// prefix that the client gives in the place of its own.
#[derive(Clone)]
pub(super) struct StoredText {
    file: PackagedFile,
    rules: Option<Arc<ResponseProcessing>>,
    identifier: Option<Identifier>,
}

impl StoredText {
    /// The text of the document of `package` at `path`, scored by `rules`
    /// when it is an item that names their template.
    pub(super) fn of(
        package: &Package,
        path: &str,
        rules: Option<Arc<ResponseProcessing>>,
    ) -> Result<Self, ApiError> {
        let file = package.file(path).cloned();
        let file = file.ok_or_else(|| not_read_again(path))?;
        Ok(Self {
            file,
            rules,
            identifier: None,
        })
    }

    /// The bytes of the text at most: those of the file, and of the rules and
    /// the identifier written into it.
    pub(super) fn length(&self) -> usize {
        let file = usize::try_from(self.file.size()).unwrap_or(usize::MAX);
        let rules = self.rules.as_ref();
        let identifier = self.identifier.as_ref();
        file.saturating_add(rules.map_or(0, |rules| rules.to_element().len()))
            .saturating_add(identifier.map_or(0, |identifier| identifier.as_str().len()))
    }

    /// The text, expanded from the package.
    pub(super) fn read(&self) -> Result<String, ApiError> {
        let mut text = String::from_utf8(self.file.bytes().into())
            .map_err(|_| ApiError::internal("a file a package read as text is not text", []))?;
        let not_read = |error| {
            ApiError::internal(
                "a document of a package is not read again",
                [("error", json!(log::chain(&error)))],
            )
        };
        if let Some(rules) = &self.rules {
            text = write_template_rules(&text, rules).map_err(not_read)?;
        }
        if let Some(identifier) = &self.identifier {
            text = identify_document(&text, identifier).map_err(not_read)?;
        }
        Ok(text)
    }
}

/// Reads the package `body`, each identifier with the prefix that `relation`
/// gives, refusing one that does not parse, holds two
/// documents of one kind with one QTI identifier, an item that is invalid
/// scored by the template of the package it names, items that hold too much
/// once the rules of their templates are written into them, a document longer
/// than one sent alone may be, or a test that takes more memory than one may,
/// and hashes its assets.
pub(super) fn read_package(body: &Bytes, relation: Relation) -> Result<ReadPackage, ApiError> {
    let Relation {
        new_versions,
        identifier_prefix: prefix,
    } = relation;
    let package =
        Package::read_apart(body, limits(body.len()), prefix.clone()).map_err(|error| {
            file_problems(
                "the package cannot be read; errors lists each problem by file",
                error,
            )
        })?;
    let mut documents = package_documents(&package)?;
    if prefix.is_some() {
        for document in &mut documents {
            document.text.identifier = Some(document.qti_identifier.clone());
        }
    }
    refuse_repeated_identifiers(&documents)?;
    refuse_long_documents(&documents)?;
    refuse_large_tests(&package, &documents)?;
    let assets = package_assets(&package, &documents)?;
    let prefix = prefix.as_ref().map_or("", Identifier::as_str);
    let relation = [prefix.as_bytes(), &[u8::from(new_versions)]];
    Ok(ReadPackage {
        fingerprint: fingerprint("import package", &[body, relation[0], relation[1]]),
        documents,
        assets,
        new_versions,
        package,
    })
}

/// The rules of each response processing template of `package`, by its path.
///
/// # Errors
///
/// Refuses a package whose items would hold more of them, each those of the
/// template that it names, than the files of a package hold.
fn template_rules(
    package: &Package,
) -> Result<BTreeMap<&PackagePath, Arc<ResponseProcessing>>, ApiError> {
    let templates = package.templates();
    let lengths: BTreeMap<&PackagePath, usize> = templates
        .iter()
        .map(|(path, template)| (path, template.processing.to_element().len()))
        .collect();
    let named = package.items().values();
    let named = named.filter_map(|item| lengths.get(item.template.as_ref()?));
    let written: usize = named.sum();
    let limit = Limits::default().package_bytes;
    if u64::try_from(written).is_ok_and(|written| written <= limit) {
        let rules = templates.iter();
        return Ok(rules
            .map(|(path, template)| (path, Arc::new(template.processing.clone())))
            .collect());
    }
    Err(ApiError::new(
        Code::InvalidContent,
        format!(
            "the items of the package would hold {written} bytes of rules, each those of the template it names, more than the {limit} bytes of a package"
        ),
    ))
}

/// The item whose text is `text`, at `path` of a package, whose rules are
/// those of the template of the package that it names.
///
/// # Errors
///
/// Refuses one that is invalid with these rules.
fn scored_item(path: &PackagePath, text: &StoredText) -> Result<AssessmentItem, ApiError> {
    let text = text.read()?;
    let read = documents::read_tree(path.as_str(), &text)
        .and_then(|tree| Ok(AssessmentItem::read_tree(&tree)?));
    read.map_err(|unreadable| {
        let diagnostics = match unreadable {
            Unreadable::Invalid(diagnostics) => diagnostics,
            unreadable @ Unreadable::References(_) => return unreadable.into(),
        };
        let omitted = diagnostics.omitted();
        ApiError::new(
            Code::InvalidContent,
            "an item is invalid scored by the template of the package it names",
        )
        .with_errors(
            diagnostics
                .into_iter()
                .map(|diagnostic| Invalid::file_diagnostic(path.as_str(), &diagnostic)),
        )
        .with_omitted(omitted)
    })
}

/// The QTI documents of `package`, in the order they are stored, by which
/// lists give them: stimuli, items, sections, and tests, each kind by path, a
/// test in the order the manifest declares it.
///
/// # Errors
///
/// Refuses what [`template_rules`] and [`scored_item`] refuse, and items that
/// would not be delivered for their images.
fn package_documents(package: &Package) -> Result<Vec<PackagedDocument>, ApiError> {
    let mut documents = Vec::new();
    for (path, packaged) in package.stimuli() {
        let stimulus = package
            .stimulus(path.as_str())
            .ok_or_else(|| not_read_again(path.as_str()))?;
        documents.push(PackagedDocument {
            kind: ContentKind::Stimulus,
            path: path.clone(),
            text: StoredText::of(package, path.as_str(), None)?,
            qti_identifier: packaged.identifier.clone(),
            title: packaged.title.clone(),
            measure: Measure::of(&stimulus.to_xml()),
            item: None,
            scorers: Vec::new(),
            topic: None,
        });
    }
    let mut problems = Vec::new();
    let mut identified = BTreeMap::new();
    let topics = stated_topics(package);
    let rules_of = template_rules(package)?;
    for (path, packaged) in package.items() {
        let rules = packaged.template.as_ref();
        let rules = rules.and_then(|template| rules_of.get(template)).cloned();
        let is_scored_by_template = rules.is_some();
        let text = StoredText::of(package, path.as_str(), rules)?;
        let scored = if is_scored_by_template {
            scored_item(path, &text)?
        } else {
            package
                .item(path.as_str())
                .ok_or_else(|| not_read_again(path.as_str()))?
        };
        let images = images(package, path, &scored, &mut identified);
        let item = ItemSummary::of(&scored);
        let scorers = versions::scorers(&scored.outcome_declarations);
        problems.extend(test_content::image_problem(path.as_str(), &scored, &images));
        problems.extend(test_content::recording_problems(path.as_str(), &scored));
        documents.push(PackagedDocument {
            kind: ContentKind::Item,
            path: path.clone(),
            text,
            qti_identifier: packaged.identifier.clone(),
            title: packaged.title.clone(),
            measure: Measure::of(&scored.to_xml()),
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
            text: StoredText::of(package, path.as_str(), None)?,
            qti_identifier: section.identifier.clone(),
            title: section.title.clone(),
            measure: Measure::of(&section.to_xml()),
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
            text: StoredText::of(package, packaged.source.path.as_str(), None)?,
            qti_identifier: test.identifier.clone(),
            title: test.title.clone(),
            measure: Measure::of(&test.to_xml()),
            item: None,
            scorers: versions::scorers(&test.outcome_declarations),
            topic: None,
        });
    }
    if !problems.is_empty() {
        return Err(ApiError::new(
            Code::InvalidContent,
            "items of the package could not be delivered or answered; errors lists each",
        )
        .with_errors(problems));
    }
    Ok(documents)
}

/// The image files the runtime reads for `item`, the item of `package` at
/// `path`. Items may share an image, which is expanded to identify it, so
/// `identified` keeps each.
fn images(
    package: &Package,
    path: &PackagePath,
    item: &AssessmentItem,
    identified: &mut BTreeMap<PackagePath, Option<ImageFile>>,
) -> ItemImages {
    image_files(item)
        .into_iter()
        .filter_map(|href| {
            let target = resolve_href(path.as_str(), href)?;
            let file = package.file(target.as_str())?;
            let image = identified
                .entry(target)
                .or_insert_with(|| ImageFile::identify(&file.head(IMAGE_HEADER_BYTES)));
            Some((href.to_owned(), image.clone()?))
        })
        .collect()
}

/// The failure of a document of a package, at `path`, that reading the
/// package read, and that is not read again.
fn not_read_again(path: &str) -> ApiError {
    ApiError::internal(
        "a document of a package is not read again",
        [("path", json!(path))],
    )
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
        .filter(|document| !declared.insert((document.kind.name(), &document.qti_identifier)))
        .map(|document| {
            Invalid::file(
                document.path.as_str(),
                None,
                format!(
                    "another {} of the package declares the QTI identifier {}",
                    document.kind.name(),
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

/// Refuses those of `documents` that would be stored longer than the
/// [`MAX_DOCUMENT_BYTES`] of one sent alone, naming each: a client that reads
/// one is sent it whole.
fn refuse_long_documents(documents: &[PackagedDocument]) -> Result<(), ApiError> {
    let errors: Vec<Invalid> = documents
        .iter()
        .filter_map(|document| {
            let path = document.path.as_str();
            let length = document.text.length();
            (length > MAX_DOCUMENT_BYTES).then(|| {
                let detail = format!(
                    "the document takes {length} bytes, more than the limit of \
                     {MAX_DOCUMENT_BYTES}; keep images and sounds in files of their own"
                );
                Invalid::file(path, None, detail)
            })
        })
        .collect();
    if errors.is_empty() {
        return Ok(());
    }
    let detail = "documents of the package are too long; errors lists each";
    Err(ApiError::new(Code::InvalidContent, detail).with_errors(errors))
}

/// What the references of a test or a section document of a package lead
/// to, those of section documents at any depth included.
#[derive(Default)]
pub(super) struct Reached<'p> {
    /// The identifier of each item reference, and the path of its item.
    pub(super) items: Vec<(&'p Identifier, &'p PackagePath)>,
    /// The paths of the section documents.
    pub(super) sections: BTreeSet<&'p PackagePath>,
}

impl<'p> Reached<'p> {
    /// What the item references of `item_paths` and the section references
    /// of `section_paths`, of a document of `package`, lead to.
    pub(super) fn from(
        package: &'p Package,
        item_paths: &'p BTreeMap<Identifier, PackagePath>,
        section_paths: &'p BTreeMap<Identifier, PackagePath>,
    ) -> Self {
        let mut items: Vec<(&Identifier, &PackagePath)> = item_paths.iter().collect();
        let mut sections = BTreeSet::new();
        let mut pending: Vec<&PackagePath> = section_paths.values().collect();
        while let Some(path) = pending.pop() {
            if !sections.insert(path) {
                continue;
            }
            // Reading the package found what each reference names.
            if let Some(section) = package.sections().get(path) {
                items.extend(&section.item_paths);
                pending.extend(section.section_paths.values());
            }
        }
        Self { items, sections }
    }

    /// The paths of the stimuli that the items present.
    pub(super) fn stimuli(&self, package: &'p Package) -> BTreeSet<&'p PackagePath> {
        // A test may name one item by thousands of references.
        let items: BTreeSet<&PackagePath> = self.items.iter().map(|(_, path)| *path).collect();
        items
            .into_iter()
            .filter_map(|path| package.items().get(path))
            .flat_map(|item| item.stimulus_paths.values())
            .collect()
    }
}

/// Refuses a package of which a test, with its section documents, items, and
/// stimuli, a section document that nothing in the package includes, with its
/// section documents and items, or an item, with its stimuli, takes more
/// memory than [`references::refuse_large`] allows, by the memory of each of
/// `documents`, whose tests and such section documents lead to more than
/// [`pins::refuse_many`] allows, or of which an item holds more text than
/// [`references::refuse_long`] does.
fn refuse_large_tests(package: &Package, documents: &[PackagedDocument]) -> Result<(), ApiError> {
    let measures: BTreeMap<&PackagePath, Measure> = documents
        .iter()
        .map(|document| (&document.path, document.measure))
        .collect();
    let taken = |path, reached: &Reached<'_>, stimuli: BTreeSet<&PackagePath>| -> u64 {
        let mut read: BTreeSet<&PackagePath> =
            reached.items.iter().map(|(_, path)| *path).collect();
        read.extend(&reached.sections);
        read.extend(stimuli);
        read.insert(path);
        let read = read.into_iter().filter_map(|path| measures.get(path));
        read.map(|measure| measure.memory).sum()
    };
    let mut pinned = 0;
    let mut documents = Vec::new();
    for test in package.tests() {
        let path = &test.source.path;
        let reached = Reached::from(package, &test.item_paths, &test.section_paths);
        let stimuli = reached.stimuli(package);
        pinned += reached.items.len() + reached.sections.len() + stimuli.len();
        pins::refuse_many(pinned)?;
        documents.push((path.as_str(), taken(path, &reached, stimuli)));
    }
    let in_tests = package
        .tests()
        .iter()
        .flat_map(|test| test.section_paths.values());
    let in_sections = package.sections().values();
    let included: BTreeSet<&PackagePath> = in_tests
        .chain(in_sections.flat_map(|section| section.section_paths.values()))
        .collect();
    let sections = package.sections().iter();
    for (path, section) in sections.filter(|(path, _)| !included.contains(path)) {
        let reached = Reached::from(package, &section.item_paths, &section.section_paths);
        pinned += reached.items.len() + reached.sections.len();
        pins::refuse_many(pinned)?;
        documents.push((path.as_str(), taken(path, &reached, BTreeSet::new())));
    }
    let items = package.items().iter().map(|(path, item)| {
        let stimuli = item.stimulus_paths.values().collect();
        (path.as_str(), taken(path, &Reached::default(), stimuli))
    });
    references::refuse_large(documents.into_iter().chain(items))?;
    references::refuse_long(package.items().iter().map(|(path, item)| {
        let sent = std::iter::once(path).chain(item.stimulus_paths.values());
        let sent = sent.filter_map(|path| measures.get(path));
        (path.as_str(), sent.map(|measure| measure.text_bytes).sum())
    }))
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
    /// Whether no module loads it by a reference of its own.
    pub(super) withheld: bool,
}

/// The assets of `package` that its documents name, refusing a package of
/// which one names as an asset a file that `is_asset` says is none, giving each
/// such name once.
fn named_assets(
    package: &Package,
    is_asset: impl Fn(&PackagePath) -> bool,
) -> Result<BTreeSet<&PackagePath>, ApiError> {
    let tests = package.tests().iter().map(|it| (&it.source, &it.assets));
    let sections = package.sections().values();
    let sections = sections.map(|it| (&it.source, &it.assets));
    let items = package.items().values().map(|it| (&it.source, &it.assets));
    let stimuli = package.stimuli().values();
    let stimuli = stimuli.map(|it| (&it.source, &it.assets));
    let documents = tests.chain(sections).chain(items).chain(stimuli);
    let mut named = BTreeSet::new();
    let mut misnamed: BTreeSet<(&PackagePath, &str)> = BTreeSet::new();
    for (source, assets) in documents {
        for asset in assets {
            if is_asset(&asset.path) {
                named.insert(&asset.path);
            } else {
                misnamed.insert((&source.path, &asset.href));
            }
        }
    }
    if misnamed.is_empty() {
        return Ok(named);
    }
    let errors = misnamed.into_iter().map(|(document, name)| {
        let detail = format!(
            "{} names a document or the manifest of the package, which is no asset",
            excerpt(name)
        );
        Invalid::file(document.as_str(), None, detail)
    });
    Err(ApiError::new(
        Code::InvalidContent,
        "documents of the package name as assets what is none; errors lists each",
    )
    .with_errors(errors))
}

/// The asset that `file`, at `path` of a package, is.
fn packaged_asset(
    path: &PackagePath,
    file: PackagedFile,
    withheld: bool,
) -> Result<PackagedAsset, ApiError> {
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
        withheld,
    })
}

/// The assets of `package`, by path: every file that its manifest declares
/// beside its `documents`.
///
/// # Errors
///
/// Refuses a document that names as an asset what is none.
fn package_assets(
    package: &Package,
    documents: &[PackagedDocument],
) -> Result<Vec<PackagedAsset>, ApiError> {
    let resources = &package.manifest().resources;
    let documents_at: BTreeSet<&PackagePath> =
        documents.iter().map(|document| &document.path).collect();
    let is_asset = |path: &PackagePath| !documents_at.contains(path) && path.as_str() != MANIFEST;
    let mut withheld = named_assets(package, is_asset)?;
    let for_no_candidate = resources
        .iter()
        .filter(|resource| WITHHELD_TYPES.contains(&resource.resource_type));
    withheld.extend(for_no_candidate.flat_map(|it| it.files.iter().map(|file| &file.path)));
    let declared: BTreeSet<&PackagePath> = resources
        .iter()
        .flat_map(|resource| resource.files.iter().map(|file| &file.path))
        .collect();
    // Reading the package rejected a manifest naming a file it lacks, so
    // every file is found.
    declared
        .into_iter()
        .filter(|path| is_asset(path))
        .filter_map(|path| Some((path, package.file(path.as_str())?.clone())))
        .map(|(path, file)| packaged_asset(path, file, withheld.contains(path)))
        .collect()
}
