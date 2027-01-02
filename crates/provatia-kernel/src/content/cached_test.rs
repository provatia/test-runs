//! A test version as an instance keeps it: the content the runtime runs,
//! and what presenting it takes of its stored versions. A content version
//! never changes, so none of it is read again while it is kept.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Deref;
use std::sync::Arc;

use provatia_qti::content::TestRubricBlock;
use provatia_qti::{Identifier, View};
use provatia_qti_package::resolve_href;
use provatia_qti_runtime::{ItemContent, TestContent};

use super::Location;
use super::cache::Weighed;
use super::modules::StoredLocations;
use super::pins::PinnedItem;
use super::references::HeldSection;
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

impl CachedItem {
    /// The path within its root that each of its stimulus references names,
    /// in order, or `None` for one that names no path within the root.
    pub(super) fn stimulus_paths(&self) -> impl Iterator<Item = Option<String>> + '_ {
        self.content
            .item()
            .stimulus_refs
            .iter()
            .map(|stimulus_ref| {
                resolve_href(&self.location.path, &stimulus_ref.href)
                    .map(|path| path.as_str().to_owned())
            })
    }
}

/// A test version, with the item versions rescorings put in the place of
/// those it pins. It dereferences to its content.
#[derive(Debug)]
pub(crate) struct CachedTest {
    /// The test as the runtime runs it.
    pub(super) content: TestContent,
    /// The item versions pinned, by the identifier of their item reference.
    pub(super) pins: BTreeMap<Identifier, PinnedItem>,
    /// Where the document of the version is whose files it is presented with.
    pub(super) location: Location,
    /// The section documents that version pins, by the paths its root holds
    /// them at.
    pub(super) sections: BTreeMap<String, HeldSection>,
    /// Those paths, by the identifier of the section reference that leads to
    /// each: the version that scores may name the documents otherwise.
    pub(super) section_paths: BTreeMap<Identifier, String>,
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
    /// Where the document of the version is whose files it is presented with.
    pub(crate) fn location(&self) -> &Location {
        &self.location
    }

    /// The item versions pinned, by the identifier of their item reference.
    pub(crate) fn pins(&self) -> &BTreeMap<Identifier, PinnedItem> {
        &self.pins
    }

    /// The items to which the section document that its root holds at `path`
    /// refers.
    pub(super) fn items_of_section(&self, path: &str) -> BTreeSet<ItemId> {
        let held = self.sections.get(path);
        held.into_iter()
            .flat_map(|held| held.section.item_refs())
            .filter_map(|item_ref| self.pins.get(&item_ref.identifier))
            .map(|pinned| pinned.item)
            .collect()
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

    /// The content of the item in the place of the item reference
    /// `reference`, annulled where the item is.
    ///
    /// # Errors
    ///
    /// Answers 500 when the test has no such reference, as
    /// [`CachedTest::item_version`] does.
    pub(crate) fn item_at(&self, reference: &Identifier) -> Result<&Arc<ItemContent>, ApiError> {
        self.content.shared_item(reference).ok_or_else(|| {
            ApiError::unusable_stored("content", "an item reference is not one its test holds")
        })
    }

    /// The rubric blocks shown to candidates that apply at the item
    /// reference `reference`, those of the section documents the test pins
    /// included, in the order of
    /// [`rubric_blocks_at`](provatia_qti::AssessmentTest::rubric_blocks_at),
    /// each with where the document that holds it is.
    pub(crate) fn candidate_rubric_blocks_at(
        &self,
        reference: &Identifier,
    ) -> Vec<(&TestRubricBlock, &Location)> {
        self.test()
            .rubric_blocks_at(reference, |_: Option<&HeldSection>, section_ref| {
                let path = self.section_paths.get(&section_ref.identifier)?;
                let held = self.sections.get(path)?;
                Some((held, &held.section))
            })
            .into_iter()
            .filter(|held| held.block.view.0.contains(&View::Candidate))
            .map(|held| {
                let holder = held.document.map_or(&self.location, |held| &held.location);
                (held.block, holder)
            })
            .collect()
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
