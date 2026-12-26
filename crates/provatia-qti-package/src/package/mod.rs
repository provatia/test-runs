//! Packages: reading one, its manifest, QTI documents, and the references
//! between them; building one from documents; and writing either.

mod builder;
mod inclusion;
mod memory;
mod modules;
mod moving;
mod reading;
mod references;
mod stylesheet;

pub use builder::PackageBuilder;
pub use inclusion::{included_files, resolve_inclusions};
pub use memory::reading_bytes;
pub use modules::{ModuleLocation, ModuleLocations, ModuleResolution, module_file};
pub use moving::{name_moved_documents, names_other_files};
pub use stylesheet::stylesheet_files;

use std::collections::{BTreeMap, BTreeSet};
use std::iter;

use bytes::Bytes;
use provatia_qti::{
    AssessmentItem, AssessmentSection, AssessmentStimulus, AssessmentTest, DeclaredVariables,
    ExtensionElement, Identifier, OutcomeDeclaration, ResponseProcessing,
};

use self::memory::Memory;
use crate::archive::{self, Limits, PackagedFile};
use crate::manifest::{MANIFEST, Manifest, QtiMetadata, ResourceIdentifier};
use crate::path::PackagePath;
use crate::rejection::{PackageError, PackageFailure};

/// The byte order mark of UTF-8, with which some editors begin a file.
const BYTE_ORDER_MARK: &[u8] = b"\xef\xbb\xbf";

/// The text that the bytes of a file hold, without its byte order mark, by
/// "Documents are UTF-8" of `qti/content-packages`. A file of another
/// encoding has no position to report beyond its name.
fn text_of(bytes: &[u8]) -> Result<&str, PackageFailure> {
    std::str::from_utf8(bytes.strip_prefix(BYTE_ORDER_MARK).unwrap_or(bytes))
        .map_err(|_| PackageFailure::NotUtf8)
}

/// A content package whose every reference resolves within it.
#[derive(Debug, Clone)]
pub struct Package {
    manifest: Manifest,
    files: BTreeMap<PackagePath, PackagedFile>,
    tests: Vec<PackagedTest>,
    sections: BTreeMap<PackagePath, PackagedSection>,
    items: BTreeMap<PackagePath, PackagedItem>,
    stimuli: BTreeMap<PackagePath, PackagedStimulus>,
    templates: BTreeMap<PackagePath, PackagedTemplate>,
    outcome_declarations: Vec<PackagedOutcomeDeclaration>,
    external_metadata: Vec<PackagedMetadata>,
    lti_links: BTreeMap<PackagePath, PackagedLtiLink>,
    stylesheets: BTreeMap<PackagePath, BTreeSet<PackagePath>>,
    /// The files that resources of type `imsqti_fragment_xmlv3p0` declare.
    fragments: BTreeSet<PackagePath>,
    /// The place in the manifest of the resource of each item and stimulus,
    /// by the package path of the document.
    places: BTreeMap<PackagePath, usize>,
}

impl Package {
    /// Reads a package from the bytes of its ZIP archive, rejecting it with
    /// every problem found. The package shares the memory of `archive`, in
    /// which its files stay as the archive holds them ([`PackagedFile`]). It
    /// holds the tests and the section documents, and of each item and
    /// stimulus what [`PackagedItem`] and [`PackagedStimulus`] say, which
    /// [`Package::item`] and [`Package::stimulus`] read again.
    ///
    /// Each QTI document is read once the `xi:include`s it holds are
    /// replaced by what they include, as [`InclusionFailure`] lists the
    /// ways an inclusion fails. The files a document includes may expand it
    /// to the limit `limits` sets on one file, and no deeper than
    /// [`provatia_qti::xml::MAX_DEPTH`] elements, and the files of the
    /// package may expand to the limit on a package with what reading
    /// expands again: what each document includes, and the section
    /// documents each test includes.
    ///
    /// [`InclusionFailure`]: crate::InclusionFailure
    /// [`PackageFailure`]: crate::PackageFailure
    ///
    /// ```
    /// use bytes::Bytes;
    /// use provatia_qti_package::{Limits, Package};
    ///
    /// // The package of `doc/planets/` as a ZIP archive.
    /// # let archive: Vec<u8> = include!(concat!(env!("CARGO_MANIFEST_DIR"), "/doc/planets.rs"));
    /// let archive = Bytes::from(archive);
    /// let package = Package::read(&archive, Limits::default())?;
    /// assert_eq!(package.items()["items/mars.xml"].title, "Mars");
    ///
    /// let small = Limits { file_bytes: 64, ..Limits::default() };
    /// let error = Package::read(&archive, small).expect_err("the manifest is larger");
    /// assert_eq!(
    ///     error.to_string(),
    ///     "imsmanifest.xml: the file expands beyond the limit of 64 bytes for one file"
    /// );
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns every problem found, each a [`PackageFailure`]. Problems of
    /// the archive's entries are reported alone, since the package's files
    /// are not known until the entries are read, and so is a manifest that is
    /// missing or invalid, since the package's resources are not known
    /// without it. An archive that cannot be read, more entries than
    /// `limits` allow, a file beyond `limits`, and a document that would take
    /// more memory than they allow stop reading at once.
    pub fn read(archive: &Bytes, limits: Limits) -> Result<Self, PackageError> {
        let files = archive::unpack(archive, limits)?;
        let mut memory = Memory::new(limits.document_memory_bytes);
        let manifest = reading::manifest(&files, &mut memory)?;
        Self::from_parts(manifest, files, limits, memory)
    }

