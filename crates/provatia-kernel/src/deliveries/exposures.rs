//! How many attempts of a delivery with an exposure limit drew each item,
//! which bounds the items each new attempt draws (`specs/kernel/deliveries`
//! "Items drawn within the exposure limit").

use std::collections::{BTreeMap, BTreeSet};

use provatia_qti::Identifier;
use provatia_qti_runtime::{Exposure, ExposureLimit};
use sqlx::types::Json;

use crate::database::Transaction;
use crate::id::{DeliveryId, TenantId};

/// Stores that no attempt of the delivery `delivery` of `tenant` has drawn
/// an item yet.
pub(super) async fn insert(
    transaction: &mut Transaction,
    tenant: TenantId,
    delivery: DeliveryId,
) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO delivery_exposures (tenant_id, delivery_id) VALUES ($1, $2)")
        .bind(tenant.uuid())
        .bind(delivery.uuid())
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

/// How often the attempts of `delivery` drew each item, within `limit`, or
/// `None` without a limit. The row is locked FOR UPDATE until the
/// transaction ends, so that an attempt started at the same time waits, and
/// is drawn with this one counted.
pub(crate) async fn lock(
    transaction: &mut Transaction,
    delivery: DeliveryId,
    limit: Option<ExposureLimit>,
) -> Result<Option<Exposure>, sqlx::Error> {
    let Some(limit) = limit else {
        return Ok(None);
    };
    let (attempts, Json(drawn)): (i32, Json<BTreeMap<Identifier, u64>>) = sqlx::query_as(
        "SELECT attempts, drawn FROM delivery_exposures WHERE delivery_id = $1 FOR UPDATE",
    )
    .bind(delivery.uuid())
    .fetch_one(&mut **transaction)
    .await?;
    Ok(Some(Exposure {
        limit,
        sessions: u64::try_from(attempts).unwrap_or(0),
        drawn,
    }))
}

/// Counts one more attempt of `delivery`, which drew the items of
/// `references`.
pub(crate) async fn record<'a>(
    transaction: &mut Transaction,
    delivery: DeliveryId,
    references: impl Iterator<Item = &'a Identifier>,
) -> Result<(), sqlx::Error> {
    // An item a selection with replacement drew more than once counts once.
    let references: Vec<&str> = references
        .map(Identifier::as_str)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    sqlx::query(
        "UPDATE delivery_exposures
         SET attempts = attempts + 1,
             drawn = drawn || coalesce((SELECT jsonb_object_agg(reference,
                                                                coalesce((drawn ->> reference)::bigint, 0) + 1)
                                        FROM unnest($2::text[]) AS reference), '{}')
         WHERE delivery_id = $1",
    )
    .bind(delivery.uuid())
    .bind(&references)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

/// Deletes the counts of `delivery`.
pub(super) async fn delete(
    transaction: &mut Transaction,
    delivery: DeliveryId,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM delivery_exposures WHERE delivery_id = $1")
        .bind(delivery.uuid())
        .execute(&mut **transaction)
        .await?;
    Ok(())
}
