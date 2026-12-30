//! Why a package is rejected: each problem found, naming the file it is in.

use std::collections::BTreeSet;
use std::error::Error;
use std::fmt::{self, Write};

use provatia_qti::{
    CappedList, Diagnostic, DocumentError, Identifier, MAX_DIAGNOSTICS_REPORTED, Position, excerpt,
    xml,
};
use thiserror::Error;

use crate::manifest::{MANIFEST, ResourceIdentifier, ResourceType, VariantIdentifier};
use crate::package::MAX_STYLESHEET_BYTES;
use crate::path::{MAX_PATH_BYTES, PackagePath};

/// The maximum number of problems a [`PackageError`] reports, the number
/// of violations `qti/content-model` "Located diagnostics" reports for one
/// document; it counts the rest, so that the report of a package with a
/// problem in each of its many entries stays short.
pub const MAX_REJECTIONS_REPORTED: usize = MAX_DIAGNOSTICS_REPORTED;

/// One problem of a package, with the file it concerns, if it concerns one.
#[derive(Debug)]
pub struct Rejection {
    /// The file the problem concerns: the entry's name as written in the
    /// archive for a problem of the entry itself, one that keeps it from
    /// being a file of the package, and the package path of the file for
    /// any other, cut as [`PackageFailure`] cuts a value. `Display` writes
    /// each ASCII control character of it, U+FFFE, and U+FFFF escaped, as
    /// `\u{a}`, so that a name cannot begin a line of its own.
    pub file: Option<String>,
    /// What is wrong with the file, or with the package when `file` is
    /// `None`.
    pub failure: PackageFailure,
}

impl Rejection {
    fn new(file: Option<&str>, failure: PackageFailure) -> Self {
        Self {
            file: file.map(excerpt),
            failure,
        }
    }
}

impl fmt::Display for Rejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.file {
            Some(file) => {
                for character in file.chars() {
                    if character.is_ascii_control() || !xml::is_char(character) {
                        write!(f, "{}", character.escape_unicode())?;
                    } else {
                        f.write_char(character)?;
                    }
                }
                write!(f, ": {}", self.failure)
            }
            None => self.failure.fmt(f),
        }
    }
}

/// Why a package was rejected: the first [`MAX_REJECTIONS_REPORTED`]
/// problems found in it, each naming the file it concerns, and the number
/// of the others.
#[derive(Debug)]
pub struct PackageError {
    rejections: CappedList<Rejection>,
}

