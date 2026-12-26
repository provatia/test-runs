//! Reading the documents of a package: each checked against what the
//! manifest declares, and every reference between them resolved.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use provatia_qti::xml::{self, Element};
use provatia_qti::{
    AssessmentItem, AssessmentSection, AssessmentStimulus, AssessmentTest, CappedList,
    DeclaredVariables, Diagnostic, DocumentError, ExtensionElement, Identifier,
    MAX_DIAGNOSTICS_REPORTED, OutcomeDeclaration, ResponseProcessing, excerpt,
    visit_asset_references,
};

use super::inclusion::Fragments;
use super::memory::{self, Counted, Memory, Weights};
use super::modules::ResolutionFiles;
use super::references::References;
use super::stylesheet;
use super::{
    AssetReference, DocumentSource, Package, PackagedItem, PackagedLtiLink, PackagedMetadata,
    PackagedOutcomeDeclaration, PackagedSection, PackagedStimulus, PackagedTemplate, PackagedTest,
    text_of,
};
use crate::archive::{Limits, PackagedFile};
use crate::manifest::{
    LOM_NAMESPACE, MANIFEST, Manifest, QTI_METADATA_NAMESPACE, QtiMetadata, Resource,
    ResourceIdentifier, ResourceType,
};
use crate::path::{self, Base, PackagePath};
use crate::rejection::{PackageError, PackageFailure, Rejections};

/// The namespace of the root of an LTI resource link's file,
/// `cartridge_basiclti_link` (QTI 3 Best Practices and Implementation
/// Guide, section 6.2.9.2 "Identifying LTI resources in a manifest").
const LTI_LINK_NAMESPACE: &str = "http://www.imsglobal.org/xsd/imslticc_v1p0";

/// The types of the resources of external metadata (QTI 3 Best Practices
/// and Implementation Guide, section 6.3 "External QTI Metadata").
const METADATA_TYPES: [ResourceType; 2] = [
    ResourceType::ResourceMetadata,
    ResourceType::ResourceExtensionMetadata,
];

/// The types of the resources of which a package holds no model.
const DROPPED_TYPES: [ResourceType; 2] = [ResourceType::Item, ResourceType::Stimulus];

/// The types of the resources read as response processing templates.
const TEMPLATE_TYPES: [ResourceType; 2] = [
    ResourceType::ResponseProcessingTemplate,
    ResourceType::ResponseProcessing,
];

/// What an HTTP Live Streaming playlist begins with (RFC 8216, section
/// 4.3.1.1).
const PLAYLIST: &[u8] = b"#EXTM3U";

/// Whether the name of the file at `path` ends in `.` and `extension`, in any
/// case.
fn has_extension(path: &PackagePath, extension: &str) -> bool {
    path.as_str()
        .rsplit_once('.')
        .is_some_and(|(_, written)| written.eq_ignore_ascii_case(extension))
}

/// The manifest at the root of the package, rejecting a package without
/// one, or with one that takes more than `memory` allows.
pub(super) fn manifest(
    files: &BTreeMap<PackagePath, PackagedFile>,
    memory: &mut Memory,
) -> Result<Manifest, Rejections> {
    let bytes = files
        .get(MANIFEST)
        .ok_or_else(|| {
            let elsewhere = files
                .keys()
                .filter(|path| path.as_str().rsplit('/').next() == Some(MANIFEST))
                .min_by_key(|path| path.as_str().split('/').count())
                .cloned();
            Rejections::one(None, PackageFailure::NoManifest { elsewhere })
        })?
        .bytes();
    let text = text_of(&bytes).map_err(|failure| Rejections::one(Some(MANIFEST), failure))?;
    count_manifest(text, memory)?;
    Manifest::read(text).map_err(|error| {
        let mut rejections = Rejections::new();
        rejections.push_invalid(MANIFEST, error);
        rejections
    })
}

/// Counts `text`, a manifest, in `memory`, rejecting it when it passes the
/// limit.
pub(super) fn count_manifest(text: &str, memory: &mut Memory) -> Result<(), Rejections> {
    let counted = memory.read(text, Weights::MANIFEST);
    match counted.and_then(|()| memory.hold_model()) {
        Err(Some(limit_bytes)) => {
            let failure = PackageFailure::TooMuchMemory { limit_bytes };
            Err(Rejections::one(Some(MANIFEST), failure))
        }
        Ok(()) | Err(None) => Ok(()),
    }
}

