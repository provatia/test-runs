//! Building a package from QTI documents, the parts of items, the files
//! they refer to, and resources as a manifest declares them, with a manifest
//! that declares each, its metadata, and the dependencies between them.

use std::collections::{BTreeMap, BTreeSet};

use bytes::Bytes;
use provatia_qti::{Identifier, xml};

use super::inclusion::included_files;
use super::memory::Memory;
use super::reading::count_manifest;
use super::{Package, text_of};
use crate::archive::{Limits, PackagedFile};
use crate::manifest::{
    Manifest, ManifestIdentifier, ManifestMetadata, PackageSchema, QtiMetadata, Resource,
    ResourceFile, ResourceIdentifier, ResourceMetadata, ResourceType, Variant, VariantIdentifier,
};
use crate::path::PackagePath;
use crate::rejection::{PackageError, PackageFailure, Rejections};

/// The types of the resources whose documents may hold an `xi:include`.
const INCLUDING_TYPES: [ResourceType; 8] = [
    ResourceType::Test,
    ResourceType::Section,
    ResourceType::Item,
    ResourceType::Stimulus,
    ResourceType::Fragment,
    ResourceType::ResponseProcessingTemplate,
    ResourceType::ResponseProcessing,
    ResourceType::OutcomeDeclaration,
];

