//! An attempt's plan, fixed when the attempt starts and extended when an
//! adaptive stage arrives: the items the attempt presents, in order, each
//! with its key, the item version delivered, and its instance part of the
//! runtime's serialised test session, which no change alters. One row holds
//! it whole, so that a start writes one row, and a request that walks the
//! plan reads one, however long the test. The row of an item session holds
//! the same of its item, so that a save reads that row alone.

use std::collections::BTreeMap;

use provatia_qti::Identifier;
use provatia_qti_runtime::{ItemKey, TestContent, TestSession};
use serde_json::json;
use serde_json::value::RawValue;
use sqlx::types::Json;

use crate::api::problem::ApiError;
use crate::content::pins::PinnedItem;
use crate::database::Transaction;
use crate::id::{AttemptId, ItemId, TenantId};

/// What an attempt delivers at an index of its plan, which is the item's
/// position in the order the attempt presents its items.
#[derive(Debug, Clone)]
pub(super) struct PlannedItem {
    pub(super) key: ItemKey,
    pub(super) item: ItemId,
    /// The number of the item version delivered.
    pub(super) version: i32,
    /// The JSON of the item's instance part of the runtime's serialised test
    /// session, which carries the version of its form. A request parses that
    /// of the items it restores alone.
    pub(super) instance: String,
}

/// The plan of `session` of `content`, in order: the items in the order that
/// the session presents them, each with the item version that `pinned` gives
/// its reference.
pub(super) fn of_session<'a>(
    session: &'a TestSession,
    content: &'a TestContent,
    pinned: &'a BTreeMap<Identifier, PinnedItem>,
) -> impl Iterator<Item = Result<PlannedItem, ApiError>> {
    let presented = session.presented_items(content).enumerate();
    presented.map(move |(index, (key, _))| {
        let pinned = pinned.get(&key.reference).ok_or_else(|| {
            ApiError::unusable_stored(
                "content",
                "a test version pins no item for one of its references",
            )
        })?;
        let instance = session.save_instance(index).ok_or_else(|| {
            ApiError::internal(
                "a test session holds no instance of an item it presents",
                [("item", json!(key.to_string()))],
            )
        })?;
        Ok(PlannedItem {
            key: key.clone(),
            item: pinned.item,
            version: pinned.version,
            instance: instance.to_string(),
        })
    })
}

/// Items of a plan as the arrays that a statement writes them from.
pub(super) struct ItemArrays<'a> {
    pub(super) keys: Vec<String>,
    pub(super) items: Vec<ItemId>,
    pub(super) versions: Vec<i32>,
    pub(super) instances: Vec<&'a str>,
}

impl<'a> ItemArrays<'a> {
    /// The arrays of `planned`, in its order.
    pub(super) fn of(planned: impl Iterator<Item = &'a PlannedItem> + Clone) -> Self {
        Self {
            keys: planned.clone().map(|item| item.key.to_string()).collect(),
            items: planned.clone().map(|item| item.item).collect(),
            versions: planned.clone().map(|item| item.version).collect(),
            instances: planned.map(|item| item.instance.as_str()).collect(),
        }
    }
}

/// Stores `plan`, every item in order, as the plan of `attempt`, in place of
/// the one that a stage extended.
pub(super) async fn store<'a>(
    transaction: &mut Transaction,
    tenant: TenantId,
    attempt: AttemptId,
    plan: impl Iterator<Item = &'a PlannedItem> + Clone,
) -> Result<(), sqlx::Error> {
    let plan = ItemArrays::of(plan);
    sqlx::query(
        "INSERT INTO attempt_plans
             (tenant_id, attempt_id, item_keys, item_ids, item_versions, instances)
         VALUES ($1, $2, $3, $4, $5, $6::json[])
         ON CONFLICT (tenant_id, attempt_id)
         DO UPDATE SET item_keys = excluded.item_keys, item_ids = excluded.item_ids,
                       item_versions = excluded.item_versions, instances = excluded.instances",
    )
    .bind(tenant)
    .bind(attempt)
    .bind(plan.keys)
    .bind(plan.items)
    .bind(plan.versions)
    .bind(plan.instances)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

/// The plan of `attempt`, in order.
///
/// # Errors
///
/// Returns a 500 problem when the attempt has no plan, or one that holds
/// what is no item key.
pub(super) async fn read(
    transaction: &mut Transaction,
    attempt: AttemptId,
) -> Result<Vec<PlannedItem>, ApiError> {
    let row: Option<Row> = sqlx::query_as(
        "SELECT item_keys, item_ids, item_versions, instances
         FROM attempt_plans WHERE attempt_id = $1",
    )
    .bind(attempt)
    .fetch_optional(&mut **transaction)
    .await?;
    let (keys, items, versions, instances) =
        row.ok_or_else(|| ApiError::unusable_stored("attempt", "it has no plan"))?;
    // The table holds the four to one length.
    let columns = keys.iter().zip(items).zip(versions).zip(instances);
    columns
        .map(|(((key, item), version), instance)| {
            Ok(PlannedItem {
                key: stored_key(key)?,
                item,
                version,
                instance: stored_instance(instance),
            })
        })
        .collect()
}

/// The keys, the items, their versions, and the instance parts of a plan's
/// row.
type Row = (Vec<String>, Vec<ItemId>, Vec<i32>, Vec<Json<Box<RawValue>>>);

/// The plan index `index` as the database stores it.
pub(super) fn stored_index(index: usize) -> Result<i32, ApiError> {
    i32::try_from(index)
        .map_err(|_| ApiError::unusable_stored("attempt", "a plan index exceeds the stored range"))
}

/// The item key a stored column holds as `text`.
pub(super) fn stored_key(text: &str) -> Result<ItemKey, ApiError> {
    text.parse()
        .map_err(|_| ApiError::unusable_stored("attempt", "an item key is not one"))
}

/// The JSON of the instance part a stored column holds as `instance`.
pub(super) fn stored_instance(Json(instance): Json<Box<RawValue>>) -> String {
    Box::<str>::from(instance).into()
}