impl Package {
    /// The package of `files` that `manifest` declares, whose documents are
    /// read with inclusions within `limits` and `memory`, rejecting it with
    /// every problem found.
    pub(super) fn from_parts(
        manifest: Manifest,
        mut files: BTreeMap<PackagePath, PackagedFile>,
        limits: Limits,
        memory: Memory,
    ) -> Result<Self, PackageError> {
        // An entry no resource declares lies outside the package
        // (interpretation INT-078).
        let in_package: BTreeSet<&PackagePath> = manifest
            .resources
            .iter()
            .flat_map(|resource| &resource.files)
            .map(|file| &file.path)
            .collect();
        files.retain(|path, _| path.as_str() == MANIFEST || in_package.contains(path));
        let declared = Declared::new(&manifest);
        let fragments = fragments(&manifest);
        let mut reading = Reading {
            files: &files,
            manifest: &manifest,
            fragments: Fragments::new(&files, &fragments, limits, memory),
            resolution_files: ResolutionFiles::new(&files),
            documents: BTreeMap::new(),
            rejections: Rejections::new(),
        };
        reading.check_declarations(&in_package);
        let stylesheets = reading.stylesheets();
        reading.check_playlists();
        let templates = reading.templates();
        let outcome_declarations = reading.outcome_declarations();
        let external_metadata = reading.external_metadata();
        let lti_links = reading.lti_links();
        let stimuli = reading.stimuli();
        let items = reading.items(&declared);
        let sections = reading.sections(&declared);
        let tests = reading.tests(&declared, &sections, &items);
        if !reading.rejections.is_empty() {
            return Err(reading.rejections.into());
        }
        let places = places(&manifest);
        Ok(Self {
            manifest,
            files,
            tests,
            sections,
            items,
            stimuli,
            templates,
            outcome_declarations,
            external_metadata,
            lti_links,
            stylesheets,
            fragments,
            places,
        })
    }

    /// The tree of the item or the stimulus at `path`, its inclusions
    /// resolved as they were when the package was read.
    pub(super) fn tree(&self, path: &PackagePath) -> Option<Element> {
        let resource = self.manifest.resources.get(*self.places.get(path)?)?;
        let bytes = self.files.get(path)?.bytes();
        let mut root = xml::parse(text_of(&bytes).ok()?).ok()?;
        let own_files = resource.files.iter().map(|file| &file.path);
        Fragments::again(&self.files, &self.fragments)
            .resolve(&mut root, path, own_files, &mut Rejections::new())
            .map(|_| root)
    }
}

/// The files that the fragments `manifest` declares name.
fn fragments(manifest: &Manifest) -> BTreeSet<PackagePath> {
    manifest
        .resources
        .iter()
        .filter(|resource| resource.resource_type == ResourceType::Fragment)
        .flat_map(|resource| &resource.files)
        .map(|file| file.path.clone())
        .collect()
}

/// The place in `manifest` of the resource of each item and stimulus, by the
/// package path of its document.
fn places(manifest: &Manifest) -> BTreeMap<PackagePath, usize> {
    manifest
        .resources
        .iter()
        .enumerate()
        .filter(|(_, resource)| DROPPED_TYPES.contains(&resource.resource_type))
        .filter_map(|(place, resource)| Some((resource.main_file()?.clone(), place)))
        .collect()
}

/// The main files of the resources of each type a reference names, which a
/// reference to a document of that type resolves to whether or not the
/// document reads, so that a document that does not read is reported once.
struct Declared<'p> {
    items: BTreeSet<&'p PackagePath>,
    lti_links: BTreeSet<&'p PackagePath>,
    sections: BTreeSet<&'p PackagePath>,
    stimuli: BTreeSet<&'p PackagePath>,
    templates: BTreeSet<&'p PackagePath>,
}