/// A problem that rejects a package, found in its archive, its entries, its
/// manifest, or its documents. The error of the ZIP or JSON reader it
/// carries is its source. A value of the package it quotes, such as an
/// `href`, is cut to its first 1,024 bytes and marked `…`.
#[derive(Debug, Error)]
pub enum PackageFailure {
    /// The archive is not a ZIP archive that can be read.
    #[error("the package is not a readable ZIP archive")]
    UnreadableArchive {
        /// The error of the ZIP reader.
        #[source]
        cause: Box<dyn Error + Send + Sync>,
    },
    /// The archive holds more entries than the limit on entries, and
    /// reading stopped before any was read; or a package built holds more
    /// files, its manifest counted, than its archive may hold entries.
    #[error("the archive holds more than {limit} entries")]
    TooManyEntries {
        /// The limit, in entries.
        limit: usize,
    },
    /// The entry is encrypted, damaged, or compressed in a way that the
    /// library does not read.
    #[error("the entry cannot be read")]
    UnreadableEntry {
        /// The error of the ZIP reader.
        #[source]
        cause: Box<dyn Error + Send + Sync>,
    },
    /// The entry's path leaves the package.
    #[error("the entry's path leaves the package")]
    OutsidePackage,
    /// The entry's name holds a `:`, a `\`, an ASCII control character, U+FFFE,
    /// or U+FFFF, or is longer than 1,024 bytes, which a file system may
    /// refuse.
    #[error(
        "the entry's name holds a colon, a backslash, a control character, U+FFFE, or U+FFFF, or is longer than {} bytes, which a file system may refuse",
        MAX_PATH_BYTES
    )]
    UnportableName,
    /// The entry has the package path of an earlier entry.
    #[error("the entry has the path of the entry {earlier}")]
    DuplicatePath {
        /// The name of the earlier entry.
        earlier: String,
    },
    /// The entry is a symbolic link.
    #[error("the entry is a symbolic link")]
    SymbolicLink,
    /// The file expands beyond the limit on one file, and reading stopped;
    /// or a file of a package built is larger than that limit.
    #[error("the file expands beyond the limit of {limit_bytes} bytes for one file")]
    FileTooLarge {
        /// The limit, in bytes.
        limit_bytes: u64,
    },
    /// The files expand beyond the limit on a package, with those that reading
    /// the documents up to the file expands again, and reading stopped; or the
    /// files of a package built, its manifest counted, are together larger
    /// than that limit.
    #[error("the files expand beyond the limit of {limit_bytes} bytes for a package")]
    PackageTooLarge {
        /// The limit, in bytes.
        limit_bytes: u64,
    },
    /// With the file, the documents read so far take more memory than the
    /// limit, and reading stopped.
    #[error(
        "reading the documents takes more than the limit of {limit_bytes} bytes of memory for a \
         package; split the package into smaller ones"
    )]
    TooMuchMemory {
        /// The limit, in bytes.
        limit_bytes: u64,
    },
    /// The package has no manifest at its root.
    #[error("the package has no {} at its root{}", MANIFEST, manifest_elsewhere(elsewhere.as_ref()))]
    NoManifest {
        /// The manifest nearest the root, if a directory holds one.
        elsewhere: Option<PackagePath>,
    },
    /// The file is not UTF-8 text.
    #[error("the file is not UTF-8")]
    NotUtf8,
    /// The manifest or a QTI document is invalid, as the diagnostic states.
    #[error("{0}")]
    Invalid(Diagnostic),
    /// A resource declares a file the package does not hold.
    #[error(
        "resource {resource} declares {path}, which the package does not hold{}",
        .found.told(None)
    )]
    MissingFile {
        /// The resource's identifier.
        resource: ResourceIdentifier,
        /// The file's package path.
        path: PackagePath,
        /// What the archive holds of it.
        found: Found,
    },
    /// The document of a resource is a QTI document of another type.
    #[error(
        "resource {resource} declares the type {declared}, and its document {path} is of the type {own}"
    )]
    OtherType {
        /// The resource's identifier.
        resource: ResourceIdentifier,
        /// The type it declares.
        declared: ResourceType,
        /// The package path of its document.
        path: PackagePath,
        /// The type of the document.
        own: ResourceType,
    },
    /// A resource's `href` names a file that no resource declares, and that
    /// therefore lies outside the package.
    #[error("resource {resource} names {path} in its href, which no resource declares as a file")]
    UndeclaredHref {
        /// The resource's identifier.
        resource: ResourceIdentifier,
        /// The package path its `href` names.
        path: PackagePath,
    },
    /// A file given to a package builder with a resource that does not
    /// declare it.
    #[error("the file was given with a resource that does not declare it")]
    UndeclaredGivenFile,
    /// A resource depends on a resource the manifest does not declare.
    #[error("resource {resource} depends on {dependency}, which the manifest does not declare")]
    UnknownDependency {
        /// The resource's identifier.
        resource: ResourceIdentifier,
        /// The identifier of the resource it depends on.
        dependency: ResourceIdentifier,
    },
    /// A variant of a resource names a resource the manifest does not
    /// declare.
    #[error(
        "variant {variant} of resource {resource} names {target}, which the manifest does not declare"
    )]
    UnknownVariant {
        /// The identifier of the resource whose variant it is.
        resource: ResourceIdentifier,
        /// The variant's identifier.
        variant: VariantIdentifier,
        /// The identifier of the resource it names.
        target: ResourceIdentifier,
    },
    /// A resource of a QTI document has no `href`, and declares several
    /// files, so that it names no document.
    #[error("resource {resource} has no href and declares several files")]
    NoMainFile {
        /// The resource's identifier.
        resource: ResourceIdentifier,
    },
    /// Two resources name the file as their document, so that which of the
    /// two a reference to it means is not known.
    #[error("resources {first} and {other} both name the file as their document")]
    SharedDocument {
        /// The identifier of the one read first.
        first: ResourceIdentifier,
        /// The identifier of the other.
        other: ResourceIdentifier,
    },
    /// An asset reference of a document is an absolute URL, or a stylesheet
    /// names a file at another host: every asset is a file of the package
    /// ("Assets are files of the package", `qti/content-packages`).
    #[error("{url} is an absolute URL, and every asset is a file of the package")]
    ExternalAsset {
        /// The URL as written.
        url: String,
    },
    /// A stylesheet names a part of an image for a filter, a mask, or a shape
    /// ("Parts of images in stylesheets", `qti/content-packages`).
    #[error(
        "{url} is a part of an image, which a browser opens as a document that may load from another host; a filter, a mask, or a shape names no part of a file"
    )]
    PartOfImage {
        /// The URL as written.
        url: String,
    },
    /// A stylesheet declares by `@charset` an encoding that is not UTF-8
    /// ("Stylesheets are UTF-8", `qti/content-packages`).
    #[error("the stylesheet declares the encoding {encoding}, and a stylesheet is UTF-8")]
    StylesheetEncoding {
        /// The encoding as written.
        encoding: String,
    },
    /// A stylesheet is larger than [`MAX_STYLESHEET_BYTES`] ("Size of a
    /// stylesheet", `qti/content-packages`).
    #[error(
        "the stylesheet is larger than {} bytes; put the fonts and the pictures it holds into \
         files of their own",
        MAX_STYLESHEET_BYTES
    )]
    StylesheetTooLarge,
    /// The file is a playlist ("Playlists are rejected",
    /// `qti/content-packages`).
    #[error(
        "the file is a playlist, which not every browser plays and which may \
         name media at another host; a sound or a film is one file"
    )]
    Playlist,
    /// An asset reference of a document, or any reference to a file that
    /// content included from another directory holds, resolves to no file
    /// of the package.
    #[error("{href} does not resolve to a file of the package{}", .found.told(None))]
    UnresolvedAsset {
        /// The reference as written.
        href: String,
        /// What the archive holds of the file.
        found: Found,
    },
    /// An item, section, or stimulus reference resolves to no such document
    /// of the package.
    #[error("{}", unresolved_document(*.resource_type, .reference, .href, .found))]
    UnresolvedDocument {
        /// The type of the resource that the reference needs.
        resource_type: ResourceType,
        /// The reference's identifier.
        reference: Identifier,
        /// Its `href` as written.
        href: String,
        /// What the archive holds of the file.
        found: Found,
    },
    /// An item's response processing names a template that is not
    /// standard, and its `template-location` locates no response
    /// processing template of the package.
    #[error("{}", unresolved_template(.template, .location.as_deref(), .found))]
    UnresolvedTemplate {
        /// The `template` as written.
        template: String,
        /// The `template-location` as written, if the item gives one.
        location: Option<String>,
        /// What the archive holds of the file it locates.
        found: Found,
    },
    /// A module an item's portable custom interactions name has no location
    /// that is a file of the package. A location written as an absolute URL
    /// is none: every module is a file of the package ("Module locations
    /// are files of the package", `qti/content-packages`).
    #[error(
        "module {module} has no location that is a file of the package{}",
        none_of(.locations)
    )]
    UnresolvedModule {
        /// The module's identifier.
        module: Identifier,
        /// The first two of its locations: each an absolute URL as written,
        /// or the package path of a file that the package lacks.
        locations: Vec<String>,
    },
    /// The file is not a module resolution file: a JSON object whose
    /// `paths` maps modules to their locations.
    #[error("the file is not a module resolution file")]
    InvalidModuleResolution {
        /// The error of the JSON reader.
        #[source]
        cause: Box<dyn Error + Send + Sync>,
    },
    /// An `xi:include` of the file cannot be resolved.
    #[error("{position}: {failure}")]
    Inclusion {
        /// Where the `xi:include` is in the file.
        position: Position,
        /// Why it cannot be resolved.
        failure: InclusionFailure,
    },
}

