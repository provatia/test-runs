//! The items and the question sets that a test or a question set is made of:
//! how a request names them, the root of its own that the kernel places them
//! in, beside which its document is stored, and the points of the items.

use std::collections::HashMap;
use std::fmt::Display;

use provatia_api::{InvalidField, Members, RequestError, member};
use provatia_kernel_client::{Client, ItemToPlace, ProblemCode, Root, SectionToPlace};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::endpoints::version;
use super::storing::TEST_PATH;
use super::test_assembly::qti_document::SCORE;
use crate::api::kernel;
use crate::api::problem::ApiError;
use crate::id::{ItemId, OrganizationId};
use crate::kernel::descriptions::ItemVersion;
use crate::state::ApiState;

/// The sections of a test at most, those of its test parts together: room for
/// the 63 of TKA SD/MI and SMP/MTs, of which 60 each present one of two
/// versions of a question.
pub(super) const MAX_SECTIONS: usize = 100;

/// The items of a test at most, those of its question sets among them, the
/// most a root of the kernel is created holding.
pub(super) const MAX_ITEMS: usize = 1000;

/// An item that a test or a question set is made of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NamedItem {
    /// The item, by its identifier in the kernel.
    pub(crate) item: ItemId,
    /// The number of its version; its latest when the test or the set was
    /// stored, when absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1)]
    pub(crate) version: Option<u32>,
}

impl NamedItem {
    /// The item that the members of `entry` name.
    pub(super) fn read(entry: &mut Members<ApiError>) -> Option<Self> {
        let item = entry.required("item", member::identifier::<ItemId>);
        let version = entry.optional("version", version);
        item.map(|item| Self { item, version })
    }
}

/// The items and the question sets that a request names.
#[derive(Debug, Default)]
pub(super) struct ToPlace {
    items: Vec<ItemToPlace>,
    sets: Vec<SectionToPlace>,
    /// The JSON pointer that names each in the request, by that which names
    /// it in the request to the kernel.
    pointers: HashMap<String, String>,
}

impl ToPlace {
    /// Adds version `version` of `item`, or its latest, which `pointer` names.
    pub(super) fn item(&mut self, pointer: String, item: impl Display, version: Option<u32>) {
        let named = format!("/items/{}", self.items.len());
        self.pointers.insert(named, pointer);
        let item = item.to_string().into();
        self.items.push(ItemToPlace { item, version });
    }

    /// Adds version `version` of the question set `set`, or its latest, which
    /// `pointer` names.
    pub(super) fn question_set(
        &mut self,
        pointer: String,
        set: impl Display,
        version: Option<u32>,
    ) {
        let named = format!("/sections/{}", self.sets.len());
        self.pointers.insert(named, pointer);
        let section = set.to_string().into();
        self.sets.push(SectionToPlace { section, version });
    }

    /// Creates with `client` a root that holds each, in the order added, once
    /// for `key`.
    ///
    /// # Errors
    ///
    /// Refuses each that the item bank lacks, or lacks in its version, by its
    /// pointer; answers 404 for a repeat of a request whose root has lost one
    /// since, or returns the failure of the kernel.
    pub(super) async fn place(&self, client: &Client, key: &str) -> Result<Root, ApiError> {
        let root = client
            .create_root(&self.items, &self.sets, key)
            .await
            .map_err(|error| match error.problem() {
                Some(problem) if problem.code == ProblemCode::InvalidRequest => {
                    let missing = problem.errors.iter().filter_map(|entry| {
                        let pointer = self.pointers.get(entry.field.as_ref()?)?;
                        Some(InvalidField::new(pointer, entry.detail.clone()))
                    });
                    RequestError::Invalid(missing.collect()).into()
                }
                _ => kernel::document_refusal(&error, TEST_PATH),
            })?;
        if root.items.len() == self.items.len() && root.sections.len() == self.sets.len() {
            Ok(root)
        } else {
            Err(ApiError::not_found(
                "an item or a question set named was deleted since the request was first made",
            ))
        }
    }
}

/// The maximum that each of `items` declares for its `SCORE`, in order,
/// which `client` reads of each version once.
pub(super) async fn score_maxima(
    state: &ApiState,
    client: &Client,
    organization: OrganizationId,
    items: &[ItemVersion],
) -> Result<Vec<Option<f64>>, ApiError> {
    let described = state
        .descriptions
        .of_items(client, organization, items.iter().cloned())
        .await
        .map_err(|error| kernel::failure(&error))?;
    let maximum = |item| described[item].outcome(SCORE)?.maximum;
    Ok(items.iter().map(maximum).collect())
}