/// The types of the resources a builder writes first, in the order the
/// manifest declares them; a resource of another type follows them, in the
/// order of [`ResourceType::ALL`].
const RESOURCE_TYPES: [ResourceType; 9] = [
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

/// A package being built from documents and the files they refer to, and
/// from resources as a manifest declares them. A file added by itself has a
/// resource of its own, so that one several documents refer to is held
/// once; a resource added whole keeps its type, its files with their
/// metadata, its `href`, and the dependencies and variants that name a
/// resource of the package. Building makes each resource of a document
/// depend on the resources of the documents, the templates, and the files
/// its document refers to, the module resolution files an item's modules
/// are resolved through and the files its document includes among them.
/// The package and each resource carry the metadata given for them, and that
/// of an item gains the QTI metadata which its document states and neither
/// the resource nor external metadata of the item has.
///
/// ```
/// use bytes::Bytes;
/// use provatia_qti::{AssessmentItem, Identifier};
/// use provatia_qti_package::{Limits, Package, PackageBuilder, ResourceType, package_path};
///
/// let item = AssessmentItem::read(r#"
///     <qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
///         identifier="mars" title="Mars" time-dependent="false">
///       <qti-item-body><p><img src="../images/mars.svg" alt="Mars"/></p></qti-item-body>
///     </qti-assessment-item>"#)?;
/// let path = |name| package_path(name).expect("the name is a package path");
/// let mut builder = PackageBuilder::new(Identifier::from_static("planets"));
/// builder
///     .typed_file(path("items/mars.xml"), ResourceType::Item, item.to_xml().into())
///     .typed_file(
///         path("images/mars.svg"),
///         ResourceType::WebContent,
///         Bytes::from_static(b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>"),
///     );
/// let archive = builder.build(Limits::default())?;
///
/// let package = Package::read(&archive, Limits::default())?;
/// assert_eq!(package.item("items/mars.xml"), Some(item));
/// let mars = &package.items()["items/mars.xml"];
/// assert_eq!(mars.assets[0].path.as_str(), "images/mars.svg");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug)]
pub struct PackageBuilder {
    identifier: ManifestIdentifier,
    metadata: ManifestMetadata,
    /// The resources added, each by the order it was added in.
    resources: BTreeMap<usize, Added>,
    /// The resources that declare each file added, by the order of
    /// [`PackageBuilder::resources`].
    declared_by: BTreeMap<PackagePath, BTreeSet<usize>>,
    /// The bytes of each file added.
    files: BTreeMap<PackagePath, PackagedFile>,
}

impl PackageBuilder {
    /// A builder of the package `identifier`, which holds nothing and whose
    /// manifest declares only the schema `QTI Package`.
    #[must_use]
    pub fn new(identifier: Identifier) -> Self {
        Self {
            identifier: ManifestIdentifier(identifier),
            metadata: ManifestMetadata {
                schema: PackageSchema::QtiPackage,
                curriculum_standards: None,
                lom: None,
            },
            resources: BTreeMap::new(),
            declared_by: BTreeMap::new(),
            files: BTreeMap::new(),
        }
    }

    /// Gives the manifest `metadata`, in place of any given before.
    pub fn package_metadata(&mut self, metadata: ManifestMetadata) -> &mut Self {
        self.metadata = metadata;
        self
    }

    /// Adds the file of `bytes` at `path`, as written, in a resource of
    /// `resource_type` of its own, in place of anything added there before:
    /// a document whose bytes are kept, such as an item with comments, or a
    /// template of type `imsqti_resprocessing_xmlv3p0`.
    pub fn typed_file(
        &mut self,
        path: PackagePath,
        resource_type: ResourceType,
        bytes: Bytes,
    ) -> &mut Self {
        let added = Added {
            resource_type,
            identifier: None,
            href: Some(path.clone()),
            metadata: None,
            files: vec![ResourceFile {
                path: path.clone(),
                metadata: None,
            }],
            dependencies: Vec::new(),
            variants: Vec::new(),
            undeclared: Vec::new(),
        };
        self.add(added, [(path, bytes)])
    }

    /// Adds `resource`, as a manifest declares it, with the bytes of its
    /// files that `files` gives, in place of each resource added before
    /// whose document or first file it declares; another file that both
    /// declare, such as a stylesheet, stays with both. Building
    /// rejects a file of `files` it does not declare. Its
    /// type, its `href`, its metadata, and its files with their
    /// metadata are written as given, and its identifier unless a resource
    /// written before it has that identifier. A dependency or a variant
    /// names a resource by the identifier it was added with: it is written
    /// with the identifier that resource is written with, and left out when
    /// no resource, or more than one, was added with it. A variant keeps its
    /// own identifier unless a resource or a variant written before it has
    /// it. Building adds the dependencies it finds, as for every resource.
    pub fn resource(
        &mut self,
        resource: Resource,
        files: impl IntoIterator<Item = (PackagePath, Bytes)>,
    ) -> &mut Self {
        let added = Added {
            resource_type: resource.resource_type,
            identifier: Some(resource.identifier),
            href: resource.href,
            metadata: resource.metadata,
            files: resource.files,
            dependencies: resource.dependencies,
            variants: resource.variants,
            undeclared: Vec::new(),
        };
        self.add(added, files)
    }

    /// The metadata of the resource whose document or first file is at
    /// `path`, or else of the first that declares the file there, empty when
    /// it had none, or `None` when no file was added there.
    pub fn resource_metadata(&mut self, path: &PackagePath) -> Option<&mut ResourceMetadata> {
        let declaring = self.declared_by.get(path)?;
        let order = declaring
            .iter()
            .find(|order| self.leads(**order, path))
            .or_else(|| declaring.first())?;
        let resource = self.resources.get_mut(order)?;
        Some(resource.metadata.get_or_insert_default())
    }

    /// The ZIP archive of the package of what was added, each document
    /// written as given and the metadata of an item completed with what its
    /// document states, once [`Package::read`] has read it within `limits`.
    ///
    /// # Errors
    ///
    /// Returns each file given with [`PackageBuilder::resource`] that the
    /// resource does not declare, and reads nothing; otherwise every
    /// problem for which [`Package::read`] rejects the package: among them
    /// each reference of a document to a document, a part, or a file that
    /// was not added, so that a test is written only with every item,
    /// section, stimulus, template, fragment, and file it refers to, a file
    /// a resource declares and whose bytes were not given, and what passes
    /// a limit.
    pub fn build(&self, limits: Limits) -> Result<Bytes, PackageError> {
        let mut undeclared = Rejections::new();
        for path in self.resources.values().flat_map(|added| &added.undeclared) {
            undeclared.push(Some(path.as_str()), PackageFailure::UndeclaredGivenFile);
        }
        if !undeclared.is_empty() {
            return Err(undeclared.into());
        }
        let mut added: Vec<&Added> = self.resources.values().collect();
        added.sort_by_key(|added| (rank(added.resource_type), added.lead()));
        let identifiers = identifiers(&self.identifier, &added);
        let written = written_identifiers(&added, &identifiers);
        let named = |identifier: &ResourceIdentifier| written.get(identifier).copied().cloned();
        let mut resources: Vec<Resource> = added
            .iter()
            .zip(identifiers.iter().cloned())
            .map(|(added, identifier)| Resource {
                identifier,
                resource_type: added.resource_type,
                href: added.href.clone(),
                metadata: added.metadata.clone(),
                files: added.files.clone(),
                dependencies: added.dependencies.iter().filter_map(named).collect(),
                variants: added
                    .variants
                    .iter()
                    .filter_map(|variant| {
                        Some(Variant {
                            resource: named(&variant.resource)?,
                            ..variant.clone()
                        })
                    })
                    .collect(),
            })
            .collect();
        identify_variants(&self.identifier, &mut resources);
        let manifest = Manifest {
            identifier: self.identifier.clone(),
            metadata: self.metadata.clone(),
            resources,
        };
        let mut memory = Memory::new(limits.document_memory_bytes);
        // Reading the archive refuses what passes the limit, but only once all
        // of it was held.
        count_manifest(&manifest.to_xml(), &mut memory)?;
        let mut package = Package::from_parts(manifest, self.files.clone(), limits, memory)?;
        package.depend();
        package.complete_metadata();
        let archive = package.write();
        // One package is held at a time.
        drop(package);
        Package::read(&archive, limits)?;
        Ok(archive)
    }

    /// Whether the document or first file of the resource added as `order`
    /// is at `path`.
    fn leads(&self, order: usize, path: &PackagePath) -> bool {
        self.resources
            .get(&order)
            .is_some_and(|resource| resource.lead() == Some(path))
    }

    /// Adds `added`, with the bytes of its files, in place of each resource
    /// added before whose document or first file it declares. A path of
    /// `files` that `added` does not declare is kept in it, for building to
    /// reject.
    fn add(
        &mut self,
        mut added: Added,
        files: impl IntoIterator<Item = (PackagePath, Bytes)>,
    ) -> &mut Self {
        let replaced: BTreeSet<usize> = added
            .files
            .iter()
            .filter_map(|file| Some((&file.path, self.declared_by.get(&file.path)?)))
            .flat_map(|(path, declaring)| {
                declaring
                    .iter()
                    .copied()
                    .filter(|order| self.leads(*order, path))
            })
            .collect();
        for order in replaced {
            if let Some(earlier) = self.resources.remove(&order) {
                for file in earlier.files {
                    let Some(declaring) = self.declared_by.get_mut(&file.path) else {
                        continue;
                    };
                    declaring.remove(&order);
                    if declaring.is_empty() {
                        self.declared_by.remove(&file.path);
                        self.files.remove(&file.path);
                    }
                }
            }
        }
        let order = self
            .resources
            .last_key_value()
            .map_or(0, |(order, _)| order + 1);
        for file in &added.files {
            self.declared_by
                .entry(file.path.clone())
                .or_default()
                .insert(order);
        }
        let declared: BTreeSet<&PackagePath> = added.files.iter().map(|file| &file.path).collect();
        let mut undeclared = Vec::new();
        for (path, bytes) in files {
            if declared.contains(&path) {
                self.files.insert(path, PackagedFile::from(bytes));
            } else {
                undeclared.push(path);
            }
        }
        added.undeclared = undeclared;
        self.resources.insert(order, added);
        self
    }
}

impl Package {
    /// Makes each resource of the manifest depend on the resources of the
    /// documents and files its document refers to, which reading resolved,
    /// besides those it depends on already, in the order the manifest
    /// declares them.
    fn depend(&mut self) {
        // The place of each resource in the manifest, which orders the
        // dependencies of a resource.
        let places: BTreeMap<&ResourceIdentifier, usize> = self
            .manifest
            .resources
            .iter()
            .enumerate()
            .map(|(place, resource)| (&resource.identifier, place))
            .collect();
        // Each resource by the path of its document or file.
        let declaring: BTreeMap<&PackagePath, &ResourceIdentifier> = self
            .manifest
            .resources
            .iter()
            .flat_map(|resource| {
                resource
                    .files
                    .iter()
                    .map(move |file| (&file.path, &resource.identifier))
            })
            .collect();
        let mut targets = self.referenced();
        // The files each document and fragment includes, from its tree as
        // written, which reading parsed already.
        let included: Vec<(&PackagePath, BTreeSet<PackagePath>)> = self
            .manifest
            .resources
            .iter()
            .filter(|resource| INCLUDING_TYPES.contains(&resource.resource_type))
            .filter_map(|resource| {
                let path = resource.main_file()?;
                let bytes = self.files.get(path)?.bytes();
                let root = xml::parse(text_of(&bytes).ok()?).ok()?;
                let files = included_files(&root, path)
                    .into_iter()
                    .map(|(file, _)| file);
                Some((path, files.collect()))
            })
            .collect();
        for (path, files) in &included {
            targets.entry(path).or_default().extend(files);
        }
        let dependencies: Vec<Vec<ResourceIdentifier>> = self
            .manifest
            .resources
            .iter()
            .map(|resource| {
                let found = resource
                    .main_file()
                    .and_then(|path| targets.get(path))
                    .into_iter()
                    .flatten()
                    .filter_map(|referenced| declaring.get(referenced).copied());
                let depended: BTreeSet<(usize, &ResourceIdentifier)> = found
                    .chain(&resource.dependencies)
                    .filter(|identifier| **identifier != resource.identifier)
                    .filter_map(|identifier| Some((*places.get(identifier)?, identifier)))
                    .collect();
                depended
                    .into_iter()
                    .map(|(_, identifier)| identifier.clone())
                    .collect()
            })
            .collect();
        for (resource, dependencies) in self.manifest.resources.iter_mut().zip(dependencies) {
            resource.dependencies = dependencies;
        }
    }

    /// Completes the QTI metadata of the resource of each item with what its
    /// document states.
    fn complete_metadata(&mut self) {
        let mut external: BTreeMap<&ResourceIdentifier, Vec<&QtiMetadata>> = BTreeMap::new();
        for metadata in &self.external_metadata {
            for described in &metadata.describes {
                external.entry(described).or_default().extend(&metadata.qti);
            }
        }
        let items = &self.items;
        for resource in &mut self.manifest.resources {
            if resource.resource_type != ResourceType::Item {
                continue;
            }
            let Some(item) = resource.main_file().and_then(|path| items.get(path)) else {
                continue;
            };
            let elsewhere = external
                .get(&resource.identifier)
                .map_or(&[][..], Vec::as_slice);
            let mut metadata = resource.metadata.take().unwrap_or_default();
            let mut qti = metadata.qti.take().unwrap_or_default();
            qti.complete(&item.qti_metadata, elsewhere);
            metadata.qti = (qti != QtiMetadata::default()).then_some(qti);
            resource.metadata = (metadata != ResourceMetadata::default()).then_some(metadata);
        }
    }

    /// The documents and files each document refers to, by the path of the
    /// referring document, as reading resolved them.
    fn referenced(&self) -> BTreeMap<&PackagePath, BTreeSet<&PackagePath>> {
        let mut targets: BTreeMap<&PackagePath, BTreeSet<&PackagePath>> = BTreeMap::new();
        for test in &self.tests {
            let referenced = test
                .item_paths
                .values()
                .chain(test.linked_item_paths.values())
                .chain(test.section_paths.values());
            let assets = test.assets.iter().map(|asset| &asset.path);
            targets.insert(&test.source.path, referenced.chain(assets).collect());
        }
        for section in self.sections.values() {
            let referenced = section
                .item_paths
                .values()
                .chain(section.linked_item_paths.values())
                .chain(section.section_paths.values());
            let assets = section.assets.iter().map(|asset| &asset.path);
            targets.insert(&section.source.path, referenced.chain(assets).collect());
        }
        for item in self.items.values() {
            let assets = item.assets.iter().map(|asset| &asset.path);
            let modules = item
                .modules
                .values()
                .flat_map(|locations| [&locations.primary, &locations.fallback])
                .flatten()
                .map(|location| &location.file);
            let referenced = item
                .stimulus_paths
                .values()
                .chain(assets)
                .chain(modules)
                .chain(&item.resolution_files)
                .chain(&item.template);
            targets.insert(&item.source.path, referenced.collect());
        }
        for stimulus in self.stimuli.values() {
            let assets = stimulus.assets.iter().map(|asset| &asset.path);
            targets.insert(&stimulus.source.path, assets.collect());
        }
        targets
    }
}

/// A resource added to a builder, which building declares with an
/// identifier.
#[derive(Debug)]
struct Added {
    resource_type: ResourceType,
    /// The identifier it was declared with, which building keeps unless a
    /// resource written before it has it.
    identifier: Option<ResourceIdentifier>,
    href: Option<PackagePath>,
    metadata: Option<ResourceMetadata>,
    files: Vec<ResourceFile>,
    /// The resources it depends on, by the identifiers they were added
    /// with.
    dependencies: Vec<ResourceIdentifier>,
    /// Its variants, each naming its resource by the identifier that
    /// resource was added with.
    variants: Vec<Variant>,
    /// The paths of the files given with it that it does not declare.
    undeclared: Vec<PackagePath>,
}

impl Added {
    /// The path that orders the resource among those of its type: its
    /// `href`, or its first file.
    fn lead(&self) -> Option<&PackagePath> {
        self.href
            .as_ref()
            .or_else(|| self.files.first().map(|file| &file.path))
    }
}

/// The place of resources of `resource_type` in the manifest: that of
/// [`RESOURCE_TYPES`], or after them, in the order of the type.
fn rank(resource_type: ResourceType) -> (usize, ResourceType) {
    let place = RESOURCE_TYPES
        .iter()
        .position(|listed| *listed == resource_type)
        .unwrap_or(RESOURCE_TYPES.len());
    (place, resource_type)
}

/// The identifier of each of `added`, in its order: the one it was declared
/// with, unless the manifest, whose identifier is `manifest`, or a resource
/// before it has it, or else the first free one of the word of its type
/// numbered from 1, such as `item-1`. The identifiers of a manifest and its
/// resources are of the type `xs:ID`, unique in the document.
fn identifiers(manifest: &ManifestIdentifier, added: &[&Added]) -> Vec<ResourceIdentifier> {
    let mut taken = BTreeSet::from([ResourceIdentifier(manifest.0.clone())]);
    let kept: Vec<Option<ResourceIdentifier>> = added
        .iter()
        .map(|added| {
            added
                .identifier
                .clone()
                .filter(|identifier| taken.insert(identifier.clone()))
        })
        .collect();
    let mut numbers: BTreeMap<&str, usize> = BTreeMap::new();
    added
        .iter()
        .zip(kept)
        .map(|(added, kept)| {
            kept.unwrap_or_else(|| {
                let word = kind(added.resource_type);
                let number = numbers.entry(word).or_insert(0);
                loop {
                    *number += 1;
                    let numbered =
                        ResourceIdentifier(Identifier::from_static(word).numbered(*number));
                    if taken.insert(numbered.clone()) {
                        break numbered;
                    }
                }
            })
        })
        .collect()
}

/// The identifier each of `added` is written with, `identifiers` in its
/// order, by the identifier it was added with, for each identifier that
/// one of them alone was added with.
fn written_identifiers<'a>(
    added: &[&'a Added],
    identifiers: &'a [ResourceIdentifier],
) -> BTreeMap<&'a ResourceIdentifier, &'a ResourceIdentifier> {
    let mut written = BTreeMap::new();
    let mut repeated = BTreeSet::new();
    for (added, identifier) in added.iter().zip(identifiers) {
        if let Some(declared) = &added.identifier
            && written.insert(declared, identifier).is_some()
        {
            repeated.insert(declared);
        }
    }
    written.retain(|declared, _| !repeated.contains(declared));
    written
}

/// Gives each variant of `resources` the identifier it was declared with,
/// unless the manifest, whose identifier is `manifest`, a resource, or a
/// variant before it has it, or else the first free one of the word
/// `variant` numbered from 1, such as `variant-1`.
fn identify_variants(manifest: &ManifestIdentifier, resources: &mut [Resource]) {
    let mut taken: BTreeSet<Identifier> = resources
        .iter()
        .map(|resource| resource.identifier.0.clone())
        .chain([manifest.0.clone()])
        .collect();
    let mut number = 0;
    for variant in resources
        .iter_mut()
        .flat_map(|resource| &mut resource.variants)
    {
        if taken.insert(variant.identifier.0.clone()) {
            continue;
        }
        variant.identifier = loop {
            number += 1;
            let numbered = Identifier::from_static("variant").numbered(number);
            if taken.insert(numbered.clone()) {
                break VariantIdentifier(numbered);
            }
        };
    }
}

/// The word the identifier a builder gives a resource of `resource_type`
/// begins with.
fn kind(resource_type: ResourceType) -> &'static str {
    match resource_type {
        ResourceType::Test => "test",
        ResourceType::Section => "section",
        ResourceType::Item => "item",
        ResourceType::Stimulus => "stimulus",
        ResourceType::ResponseProcessingTemplate | ResourceType::ResponseProcessing => "template",
        ResourceType::Fragment => "fragment",
        ResourceType::OutcomeDeclaration => "outcome",
        ResourceType::WebContent => "file",
        ResourceType::LearningApplicationResource
        | ResourceType::BasicLti
        | ResourceType::ControlFile
        | ResourceType::ResourceMetadata
        | ResourceType::ResourceExtensionMetadata
        | ResourceType::UsageData
        | ResourceType::Pls
        | ResourceType::Css2
        | ResourceType::Css3
        | ResourceType::Extension => "resource",
    }
}