impl PackageError {
    /// The problems reported, in the order they were found.
    #[must_use]
    pub fn rejections(&self) -> &[Rejection] {
        self.rejections.kept()
    }

    /// The number of problems found beyond those reported.
    #[must_use]
    pub fn omitted(&self) -> usize {
        self.rejections.omitted()
    }
}

impl fmt::Display for PackageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.rejections.write(f, "problem")
    }
}

impl Error for PackageError {}

impl From<Rejections> for PackageError {
    fn from(rejections: Rejections) -> Self {
        Self {
            rejections: rejections.listed,
        }
    }
}

impl IntoIterator for PackageError {
    type Item = Rejection;
    type IntoIter = std::vec::IntoIter<Rejection>;

    /// The problems reported.
    fn into_iter(self) -> Self::IntoIter {
        self.rejections.into_iter()
    }
}

/// What the archive holds of a file that a reference names in vain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    /// No file of that path, in whatever case.
    Nothing,
    /// The file, which the manifest does not declare as the reference needs.
    Undeclared,
    /// This file, whose path differs in case alone.
    OtherCase(PackagePath),
}

impl Found {
    /// What the failure of a reference adds: what its author finds on opening
    /// the archive, and the resource that the manifest lacks, which is of
    /// `needed` where a document of one type alone will do.
    fn told(&self, needed: Option<ResourceType>) -> String {
        match (self, needed) {
            (Self::Nothing, _) => String::new(),
            (Self::Undeclared, None) => {
                ": the archive holds it, and no resource of the manifest declares it".to_owned()
            }
            (Self::Undeclared, Some(needed)) => format!(
                ": the archive holds it, and the manifest declares no resource of the type {needed} for it"
            ),
            (Self::OtherCase(path), _) => {
                format!(": the archive holds {path}, which differs in case")
            }
        }
    }
}

