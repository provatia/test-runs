//! Each instance's cache of the content attempts read: the test versions,
//! each with the item versions, section documents, and locations it is
//! presented with, and the stimulus versions read from their QTI documents,
//! with the room for those being read.
//! Content versions never change, so an entry is never stale;
//! `docs/kernel.md#caches` gives each cache's size and eviction.

use std::collections::BTreeSet;
use std::future::Future;
use std::hash::Hash;
use std::sync::{Arc, LazyLock, Weak};

use opentelemetry::global;
use opentelemetry::metrics::Counter;
use provatia_qti::AssessmentStimulus;
use provatia_service::telemetry::SCOPE;
use quick_cache::sync::{Cache, DefaultLifecycle};
use quick_cache::{DefaultHashBuilder, OptionsBuilder, Weighter};
use tokio::sync::OwnedSemaphorePermit;

use super::Location;
use super::cached_test::{CachedItem, CachedTest};
use super::test_content::Replacements;
use crate::api::problem::ApiError;
use crate::id::{ItemId, RootId, StimulusId, TenantId, TestId};
use crate::turns::Turns;

/// The memory the test versions an instance keeps take, in bytes, the items
/// they hold included, and so the most that one may take: 128 MiB of the
/// memory `docs/kernel.md#capacity` adds up, which has as much again for the
/// tests and stimuli being read. An evicted test version is read
/// again from its documents when an attempt of it next needs it.
pub(super) const TESTS_BYTES: u64 = 128 * 1024 * 1024;

/// The memory that an ordinary test takes at most, in bytes, as one of 100
/// items of 6 kB of prose does: an eighth of the room.
const ORDINARY_BYTES: u64 = TESTS_BYTES / 8;

/// The memory the stimulus versions an instance keeps take, in bytes.
const STIMULI_BYTES: u64 = 16 * 1024 * 1024;

/// The memory the sets of roots an instance keeps take, in bytes.
const ROOTS_BYTES: u64 = 4 * 1024 * 1024;

/// The memory a document takes once parsed, an item's with its `candidate`
/// view, in bytes for each of its elements, for each of its WAI-ARIA
/// attributes, whose element then has a place for every one, and for each
/// byte of its XML. Of 31 items that each repeat one construct, counted by the
/// allocator, cells with a `role` take the most of it, 95 %, and an ordinary
/// item takes half.
const BYTES_HELD_PER_ELEMENT: u64 = 1_250;
const BYTES_HELD_PER_ARIA_ATTRIBUTE: u64 = 1_750;
const BYTES_HELD_PER_DOCUMENT_BYTE: u64 = 3;

/// The entries each cache is made for, from which `quick_cache` sizes its
/// record of what it evicted: the stimuli of 64 kB that fill the cache of
/// stimuli, and more than the test versions of 100 items of 1.5 kB, 3 MB each,
/// that fill the cache of tests.
const ENTRIES: usize = 256;

/// The item versions whose sharing the cache keeps track of.
const SHARED_ITEMS: usize = 25_600;

/// The number of test contents built. Building the content of a test
/// builds that of each of its items that no test kept holds, which computes
/// the item's `candidate` view.
static CONTENTS_BUILT: LazyLock<Counter<u64>> = LazyLock::new(|| {
    global::meter(SCOPE)
        .u64_counter("provatia.test_content.builds")
        .with_description(
            "Test contents built, each with the candidate views of its items not shared",
        )
        .with_unit("{reading}")
        .build()
});

/// What a cache bounded by memory holds.
pub(super) trait Weighed {
    /// The memory it takes, in bytes.
    fn weight(&self) -> u64;
}

/// A stimulus version.
#[derive(Debug)]
pub(crate) struct CachedStimulus {
    /// The stimulus, which is the same in every view.
    pub(crate) stimulus: AssessmentStimulus,
    /// Where its document is.
    pub(crate) location: Location,
}

impl Weighed for CachedStimulus {
    fn weight(&self) -> u64 {
        held_by(&self.stimulus.to_xml())
    }
}

/// The roots that hold a test version and the item versions it pins: those
/// whose assets a delivery of it serves, but for those of the replacements
/// its rescorings recorded.
#[derive(Debug)]
pub(crate) struct DeliveredRoots(pub(super) BTreeSet<RootId>);

impl DeliveredRoots {
    /// Whether `root` is one of them.
    pub(crate) fn contains(&self, root: RootId) -> bool {
        self.0.contains(&root)
    }
}

impl Weighed for DeliveredRoots {
    fn weight(&self) -> u64 {
        let held = size_of::<Self>() + self.0.len() * size_of::<RootId>() * 2;
        u64::try_from(held).unwrap_or(u64::MAX)
    }
}

