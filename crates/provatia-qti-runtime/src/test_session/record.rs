//! The serialised form of a test session: the parts a caller stores, which
//! items it restores them with, and the records of the test-level part and
//! of each item's instance.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use provatia_qti::Identifier;
use provatia_qti::pnp::{AdditionalTime, TimeMultiplier};
use serde::de::{self, Unexpected};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value as Json;

use super::question_numbers::Given;
use super::{ItemKey, PartWindow, Place, TestContent};
use crate::saved::{RestoreError, SavedValue};
use crate::time::Timestamp;

/// A test session in its serialised form, in parts a caller may store
/// separately: the test-level part, whose size does not grow with the
/// number of items, and the parts of each item the session holds, by the
/// item's position in the order the items are presented.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedTestSession {
    /// The test-level part: the state, test part, position, number of items
    /// of the plan, outcomes, and time.
    pub test: Json,
    /// The parts of each item held, by position.
    pub items: BTreeMap<usize, SavedItem>,
}

/// One item of a saved test session: its reference, which no part repeats,
/// so that a caller stores it once, beside them, and its parts.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedItem {
    /// The identifier of the item's reference.
    pub reference: Identifier,
    /// The item's instance: the number of its instance where a section
    /// selects with replacement, the sections that enclose it, its
    /// reference's categories, and the seed of its session, which no input
    /// changes, so that a caller stores it once.
    pub instance: Json,
    /// The item's session, or `None` while it has never been needed: its
    /// initial session is then derived from the instance's seed.
    pub session: Option<Json>,
}

/// Which items a caller restores.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Restored<'p> {
    /// Every item: a saved session that lacks one is rejected.
    All,
    /// The items whose parts the saved session holds, in a session whose
    /// plan holds these keys, the key of the item at each position from the
    /// first: an input that needs another item is rejected. Where the
    /// content carries another version of an item, an instance not held may
    /// be the one re-evaluated against it, so the session is not rejected
    /// for its held instances' not being re-evaluated; a caller that stores
    /// the content and the re-evaluated sessions together keeps them in
    /// step.
    Held(&'p [ItemKey]),
}

/// The test-level part of a saved test session. Its state, suspension, and
/// awaited stage are three fields, as the first version of the form writes
/// them.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TestRecord {
    pub(super) state: RecordedState,
    pub(super) test_part: Identifier,
    pub(super) position: usize,
    /// The number of items of the plan.
    pub(super) plan_length: usize,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) outcomes: BTreeMap<Identifier, SavedValue>,
    pub(super) random: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) clock: Option<Timestamp>,
    pub(super) test_duration_milliseconds: u64,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) duration_milliseconds: BTreeMap<Identifier, u64>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(super) ended: BTreeSet<Identifier>,
    pub(super) suspended: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) additional_time: Option<SavedAdditionalTime>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) unit_additional_milliseconds: BTreeMap<Identifier, u64>,
    pub(super) test_granted_milliseconds: u64,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) granted_milliseconds: BTreeMap<Identifier, u64>,
    pub(super) processed: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) outcome_processing_stopped: bool,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(super) parts_ended: BTreeSet<Identifier>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) adaptive: Vec<AdaptiveRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) awaiting: Option<Identifier>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) engine_outcomes: BTreeMap<Identifier, SavedValue>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) external_scores: BTreeMap<Identifier, SavedValue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) context: Option<ContextRecord>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) part_schedule: BTreeMap<Identifier, PartWindow>,
    /// The part the session started in after it opened, and the
    /// milliseconds then left until its close.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) started_late: Option<(Identifier, u64)>,
    /// The position from which the session enters the scheduled part it
    /// awaits the opening of, and the part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) opening: Option<(usize, Identifier)>,
    #[serde(default, skip_serializing_if = "Given::is_empty")]
    pub(super) given: Given,
}