    /// The manifest the package was read with, its resources in the order
    /// it declares them.
    #[must_use]
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// The tests, in the order the manifest declares them.
    #[must_use]
    pub fn tests(&self) -> &[PackagedTest] {
        &self.tests
    }

    /// The section documents, by package path.
    #[must_use]
    pub fn sections(&self) -> &BTreeMap<PackagePath, PackagedSection> {
        &self.sections
    }

    /// The items, by package path.
    #[must_use]
    pub fn items(&self) -> &BTreeMap<PackagePath, PackagedItem> {
        &self.items
    }

    /// The item at `path`, read again with its inclusions resolved; `None`
    /// when the package holds no item there.
    #[must_use]
    pub fn item(&self, path: &str) -> Option<AssessmentItem> {
        let (path, _) = self.items.get_key_value(path)?;
        AssessmentItem::read_tree(&self.tree(path)?).ok()
    }

    /// The stimuli, by package path.
    #[must_use]
    pub fn stimuli(&self) -> &BTreeMap<PackagePath, PackagedStimulus> {
        &self.stimuli
    }

    /// The stimulus at `path`, read again with its inclusions resolved;
    /// `None` when the package holds no stimulus there.
    #[must_use]
    pub fn stimulus(&self, path: &str) -> Option<AssessmentStimulus> {
        let (path, _) = self.stimuli.get_key_value(path)?;
        AssessmentStimulus::read_tree(&self.tree(path)?).ok()
    }

    /// The response processing templates, by package path.
    #[must_use]
    pub fn templates(&self) -> &BTreeMap<PackagePath, PackagedTemplate> {
        &self.templates
    }

    /// The outcome declaration documents, in the order the manifest
    /// declares them.
    #[must_use]
    pub fn outcome_declarations(&self) -> &[PackagedOutcomeDeclaration] {
        &self.outcome_declarations
    }

    /// The external metadata of the package, in the order the manifest
    /// declares it: each resource of type `resourcemetadata/xml` or
    /// `resourceextmetadata/xml`, with the resources it describes.
    #[must_use]
    pub fn external_metadata(&self) -> &[PackagedMetadata] {
        &self.external_metadata
    }

    /// The LTI resource links of the package, resources of type
    /// `imsbasiclti_xmlv1p3`, by the package path of their file, which an
    /// item reference may name in the place of an item.
    #[must_use]
    pub fn lti_links(&self) -> &BTreeMap<PackagePath, PackagedLtiLink> {
        &self.lti_links
    }

    /// The stylesheets of the package, its files named `.css` in any case, by
    /// package path, each with the files of the package it names, which a
    /// browser that applies it loads.
    #[must_use]
    pub fn stylesheets(&self) -> &BTreeMap<PackagePath, BTreeSet<PackagePath>> {
        &self.stylesheets
    }

    /// The bytes of a file of the package.
    #[must_use]
    pub fn file(&self, path: &str) -> Option<&PackagedFile> {
        self.files.get(path)
    }

    /// The package as a ZIP archive: its manifest, written from
    /// [`Package::manifest`], and each of its other files as read, so that
    /// each document keeps its `xi:include`s and each fragment its bytes.
    /// [`Package::read`] reads the archive to an equal package.
    ///
    /// # Panics
    ///
    /// Never: a ZIP archive written in memory holds files of any number and
    /// size, and names longer than those of [`PackagePath`].
    #[must_use]
    pub fn write(&self) -> Bytes {
        let manifest = PackagedFile::from(Bytes::from(self.manifest.to_xml()));
        let others = self
            .files
            .iter()
            .filter(|(path, _)| path.as_str() != MANIFEST)
            .map(|(path, file)| (path.as_str(), file));
        archive::pack(iter::once((MANIFEST, &manifest)).chain(others))
            .expect("the files of a package are written to memory")
    }
}

/// Where a document of the package is: the resource of the manifest that
/// declares it, and the package path of its file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentSource {
    /// The identifier of the resource.
    pub resource: ResourceIdentifier,
    /// The package path of the document's file.
    pub path: PackagePath,
}

/// A test of the package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackagedTest {
    /// Where the test is.
    pub source: DocumentSource,
    /// The test, read and validated with its inclusions resolved.
    pub test: AssessmentTest,
    /// The package path of the item each item reference of its inline
    /// sections names.
    pub item_paths: BTreeMap<Identifier, PackagePath>,
    /// The package path of the LTI resource link each item reference of
    /// its inline sections names in the place of an item.
    pub linked_item_paths: BTreeMap<Identifier, PackagePath>,
    /// The package path of the section document each section reference of
    /// its test parts and inline sections names.
    pub section_paths: BTreeMap<Identifier, PackagePath>,
    /// The files it refers to, in document order: the engine settings,
    /// usage data, and metadata files of its inline adaptive sections, then
    /// the files its stylesheets and the content of its rubric blocks and
    /// feedback load.
    pub assets: Vec<AssetReference>,
}