/// The content cache of an instance.
#[derive(Debug)]
pub(crate) struct ContentCache {
    /// Each test version, by tenant, test, version, and the item versions
    /// that replace those it pins.
    tests: Bounded<(TenantId, TestId, i32, Replacements), CachedTest>,
    /// Each stimulus version, by tenant, stimulus, and version.
    stimuli: Bounded<(TenantId, StimulusId, i32), CachedStimulus>,
    /// The roots of each test version, by tenant, test, and version, which
    /// a request for an asset reads without the content.
    roots: Bounded<(TenantId, TestId, i32), DeliveredRoots>,
    /// The item versions the test versions kept hold, by tenant, item, and
    /// version, so that a test version read takes those from another. An
    /// item no test version holds any more is gone.
    items: Cache<(TenantId, ItemId, i32), Weak<CachedItem>>,
    /// The room for the test and stimulus versions being read.
    reading: Turns,
}

impl ContentCache {
    /// Room to read documents that take `memory` bytes once read, held until
    /// what they make is built. Those that take more than all of it, as a
    /// test with its corrections may, have all of it, and are read alone.
    /// Those that take more than [`ORDINARY_BYTES`] wait for it one at a time,
    /// so that an ordinary test, or a stimulus, waits behind one of them at
    /// most, however many there are.
    ///
    /// # Errors
    ///
    /// Refuses the request that has waited too long, as [`Turns::room_for`]
    /// does.
    pub(super) async fn room_to_read(&self, memory: u64) -> Result<OwnedSemaphorePermit, ApiError> {
        let held = usize::try_from(memory.min(TESTS_BYTES)).unwrap_or(usize::MAX);
        if memory > ORDINARY_BYTES {
            self.reading.room_in_turn(held).await
        } else {
            self.reading.room_for(held).await
        }
    }

    /// Version `version` of `test` with `replacements`, if the instance holds
    /// it.
    pub(super) fn kept_test(
        &self,
        tenant: TenantId,
        (test, version): (TestId, i32),
        replacements: &Replacements,
    ) -> Option<Arc<CachedTest>> {
        let key = (tenant, test, version, replacements.clone());
        Some(self.tests.0.get(&key)?.value)
    }

    /// Version `version` of `test` with `replacements`, read by `read` when
    /// the instance does not hold it.
    ///
    /// # Errors
    ///
    /// Returns the failure of `read`, which is not kept.
    pub(crate) async fn test(
        &self,
        tenant: TenantId,
        (test, version): (TestId, i32),
        replacements: &Replacements,
        read: impl Future<Output = Result<CachedTest, ApiError>>,
    ) -> Result<Arc<CachedTest>, ApiError> {
        let key = (tenant, test, version, replacements.clone());
        self.tests
            .get_or_read(&key, async {
                let stored = read.await?;
                CONTENTS_BUILT.add(1, &[]);
                Ok(stored)
            })
            .await
    }

    /// Version `version` of `item`, if a test version kept holds it.
    pub(super) fn shared_item(
        &self,
        tenant: TenantId,
        item: ItemId,
        version: i32,
    ) -> Option<Arc<CachedItem>> {
        self.items.get(&(tenant, item, version))?.upgrade()
    }

    /// Lets the test versions read from now on share `stored`, version
    /// `version` of `item`.
    pub(super) fn share_item(
        &self,
        tenant: TenantId,
        item: ItemId,
        version: i32,
        stored: &Arc<CachedItem>,
    ) {
        self.items
            .insert((tenant, item, version), Arc::downgrade(stored));
    }

    /// The roots of version `version` of `test`, read by `read` when the
    /// instance does not hold them.
    ///
    /// # Errors
    ///
    /// Returns the failure of `read`, which is not kept.
    pub(super) async fn roots(
        &self,
        tenant: TenantId,
        (test, version): (TestId, i32),
        read: impl Future<Output = Result<DeliveredRoots, ApiError>>,
    ) -> Result<Arc<DeliveredRoots>, ApiError> {
        self.roots.get_or_read(&(tenant, test, version), read).await
    }

    /// Version `version` of `stimulus`, read by `read` when the instance
    /// does not hold it.
    ///
    /// # Errors
    ///
    /// Returns the failure of `read`, which is not kept.
    pub(crate) async fn stimulus(
        &self,
        tenant: TenantId,
        stimulus: StimulusId,
        version: i32,
        read: impl Future<Output = Result<CachedStimulus, ApiError>>,
    ) -> Result<Arc<CachedStimulus>, ApiError> {
        self.stimuli
            .get_or_read(&(tenant, stimulus, version), read)
            .await
    }
}

impl Default for ContentCache {
    fn default() -> Self {
        Self {
            tests: Bounded::new(TESTS_BYTES),
            stimuli: Bounded::new(STIMULI_BYTES),
            roots: Bounded::new(ROOTS_BYTES),
            items: Cache::new(SHARED_ITEMS),
            reading: Turns::new(usize::try_from(TESTS_BYTES).unwrap_or(usize::MAX)),
        }
    }
}

/// The memory the document `xml` takes once parsed, in bytes, at most. `xml`
/// is as a model writes it, where each `<` begins a tag.
pub(super) fn held_by(xml: &str) -> u64 {
    let count = |text: &str| xml.matches(text).count();
    [
        (count("<") - count("</"), BYTES_HELD_PER_ELEMENT),
        (
            count(" role=") + count(" aria-"),
            BYTES_HELD_PER_ARIA_ATTRIBUTE,
        ),
        (xml.len(), BYTES_HELD_PER_DOCUMENT_BYTE),
    ]
    .into_iter()
    .map(|(parts, bytes)| {
        u64::try_from(parts)
            .unwrap_or(u64::MAX)
            .saturating_mul(bytes)
    })
    .fold(0, u64::saturating_add)
}