impl<'p> Declared<'p> {
    fn new(manifest: &'p Manifest) -> Self {
        let of = |types: &[ResourceType]| {
            manifest
                .resources
                .iter()
                .filter(|resource| types.contains(&resource.resource_type))
                .filter_map(Resource::main_file)
                .collect()
        };
        Self {
            items: of(&[ResourceType::Item]),
            lti_links: of(&[ResourceType::BasicLti]),
            sections: of(&[ResourceType::Section]),
            stimuli: of(&[ResourceType::Stimulus]),
            templates: of(&TEMPLATE_TYPES),
        }
    }
}

/// The files and manifest of a package being read, and the rejections
/// found so far.
struct Reading<'p> {
    files: &'p BTreeMap<PackagePath, PackagedFile>,
    manifest: &'p Manifest,
    fragments: Fragments<'p>,
    resolution_files: ResolutionFiles<'p>,
    /// Of each document read so far, the resource it is of, and its bytes
    /// with those it includes.
    documents: BTreeMap<&'p PackagePath, (&'p ResourceIdentifier, u64)>,
    rejections: Rejections,
}

impl<'p> Reading<'p> {
    /// Checks that the document each resource names is one of the files
    /// `declared`, those of every resource, that each of these exists, and
    /// that every dependency and variant names a resource.
    fn check_declarations(&mut self, declared: &BTreeSet<&PackagePath>) {
        let resources: BTreeSet<&ResourceIdentifier> = self
            .manifest
            .resources
            .iter()
            .map(|resource| &resource.identifier)
            .collect();
        for resource in &self.manifest.resources {
            // A file no resource declares lies outside the package
            // (interpretation INT-078), so an `href` cannot name it.
            if let Some(href) = resource
                .href
                .as_ref()
                .filter(|href| !declared.contains(href))
            {
                self.reject(
                    MANIFEST,
                    PackageFailure::UndeclaredHref {
                        resource: resource.identifier.clone(),
                        path: href.clone(),
                    },
                );
            }
            for file in &resource.files {
                if !self.files.contains_key(&file.path) {
                    self.reject(
                        MANIFEST,
                        PackageFailure::MissingFile {
                            resource: resource.identifier.clone(),
                            path: file.path.clone(),
                        },
                    );
                }
            }
            for dependency in &resource.dependencies {
                if !resources.contains(dependency) {
                    self.reject(
                        MANIFEST,
                        PackageFailure::UnknownDependency {
                            resource: resource.identifier.clone(),
                            dependency: dependency.clone(),
                        },
                    );
                }
            }
            for variant in &resource.variants {
                if !resources.contains(&variant.resource) {
                    self.reject(
                        MANIFEST,
                        PackageFailure::UnknownVariant {
                            resource: resource.identifier.clone(),
                            variant: variant.identifier.clone(),
                            target: variant.resource.clone(),
                        },
                    );
                }
            }
        }
    }

    /// The files of the package that each of its stylesheets names, a
    /// stylesheet being a file named `.css` in any case, whether a document or
    /// a module applies it, rejecting each URL by which one may load from
    /// another host.
    fn stylesheets(&mut self) -> BTreeMap<PackagePath, BTreeSet<PackagePath>> {
        let files = self.files;
        let mut stylesheets = BTreeMap::new();
        for (path, file) in files {
            if !has_extension(path, "css") {
                continue;
            }
            let bytes = file.bytes();
            if let Some(encoding) = stylesheet::encoding_other_than_utf_8(&bytes) {
                let encoding = excerpt(&encoding);
                self.reject(
                    path.as_str(),
                    PackageFailure::StylesheetEncoding { encoding },
                );
                continue;
            }
            let base = Base::of(path);
            let mut named = BTreeSet::new();
            stylesheet::read_urls(&bytes, |url| match url {
                Ok(url) => named.extend(
                    base.resolve(url)
                        .and_then(|named| files.get_key_value(&named))
                        .map(|(named, _)| named),
                ),
                Err(failure) => self.reject(path.as_str(), failure),
            });
            if self.hold(path, named.iter().map(|named| named.as_str())) {
                stylesheets.insert(path.clone(), named.into_iter().cloned().collect());
            }
        }
        stylesheets
    }

