//! The identifiers that several modules of the tool share.

use provatia_api::Id;

/// The tool's identifier of a learning platform's registration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegistrationId(pub(crate) i64);

provatia_api::resource!(pub DeepLinkResource, "dpl", "a deep link", "DeepLinkId");

/// The tool's identifier of a delivery deep linking chose, which the
/// resource link of the response carries as a custom parameter.
pub type DeepLinkId = Id<DeepLinkResource>;