/// A cache whose entries take at most a given memory together, by what
/// each says it takes. One that alone takes nearly all of it or more counts
/// for 9 tenths, so that it is kept, in the place of the others, and not
/// read again by every request.
#[derive(Debug)]
struct Bounded<K, V>(Cache<K, Entry<V>, ByWeight>);

impl<K: Eq + Hash + Clone, V: Weighed> Bounded<K, V> {
    /// A cache of entries that take at most `capacity` bytes together.
    fn new(capacity: u64) -> Self {
        // An entry that takes more than its shard is not kept, so the cache
        // has one.
        let options = OptionsBuilder::new()
            .shards(1)
            .estimated_items_capacity(ENTRIES)
            .weight_capacity(capacity)
            .build()
            .expect("both capacities are set");
        Self(Cache::with_options(
            options,
            ByWeight,
            DefaultHashBuilder::default(),
            DefaultLifecycle::default(),
        ))
    }

    /// The value of `key`, read by `read` when the cache does not hold it.
    async fn get_or_read(
        &self,
        key: &K,
        read: impl Future<Output = Result<V, ApiError>>,
    ) -> Result<Arc<V>, ApiError> {
        let entry = self
            .0
            .get_or_insert_async(key, async {
                let value = read.await?;
                Ok::<_, ApiError>(Entry {
                    weight: value.weight().min(self.0.capacity() / 10 * 9),
                    value: Arc::new(value),
                })
            })
            .await?;
        Ok(entry.value)
    }
}

/// An entry of a [`Bounded`] cache, with what it counts for, which an
/// eviction reads of every entry it passes.
#[derive(Debug)]
struct Entry<V> {
    value: Arc<V>,
    weight: u64,
}

impl<V> Clone for Entry<V> {
    fn clone(&self) -> Self {
        Self {
            value: Arc::clone(&self.value),
            weight: self.weight,
        }
    }
}

/// Weighs an [`Entry`] by the memory it counts for.
#[derive(Debug, Clone)]
struct ByWeight;

impl<K, V> Weighter<K, Entry<V>> for ByWeight {
    fn weight(&self, _: &K, entry: &Entry<V>) -> u64 {
        entry.weight
    }
}

#[cfg(test)]
mod tests {
    use futures_util::FutureExt;

    use super::*;

    /// A value of a given weight.
    struct Heavy(u64);

    impl Weighed for Heavy {
        fn weight(&self) -> u64 {
            self.0
        }
    }

    #[tokio::test]
    async fn entries_take_no_more_than_the_caches_memory_together() {
        let cache = Bounded::new(10_000);
        for key in 0..1_000 {
            cache
                .get_or_read(&key, async { Ok(Heavy(90)) })
                .await
                .expect("the value is read");
            assert!(cache.0.weight() <= 10_000, "after {key}");
        }
        assert!(cache.0.weight() > 9_000, "{}", cache.0.weight());
    }

    #[tokio::test(start_paused = true)]
    async fn what_takes_more_than_the_room_is_read_alone() {
        let cache = ContentCache::default();
        let large = cache.room_to_read(2 * TESTS_BYTES).await;
        let large = large.expect("it has all of the room");
        assert!(cache.room_to_read(1).await.is_err(), "none is left");
        drop(large);
        assert!(cache.room_to_read(1).await.is_ok());
    }

    /// kernel/content-repository#Ordinary test behind large ones
    #[tokio::test]
    async fn an_ordinary_test_waits_behind_one_of_the_large_ones_that_wait() {
        let cache = ContentCache::default();
        let read = cache.room_to_read(TESTS_BYTES).await.expect("room");
        let mut first = Box::pin(cache.room_to_read(TESTS_BYTES));
        let mut second = Box::pin(cache.room_to_read(TESTS_BYTES));
        let mut ordinary = Box::pin(cache.room_to_read(ORDINARY_BYTES));
        assert!((&mut first).now_or_never().is_none());
        assert!((&mut second).now_or_never().is_none());
        assert!((&mut ordinary).now_or_never().is_none());

        drop(read);
        let first = first.await.expect("the first has its room");
        assert!((&mut second).now_or_never().is_none());
        assert!((&mut ordinary).now_or_never().is_none());

        drop(first);
        let ordinary = ordinary.now_or_never().expect("it waits for no other");
        assert!(ordinary.is_ok());
        drop(ordinary);
        assert!(second.await.is_ok());
    }

    #[tokio::test]
    async fn an_entry_heavier_than_the_cache_is_read_once() {
        let cache = Bounded::new(10_000);
        let mut reads = 0;
        for _ in 0..3 {
            let heavy = cache
                .get_or_read(&"heavy", async {
                    reads += 1;
                    Ok(Heavy(1_000_000))
                })
                .await
                .expect("the value is read");
            assert_eq!(heavy.weight(), 1_000_000);
        }
        assert_eq!(reads, 1);
    }
}