    /// Rejects each playlist. Chromium plays a file that begins as one,
    /// whatever its name and media type, and `WebKit` one so named, whatever it
    /// begins with, or one a `type` calls so, a byte order mark before it.
    fn check_playlists(&mut self) {
        for (path, file) in self.files {
            let head = file.head(super::BYTE_ORDER_MARK.len() + PLAYLIST.len());
            let text = head.strip_prefix(super::BYTE_ORDER_MARK).unwrap_or(&head);
            if text.starts_with(PLAYLIST)
                || has_extension(path, "m3u8")
                || has_extension(path, "m3u")
            {
                self.reject(path.as_str(), PackageFailure::Playlist);
            }
        }
    }

    /// The response processing templates the manifest declares, by package
    /// path.
    fn templates(&mut self) -> BTreeMap<PackagePath, PackagedTemplate> {
        let mut templates = BTreeMap::new();
        for resource in self.resources(&TEMPLATE_TYPES) {
            let read = |_: &PackagePath, root: &Element| ResponseProcessing::read_tree(root);
            if let Some((source, processing, _)) = self.document(resource, read) {
                let path = source.path.clone();
                templates.insert(path, PackagedTemplate { source, processing });
            }
        }
        templates
    }

    /// The outcome declaration documents the manifest declares, in its
    /// order.
    fn outcome_declarations(&mut self) -> Vec<PackagedOutcomeDeclaration> {
        let mut declarations = Vec::new();
        for resource in self.resources(&[ResourceType::OutcomeDeclaration]) {
            let read = |_: &PackagePath, root: &Element| OutcomeDeclaration::read_tree(root);
            if let Some((source, declaration, _)) = self.document(resource, read) {
                declarations.push(PackagedOutcomeDeclaration {
                    source,
                    declaration,
                });
            }
        }
        declarations
    }

    /// The external metadata the manifest declares, in its order, each
    /// with the resources that depend on it.
    fn external_metadata(&mut self) -> Vec<PackagedMetadata> {
        // The resources that depend on each, in the order the manifest
        // declares them.
        let mut dependents: BTreeMap<&ResourceIdentifier, BTreeSet<usize>> = BTreeMap::new();
        for (place, resource) in self.manifest.resources.iter().enumerate() {
            for dependency in &resource.dependencies {
                dependents.entry(dependency).or_default().insert(place);
            }
        }
        let mut external = Vec::new();
        for resource in self.resources(&METADATA_TYPES) {
            let lom = resource.resource_type == ResourceType::ResourceMetadata;
            let read = |root: &Element, problems: &mut CappedList<Diagnostic>| {
                if !lom {
                    return Some(None);
                }
                if !root.name.is(Some(LOM_NAMESPACE), "lom") {
                    problems.push(root.unexpected_root("lom", LOM_NAMESPACE));
                    return None;
                }
                let qti = root
                    .elements()
                    .find(|child| child.name.is(Some(QTI_METADATA_NAMESPACE), "qtiMetadata"));
                match qti {
                    Some(qti) => QtiMetadata::read(qti, problems).map(Some),
                    None => Some(None),
                }
            };
            let Some((source, (root, qti))) = self.other_document(resource, read) else {
                continue;
            };
            let describes = dependents
                .get(&resource.identifier)
                .into_iter()
                .flatten()
                .filter_map(|place| self.manifest.resources.get(*place))
                .map(|dependent| dependent.identifier.clone())
                .collect();
            external.push(PackagedMetadata {
                source,
                qti,
                metadata: root,
                describes,
            });
        }
        external
    }

    /// The LTI resource links the manifest declares, by the package path of
    /// their file.
    fn lti_links(&mut self) -> BTreeMap<PackagePath, PackagedLtiLink> {
        let mut links = BTreeMap::new();
        for resource in self.resources(&[ResourceType::BasicLti]) {
            let read = |root: &Element, problems: &mut CappedList<Diagnostic>| {
                if root
                    .name
                    .is(Some(LTI_LINK_NAMESPACE), "cartridge_basiclti_link")
                {
                    Some(())
                } else {
                    let expected = "cartridge_basiclti_link";
                    problems.push(root.unexpected_root(expected, LTI_LINK_NAMESPACE));
                    None
                }
            };
            if let Some((source, (link, ()))) = self.other_document(resource, read) {
                let path = source.path.clone();
                links.insert(path, PackagedLtiLink { source, link });
            }
        }
        links
    }

