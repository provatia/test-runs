//! The item bank: the content objects the kernel holds for an organisation,
//! which the assessment platform imports, lists, reads, assembles, previews,
//! exports, and deletes through the kernel, and keeps no copy of but the
//! assemblies and the templates of the tests and the question sets it wrote
//! and the outlines of those it listed.

pub(crate) mod cat_engines;
pub mod deletion;
pub(crate) mod endpoints;
pub(crate) mod exchange;
pub mod outlines;
pub(crate) mod packages;
pub mod previews;
pub mod question_kind;
pub mod question_sets;
pub mod questions;
pub(crate) mod readings;
pub(crate) mod references;
pub mod test_assembly;
mod test_storing;
pub mod test_templates;
pub(crate) mod topics;

use std::str::FromStr;

use provatia_kernel_client::{Client, ContentQuery, ResourceId};

use crate::api::kernel;
use crate::api::problem::ApiError;

provatia_api::named_values! {
    /// The kind of a content object.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ContentKind("a kind of content", "The kind of a content object.") {
        /// An assessment item.
        Item = "item",
        /// An assessment test.
        Test = "test",
        /// An assessment section kept as a document of its own.
        Section = "section",
        /// A shared stimulus.
        Stimulus = "stimulus",
    }
}

impl ContentKind {
    /// The kind of the content object `content`, which the prefix of its
    /// identifier names, or `None` for an identifier of none.
    #[must_use]
    pub fn of(content: &ResourceId) -> Option<Self> {
        match content.as_str().split_once('_')?.0 {
            "itm" => Some(Self::Item),
            "tst" => Some(Self::Test),
            "sec" => Some(Self::Section),
            "stm" => Some(Self::Stimulus),
            _ => None,
        }
    }

    /// The kind as the kernel's client names it.
    #[must_use]
    pub const fn of_kernel(self) -> provatia_kernel_client::ContentKind {
        match self {
            Self::Item => provatia_kernel_client::ContentKind::Item,
            Self::Test => provatia_kernel_client::ContentKind::Test,
            Self::Section => provatia_kernel_client::ContentKind::Section,
            Self::Stimulus => provatia_kernel_client::ContentKind::Stimulus,
        }
    }

    /// The kind the kernel's client names `kind`, or `None` for one a later
    /// kernel added.
    #[must_use]
    pub const fn from_kernel(kind: provatia_kernel_client::ContentKind) -> Option<Self> {
        match kind {
            provatia_kernel_client::ContentKind::Item => Some(Self::Item),
            provatia_kernel_client::ContentKind::Test => Some(Self::Test),
            provatia_kernel_client::ContentKind::Section => Some(Self::Section),
            provatia_kernel_client::ContentKind::Stimulus => Some(Self::Stimulus),
            _ => None,
        }
    }
}

/// The content object of `kind` whose QTI identifier is `identifier`, asked of
/// the kernel with `client`; `None` where it holds none.
///
/// # Errors
///
/// Returns the failure of the kernel.
async fn content_named<I: FromStr>(
    client: &Client,
    kind: ContentKind,
    identifier: &str,
) -> Result<Option<I>, ApiError> {
    let query = ContentQuery {
        kind: Some(kind.of_kernel()),
        qti_identifier: Some(identifier),
        ..ContentQuery::default()
    };
    let page = client
        .list_content(&query)
        .await
        .map_err(|error| kernel::failure(&error))?;
    let named = page.data.first();
    Ok(named.and_then(|content| content.id.as_str().parse().ok()))
}
