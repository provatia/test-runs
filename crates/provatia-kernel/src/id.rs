//! The identifiers of the resources of the kernel's API, each written as
//! `provatia_api::Id` writes it with the prefix of its resource.

use provatia_api::Id;

/// The resources the kernel's API identifies, each with the prefix of its
/// identifiers and what it is.
pub mod resource {
    use provatia_api::resource;

    resource!(pub Tenant, "ten", "a tenant", "TenantId");
    resource!(pub Credential, "crd", "an API credential", "CredentialId");
    resource!(pub Item, "itm", "an item", "ItemId");
    resource!(pub Test, "tst", "a test", "TestId");
    resource!(pub(crate) Section, "sec", "a section", "SectionId");
    resource!(pub(crate) Stimulus, "stm", "a stimulus", "StimulusId");
    resource!(pub Root, "rot", "a root", "RootId");
    resource!(pub(crate) Asset, "ast", "an asset", "AssetId");
    resource!(pub Delivery, "dlv", "a delivery", "DeliveryId");
    resource!(pub Attempt, "att", "an attempt", "AttemptId");
    resource!(pub(crate) File, "fil", "a candidate file", "FileId");
    resource!(pub(crate) Result, "res", "a result", "ResultId");
    resource!(pub(crate) Erasure, "ers", "an erasure", "ErasureId");
}

/// The identifier of a tenant.
pub type TenantId = Id<resource::Tenant>;
/// The identifier of an API credential.
pub type CredentialId = Id<resource::Credential>;
/// The identifier of an item.
pub type ItemId = Id<resource::Item>;
/// The identifier of a test.
pub type TestId = Id<resource::Test>;
/// The identifier of a section, held in a section document.
pub(crate) type SectionId = Id<resource::Section>;
/// The identifier of a shared stimulus.
pub(crate) type StimulusId = Id<resource::Stimulus>;
/// The identifier of a root, which holds documents and assets at paths.
pub type RootId = Id<resource::Root>;
/// The identifier of an asset.
pub(crate) type AssetId = Id<resource::Asset>;
/// The identifier of a delivery.
pub type DeliveryId = Id<resource::Delivery>;
/// The identifier of an attempt.
pub type AttemptId = Id<resource::Attempt>;
/// The identifier of a candidate file: a file a candidate uploaded as a
/// response.
pub(crate) type FileId = Id<resource::File>;
/// The identifier of a result.
pub(crate) type ResultId = Id<resource::Result>;
/// The identifier of an erasure: a client's request to erase a candidate, which
/// the events of its acceptance and of its end name.
pub(crate) type ErasureId = Id<resource::Erasure>;