/// The context of a saved test session: `QTI_CONTEXT`, and the values
/// supplied for context variables.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ContextRecord {
    pub(super) qti_context: SavedValue,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) values: BTreeMap<Identifier, SavedValue>,
}

/// The state the test-level part records beside its suspension and the
/// stage it awaits: whether the session has accepted an input, and whether
/// the test has ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum RecordedState {
    Initial,
    Interacting,
    Closed,
}

/// An adaptive section of a saved test session: where it stands in the
/// plan, and how far it has run.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct AdaptiveRecord {
    pub(super) section: Identifier,
    pub(super) test_part: Identifier,
    pub(super) position: usize,
    pub(super) entered: bool,
    pub(super) ended: bool,
    pub(super) reported: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) requested: Option<Timestamp>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(super) outcomes: BTreeSet<Identifier>,
}

/// The additional testing time of a saved test session.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum SavedAdditionalTime {
    Multiplier(
        #[serde(
            serialize_with = "serialize_multiplier",
            deserialize_with = "deserialize_multiplier"
        )]
        TimeMultiplier,
    ),
    Minutes(u32),
    Unlimited,
}

impl From<AdditionalTime> for SavedAdditionalTime {
    fn from(additional: AdditionalTime) -> Self {
        match additional {
            AdditionalTime::Multiplier(multiplier) => Self::Multiplier(multiplier),
            AdditionalTime::Minutes(minutes) => Self::Minutes(minutes),
            AdditionalTime::Unlimited => Self::Unlimited,
        }
    }
}

impl From<SavedAdditionalTime> for AdditionalTime {
    fn from(saved: SavedAdditionalTime) -> Self {
        match saved {
            SavedAdditionalTime::Multiplier(multiplier) => AdditionalTime::Multiplier(multiplier),
            SavedAdditionalTime::Minutes(minutes) => AdditionalTime::Minutes(minutes),
            SavedAdditionalTime::Unlimited => AdditionalTime::Unlimited,
        }
    }
}

/// The instance part of one item of a saved session.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct InstanceRecord {
    /// The number of the item's instance of its reference, inside a section
    /// that selects with replacement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) occurrence: Option<NonZeroU32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) categories: Vec<Identifier>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) sections: Vec<Identifier>,
    pub(super) seed: u64,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) template_defaults: BTreeMap<Identifier, SavedValue>,
}

impl InstanceRecord {
    /// Checks that the record is an instance of the item reference
    /// `reference` of `content`, which it is restored with: each section the
    /// record names is one of the test's, and the record's sections and
    /// categories are those of the reference. Returns the place of the
    /// reference.
    pub(super) fn check<'c>(
        &self,
        reference: &Identifier,
        content: &'c TestContent,
    ) -> Result<&'c Place, RestoreError> {
        let Some((_, place)) = content.place(reference) else {
            return Err(RestoreError::UnknownReference(reference.clone()));
        };
        if let Some(unknown) = self
            .sections
            .iter()
            .find(|section| !content.has_section(section))
        {
            return Err(RestoreError::UnknownReference(unknown.clone()));
        }
        if self.sections != place.sections || self.categories != place.categories {
            return Err(RestoreError::ReferenceMismatch(reference.clone()));
        }
        Ok(place)
    }
}

/// Writes a time multiplier of the saved form as its factor, as
/// `#[serde(serialize_with)]` calls it.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "`serialize_with` passes the field by reference"
)]
fn serialize_multiplier<S: Serializer>(
    multiplier: &TimeMultiplier,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_f64(multiplier.factor())
}

/// Reads a time multiplier of the saved form, a finite number of at least
/// 1, as `#[serde(deserialize_with)]` calls it.
fn deserialize_multiplier<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<TimeMultiplier, D::Error> {
    let factor = f64::deserialize(deserializer)?;
    TimeMultiplier::new(factor).ok_or_else(|| {
        de::Error::invalid_value(Unexpected::Float(factor), &"a finite number of at least 1")
    })
}
