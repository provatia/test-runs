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
    AssetReference, DocumentSource, ModuleLocation, ModuleLocations, ModuleResolution, Package,
    PackageBuilder, PackagedItem, PackagedLtiLink, PackagedMetadata, PackagedOutcomeDeclaration,
    PackagedSection, PackagedStimulus, PackagedTemplate, PackagedTest, WriteError, included_files,
    name_moved_documents, names_other_files, reading_bytes, resolve_inclusions,
};
pub use path::{PackagePath, package_path, require_asset_files, resolve_href};
pub use rejection::{
    InclusionFailure, MAX_REJECTIONS_REPORTED, PackageError, PackageFailure, Rejection,
};
