//! An attempt's plan, fixed when the attempt starts and extended when an
//! adaptive stage arrives: one row per item, in the order the attempt
//! presents them, holding the item's key, the item version delivered, and
//! the item's instance part of the runtime's serialised test session, which
//! no change alters. A request reads the rows of only the items it
//! restores, by index or by item key, which no plan repeats, and a request
//! that gives the runtime the plan with some of its items reads the key of
//! every row.

use provatia_qti_runtime::ItemKey;
use serde_json::Value;
use uuid::Uuid;

use super::session::stored_index;
use crate::api::problem::ApiError;
use crate::database::Transaction;
use crate::id::{AttemptId, ItemId, TenantId};

/// The item an attempt delivers at an index of its plan.
#[derive(Debug, Clone)]
pub(super) struct DeliveredItem {
    pub(super) key: ItemKey,
    pub(super) item: ItemId,
    /// The number of the item version delivered.
    pub(super) version: i32,
}

/// One row of an attempt's plan.
pub(super) struct PlannedItem {
    /// The item's index: its position in the order the attempt presents
    /// its items.
    pub(super) index: usize,
    pub(super) delivered: DeliveredItem,
    /// The item's instance part of the runtime's serialised test session,
    /// which carries the version of its form.
    pub(super) instance: Value,
}

/// The rows of a plan a request reads.
#[derive(Debug, Clone, Copy)]
pub(super) enum Rows<'a> {
    /// Every row.
    Every,
    /// Every row but those at these indexes, which the request has read.
    Except(&'a [i32]),
    /// The rows at these indexes.
    At(&'a [i32]),
    /// The rows at these indexes, and the row of the item of this key.
    AtAndKey(&'a [i32], &'a ItemKey),
}

/// Stores `plan` as the plan of `attempt`.
pub(super) async fn insert(
    transaction: &mut Transaction,
    tenant: TenantId,
    attempt: AttemptId,
    plan: &[PlannedItem],
) -> Result<(), ApiError> {
    let indexes = plan
        .iter()
        .map(|planned| stored_index(planned.index))
        .collect::<Result<Vec<_>, _>>()?;
    let keys: Vec<String> = plan
        .iter()
        .map(|planned| planned.delivered.key.to_string())
        .collect();
    let items: Vec<Uuid> = plan
        .iter()
        .map(|planned| planned.delivered.item.uuid())
        .collect();
    let versions: Vec<i32> = plan
        .iter()
        .map(|planned| planned.delivered.version)
        .collect();
    let instances: Vec<&Value> = plan.iter().map(|planned| &planned.instance).collect();
    sqlx::query(
        "INSERT INTO attempt_plans (tenant_id, attempt_id, plan_index, item_key, item_id, item_version, instance)
         SELECT $1, $2, * FROM unnest($3::integer[], $4::text[], $5::uuid[], $6::integer[], $7::jsonb[])",
    )
    .bind(tenant.uuid())
    .bind(attempt.uuid())
    .bind(&indexes)
    .bind(&keys)
    .bind(&items)
    .bind(&versions)
    .bind(&instances)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

/// The rows `rows` names of the plan of `attempt`.
///
/// # Errors
///
/// Returns a 500 problem when the plan cannot be read, or a row holds an
/// index or an item key out of its range.
pub(super) async fn list(
    transaction: &mut Transaction,
    attempt: AttemptId,
    rows: Rows<'_>,
) -> Result<Vec<PlannedItem>, ApiError> {
    // A statement for each kind of read, so that a plan PostgreSQL keeps for
    // the statement, which knows nothing of the values bound, reads the
    // rows at indexes through the primary key, and the row of a key through
    // `attempt_plans_key`, rather than every row of the attempt.
    let rows: Vec<Row> =
        match rows {
            Rows::Every => sqlx::query_as(
                "SELECT plan_index, item_key, item_id, item_version, instance FROM attempt_plans
                 WHERE attempt_id = $1",
            )
            .bind(attempt.uuid())
            .fetch_all(&mut **transaction)
            .await?,
            Rows::Except(indexes) => sqlx::query_as(
                "SELECT plan_index, item_key, item_id, item_version, instance FROM attempt_plans
                 WHERE attempt_id = $1 AND plan_index <> ALL ($2)",
            )
            .bind(attempt.uuid())
            .bind(indexes)
            .fetch_all(&mut **transaction)
            .await?,
            Rows::At(indexes) => sqlx::query_as(
                "SELECT plan_index, item_key, item_id, item_version, instance FROM attempt_plans
                 WHERE attempt_id = $1 AND plan_index = ANY ($2)",
            )
            .bind(attempt.uuid())
            .bind(indexes)
            .fetch_all(&mut **transaction)
            .await?,
            Rows::AtAndKey(indexes, key) => sqlx::query_as(
                "SELECT plan_index, item_key, item_id, item_version, instance FROM attempt_plans
                 WHERE attempt_id = $1 AND plan_index = ANY ($2)
                 UNION ALL
                 SELECT plan_index, item_key, item_id, item_version, instance FROM attempt_plans
                 WHERE attempt_id = $1 AND item_key = $3 AND plan_index <> ALL ($2)",
            )
            .bind(attempt.uuid())
            .bind(indexes)
            .bind(key.to_string())
            .fetch_all(&mut **transaction)
            .await?,
        };
    rows.into_iter()
        .map(|row| {
            Ok(PlannedItem {
                index: row.plan_index,
                delivered: DeliveredItem {
                    key: stored_key(&row.item_key)?,
                    item: row.item_id,
                    version: row.item_version,
                },
                instance: row.instance,
            })
        })
        .collect()
}

/// The key of the item at each index of the plan of `attempt`, in order:
/// the plan a session restored with some of its items runs.
///
/// # Errors
///
/// Returns a 500 problem when the plan cannot be read, or a row holds an
/// item key out of its range.
pub(super) async fn keys(
    transaction: &mut Transaction,
    attempt: AttemptId,
) -> Result<Vec<ItemKey>, ApiError> {
    let keys: Vec<String> = sqlx::query_scalar(
        "SELECT item_key FROM attempt_plans WHERE attempt_id = $1 ORDER BY plan_index",
    )
    .bind(attempt.uuid())
    .fetch_all(&mut **transaction)
    .await?;
    keys.iter().map(|key| stored_key(key)).collect()
}

/// Deletes the rows of the plan of `attempt` from the index `from` on.
pub(super) async fn delete_from(
    transaction: &mut Transaction,
    attempt: AttemptId,
    from: i32,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM attempt_plans WHERE attempt_id = $1 AND plan_index >= $2")
        .bind(attempt.uuid())
        .bind(from)
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

/// Deletes the plans of `attempts`.
pub(super) async fn delete(
    transaction: &mut Transaction,
    attempts: &[AttemptId],
) -> Result<(), sqlx::Error> {
    let attempts: Vec<Uuid> = attempts.iter().map(|attempt| attempt.uuid()).collect();
    sqlx::query("DELETE FROM attempt_plans WHERE attempt_id = ANY ($1)")
        .bind(&attempts)
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

/// The item key a stored column holds as `text`.
pub(super) fn stored_key(text: &str) -> Result<ItemKey, ApiError> {
    text.parse()
        .map_err(|_| ApiError::unusable_stored("attempt", "an item key is not one"))
}

/// A row of the plans [`list`] reads.
#[derive(sqlx::FromRow)]
struct Row {
    #[sqlx(try_from = "i32")]
    plan_index: usize,
    item_key: String,
    #[sqlx(try_from = "Uuid")]
    item_id: ItemId,
    item_version: i32,
    instance: Value,
}
