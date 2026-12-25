//! The topics of items: where a tenant files each item, a text beside its
//! versions.

use axum::Json;
use axum::extract::Query;
use axum::extract::rejection::QueryRejection;
use provatia_api::{Page, PageQuery};
use provatia_qti::xml::is_char;
use provatia_qti_package::ResourceMetadata;
use serde::Serialize;
use serde_json::Value;
use utoipa::ToSchema;
use uuid::Uuid;

use super::nfc;
use crate::api::problem::{ApiCredentialProblems, ApiError, Problem};
use crate::database::locks::{self, LockKey, LockMode};
use crate::database::{Transaction, tenant_transaction};
use crate::id::TenantId;
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;

/// The most characters of a topic.
const MAX_CHARACTERS: usize = 100;

/// A topic that at least one item has.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct Topic {
    /// The topic, as the first item that had it was given it.
    topic: String,
}

#[utoipa::path(
    get,
    path = "/topics",
    operation_id = "list_topics",
    tag = "content",
    summary = "List the topics of items",
    description = "Each topic that at least one item has, in the order in which they were first given, a page at a \
                   time.",
    params(PageQuery),
    responses(
        (status = 200, description = "A page of the topics", body = Page<Topic>),
        (status = 400, description = "The query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The limit or cursor is invalid: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["content:read"])),
)]
pub(crate) async fn list(
    credential: Credential,
    page: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<Topic>>, ApiError> {
    credential.require(Scope::ContentRead)?;
    let page = page?.0.validate()?;
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    let rows: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT topic_id, topic FROM topics WHERE $1::uuid IS NULL OR topic_id > $1
         ORDER BY topic_id LIMIT $2",
    )
    .bind(page.after())
    .bind(page.rows_to_fetch())
    .fetch_all(&mut *transaction)
    .await?;
    transaction.commit().await?;
    let Page { data, next_cursor } = page.page(rows, |(id, _)| id.as_u128());
    let data = data.into_iter().map(|(_, topic)| Topic { topic }).collect();
    Ok(Json(Page { data, next_cursor }))
}

/// The topic that the member `value` states, without the white space around
/// it.
pub(super) fn read(value: &Value) -> Result<String, String> {
    value.as_str().and_then(stated).ok_or_else(|| {
        format!("must be a string of 1 to {MAX_CHARACTERS} characters that XML can hold, or null")
    })
}

/// `text` without the white space around it, when a topic may be so: the
/// manifest of an export states the topic, so XML holds each character.
fn stated(text: &str) -> Option<String> {
    let topic = text.trim();
    let bounded = (1..=MAX_CHARACTERS).contains(&topic.chars().count());
    (bounded && topic.chars().all(is_char)).then(|| topic.to_owned())
}

/// The topic that `metadata`, that of an item's resource, states: the first
/// entry of its first classification by discipline, when a topic may be so.
pub(super) fn of_resource(metadata: &ResourceMetadata) -> Option<String> {
    stated(&metadata.discipline()?)
}

/// What `topic` is compared by: topics that differ in case, in white space
/// around them, or in how their accents are encoded alone are one.
pub(super) fn key(topic: &str) -> String {
    nfc(&topic.trim().to_lowercase())
}

/// Gives the item `item`, whose row the transaction holds locked, the topic
/// `topic` as it was first written, or takes from it the one it has.
pub(super) async fn give(
    transaction: &mut Transaction,
    tenant: TenantId,
    item: Uuid,
    topic: Option<&str>,
) -> Result<(), sqlx::Error> {
    locks::lock(transaction, &[LockKey::Topics(tenant)], LockMode::Exclusive).await?;
    if let Some(topic) = topic {
        sqlx::query(
            "INSERT INTO topics (tenant_id, topic_id, topic, key) VALUES ($1, $2, $3, $4)
             ON CONFLICT (tenant_id, key) DO NOTHING",
        )
        .bind(tenant.uuid())
        .bind(Uuid::now_v7())
        .bind(topic)
        .bind(key(topic))
        .execute(&mut **transaction)
        .await?;
    }
    let earlier: Option<Uuid> = sqlx::query_scalar(
        "UPDATE content_objects AS held SET topic_id = (SELECT topic_id FROM topics WHERE key = $2)
         FROM content_objects AS earlier
         WHERE held.content_id = $1 AND earlier.content_id = $1 RETURNING earlier.topic_id",
    )
    .bind(item)
    .bind(topic.map(key))
    .fetch_one(&mut **transaction)
    .await?;
    delete_unused(transaction, earlier).await
}

/// Gives each item of `batches` the topic beside it, but for the items that
/// have one, by as many statements as there are batches.
pub(super) async fn give_missing(
    transaction: &mut Transaction,
    tenant: TenantId,
    batches: &[&[(Uuid, &str)]],
) -> Result<(), sqlx::Error> {
    if batches.is_empty() {
        return Ok(());
    }
    let items: Vec<Uuid> = batches
        .iter()
        .flat_map(|batch| batch.iter().map(|(item, _)| *item))
        .collect();
    // Before the topics, as a change of one item's topic holds them.
    sqlx::query(
        "SELECT FROM content_objects WHERE content_id = ANY($1) AND topic_id IS NULL
         ORDER BY content_id FOR NO KEY UPDATE",
    )
    .bind(&items)
    .execute(&mut **transaction)
    .await?;
    locks::lock(transaction, &[LockKey::Topics(tenant)], LockMode::Exclusive).await?;
    for batch in batches {
        let (items, topics): (Vec<Uuid>, Vec<&str>) = batch.iter().copied().unzip();
        let keys: Vec<String> = topics.iter().map(|topic| key(topic)).collect();
        let new: Vec<Uuid> = batch.iter().map(|_| Uuid::now_v7()).collect();
        sqlx::query(
            "INSERT INTO topics (tenant_id, topic_id, topic, key)
             SELECT $1, stated.topic_id, stated.topic, stated.key
             FROM unnest($2::uuid[], $3::uuid[], $4::text[], $5::text[])
                  AS stated (content_id, topic_id, topic, key)
             JOIN content_objects held USING (content_id)
             WHERE held.topic_id IS NULL
             ORDER BY stated.topic_id
             ON CONFLICT (tenant_id, key) DO NOTHING",
        )
        .bind(tenant.uuid())
        .bind(&items)
        .bind(&new)
        .bind(&topics)
        .bind(&keys)
        .execute(&mut **transaction)
        .await?;
        sqlx::query(
            "UPDATE content_objects AS held SET topic_id = topics.topic_id
             FROM unnest($1::uuid[], $2::text[]) AS stated (content_id, key)
             JOIN topics ON topics.key = stated.key
             WHERE held.content_id = stated.content_id AND held.topic_id IS NULL",
        )
        .bind(&items)
        .bind(&keys)
        .execute(&mut **transaction)
        .await?;
    }
    Ok(())
}

/// Deletes `topic`, which an item had that the transaction deleted, when no
/// other item has it.
pub(super) async fn delete_with_item(
    transaction: &mut Transaction,
    tenant: TenantId,
    topic: Uuid,
) -> Result<(), sqlx::Error> {
    locks::lock(transaction, &[LockKey::Topics(tenant)], LockMode::Exclusive).await?;
    delete_unused(transaction, Some(topic)).await
}

/// Deletes `topic`, if one is given, when no item has it any more; the
/// transaction holds the tenant's topics locked.
async fn delete_unused(
    transaction: &mut Transaction,
    topic: Option<Uuid>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM topics WHERE topic_id = $1
           AND NOT EXISTS (SELECT FROM content_objects WHERE topic_id = $1)",
    )
    .bind(topic)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}
