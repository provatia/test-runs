//! The examinations that hold a question, whatever version of their test they
//! offer: the kernel finds their deliveries, each with the version of the
//! question that scores it.

use std::collections::HashMap;

use axum::Json;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use provatia_api::{Page, PageQuery};
use provatia_kernel_client::{Cursor, ItemId, ListQuery};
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

/// An examination whose test holds a question.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ExaminationOfQuestion {
    /// Its identifier.
    id: ExaminationId,
    /// Its title.
    title: String,
    /// Its state, `published` or `closed`.
    state: ExaminationState,
    /// From when an access code is accepted.
    #[serde(with = "time::serde::rfc3339")]
    opens_at: OffsetDateTime,
    /// The number of each version of the question that scores it, in order:
    /// the one its last rescoring with the question put in place, or else
    /// those its test holds.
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

/// What the assessment platform holds of an examination that holds a question.
#[derive(sqlx::FromRow)]
struct Held {
    delivery_id: String,
    examination_id: ExaminationId,
    title: String,
    state: ExaminationState,
    opens_at: OffsetDateTime,
    started: i64,
    released: i64,
}

#[utoipa::path(
    get,
    path = "/content/{content}/examinations",
    operation_id = "list_content_examinations",
    tag = "content",
    summary = "List the examinations that hold a question",
    description = "Each published and each closed examination whose test holds the item, whatever version of the test \
                   it offers, the latest published first, a page at a time.",
    params(
        ("content" = String, Path, description = "The item's identifier in the kernel"),
        PageQuery,
    ),
    responses(
        (status = 200, description = "A page of the examinations that hold it", body = Page<ExaminationOfQuestion>),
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
) -> Result<Json<Page<ExaminationOfQuestion>>, ApiError> {
    let (kind, content) = content_object(content?.0)?;
    let page = page?.0.validate()?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::ContentRead).await?;
    if kind != ContentKind::Item {
        return Err(ApiError::not_found(format!("{content} names no item")));
    }
    let cursor = page.cursor().map(Cursor::from);
    let page = client
        .list_item_deliveries(
            &ItemId::from(content.to_string()),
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
            Some(ExaminationOfQuestion {
                id: examination.examination_id,
                title: examination.title,
                state: examination.state,
                opens_at: examination.opens_at,
                versions: listed.versions,
                annulled: listed.annulled,
                started: examination.started,
                released: examination.released,
            })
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
    let held: Vec<Held> = sqlx::query_as(
        "SELECT x.delivery_id, x.examination_id, x.title, x.state, x.opens_at,
                count(e.attempt_id) AS started, count(e.released_at) AS released
         FROM examinations x LEFT JOIN entries e USING (organization_id, examination_id)
         WHERE x.delivery_id = ANY($1)
         GROUP BY x.organization_id, x.examination_id",
    )
    .bind(deliveries)
    .fetch_all(transaction)
    .await?;
    Ok(held
        .into_iter()
        .map(|examination| (examination.delivery_id.clone(), examination))
        .collect())
}
