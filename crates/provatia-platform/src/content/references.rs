//! Where a content object is used: what refers to it in the kernel, with the
//! examinations that offer each test.

use std::collections::HashMap;

use axum::Json;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use provatia_api::{Page, PageQuery};
use provatia_kernel_client::{Cursor, ListQuery, SectionId};
use serde::Serialize;
use sqlx::PgConnection;
use utoipa::ToSchema;

use super::endpoints::{content_object, missing};
use super::{ContentKind, previews};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::kernel;
use crate::api::problem::{ApiError, KernelProblems};
use crate::database::organization_transaction;
use crate::state::ApiState;

/// A content object whose latest version holds another.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ReferringContent {
    /// Its identifier in the kernel, with the prefix of its kind.
    id: String,
    /// Its kind.
    kind: ContentKind,
    /// The title of its latest version.
    title: String,
    /// The number of its latest version.
    #[schema(minimum = 1)]
    version: u32,
    /// The number of each version it holds of the content object asked for,
    /// in order.
    #[schema(min_items = 1, minimum = 1)]
    referenced_versions: Vec<u32>,
    /// Of a test, each question set through which it holds it: a later
    /// version of the content object reaches the test through a later version
    /// of the set.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
    through: Vec<HoldingSet>,
    /// How many examinations offer a version of it; absent for content of
    /// another kind than a test.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 0)]
    examinations: Option<i64>,
}

/// A question set through which a test holds a content object.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct HoldingSet {
    /// The set, a section document.
    #[schema(value_type = crate::id::SectionId)]
    id: SectionId,
    /// The title of its latest version.
    title: String,
    /// The number of each version that version holds, in order.
    #[schema(min_items = 1, minimum = 1)]
    referenced_versions: Vec<u32>,
}

#[utoipa::path(
    get,
    path = "/content/{content}/references",
    operation_id = "list_content_references",
    tag = "content",
    summary = "List where a content object is used",
    description = "The content objects whose latest versions hold a version of the content object, oldest first, a \
                   page at a time: the tests, each with the number of examinations that offer a version of it, the \
                   sections kept as documents of their own, and, for a stimulus, the items that present it.",
    params(
        ("content" = String, Path, description = "The content object's identifier in the kernel, with the prefix of its kind"),
        PageQuery,
    ),
    responses(
        (status = 200, description = "A page of the content objects that hold it", body = Page<ReferringContent>),
        (status = 422, description = "The limit or the cursor is invalid: `invalid_request`"),
        KernelProblems,
    ),
    security(("staff_session" = ["content:read"]), ("platform_credential" = ["content:read"])),
)]
pub(crate) async fn list(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    content: Result<Path<String>, PathRejection>,
    page: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<ReferringContent>>, ApiError> {
    let (_, content) = content_object(content?.0)?;
    let page = page?.0.validate()?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::ContentRead).await?;
    let cursor = page.cursor().map(Cursor::from);
    let page = client
        .list_references(
            &content,
            &ListQuery {
                limit: Some(page.limit()),
                cursor: cursor.as_ref(),
            },
        )
        .await
        .map_err(|error| missing(&error, &content))?;
    let referring: Vec<_> = page
        .data
        .into_iter()
        .filter(|referring| !previews::is_name(&referring.qti_identifier))
        .map(|referring| (ContentKind::of_kernel(referring.kind), referring))
        .collect();
    let tests: Vec<&str> = referring
        .iter()
        .filter(|(kind, _)| *kind == ContentKind::Test)
        .map(|(_, referring)| referring.id.as_str())
        .collect();
    let offering = if tests.is_empty() {
        HashMap::new()
    } else {
        let mut transaction = organization_transaction(state.pool(), organization).await?;
        let offering = count_offering(&mut transaction, &tests).await?;
        transaction.commit().await?;
        offering
    };
    let data = referring
        .into_iter()
        .map(|(kind, referring)| ReferringContent {
            examinations: (kind == ContentKind::Test)
                .then(|| offering.get(referring.id.as_str()).copied().unwrap_or(0)),
            id: referring.id.to_string(),
            kind,
            title: referring.title,
            version: referring.version,
            referenced_versions: referring.referenced_versions,
            through: referring
                .through
                .into_iter()
                .flatten()
                .map(|set| HoldingSet {
                    id: set.id,
                    title: set.title,
                    referenced_versions: set.referenced_versions,
                })
                .collect(),
        })
        .collect();
    Ok(Json(Page {
        data,
        next_cursor: page.next_cursor.map(|cursor| cursor.as_str().to_owned()),
    }))
}

/// How many examinations of the organisation `transaction` acts for offer
/// each of `tests` that at least one offers.
///
/// # Errors
///
/// Returns the database's error.
pub(super) async fn count_offering(
    transaction: &mut PgConnection,
    tests: &[&str],
) -> Result<HashMap<String, i64>, sqlx::Error> {
    let counts: Vec<(String, i64)> = sqlx::query_as(
        "SELECT test_id, count(*) FROM examinations WHERE test_id = ANY($1) GROUP BY test_id",
    )
    .bind(tests)
    .fetch_all(transaction)
    .await?;
    Ok(counts.into_iter().collect())
}
