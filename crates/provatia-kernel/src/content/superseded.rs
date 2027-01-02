//! What a version of a test pins in an earlier version than there is.

use axum::Json;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query};
use provatia_api::{Page, PageQuery};
use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

use super::versions::{self, VersionPath};
use crate::api::problem::{ApiCredentialProblems, ApiError};
use crate::database::tenant_transaction;
use crate::id::{ContentId, ContentKind};
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;

/// An item, a section, or a stimulus that a version of a test pins in an
/// earlier version than its latest.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct SupersededContent {
    /// Its identifier.
    id: ContentId,
    /// The kind of content.
    kind: ContentKind,
    /// The title of the version pinned.
    title: String,
    /// The number of the version pinned, the earliest of several.
    #[schema(minimum = 1)]
    version: i32,
    /// The number of its latest version; for a stimulus, the latest stored at
    /// the path of the one pinned.
    #[schema(minimum = 2)]
    latest_version: i32,
    /// The number of the latest version before the one pinned of which the
    /// latest has the document and the files again. Absent where there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1)]
    restored_version: Option<i32>,
}

#[utoipa::path(
    get,
    path = "/content/{content}/versions/{version}/superseded-content",
    operation_id = "list_superseded_content",
    tag = "content",
    summary = "List what a version of a test holds in an earlier version than there is",
    description = "The items, sections, and stimuli that the version of the test pins and that have a later version, \
                   oldest first, a page at a time: what a next version of the test could hold instead. An item \
                   finds its stimuli by their paths, so only a version stored at the path of the one pinned counts \
                   as later for a stimulus. One whose latest version is the same document in the same root is left out.",
    params(
        ("content" = ContentId, Path, description = "The test; other content pins nothing"),
        ("version" = u32, Path, minimum = 1, description = "The version's number, counted from 1"),
        PageQuery,
    ),
    responses(
        (status = 200, description = "A page of what has a later version", body = Page<SupersededContent>),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["content:read"])),
)]
pub(crate) async fn list(
    credential: Credential,
    path: Result<Path<VersionPath>, PathRejection>,
    page: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<SupersededContent>>, ApiError> {
    credential.require(Scope::ContentRead)?;
    let path = path?.0;
    let page = page?.0.validate()?;
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    let (test, stored) = versions::load(&mut transaction, path).await?;
    let superseded: Vec<(Uuid, ContentKind, String, i32, i32)> = sqlx::query_as(
        "SELECT DISTINCT ON (held.content_id)
                held.content_id, o.kind, held.title, held.version, latest.version
         FROM (
             SELECT item_id AS content_id, item_version AS version FROM test_version_items
             WHERE test_id = $1 AND test_version = $2
             UNION
             SELECT content_id, content_version FROM test_version_documents
             WHERE test_id = $1 AND test_version = $2
         ) pinned
         JOIN content_versions held USING (content_id, version)
         JOIN content_objects o USING (tenant_id, content_id)
         CROSS JOIN LATERAL (
             SELECT v.version, v.root_id, v.document FROM content_versions v
             WHERE v.tenant_id = held.tenant_id AND v.content_id = held.content_id
               AND (o.kind <> 'stimulus' OR (v.root_id, v.path) = (held.root_id, held.path))
             ORDER BY v.version DESC LIMIT 1
         ) latest
         WHERE ($3::uuid IS NULL OR held.content_id > $3) AND latest.version > held.version
           AND (latest.root_id, latest.document) <> (held.root_id, held.document)
         ORDER BY held.content_id, held.version LIMIT $4",
    )
    .bind(test.uuid)
    .bind(stored.version)
    .bind(page.after())
    .bind(page.rows_to_fetch())
    .fetch_all(&mut *transaction)
    .await?;
    let latest: Vec<(Uuid, i32)> = superseded.iter().map(|row| (row.0, row.4)).collect();
    let alike = versions::list_alike(&mut transaction, &latest).await?;
    transaction.commit().await?;
    let superseded = superseded
        .into_iter()
        .map(
            |(uuid, kind, title, version, latest_version)| SupersededContent {
                id: ContentId { kind, uuid },
                kind,
                title,
                version,
                latest_version,
                restored_version: alike
                    .get(&(uuid, latest_version))
                    .and_then(|alike| versions::restored(alike, version)),
            },
        )
        .collect();
    Ok(Json(page.page(superseded, |row| row.id.uuid.as_u128())))
}