/// A section document of the package, which a section reference names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackagedSection {
    /// Where the section document is.
    pub source: DocumentSource,
    /// The section, read and validated with its inclusions resolved.
    pub section: AssessmentSection,
    /// The package path of the item each item reference of the section and
    /// its inline sections names.
    pub item_paths: BTreeMap<Identifier, PackagePath>,
    /// The package path of the LTI resource link each item reference of
    /// the section and its inline sections names in the place of an item.
    pub linked_item_paths: BTreeMap<Identifier, PackagePath>,
    /// The package path of the section document each section reference of
    /// the section and its inline sections names.
    pub section_paths: BTreeMap<Identifier, PackagePath>,
    /// The files it refers to, in document order: the engine settings,
    /// usage data, and metadata files of the section and its inline
    /// sections, when adaptive, then the files the content of their rubric
    /// blocks loads.
    pub assets: Vec<AssetReference>,
}

/// An item of the package, which was read and validated with its inclusions
/// resolved, and which [`Package::item`] reads again: the items of a package
/// together would take many times the memory of its archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackagedItem {
    /// Where the item is.
    pub source: DocumentSource,
    /// The identifier of the item.
    pub identifier: Identifier,
    /// The title of the item.
    pub title: String,
    /// The QTI metadata its document states.
    pub qti_metadata: QtiMetadata,
    /// The variables of the item, which the tests that refer to it read.
    pub variables: DeclaredVariables,
    /// The package path of the stimulus each stimulus reference names.
    pub stimulus_paths: BTreeMap<Identifier, PackagePath>,
    /// The files it refers to, in document order: its asset references
    /// except its stimulus references and the module locations of its
    /// portable custom interactions.
    pub assets: Vec<AssetReference>,
    /// The package path of the response processing template that gives the
    /// rules of its response processing, unless the template is standard or
    /// there is none.
    pub template: Option<PackagePath>,
    /// The locations of each module its portable custom interactions name.
    pub modules: BTreeMap<Identifier, ModuleLocations>,
    /// The module resolution files of the package its modules were
    /// resolved through.
    pub resolution_files: BTreeSet<PackagePath>,
}

/// A stimulus of the package, which was read and validated with its
/// inclusions resolved, and which [`Package::stimulus`] reads again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackagedStimulus {
    /// Where the stimulus is.
    pub source: DocumentSource,
    /// The identifier of the stimulus.
    pub identifier: Identifier,
    /// The title of the stimulus.
    pub title: String,
    /// The files it refers to, in document order.
    pub assets: Vec<AssetReference>,
}

/// A response processing template of the package: a resource of type
/// `imsqti_rptemplate_xmlv3p0` or `imsqti_resprocessing_xmlv3p0`, whose
/// document is a `qti-response-processing` (interpretation INT-027 of the
/// conformance suite).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackagedTemplate {
    /// Where the template is.
    pub source: DocumentSource,
    /// Its rules, read with its inclusions resolved.
    pub processing: ResponseProcessing,
}

/// An outcome declaration of the package: a resource of type
/// `imsqti_outcomes_xmlv3p0`, whose document is a
/// `qti-outcome-declaration`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackagedOutcomeDeclaration {
    /// Where the declaration is.
    pub source: DocumentSource,
    /// The declaration, read and validated.
    pub declaration: OutcomeDeclaration,
}

/// External metadata of the package: a resource of type
/// `resourcemetadata/xml`, whose file holds LOM metadata that may hold QTI
/// metadata, or of type `resourceextmetadata/xml`, whose file holds
/// metadata of another schema (QTI 3 Best Practices and Implementation
/// Guide, section 6.3 "External QTI Metadata").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackagedMetadata {
    /// Where the metadata is.
    pub source: DocumentSource,
    /// The QTI metadata the LOM metadata holds, read into its fields.
    pub qti: Option<QtiMetadata>,
    /// The root element of the file, kept as written.
    pub metadata: ExtensionElement,
    /// The resources that depend on it, which it describes, in the order
    /// the manifest declares them.
    pub describes: Vec<ResourceIdentifier>,
}

/// An LTI resource link of the package: a resource of type
/// `imsbasiclti_xmlv1p3`, whose file describes the link as a
/// `cartridge_basiclti_link` (QTI 3 Best Practices and Implementation
/// Guide, section 6.2.9.2 "Identifying LTI resources in a manifest").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackagedLtiLink {
    /// Where the link is.
    pub source: DocumentSource,
    /// The `cartridge_basiclti_link`, kept as written.
    pub link: ExtensionElement,
}

/// A file a document refers to, such as an image or a stylesheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetReference {
    /// The reference as the document holds it once its inclusions are
    /// resolved.
    pub href: String,
    /// The package path it resolves to.
    pub path: PackagePath,
}