    /// The stimuli the manifest declares, by package path, with their
    /// assets resolved.
    fn stimuli(&mut self) -> BTreeMap<PackagePath, PackagedStimulus> {
        let mut stimuli = BTreeMap::new();
        for resource in self.resources(&[ResourceType::Stimulus]) {
            let read = |_: &PackagePath, root: &Element| AssessmentStimulus::read_tree(root);
            let Some((source, stimulus, files)) = self.document(resource, read) else {
                continue;
            };
            let assets = self.assets(&source.path, files.iter().map(String::as_str));
            let path = source.path.clone();
            let packaged = PackagedStimulus {
                source,
                identifier: stimulus.identifier,
                title: stimulus.title,
                assets,
            };
            self.drop_model(&path, memory::held_by_stimulus(&packaged));
            stimuli.insert(path, packaged);
        }
        stimuli
    }

    /// The items the manifest declares, by package path, with their
    /// stimuli, assets, templates, and modules resolved among the documents
    /// `declared`.
    fn items(&mut self, declared: &Declared<'_>) -> BTreeMap<PackagePath, PackagedItem> {
        let mut items = BTreeMap::new();
        for resource in self.resources(&[ResourceType::Item]) {
            let read = |_: &PackagePath, root: &Element| AssessmentItem::read_tree(root);
            let Some((source, item, files)) = self.document(resource, read) else {
                continue;
            };
            let path = &source.path;
            let mut stimulus_paths = BTreeMap::new();
            for stimulus_ref in &item.stimulus_refs {
                match target(path, &stimulus_ref.href, &declared.stimuli) {
                    Some(resolved) => {
                        let identifier = stimulus_ref.identifier.clone();
                        if !self.hold(path, [identifier.as_str(), resolved.as_str()]) {
                            break;
                        }
                        stimulus_paths.insert(identifier, resolved);
                    }
                    None => self.reject(
                        path.as_str(),
                        PackageFailure::UnresolvedStimulus {
                            reference: stimulus_ref.identifier.clone(),
                            href: excerpt(&stimulus_ref.href),
                        },
                    ),
                }
            }
            let assets = self.assets(path, files.iter().map(String::as_str));
            let template = self.template(path, &item, &declared.templates);
            let modules = self.resolution_files.modules(
                path,
                &item,
                &mut self.fragments.memory,
                &mut self.rejections,
            );
            let path = path.clone();
            let variables = memory::held_by_variables(&item);
            let packaged = PackagedItem {
                source,
                qti_metadata: QtiMetadata::of(&item),
                variables: DeclaredVariables::of(&item),
                identifier: item.identifier,
                title: item.title,
                stimulus_paths,
                assets,
                template,
                modules: modules.modules,
                resolution_files: modules.resolution_files,
            };
            let held = memory::held_by_item(&packaged).saturating_add(variables);
            self.drop_model(&path, held);
            items.insert(path, packaged);
        }
        items
    }

    /// The section documents the manifest declares, by package path, with
    /// their references resolved among the documents `declared`.
    fn sections(&mut self, declared: &Declared<'_>) -> BTreeMap<PackagePath, PackagedSection> {
        let mut sections = BTreeMap::new();
        for resource in self.resources(&[ResourceType::Section]) {
            let read = |_: &PackagePath, root: &Element| AssessmentSection::read_tree(root);
            let Some((source, section, files)) = self.document(resource, read) else {
                continue;
            };
            let references = References::of_section(&section);
            let targets = self.references(&source.path, &references, declared);
            let files = files.iter().map(String::as_str);
            let hrefs = references.adaptive_hrefs().chain(files);
            let assets = self.assets(&source.path, hrefs);
            let path = source.path.clone();
            let packaged = PackagedSection {
                source,
                section,
                item_paths: targets.items,
                linked_item_paths: targets.linked_items,
                section_paths: targets.sections,
                assets,
            };
            sections.insert(path, packaged);
        }
        sections
    }