/// Why an `xi:include` cannot be resolved. An `href` it quotes is cut as
/// [`PackageFailure`] cuts a value.
#[derive(Debug, Error)]
pub enum InclusionFailure {
    /// It names no file declared as a fragment or by the including
    /// resource, and holds no `xi:fallback`.
    #[error(
        "xi:include names {href}, which no fragment resource or the including resource declares, and holds no xi:fallback"
    )]
    Unresolved {
        /// Its `href` as written.
        href: String,
    },
    /// Its `href` holds a fragment identifier, which XInclude 1.0, section
    /// 3.1, makes a fatal error.
    #[error("xi:include names {href}, whose fragment identifier XInclude does not allow")]
    FragmentIdentifier {
        /// Its `href` as written.
        href: String,
    },
    /// It carries an `xpointer`, which would include part of a file.
    #[error("xi:include carries an xpointer; only whole files are included")]
    Partial,
    /// It includes as XML with an empty or absent `href`, which XInclude
    /// 1.0 allows only with an `xpointer`: section 3.1 requires one where
    /// `href` is absent, and without one an empty `href` includes the
    /// document in itself, which section 4.2.7 makes a fatal error.
    #[error("xi:include includes as XML and names no file in its href")]
    MissingHref,
    /// It holds a second `xi:fallback`, which XInclude 1.0, section 3.1,
    /// makes a fatal error.
    #[error("xi:include holds more than one xi:fallback")]
    SecondFallback,
    /// It holds an element of the XInclude namespace other than
    /// `xi:fallback`, which XInclude 1.0, section 3.1, makes a fatal error.
    #[error("xi:include holds an XInclude element other than xi:fallback")]
    XIncludeChild,
    /// An `xi:fallback` stands outside an `xi:include`, which XInclude 1.0,
    /// section 3.2, makes a fatal error.
    #[error("xi:fallback stands outside xi:include")]
    StrayFallback,
    /// It includes a file that the inclusions leading to it include
    /// already.
    #[error("xi:include includes {href}, which the inclusions leading to it include already")]
    Loop {
        /// Its `href` as written.
        href: String,
    },
    /// With it, the files the document includes pass the limit on one file.
    #[error(
        "the inclusions expand the document beyond the limit of {limit_bytes} bytes for one file"
    )]
    FileTooLarge {
        /// The limit, in bytes.
        limit_bytes: u64,
    },
    /// With it, the files the documents of the package include, and the
    /// files of the package, pass the limit on a package.
    #[error(
        "the inclusions expand the package beyond the limit of {limit_bytes} bytes for a package"
    )]
    PackageTooLarge {
        /// The limit, in bytes.
        limit_bytes: u64,
    },
    /// It includes as text a file that holds this character, which XInclude
    /// 1.0, section 4.3, makes a fatal error.
    #[error(
        "xi:include includes {href} as text, which holds U+{:04X}, no XML character",
        u32::from(*.character)
    )]
    NotXmlCharacter {
        /// Its `href` as written.
        href: String,
        /// The first such character.
        character: char,
    },
    /// The content it leads to nests the document's elements, or the
    /// inclusions that lead to it, each through a file or an `xi:fallback`,
    /// deeper than [`provatia_qti::xml::MAX_DEPTH`].
    #[error(
        "the inclusions nest the document's elements or one another deeper than {}",
        xml::MAX_DEPTH
    )]
    TooDeep,
    /// With what it leads to, the document holds more elements and
    /// attributes than [`provatia_qti::xml::MAX_NODES`].
    #[error(
        "the inclusions expand the document beyond {} elements and attributes",
        xml::MAX_NODES
    )]
    TooManyNodes,
}

