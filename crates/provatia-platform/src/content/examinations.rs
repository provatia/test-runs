//! The examinations that hold a question or a passage, whatever version of
//! their test they offer: the kernel finds their deliveries, each with the
//! version of the question that scores it, or of the passage that whoever
//! starts next is presented; and those that offer a test.

use std::collections::HashMap;

use axum::Json;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use provatia_api::{Page, PageQuery, PageRequest};
use provatia_kernel_client::{ContentId, Cursor, ListQuery};
use serde::Serialize;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::ContentKind;
use super::endpoints::{content_object, missing};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::kernel;
use crate::api::problem::{ApiError, KernelProblems};
use crate::database::organization_transaction;
use crate::examinations::ExaminationState;
use crate::id::ExaminationId;
use crate::state::ApiState;

/// An examination whose test holds a question or a passage, or that offers a
/// test.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ExaminationOfContent {
    /// Its identifier.
    id: ExaminationId,
    /// Its title.
    title: String,
    /// Its state, `published` or `closed`.
    state: ExaminationState,
    /// From when an access code is accepted.
    #[serde(with = "time::serde::rfc3339")]
    opens_at: OffsetDateTime,
    /// The number of each version, in order: of a question those that score
    /// it, the one its last rescoring with the question put in place, or else
    /// those its test holds; of a passage those that whoever starts next is
    /// presented; of a test the one it was published with, or that of its last
    /// rescoring with the test.
    #[schema(min_items = 1, minimum = 1)]
    versions: Vec<u32>,
    /// Whether the question is annulled there, so that everyone given it has
    /// its points.
    annulled: bool,
    /// How many of its entries have started an attempt.
    #[schema(minimum = 0)]
    started: i64,
    /// How many of its entries have a released result.
    #[schema(minimum = 0)]
    released: i64,
}

/// What the assessment platform holds of an examination that is published or
/// closed.
#[derive(sqlx::FromRow)]
struct Held {
    delivery_id: String,
    examination_id: ExaminationId,
    title: String,
    state: ExaminationState,
    opens_at: OffsetDateTime,
    /// The version of its test that scores it.
    #[sqlx(try_from = "i32")]
    test_version: u32,
    started: i64,
    released: i64,
}

impl Held {
    /// The examination, scored by `versions` of the content object asked for,
    /// which is `annulled` there.
    fn with(self, versions: Vec<u32>, annulled: bool) -> ExaminationOfContent {
        ExaminationOfContent {
            id: self.examination_id,
            title: self.title,
            state: self.state,
            opens_at: self.opens_at,
            versions,
            annulled,
            started: self.started,
            released: self.released,
        }
    }
}

/// The query of each [`Held`] of which `$condition` holds.
macro_rules! held_where {
    ($condition:literal) => {
        concat!(
            "SELECT x.delivery_id, x.examination_id, x.title, x.state, x.opens_at,
                    coalesce(x.scored_test_version, x.test_version) AS test_version,
                    count(e.attempt_id) AS started, count(e.released_at) AS released
             FROM examinations x LEFT JOIN entries e USING (organization_id, examination_id)
             WHERE ",
            $condition,
            " GROUP BY x.organization_id, x.examination_id"
        )
    };
}

#[utoipa::path(
    get,
    path = "/content/{content}/examinations",
    operation_id = "list_content_examinations",
    tag = "content",
    summary = "List the examinations that hold a question or a passage, or offer a test",
    description = "Each published and each closed examination whose test holds the item or the stimulus, whatever \
                   version of the test it offers, the latest published first, or that offers the test, in any \
                   version, the latest created first, a page at a time.",
    params(
        ("content" = String, Path, description = "The identifier of the item, the stimulus, or the test in the kernel"),
        PageQuery,
    ),
    responses(
        (status = 200, description = "A page of the examinations that hold or offer it", body = Page<ExaminationOfContent>),
        KernelProblems,
    ),
    security(("staff_session" = ["content:read"]), ("platform_credential" = ["content:read"])),
)]
pub(crate) async fn list(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    content: Result<Path<String>, PathRejection>,
    page: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<ExaminationOfContent>>, ApiError> {
    let (kind, content) = content_object(content?.0)?;
    let page = page?.0.validate()?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::ContentRead).await?;
    if kind == ContentKind::Test {
        let read = client.get_content(&content).await;
        read.map_err(|error| missing(&error, &content))?;
        let mut transaction = organization_transaction(state.pool(), organization).await?;
        let offering = load_offering(&mut transaction, &content, page).await?;
        transaction.commit().await?;
        return Ok(Json(offering));
    }
    if !matches!(kind, ContentKind::Item | ContentKind::Stimulus) {
        let detail = format!("{content} names no item, stimulus, or test");
        return Err(ApiError::not_found(detail));
    }
    let cursor = page.cursor().map(Cursor::from);
    let page = client
        .list_content_deliveries(
            &content,
            &ListQuery {
                limit: Some(page.limit()),
                cursor: cursor.as_ref(),
            },
        )
        .await
        .map_err(|error| missing(&error, &content))?;
    let deliveries: Vec<&str> = page
        .data
        .iter()
        .map(|listed| listed.delivery.as_str())
        .collect();
    let mut held = if deliveries.is_empty() {
        HashMap::new()
    } else {
        let mut transaction = organization_transaction(state.pool(), organization).await?;
        let held = load_by_delivery(&mut transaction, &deliveries).await?;
        transaction.commit().await?;
        held
    };
    // The deliveries of a preview, and of another client of the tenant, are
    // no examination's.
    let data = page
        .data
        .into_iter()
        .filter_map(|listed| {
            let examination = held.remove(listed.delivery.as_str())?;
            Some(examination.with(listed.versions, listed.annulled))
        })
        .collect();
    Ok(Json(Page {
        data,
        next_cursor: page.next_cursor.map(|cursor| cursor.as_str().to_owned()),
    }))
}

/// The examination of each of `deliveries` that has one, of the organisation
/// `transaction` acts for, by its delivery.
async fn load_by_delivery(
    transaction: &mut PgConnection,
    deliveries: &[&str],
) -> Result<HashMap<String, Held>, sqlx::Error> {
    let held: Vec<Held> = sqlx::query_as(held_where!("x.delivery_id = ANY($1)"))
        .bind(deliveries)
        .fetch_all(transaction)
        .await?;
    Ok(held
        .into_iter()
        .map(|examination| (examination.delivery_id.clone(), examination))
        .collect())
}

/// The published and closed examinations that offer `test`, of the
/// organisation `transaction` acts for, on `page`, the latest created first.
async fn load_offering(
    transaction: &mut PgConnection,
    test: &ContentId,
    page: PageRequest,
) -> Result<Page<ExaminationOfContent>, sqlx::Error> {
    let held: Vec<Held> = sqlx::query_as(concat!(
        held_where!(
            "x.test_id = $1 AND x.state <> 'draft' AND ($2::uuid IS NULL OR x.examination_id < $2)"
        ),
        " ORDER BY x.examination_id DESC LIMIT $3"
    ))
    .bind(test.to_string())
    .bind(page.after())
    .bind(page.rows_to_fetch())
    .fetch_all(transaction)
    .await?;
    let offering = held
        .into_iter()
        .map(|examination| {
            let version = examination.test_version;
            examination.with(vec![version], false)
        })
        .collect();
    Ok(page.page(offering, |examination: &ExaminationOfContent| {
        examination.id.uuid().as_u128()
    }))
}