    /// The tests the manifest declares, in its order, with their references
    /// resolved among the documents `declared`. Each is read with the
    /// section documents of `sections` its section references include and
    /// the items of `items` its item references name, each resolved against
    /// the document that holds the reference. A section document is read
    /// again in each test that includes it, and counts again.
    fn tests(
        &mut self,
        declared: &Declared<'_>,
        sections: &BTreeMap<PackagePath, PackagedSection>,
        items: &BTreeMap<PackagePath, PackagedItem>,
    ) -> Vec<PackagedTest> {
        let mut tests = Vec::new();
        let documents = self.documents.clone();
        for resource in self.resources(&[ResourceType::Test]) {
            // A test is checked through a reference more than once, and
            // includes its section document once.
            let included = RefCell::new(BTreeMap::new());
            let read = |path: &PackagePath, root: &Element| {
                let resolve = |referrer: Option<&str>, href: &str| {
                    let document = match referrer {
                        Some(name) => sections.get_key_value(name)?.0,
                        None => path,
                    };
                    document.resolve(href)
                };
                AssessmentTest::read_tree_with_documents(
                    root,
                    |referrer, href| {
                        let (name, section) = sections.get_key_value(&resolve(referrer, href)?)?;
                        let bytes = documents.get(name).map_or(0, |(_, bytes)| *bytes);
                        included.borrow_mut().insert(name, bytes);
                        Some((name.as_str(), &section.section))
                    },
                    |referrer, href| Some(&items.get(&resolve(referrer, href)?)?.variables),
                )
            };
            let read = self.document(resource, read);
            let included_bytes = included.into_inner().into_values().sum();
            // Past the limit, each test more would be as much work.
            if let Some(path) = resource.main_file()
                && !self.count_again(path, included_bytes)
            {
                break;
            }
            let Some((source, test, files)) = read else {
                continue;
            };
            let references = References::of_test(&test);
            let targets = self.references(&source.path, &references, declared);
            let files = files.iter().map(String::as_str);
            let hrefs = references.adaptive_hrefs().chain(files);
            let assets = self.assets(&source.path, hrefs);
            tests.push(PackagedTest {
                source,
                test,
                item_paths: targets.items,
                linked_item_paths: targets.linked_items,
                section_paths: targets.sections,
                assets,
            });
        }
        tests
    }

    /// The resources of the manifest whose type is one of `types`, in the
    /// order it declares them.
    fn resources(&self, types: &[ResourceType]) -> impl Iterator<Item = &'p Resource> + use<'p> {
        let types = types.to_vec();
        self.manifest
            .resources
            .iter()
            .filter(move |resource| types.contains(&resource.resource_type))
    }