/// The problems of a package found so far, each once, up to
/// [`MAX_REJECTIONS_REPORTED`].
#[derive(Debug)]
pub(crate) struct Rejections {
    listed: CappedList<Rejection>,
    /// The texts of the problems listed, by which one that several documents
    /// lead to is known.
    texts: BTreeSet<String>,
}

impl Rejections {
    pub(crate) fn new() -> Self {
        Self {
            listed: CappedList::new(MAX_REJECTIONS_REPORTED),
            texts: BTreeSet::new(),
        }
    }

    /// The rejections of the one problem `failure`, in `file` if it concerns
    /// one.
    pub(crate) fn one(file: Option<&str>, failure: PackageFailure) -> Self {
        let mut rejections = Self::new();
        rejections.push(file, failure);
        rejections
    }

    /// Records the problem `failure`, in `file` if it concerns one.
    pub(crate) fn push(&mut self, file: Option<&str>, failure: PackageFailure) {
        let rejection = Rejection::new(file, failure);
        if self.is_new(&rejection) {
            self.listed.push(rejection);
        }
    }

    /// Records each violation of the document at `path`, those it reports
    /// and those it counts, which are the same each time it is read.
    pub(crate) fn push_invalid(&mut self, path: &str, error: DocumentError) {
        let violations = error
            .into_list()
            .map(|diagnostic| Rejection::new(Some(path), PackageFailure::Invalid(diagnostic)));
        if violations.kept().iter().any(|first| self.is_new(first)) {
            self.listed.append(violations);
        }
    }

    /// Whether `rejection` is not listed yet. Each is new to a full list,
    /// which counts it and keeps no text more.
    fn is_new(&mut self, rejection: &Rejection) -> bool {
        self.listed.kept().len() == MAX_REJECTIONS_REPORTED
            || self.texts.insert(rejection.to_string())
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.listed.is_empty()
    }
}

// A value a problem quotes is cut by `provatia_qti::excerpt` ("Values
// quoted in a rejection", `qti/content-packages`), which must quote a path
// of the package whole.
const _: () = assert!(MAX_PATH_BYTES <= provatia_qti::MAX_QUOTED_BYTES);

/// What the manifest `elsewhere`, if there is one, adds to the failure of a
/// package without a manifest at its root.
fn manifest_elsewhere(elsewhere: Option<&PackagePath>) -> String {
    elsewhere.map_or_else(String::new, |path| {
        format!(", but one at {path}: archive what that directory holds, and not the directory")
    })
}

/// Writes the failure of `reference`, whose `href` names no document of a
/// resource of `resource_type`, where the archive holds what `found` states.
fn unresolved_document(
    resource_type: ResourceType,
    reference: &Identifier,
    href: &str,
    found: &Found,
) -> String {
    let (kind, article) = match resource_type {
        ResourceType::Section => ("section", "a"),
        ResourceType::Stimulus => ("stimulus", "a"),
        _ => ("item", "an"),
    };
    format!(
        "{kind} reference {reference} names {href}, which is not {article} {kind} of the package{}",
        found.told(Some(resource_type))
    )
}

/// Writes the failure of response processing that names `template`, at
/// `location` if it gives one, which is no template of the package, where the
/// archive holds what `found` states.
fn unresolved_template(template: &str, location: Option<&str>, found: &Found) -> String {
    match location {
        Some(location) => format!(
            "response processing names the template {template} at {location}, which is not a \
             response processing template of the package{}",
            found.told(Some(ResourceType::ResponseProcessingTemplate))
        ),
        None => format!(
            "response processing names the template {template}, which is not standard, and no \
             template-location"
        ),
    }
}

/// What the `locations` of a rejected module add to its rejection: nothing
/// when there is none.
fn none_of(locations: &[String]) -> String {
    if locations.is_empty() {
        String::new()
    } else {
        format!(": not {}", locations.join(" nor "))
    }
}
