//! What refers to a content object: the tests, sections, and items whose
//! latest versions hold a version of it.
//!
//! A test refers to what its version pins. A reference of an item or a
//! section document names a path of its root, which holds another version once
//! one is stored there, so what is kept of it is the path.

use axum::Json;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query};
use provatia_api::{Page, PageQuery};
use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

use super::versions::{self, NumberedVersion};
use super::{ContentKind, no_content_object};
use crate::api::authentication::Credential;
use crate::api::problem::{ApiCredentialProblems, ApiError, Problem};
use crate::database::{Transaction, tenant_transaction};
use crate::id::{RootId, TenantId};
use crate::tenancy::scope::Scope;

/// A content object whose latest version refers to another.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ReferringContent {
    /// The identifier, with the prefix of its kind.
    id: String,
    /// The kind of content.
    kind: ContentKind,
    /// The `identifier` of its documents.
    qti_identifier: String,
    /// The title of its latest version.
    title: String,
    /// The number of its latest version.
    #[schema(minimum = 1)]
    version: i32,
    /// The number of each version it refers to of the content object asked
    /// for, in order: more than one when its references name paths that
    /// hold different versions.
    #[schema(min_items = 1, minimum = 1)]
    referenced_versions: Vec<i32>,
}

#[utoipa::path(
    get,
    path = "/content/{content}/references",
    operation_id = "list_content_references",
    tag = "content",
    summary = "List what refers to a content object",
    description = "The content objects whose latest versions refer to a version of the content object, oldest first, a \
                   page at a time: the tests that pin it, also through a section document or an item, the sections \
                   that hold a reference to an item or a section, and the items that present a stimulus.",
    params(("content" = String, Path, description = "The identifier of an item, a test, a section, or a stimulus"), PageQuery),
    responses(
        (status = 200, description = "A page of the content objects that refer to it", body = Page<ReferringContent>),
        (status = 400, description = "The path or query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such content object, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The limit or cursor is invalid: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["content:read"])),
)]
pub(crate) async fn list(
    credential: Credential,
    content: Result<Path<String>, PathRejection>,
    page: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<ReferringContent>>, ApiError> {
    credential.require(Scope::ContentRead)?;
    let written = content?.0;
    let (kind, id) = ContentKind::of_identifier(&written)?;
    let page = page?.0.validate()?;
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    versions::load_qti_identifier(&mut transaction, kind, id)
        .await?
        .ok_or_else(|| no_content_object(&written))?;
    let rows: Vec<Referrer> = sqlx::query_as(
        "SELECT o.content_id AS id, o.kind, o.qti_identifier, o.title, latest.version,
                array_agg(DISTINCT referring.referenced ORDER BY referring.referenced) AS referenced_versions
         FROM (
             SELECT test_id AS content_id, test_version AS version, item_version AS referenced
             FROM test_version_items WHERE item_id = $1
             UNION ALL
             SELECT test_id, test_version, content_version
             FROM test_version_documents WHERE content_id = $1
             UNION ALL
             SELECT r.content_id, NULL, coalesce(p.placed_version, (
                 SELECT max(v.version) FROM content_versions v
                 WHERE v.tenant_id = p.tenant_id AND v.content_id = p.content_id
                   AND v.root_id = p.root_id AND v.path = p.path))
             FROM root_paths p JOIN content_references r USING (tenant_id, root_id, path)
             WHERE p.content_id = $1
         ) referring
         JOIN content_objects o ON o.content_id = referring.content_id
         CROSS JOIN LATERAL (
             SELECT v.version FROM content_versions v
             WHERE v.tenant_id = o.tenant_id AND v.content_id = o.content_id
             ORDER BY v.version DESC LIMIT 1
         ) latest
         WHERE ($2::uuid IS NULL OR o.content_id > $2)
           AND (referring.version IS NULL OR referring.version = latest.version)
         GROUP BY o.content_id, o.kind, o.qti_identifier, o.title, latest.version
         ORDER BY o.content_id LIMIT $3",
    )
    .bind(id)
    .bind(page.after())
    .bind(page.rows_to_fetch())
    .fetch_all(&mut *transaction)
    .await?;
    transaction.commit().await?;
    let Page { data, next_cursor } = page.page(rows, |row| row.id.as_u128());
    let data = data.into_iter().map(ReferringContent::from).collect();
    Ok(Json(Page { data, next_cursor }))
}

/// Gives the content object of each of `versions`, its latest one, stored in
/// `root`, the references of that version in the place of its earlier ones.
pub(super) async fn replace(
    transaction: &mut Transaction,
    tenant: TenantId,
    root: RootId,
    versions: &[NumberedVersion<'_>],
) -> Result<(), sqlx::Error> {
    let changed: Vec<Uuid> = versions
        .iter()
        .filter(|version| version.version > 1)
        .map(|version| version.id)
        .collect();
    if !changed.is_empty() {
        sqlx::query("DELETE FROM content_references WHERE content_id = ANY($1)")
            .bind(&changed)
            .execute(&mut **transaction)
            .await?;
    }
    let (ids, paths): (Vec<Uuid>, Vec<&str>) = versions
        .iter()
        .flat_map(|version| {
            let references = version.new.references.iter();
            references.map(|path| (version.id, path.as_str()))
        })
        .unzip();
    if ids.is_empty() {
        return Ok(());
    }
    sqlx::query(
        "INSERT INTO content_references (tenant_id, root_id, content_id, path)
         SELECT $1, $2, reference.* FROM unnest($3::uuid[], $4::text[]) AS reference",
    )
    .bind(tenant.uuid())
    .bind(root.uuid())
    .bind(&ids)
    .bind(&paths)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

/// Deletes the references of the content object `id`.
pub(super) async fn delete_by_object(
    transaction: &mut Transaction,
    id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM content_references WHERE content_id = $1")
        .bind(id)
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

/// A row [`list`] reads.
#[derive(sqlx::FromRow)]
struct Referrer {
    id: Uuid,
    kind: ContentKind,
    qti_identifier: String,
    title: String,
    version: i32,
    referenced_versions: Vec<i32>,
}

impl From<Referrer> for ReferringContent {
    fn from(row: Referrer) -> Self {
        Self {
            id: row.kind.identifier(row.id),
            kind: row.kind,
            qti_identifier: row.qti_identifier,
            title: row.title,
            version: row.version,
            referenced_versions: row.referenced_versions,
        }
    }
}