    /// Reads the QTI document of `resource` with `read`, given its package
    /// path, once its inclusions are resolved, rejecting it when it cannot
    /// be read. Returns with it the references to files that its content
    /// holds, in document order.
    fn document<T>(
        &mut self,
        resource: &'p Resource,
        read: impl FnOnce(&'p PackagePath, &Element) -> Result<T, DocumentError>,
    ) -> Option<(DocumentSource, T, Vec<String>)> {
        let (path, mut root) = self.parsed(resource)?;
        let included = self.fragments.resolve(
            &mut root,
            path,
            resource.files.iter().map(|file| &file.path),
            &mut self.rejections,
        )?;
        self.documents
            .entry(path)
            .and_modify(|(_, bytes)| *bytes = bytes.saturating_add(included));
        match read(path, &root) {
            Ok(document) => {
                if !DROPPED_TYPES.contains(&resource.resource_type) {
                    let counted = self.fragments.memory.hold_model();
                    self.count_memory(path, counted);
                }
                let source = DocumentSource {
                    resource: resource.identifier.clone(),
                    path: path.clone(),
                };
                let mut files = Vec::new();
                visit_asset_references(&root, &mut |_, href| files.push(href.to_owned()));
                Some((source, document, files))
            }
            Err(error) => {
                self.rejections.push_invalid(path.as_str(), error);
                None
            }
        }
    }

    /// The path of the main file of `resource` and the tree of its XML,
    /// rejecting a resource without a main file, one whose main file is that
    /// of a resource read before, and a file that is not well-formed XML in
    /// UTF-8. A main file the package lacks, whether declared and absent or
    /// not declared, `check_declarations` rejects.
    fn parsed(&mut self, resource: &'p Resource) -> Option<(&'p PackagePath, Element)> {
        let Some(path) = resource.main_file() else {
            self.reject(
                MANIFEST,
                PackageFailure::NoMainFile {
                    resource: resource.identifier.clone(),
                },
            );
            return None;
        };
        let file = self.files.get(path)?;
        if let Some((first, _)) = self.documents.get(path) {
            let failure = PackageFailure::SharedDocument {
                first: (*first).clone(),
                other: resource.identifier.clone(),
            };
            self.reject(path.as_str(), failure);
            return None;
        }
        self.documents
            .insert(path, (&resource.identifier, file.size()));
        let bytes = file.bytes();
        let text = match text_of(&bytes) {
            Ok(text) => text,
            Err(failure) => {
                self.reject(path.as_str(), failure);
                return None;
            }
        };
        let counted = self.fragments.memory.read(text, Weights::DOCUMENT);
        if !self.count_memory(path, counted) {
            return None;
        }
        match xml::parse(text) {
            Ok(root) => Some((path, root)),
            Err(error) => {
                self.rejections.push_invalid(path.as_str(), error);
                None
            }
        }
    }

    /// Counts `bytes` that reading the document at `path` expands again
    /// against the limit on a package, rejecting the first document that
    /// passes it. Returns whether they are within it.
    fn count_again(&mut self, path: &PackagePath, bytes: u64) -> bool {
        match self.fragments.count_again(bytes) {
            Ok(()) => true,
            Err(passed) => {
                if let Some(limit_bytes) = passed {
                    self.reject(
                        path.as_str(),
                        PackageFailure::PackageTooLarge { limit_bytes },
                    );
                }
                false
            }
        }
    }

    /// Counts the `bytes` of memory that the package holds of the document at
    /// `path`, whose model is dropped.
    fn drop_model(&mut self, path: &PackagePath, bytes: u64) {
        let counted = self.fragments.memory.drop_model(bytes);
        self.count_memory(path, counted);
    }

    /// Counts the memory of `members`, of a reference of the document at
    /// `path` that resolved, before the package holds them: a reference of
    /// one character may name a file by a path of 1,024. Returns whether it is
    /// within the limit, past which no more are to be resolved.
    fn hold<'t>(&mut self, path: &PackagePath, members: impl IntoIterator<Item = &'t str>) -> bool {
        let counted = self.fragments.memory.count(memory::listed(members));
        self.count_memory(path, counted)
    }

    /// Rejects the document at `path` when counting its memory, `counted`,
    /// first passed the limit. Returns whether it is within the limit.
    fn count_memory(&mut self, path: &PackagePath, counted: Counted) -> bool {
        if let Err(Some(limit_bytes)) = counted {
            self.reject(path.as_str(), PackageFailure::TooMuchMemory { limit_bytes });
        }
        counted.is_ok()
    }

    /// Reads the file of `resource`, an XML document of another schema than
    /// QTI, which `read` checks and reads from its root element, reporting
    /// what it finds wrong in `problems`; the root element is kept as
    /// written. Rejects the file when it cannot be read.
    fn other_document<T>(
        &mut self,
        resource: &'p Resource,
        read: impl FnOnce(&Element, &mut CappedList<Diagnostic>) -> Option<T>,
    ) -> Option<(DocumentSource, (ExtensionElement, T))> {
        let (path, root) = self.parsed(resource)?;
        let mut problems = CappedList::new(MAX_DIAGNOSTICS_REPORTED);
        let read = read(&root, &mut problems);
        if !problems.is_empty() {
            self.rejections
                .push_invalid(path.as_str(), DocumentError::new(problems));
            return None;
        }
        let counted = self.fragments.memory.hold_model();
        self.count_memory(path, counted);
        let source = DocumentSource {
            resource: resource.identifier.clone(),
            path: path.clone(),
        };
        Some((source, (ExtensionElement::from_tree(&root), read?)))
    }

