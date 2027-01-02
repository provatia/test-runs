//! Packages: reading one, its manifest, QTI documents, and the references
//! between them; building one from documents; and writing either.

mod builder;
mod file_rules;
mod memory;
mod modules;
mod moving;
mod reading;
mod references;
mod stylesheet;
mod template_rules;
mod text_offsets;
mod xml_base;

pub use builder::PackageBuilder;
pub use file_rules::{check_file, check_styles};
pub use memory::reading_bytes;
pub use modules::{ModuleLocation, ModuleLocations, ModuleResolution, module_file};
pub use moving::{identify_document, name_moved_documents, names_other_files};
pub use stylesheet::{MAX_STYLESHEET_BYTES, stylesheet_files};
pub use template_rules::write_template_rules;
pub use xml_base::resolve_bases;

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
    stylesheets: BTreeMap<PackagePath, BTreeSet<PackagePath>>,
    /// What stands before the identifier of each document but not in its file.
    identifier_prefix: Option<Identifier>,
}

impl Package {
    /// Reads a package from the bytes of its ZIP archive, rejecting it with
    /// every problem found. The package shares the memory of `archive`, in
    /// which its files stay as the archive holds them ([`PackagedFile`]). It
    /// holds the tests and the section documents, and of each item and
    /// stimulus what [`PackagedItem`] and [`PackagedStimulus`] say, which
    /// [`Package::item`] and [`Package::stimulus`] read again.
    ///
    /// The files of the package may expand to the limit `limits` sets on a
    /// package, where a section document counts again for each test that
    /// includes it, which is checked against it.
    ///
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
        Self::read_apart(archive, limits, None)
    }

    /// Reads a package as [`Package::read`] does, each of its tests, section
    /// documents, items, and stimuli as if its root element declared its
    /// identifier with `prefix` before it, which keeps them apart from those
    /// of a package with the same identifiers. Its files stay as they are;
    /// [`identify_document`] writes such an identifier into the text of one.
    ///
    /// # Errors
    ///
    /// Returns what [`Package::read`] does, and for an identifier that is too
    /// long with the prefix, or a test that names a section document by the
    /// identifier the document declares, and not by that of its reference,
    /// what it does for such a document.
    pub fn read_apart(
        archive: &Bytes,
        limits: Limits,
        prefix: Option<Identifier>,
    ) -> Result<Self, PackageError> {
        let files = archive::unpack(archive, limits)?;
        let mut memory = Memory::new(limits.document_memory_bytes);
        let manifest = reading::manifest(&files, &mut memory)?;
        Self::from_parts(manifest, files, limits, memory, prefix)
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

    /// The item at `path`, read again; `None` when the package holds no item
    /// there.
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

    /// The stimulus at `path`, read again; `None` when the package holds no
    /// stimulus there.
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

    /// The stylesheets of the package, its files named `.css` in any case, by
    /// package path, each with the files of the package it names, which a
    /// browser that applies it loads.
    #[must_use]
    pub fn stylesheets(&self) -> &BTreeMap<PackagePath, BTreeSet<PackagePath>> {
        &self.stylesheets
    }

    /// The file of the package at `path`; `None` when it holds none there.
    #[must_use]
    pub fn file(&self, path: &str) -> Option<&PackagedFile> {
        self.files.get(path)
    }

    /// The package as a ZIP archive: its manifest, written from
    /// [`Package::manifest`], and each of its other files as read.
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
    /// The test, read and validated.
    pub test: AssessmentTest,
    /// The package path of the item each item reference of its inline
    /// sections names.
    pub item_paths: BTreeMap<Identifier, PackagePath>,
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
    /// The section, read and validated.
    pub section: AssessmentSection,
    /// The package path of the item each item reference of the section and
    /// its inline sections names.
    pub item_paths: BTreeMap<Identifier, PackagePath>,
    /// The package path of the section document each section reference of
    /// the section and its inline sections names.
    pub section_paths: BTreeMap<Identifier, PackagePath>,
    /// The files it refers to, in document order: the engine settings,
    /// usage data, and metadata files of the section and its inline
    /// sections, when adaptive, then the files the content of their rubric
    /// blocks loads.
    pub assets: Vec<AssetReference>,
}

/// An item of the package, which was read and validated, and which
/// [`Package::item`] reads again: the items of a package together would take
/// many times the memory of its archive.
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

/// A stimulus of the package, which was read and validated, and which
/// [`Package::stimulus`] reads again.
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
    /// Its rules.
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

/// A file a document refers to, such as an image or a stylesheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetReference {
    /// The reference as the document holds it, or, under an `xml:base`, as it
    /// names the file from the document.
    pub href: String,
    /// The package path it resolves to.
    pub path: PackagePath,
}
