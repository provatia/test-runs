//! The descriptions of test and item versions an instance keeps, since a
//! version never changes: what a result, a mark, and a completed attempt
//! read of a test's or an item's declarations.

use std::collections::{HashMap, HashSet};
use std::mem::size_of;
use std::sync::Arc;

use futures_util::{StreamExt, TryStreamExt, stream};
use provatia_kernel_client::{
    AdaptiveSectionDescription, Client, CompanionMaterialDescription, ContentDescription,
    ContextVariableDescription, DescribedItem, ItemId, MisfitRuleDescription, OutcomeDescription,
    PartStructure, QtiIdentifier, RequestError, SectionStructure, TestId, UnmatchedKeyDescription,
    VendorExtensionDescription,
};
use quick_cache::Weighter;
use quick_cache::sync::Cache;

use super::REQUESTS_AT_ONCE;
use crate::id::OrganizationId;

/// An item and the number of its version.
pub(crate) type ItemVersion = (ItemId, u32);

/// The bytes of descriptions an instance keeps: those of some 20,000 items
/// of one interaction and 2 outcomes, at about 800 bytes each. Chosen, not
/// measured.
const MAX_BYTES: u64 = 16 * 1024 * 1024;

/// The descriptions [`MAX_BYTES`] is expected to hold, by which the cache
/// sizes its table.
const EXPECTED_DESCRIPTIONS: usize = 4096;

/// An organisation, the identifier of a test or an item of its tenant,
/// whose prefix names its kind, and the number of a version.
type Key = (OrganizationId, String, u32);

/// The descriptions an instance keeps, the least used making way for
/// another past 16 MiB. A description is kept for the organisation whose API
/// credential read it.
#[derive(Debug)]
pub struct Descriptions(Cache<Key, Arc<ContentDescription>, Bytes>);

impl Descriptions {
    /// The description of the version `version` of `test`, read with
    /// `client`, whose tenant is that of `organization`, unless it is kept.
    pub(crate) async fn of_test(
        &self,
        client: &Client,
        organization: OrganizationId,
        (test, version): (&TestId, u32),
    ) -> Result<Arc<ContentDescription>, RequestError> {
        let key = (organization, test.as_str().to_owned(), version);
        let read = async {
            client
                .describe_content_version(test, version)
                .await
                .map(Arc::new)
        };
        self.0.get_or_insert_async(&key, read).await
    }

    /// The description of the version `version` of `test`, of the tenant of
    /// `organization`, when it is kept.
    pub(crate) fn kept_of_test(
        &self,
        organization: OrganizationId,
        (test, version): (&TestId, u32),
    ) -> Option<Arc<ContentDescription>> {
        self.0
            .get(&(organization, test.as_str().to_owned(), version))
    }

    /// The description of the version `version` of `item`, as
    /// [`Self::of_test`] gives a test's.
    ///
    /// # Errors
    ///
    /// As [`Self::of_test`].
    pub(crate) async fn of_item(
        &self,
        client: &Client,
        organization: OrganizationId,
        (item, version): (&ItemId, u32),
    ) -> Result<Arc<ContentDescription>, RequestError> {
        let key = (organization, item.as_str().to_owned(), version);
        let read = async {
            client
                .describe_content_version(item, version)
                .await
                .map(Arc::new)
        };
        self.0.get_or_insert_async(&key, read).await
    }