    /// The files that `hrefs`, references of the document at `path` to
    /// files, resolve to, rejecting each that is an absolute URL or
    /// resolves to no file.
    fn assets<'h>(
        &mut self,
        path: &PackagePath,
        hrefs: impl IntoIterator<Item = &'h str>,
    ) -> Vec<AssetReference> {
        let mut assets = Vec::new();
        for href in hrefs {
            if path::is_absolute_url(href) {
                let url = excerpt(href);
                self.reject(path.as_str(), PackageFailure::ExternalAsset { url });
                continue;
            }
            let resolved = path
                .resolve(href)
                .filter(|resolved| self.files.contains_key(resolved));
            let Some(resolved) = resolved else {
                let href = excerpt(href);
                self.reject(path.as_str(), PackageFailure::UnresolvedAsset { href });
                continue;
            };
            if !self.hold(path, [href, resolved.as_str()]) {
                break;
            }
            assets.push(AssetReference {
                href: href.to_owned(),
                path: resolved,
            });
        }
        assets
    }

    /// The template of the package that the response processing of `item`,
    /// at `path`, takes its rules from among `templates`, rejecting the item
    /// when that template is not standard and its `template-location` locates
    /// none.
    fn template(
        &mut self,
        path: &PackagePath,
        item: &AssessmentItem,
        templates: &BTreeSet<&PackagePath>,
    ) -> Option<PackagePath> {
        let processing = item.response_processing.as_ref()?;
        let template = processing.used_template()?;
        if processing.standard_template().is_some() {
            return None;
        }
        let location = processing.template_location.as_ref();
        let resolved = location.and_then(|location| target(path, location, templates));
        if resolved.is_none() {
            self.reject(
                path.as_str(),
                PackageFailure::UnresolvedTemplate {
                    template: excerpt(template),
                    location: location.map(|location| excerpt(location)),
                },
            );
        }
        resolved
    }

    /// The items, the LTI resource links, and the section documents among
    /// those `declared` that the item and section references of
    /// `references`, those of the document at `path`, name, rejecting each
    /// reference that names none.
    fn references(
        &mut self,
        path: &PackagePath,
        references: &References<'_>,
        declared: &Declared<'_>,
    ) -> Targets {
        let mut item_paths = BTreeMap::new();
        let mut linked_item_paths = BTreeMap::new();
        for item_ref in &references.items {
            let identifier = item_ref.identifier.clone();
            let href = &item_ref.href;
            let (resolved, paths) = if let Some(item) = target(path, href, &declared.items) {
                (item, &mut item_paths)
            } else if let Some(link) = target(path, href, &declared.lti_links) {
                (link, &mut linked_item_paths)
            } else {
                self.reject(
                    path.as_str(),
                    PackageFailure::UnresolvedItem {
                        reference: identifier,
                        href: excerpt(href),
                    },
                );
                continue;
            };
            if !self.hold(path, [identifier.as_str(), resolved.as_str()]) {
                break;
            }
            paths.insert(identifier, resolved);
        }
        let mut section_paths = BTreeMap::new();
        for section_ref in &references.sections {
            match target(path, &section_ref.href, &declared.sections) {
                Some(resolved) => {
                    let identifier = section_ref.identifier.clone();
                    if !self.hold(path, [identifier.as_str(), resolved.as_str()]) {
                        break;
                    }
                    section_paths.insert(identifier, resolved);
                }
                None => self.reject(
                    path.as_str(),
                    PackageFailure::UnresolvedSection {
                        reference: section_ref.identifier.clone(),
                        href: excerpt(&section_ref.href),
                    },
                ),
            }
        }
        Targets {
            items: item_paths,
            linked_items: linked_item_paths,
            sections: section_paths,
        }
    }

    /// Records the problem `failure` of `file`.
    fn reject(&mut self, file: &str, failure: PackageFailure) {
        self.rejections.push(Some(file), failure);
    }
}

/// What the item and section references of a test or a section document
/// name.
struct Targets {
    items: BTreeMap<Identifier, PackagePath>,
    linked_items: BTreeMap<Identifier, PackagePath>,
    sections: BTreeMap<Identifier, PackagePath>,
}

/// The package path `href`, written in the document at `base`, resolves to,
/// if it is one of `targets`.
fn target(base: &PackagePath, href: &str, targets: &BTreeSet<&PackagePath>) -> Option<PackagePath> {
    base.resolve(href)
        .filter(|resolved| targets.contains(resolved))
}
