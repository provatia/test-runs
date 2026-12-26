//! The descriptions of test and item versions an instance keeps: what a
//! publication, a result, a mark, and a completed attempt read of a test's or
//! an item's declarations.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use futures_util::{FutureExt, StreamExt, TryStreamExt, stream};
use provatia_kernel_client::{
    Client, ContentDescription, ContentIdentifier, ItemId, RequestError, TestId,
};

use super::REQUESTS_AT_ONCE;
use super::version_cache::{Kept, VersionCache};
use crate::id::OrganizationId;

/// An item and the number of its version.
pub(crate) type ItemVersion = (ItemId, u32);

/// The bytes of descriptions an instance keeps. Chosen: an item of one
/// interaction was measured at 1,200, and a test of 100 items at 16,000.
const MAX_BYTES: u64 = 16 * 1024 * 1024;

/// The descriptions an instance keeps, [`MAX_BYTES`] of them.
#[derive(Debug)]
pub struct Descriptions(VersionCache<ContentDescription>);

impl Descriptions {
    /// The description of the version `version` of `test`, read with
    /// `client`, whose tenant is that of `organization`, unless it is kept.
    pub(crate) async fn of_test(
        &self,
        client: &Client,
        organization: OrganizationId,
        (test, version): (&TestId, u32),
    ) -> Result<Arc<ContentDescription>, RequestError> {
        self.of(client, organization, (test, version)).await
    }

    /// The description of the version `version` of `test`, of the tenant of
    /// `organization`, when it is kept.
    pub(crate) fn kept_of_test(
        &self,
        organization: OrganizationId,
        (test, version): (&TestId, u32),
    ) -> Option<Arc<ContentDescription>> {
        self.0.get(organization, (test, version))
    }

    /// The description of the version `version` of `item`, as
    /// [`Self::of_test`] gives a test's.
    pub(crate) async fn of_item(
        &self,
        client: &Client,
        organization: OrganizationId,
        (item, version): (&ItemId, u32),
    ) -> Result<Arc<ContentDescription>, RequestError> {
        self.of(client, organization, (item, version)).await
    }

    async fn of<I: ContentIdentifier + Sync>(
        &self,
        client: &Client,
        organization: OrganizationId,
        (content, version): (&I, u32),
    ) -> Result<Arc<ContentDescription>, RequestError> {
        let read = client.describe_content_version(content, version).boxed();
        self.0
            .get_or_read(organization, (content, version), read)
            .await
    }

    /// The description of each of `versions`, once, as [`Self::of_test`]
    /// gives a test's.
    pub(crate) async fn of_items(
        &self,
        client: &Client,
        organization: OrganizationId,
        versions: impl IntoIterator<Item = ItemVersion>,
    ) -> Result<HashMap<ItemVersion, Arc<ContentDescription>>, RequestError> {
        let versions: HashSet<ItemVersion> = versions.into_iter().collect();
        stream::iter(versions)
            .map(|(item, version)| async move {
                let described = self.of_item(client, organization, (&item, version)).await?;
                Ok(((item, version), described))
            })
            .buffer_unordered(REQUESTS_AT_ONCE)
            .try_collect()
            .await
    }
}

impl Kept for ContentDescription {
    /// The length of its debug form, which holds each of its texts, and names
    /// each member in about the bytes the member takes.
    fn bytes(&self) -> usize {
        format!("{self:?}").len()
    }
}

impl Default for Descriptions {
    fn default() -> Self {
        Self(VersionCache::of(MAX_BYTES))
    }
}