    /// The description of each of `versions`, once, as [`Self::of_test`]
    /// gives a test's.
    ///
    /// # Errors
    ///
    /// As [`Self::of_test`].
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

impl Default for Descriptions {
    fn default() -> Self {
        Self(Cache::with_weighter(
            EXPECTED_DESCRIPTIONS,
            MAX_BYTES,
            Bytes,
        ))
    }
}

/// Weighs a description by the memory it and its key take.
#[derive(Debug, Clone)]
struct Bytes;

impl Weighter<Key, Arc<ContentDescription>> for Bytes {
    fn weight(&self, (_, id, _): &Key, description: &Arc<ContentDescription>) -> u64 {
        let ContentDescription {
            title,
            qti_identifier,
            root,
            path,
            outcomes,
            interactions,
            context_variables,
            plays_sound: _,
            adaptive_sections,
            features,
            vendor_extensions,
            misfit_rules,
            key_fault: _,
            unmatched_keys,
            companion_materials,
            structure,
            items,
            questions,
        } = &**description;
        let texts =
            [title, path, id]
                .into_iter()
                .chain(interactions)
                .chain(features)
                .map(|text| size_of::<String>() + text.len())
                .chain([qti_identifier.as_str().len(), root.as_str().len()])
                .chain(outcomes.iter().map(|outcome| {
                    size_of::<OutcomeDescription>() + outcome.identifier.as_str().len()
                }))
                .chain(context_variables.iter().map(|variable| {
                    size_of::<ContextVariableDescription>() + variable.identifier.as_str().len()
                }))
                .chain(adaptive_sections.iter().map(|section| {
                    size_of::<AdaptiveSectionDescription>() + section.identifier.as_str().len()
                }))
                .chain(vendor_extensions.iter().map(|extension| {
                    size_of::<VendorExtensionDescription>() + extension.kind.len()
                }))
                .chain(misfit_rules.iter().map(|rule| {
                    size_of::<MisfitRuleDescription>()
                        + rule.variable.as_str().len()
                        + rule.declared.len()
                        + rule.given.len()
                }))
                .chain(unmatched_keys.iter().map(|key| {
                    let texts = key.values.iter().chain(&key.options);
                    size_of::<UnmatchedKeyDescription>()
                        + key.variable.as_str().len()
                        + texts
                            .map(|text| size_of::<String>() + text.len())
                            .sum::<usize>()
                }))
                .chain(companion_materials.iter().map(|material| {
                    size_of::<CompanionMaterialDescription>()
                        + material.title.as_ref().map_or(0, String::len)
                }))
                .chain(items.iter().map(|item| {
                    size_of::<DescribedItem>()
                        + item.qti_identifier.as_str().len()
                        + item.title.len()
                }))
                .chain(
                    questions.keys().map(|reference| {
                        size_of::<(QtiIdentifier, u32)>() + reference.as_str().len()
                    }),
                )
                .chain(
                    structure
                        .iter()
                        .flat_map(|structure| &structure.parts)
                        .map(|part| {
                            size_of::<PartStructure>()
                                + part.identifier.as_str().len()
                                + part.title.as_ref().map_or(0, String::len)
                                + part
                                    .sections
                                    .iter()
                                    .map(|section| {
                                        size_of::<SectionStructure>()
                                            + section.identifier.as_str().len()
                                            + section.title.len()
                                            + section
                                                .item_references
                                                .iter()
                                                .map(|reference| {
                                                    size_of::<QtiIdentifier>()
                                                        + reference.as_str().len()
                                                })
                                                .sum::<usize>()
                                    })
                                    .sum::<usize>()
                        }),
                );
        let bytes = size_of::<Key>() + size_of::<ContentDescription>() + texts.sum::<usize>();
        u64::try_from(bytes).expect("a description's size is a u64")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The description of an item whose title has `characters` characters.
    fn titled(characters: usize) -> Arc<ContentDescription> {
        let description = serde_json::json!({
            "title": "t".repeat(characters),
            "qti_identifier": "q1",
            "root": "rot_01m92px12qfcma3avvey6jgs5a",
            "path": "items/q1.xml",
            "outcomes": [{ "identifier": "SCORE", "cardinality": "single", "base_type": "float" }],
            "interactions": ["qti-choice-interaction"],
            "context_variables": [],
            "adaptive_sections": [],
            "features": [],
            "items": [], "vendor_extensions": [], "misfit_rules": [], "plays_sound": false,
        });
        Arc::new(serde_json::from_value(description).expect("a description"))
    }

    #[test]
    fn the_descriptions_kept_take_no_more_than_their_bytes() {
        let kept = Descriptions::default();
        let organization = OrganizationId::generate();
        for version in 0..400 {
            let key = (
                organization,
                "itm_01m92px12qfcma3avvey6jgs5a".to_owned(),
                version,
            );
            kept.0.insert(key, titled(100_000));
        }
        assert!(kept.0.weight() <= MAX_BYTES, "{} bytes", kept.0.weight());
        assert!(kept.0.len() > 100, "{} descriptions", kept.0.len());
    }
}
