//! The identifiers of the resources of the kernel's API, each written as
//! `provatia_api::Id` writes it with the prefix of its resource, that of a
//! content object with the prefix of its kind.

use std::fmt;
use std::str::FromStr;

use provatia_api::{Id, ResourceIdError, base32_decode, member, written_identifier};
use serde::{Deserialize, Serialize, Serializer};
use utoipa::openapi::RefOr;
use utoipa::openapi::schema::{ObjectBuilder, Schema, Type};
use utoipa::{PartialSchema, ToSchema};
use uuid::Uuid;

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

/// The kind of a content object.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, ToSchema, sqlx::Type,
)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub(crate) enum ContentKind {
    /// An assessment item.
    Item,
    /// An assessment test.
    Test,
    /// A section document, which a test's section references name.
    Section,
    /// A shared stimulus, which items present with themselves.
    Stimulus,
}

impl ContentKind {
    /// Every kind.
    pub(crate) const ALL: [Self; 4] = [Self::Item, Self::Test, Self::Section, Self::Stimulus];

    /// The kind's lowercase noun, such as `item`.
    pub(crate) const fn noun(self) -> &'static str {
        match self {
            ContentKind::Item => "item",
            ContentKind::Test => "test",
            ContentKind::Section => "section",
            ContentKind::Stimulus => "stimulus",
        }
    }

    /// The prefix of the identifiers of content objects of this kind.
    pub(crate) const fn prefix(self) -> &'static str {
        match self {
            ContentKind::Item => ItemId::PREFIX,
            ContentKind::Test => TestId::PREFIX,
            ContentKind::Section => SectionId::PREFIX,
            ContentKind::Stimulus => StimulusId::PREFIX,
        }
    }
}

impl member::Enumeration for ContentKind {}

/// The identifier of a content object of any kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ContentId {
    /// The kind of the content object, whose prefix the identifier has.
    pub(crate) kind: ContentKind,
    /// The UUID, as stored in the database.
    pub(crate) uuid: Uuid,
}

impl ContentId {
    /// The identifier of a new content object of `kind`.
    pub(crate) fn generate(kind: ContentKind) -> Self {
        Self {
            kind,
            uuid: Uuid::now_v7(),
        }
    }
}

impl fmt::Display for ContentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&written_identifier(self.kind.prefix(), self.uuid))
    }
}

impl FromStr for ContentId {
    type Err = ResourceIdError;

    fn from_str(text: &str) -> Result<Self, ResourceIdError> {
        let (kind, rest) = ContentKind::ALL
            .into_iter()
            .find_map(|kind| {
                let rest = text.strip_prefix(kind.prefix())?.strip_prefix('_')?;
                Some((kind, rest))
            })
            .ok_or(ResourceIdError::WrongType {
                expected: "an item, a test, a section, or a stimulus",
                // The refusal adds the underscore of the last.
                prefix: "itm_, tst_, sec_, or stm",
            })?;
        let uuid = base32_decode(rest).ok_or(ResourceIdError::Malformed)?;
        Ok(Self { kind, uuid })
    }
}

impl Serialize for ContentId {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl PartialSchema for ContentId {
    fn schema() -> RefOr<Schema> {
        let prefixes = ContentKind::ALL.map(ContentKind::prefix).join("|");
        ObjectBuilder::new()
            .schema_type(Type::String)
            .pattern(Some(format!(
                "^({prefixes})_[0-7][0-9a-hjkmnp-tv-z]{{25}}$"
            )))
            .description(Some(
                "The identifier of an item, a test, a section, or a stimulus.",
            ))
            .into()
    }
}

impl ToSchema for ContentId {}
