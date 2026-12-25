//! A test version as an instance keeps it: the content the runtime runs,
//! and what presenting it takes of its stored versions. A content version
//! never changes, so none of it is read again while it is kept.

use std::collections::BTreeMap;
use std::ops::Deref;
use std::sync::Arc;

use provatia_qti::{AssessmentSection, AssessmentStimulusRef, Identifier};
use provatia_qti_runtime::{ItemContent, TestContent};

use super::Location;
use super::cache::Weighed;
use super::modules::StoredLocations;
use super::pins::PinnedItem;
use super::presentation::stimulus_paths;
use crate::api::problem::ApiError;
use crate::id::{ItemId, RootId, StimulusId};

/// An item version, which the test versions kept that hold it share.
#[derive(Debug)]
pub(crate) struct CachedItem {
    /// The item as the runtime runs it.
    pub(crate) content: Arc<ItemContent>,
    /// Where its document is.
    pub(crate) location: Location,
    /// The locations of the modules of its portable custom interactions.
    pub(crate) modules: BTreeMap<Identifier, StoredLocations>,
    /// The memory it takes, in bytes, as [`super::cache`] estimates it.
    pub(super) weight: u64,
}

/// A section document that a test version pins.
#[derive(Debug, Clone)]
pub(super) struct HeldSection {
    /// The path at which the root of the test holds it.
    pub(super) path: String,
    /// Where it was stored, which its assets lie beside.
    pub(super) location: Location,
    /// The section.
    pub(super) section: AssessmentSection,
}

/// A test version, with the item versions rescorings put in the place of
/// those it pins. It dereferences to its content.
#[derive(Debug)]
pub(crate) struct CachedTest {
    /// The test as the runtime runs it.
    pub(super) content: TestContent,
    /// The item versions pinned, by the identifier of their item reference.
    pub(super) pins: BTreeMap<Identifier, PinnedItem>,
    /// Where its document is.
    pub(super) location: Location,
    /// The section documents it pins, by the paths its root holds them at.
    pub(super) sections: BTreeMap<String, HeldSection>,
    /// The item versions pinned, and those the item sessions of an attempt
    /// were re-evaluated against, by item and number.
    pub(super) items: BTreeMap<(ItemId, i32), Arc<CachedItem>>,
    /// The stimulus versions it pins that its items refer to, by where they
    /// are.
    pub(super) stimuli: BTreeMap<(RootId, String), (StimulusId, i32)>,
    /// The memory it takes, in bytes, with that of each item it holds.
    pub(super) weight: u64,
}

impl CachedTest {
    /// The item versions pinned, by the identifier of their item reference.
    pub(crate) fn pins(&self) -> &BTreeMap<Identifier, PinnedItem> {
        &self.pins
    }

    /// Version `version` of `item`, which the test holds.
    ///
    /// # Errors
    ///
    /// Answers 500 when the test does not hold it, as when an attempt's plan
    /// names a version its delivery does not deliver.
    pub(crate) fn item_version(&self, item: ItemId, version: i32) -> Result<&CachedItem, ApiError> {
        self.items
            .get(&(item, version))
            .map(|stored| &**stored)
            .ok_or_else(|| {
                ApiError::unusable_stored("content", "an item version is not one its test holds")
            })
    }

    /// The first stimulus reference of `item`, an item version the test
    /// holds, whose stimulus the test version does not pin, as one a
    /// rescoring's replacement may name, and which no candidate could then
    /// be shown.
    pub(crate) fn unpinned_stimulus<'i>(
        &self,
        item: &'i CachedItem,
    ) -> Option<&'i AssessmentStimulusRef> {
        item.content
            .item()
            .stimulus_refs
            .iter()
            .zip(stimulus_paths(item))
            .find(|(_, path)| {
                path.as_ref().is_none_or(|path| {
                    !self
                        .stimuli
                        .contains_key(&(item.location.root, path.clone()))
                })
            })
            .map(|(stimulus_ref, _)| stimulus_ref)
    }
}

impl Deref for CachedTest {
    type Target = TestContent;

    fn deref(&self) -> &TestContent {
        &self.content
    }
}

impl Weighed for CachedTest {
    fn weight(&self) -> u64 {
        self.weight
    }
}
