#![doc = include_str!("../README.md")]

mod archive;
mod manifest;
mod package;
mod path;
mod rejection;

pub use archive::{Limits, PackagedFile};
pub use manifest::{
    FeedbackType, FileMetadata, InteractionType, MANIFEST, MAX_MANIFEST_NODES, Manifest,
    ManifestIdentifier, ManifestMetadata, PackageSchema, PortableCustomInteractionContext,
    QtiMetadata, Resource, ResourceFile, ResourceIdentifier, ResourceMetadata, ResourceType,
    ScoringMode, Variant, VariantIdentifier,
};
pub use package::{
    AssetReference, DocumentSource, MAX_STYLESHEET_BYTES, ModuleLocation, ModuleLocations,
    ModuleResolution, Package, PackageBuilder, PackagedItem, PackagedMetadata,
    PackagedOutcomeDeclaration, PackagedSection, PackagedStimulus, PackagedTemplate, PackagedTest,
    check_file, check_styles, included_files, module_file, name_moved_documents, names_other_files,
    reading_bytes, resolve_inclusions, stylesheet_files,
};
pub use path::{PackagePath, package_path, resolve_href};
pub use rejection::{
    Found, InclusionFailure, MAX_REJECTIONS_REPORTED, PackageError, PackageFailure, Rejection,
};
