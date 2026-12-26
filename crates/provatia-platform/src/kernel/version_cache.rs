//! A cache of what an instance reads of the versions of content, which never
//! change.

use std::sync::Arc;

use futures_util::future::BoxFuture;
use provatia_kernel_client::{ContentIdentifier, RequestError};
use quick_cache::Weighter;
use quick_cache::sync::Cache;

use crate::id::OrganizationId;

/// The bytes that what is kept of a version is expected to take, by which a
/// cache sizes its table. Chosen, not measured.
const EXPECTED_BYTES: u64 = 4096;

/// An organisation, the identifier of content of its tenant, whose prefix
/// names its kind, and the number of a version.
type Key = (OrganizationId, String, u32);

/// A `T` for each version read of late, kept for the organisation whose API
/// credential read it, the least used making way for another.
#[derive(Debug)]
pub(super) struct VersionCache<T>(Cache<Key, Weighed<T>, Bytes>);

/// What is kept of a version, and about how many bytes it takes.
type Weighed<T> = (Arc<T>, u64);

/// What can be kept of a version.
pub(super) trait Kept {
    /// About how many bytes it takes beside its own size.
    fn bytes(&self) -> usize;
}

impl<T: Kept> VersionCache<T> {
    /// A cache that takes about `bytes` at most.
    pub(super) fn of(bytes: u64) -> Self {
        let expected = usize::try_from(bytes / EXPECTED_BYTES).unwrap_or(usize::MAX);
        Self(Cache::with_weighter(expected, bytes, Bytes))
    }

    /// What is kept of the version `version` of `content`, of the tenant of
    /// `organization`.
    pub(super) fn get<I: ContentIdentifier>(
        &self,
        organization: OrganizationId,
        (content, version): (&I, u32),
    ) -> Option<Arc<T>> {
        let key = (organization, content.borrow().to_owned(), version);
        self.0.get(&key).map(|(kept, _)| kept)
    }

    /// As [`Self::get`], or what `read` gives when nothing is kept, which is
    /// kept from then on. Requests for one version at once read it once. The
    /// read stands on the heap, so that whoever finds what is kept carries
    /// nothing of its size.
    pub(super) async fn get_or_read<I: ContentIdentifier>(
        &self,
        organization: OrganizationId,
        (content, version): (&I, u32),
        read: BoxFuture<'_, Result<T, RequestError>>,
    ) -> Result<Arc<T>, RequestError> {
        let key = (organization, content.borrow().to_owned(), version);
        let weighed = async {
            let read = read.await?;
            let bytes = size_of::<Key>() + key.1.len() + size_of::<T>() + read.bytes();
            Ok((
                Arc::new(read),
                u64::try_from(bytes).expect("a size is a u64"),
            ))
        };
        let (kept, _) = self.0.get_or_insert_async(&key, weighed).await?;
        Ok(kept)
    }
}

/// Weighs what is kept by its bytes.
#[derive(Debug, Clone)]
struct Bytes;

impl<T> Weighter<Key, Weighed<T>> for Bytes {
    fn weight(&self, _: &Key, (_, bytes): &Weighed<T>) -> u64 {
        *bytes
    }
}

#[cfg(test)]
mod tests {
    use futures_util::FutureExt;
    use provatia_kernel_client::ItemId;

    use super::*;

    impl Kept for String {
        fn bytes(&self) -> usize {
            self.len()
        }
    }

    #[tokio::test]
    async fn what_is_kept_takes_no_more_than_the_bytes_of_the_cache() {
        let cache = VersionCache::of(1_000_000);
        let organization = OrganizationId::generate();
        let item = ItemId::from("itm_01m92px12qfcma3avvey6jgs5a".to_owned());
        for version in 0..100 {
            let read = async { Ok("t".repeat(50_000)) };
            let read = cache.get_or_read(organization, (&item, version), read.boxed());
            read.await.expect("the title");
        }
        assert!(cache.0.weight() <= 1_000_000, "{}", cache.0.weight());
        assert!(cache.0.len() >= 15, "{} kept", cache.0.len());
    }
}
