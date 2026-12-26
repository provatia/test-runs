//! Listing the results of a delivery, as a scoring or reporting tool reads
//! them, filtered by candidate, attempt, and status, previews left out
//! unless asked for.

use axum::Json;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query};
use futures_util::TryStreamExt;
use provatia_api::{InvalidField, Page, PageQuery, member, parameter};
use provatia_service::log;
use serde::Deserialize;
use serde_json::value::{RawValue, to_raw_value};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::api::pagination;
use crate::api::problem::{ApiCredentialProblems, ApiError, Problem};
use crate::attempts::result::{AttemptResult, ResultRow, ResultStatus, select_results};
use crate::database::tenant_transaction;
use crate::deliveries;
use crate::id::{AttemptId, DeliveryId};
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;

/// The most attempts one list names: as many as a page holds results.
const MAX_ATTEMPTS: usize = 100;

/// The bytes of results a page holds, after which it ends though more of the
/// `limit` follow, or one result of more: 8 MiB, twice what the responses
/// of one attempt may take. Chosen, not measured.
const MAX_PAGE_BYTES: usize = 8 * 1024 * 1024;

/// The results a list is limited to, as the query gives them.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct ResultFilter {
    /// Only the results of this candidate's attempts.
    #[param(nullable = false, min_length = 1, max_length = 255)]
    candidate: Option<String>,
    /// Only the results of these attempts, at most 100 identifiers separated
    /// by commas; one that names no completed attempt of the delivery has
    /// none.
    #[param(nullable = false)]
    attempts: Option<String>,
    /// Only results with this status.
    #[param(value_type = Option<ResultStatus>, nullable = false)]
    status: Option<String>,
    /// Whether each result holds its `items` and `unopened_items`, as it does
    /// unless this is `false`: a client that needs none of them reads far less
    /// without.
    #[param(value_type = Option<bool>, nullable = false)]
    items: Option<String>,
}

impl ResultFilter {
    /// The filter, or each invalid parameter.
    fn check(self) -> Result<CheckedFilter, Vec<InvalidField>> {
        let items = self
            .items
            .map_or(Ok(true), |items| parameter::boolean("items", &items));
        let candidate = self.candidate.map(|candidate| {
            member::short_string(&Value::from(candidate))
                .map_err(|detail| InvalidField::new("candidate", detail))
        });
        let attempts = self.attempts.map(|attempts| {
            attempt_identifiers(&attempts).map_err(|detail| InvalidField::new("attempts", detail))
        });
        let status = self.status.map(|status| {
            member::enumerated::<ResultStatus>(&Value::from(status))
                .map_err(|detail| InvalidField::new("status", detail))
        });
        match (
            candidate.transpose(),
            attempts.transpose(),
            status.transpose(),
            items,
        ) {
            (Ok(candidate), Ok(attempts), Ok(status), Ok(items)) => Ok(CheckedFilter {
                candidate,
                attempts,
                status,
                items,
            }),
            (candidate, attempts, status, items) => {
                Err([candidate.err(), attempts.err(), status.err(), items.err()]
                    .into_iter()
                    .flatten()
                    .collect())
            }
        }
    }
}

#[utoipa::path(
    get,
    path = "/deliveries/{delivery}/results",
    operation_id = "list_results",
    tag = "results",
    summary = "List the results of a delivery",
    description = "The results of the delivery's completed attempts, oldest first, a page at a time, each as of its \
                   current revision, limited to those the filters given match. A page ends before its `limit` once \
                   its results take 8 MiB, with a `next_cursor` as any page that others follow. The results of preview attempts are \
                   left out.",
    params(("delivery" = DeliveryId, Path, description = "The delivery"), PageQuery, ResultFilter),
    responses(
        (status = 200, description = "A page of the delivery's results", body = Page<AttemptResult>),
        (status = 400, description = "The path or query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such delivery, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The limit, cursor, candidate, attempts, status, or items is invalid: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["results:read"])),
)]
pub(crate) async fn list(
    credential: Credential,
    delivery: Result<Path<String>, PathRejection>,
    page: Result<Query<PageQuery>, QueryRejection>,
    filter: Result<Query<ResultFilter>, QueryRejection>,
) -> Result<Json<Page<Box<RawValue>>>, ApiError> {
    credential.require(Scope::ResultsRead)?;
    let delivery: DeliveryId = provatia_api::from_path(&delivery?.0)?;
    let (page, filter) = page?.0.validate_with(filter?.0.check())?;
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    deliveries::load(&mut transaction, delivery)
        .await?
        .ok_or_else(|| deliveries::not_found(delivery))?;
    let query = pagination::planned_for_filters(sqlx::query_as(select_results!(
        "CASE WHEN $7 THEN v.items END",
        "WHERE r.delivery_id = $1 AND v.revision = r.revision
           AND ($2::uuid IS NULL OR r.result_id > $2)
           AND ($4::text IS NULL OR r.candidate = $4)
           AND ($5::text IS NULL OR r.status = $5)
           AND NOT r.preview
           AND ($6::uuid[] IS NULL OR r.attempt_id = ANY ($6))
         ORDER BY r.result_id LIMIT $3"
    )))
    .bind(delivery.uuid())
    .bind(page.after())
    .bind(page.rows_to_fetch())
    .bind(filter.candidate)
    .bind(filter.status)
    .bind(filter.attempts)
    .bind(filter.items);
    let mut rows = query.fetch(&mut *transaction);
    // Each result is written as it is read, so that the page holds no more
    // than it answers with, and the first beyond it ends it.
    let mut page = page;
    let mut results: Vec<(Uuid, Box<RawValue>)> = Vec::new();
    let mut bytes = 0;
    while let Some(row) = rows.try_next().await? {
        let row: ResultRow = row;
        let result = row.result()?;
        let written = to_raw_value(&result).map_err(|error| {
            ApiError::internal(
                "a result is not written",
                [("error", json!(log::chain(&error)))],
            )
        })?;
        bytes += written.get().len();
        results.push((result.id.uuid(), written));
        if bytes > MAX_PAGE_BYTES && results.len() > 1 {
            page = page.at_most(results.len() - 1);
            break;
        }
    }
    drop(rows);
    transaction.commit().await?;
    let Page { data, next_cursor } = page.page(results, |(id, _)| id.as_u128());
    Ok(Json(Page {
        data: data.into_iter().map(|(_, result)| result).collect(),
        next_cursor,
    }))
}

/// The attempts that `written` names, separated by commas.
fn attempt_identifiers(written: &str) -> Result<Vec<Uuid>, String> {
    let names: Vec<&str> = written.split(',').take(MAX_ATTEMPTS + 1).collect();
    if names.len() > MAX_ATTEMPTS {
        return Err(format!("names more than {MAX_ATTEMPTS} attempts"));
    }
    names
        .into_iter()
        .map(|name| {
            name.parse::<AttemptId>()
                .map(AttemptId::uuid)
                .map_err(|error| error.to_string())
        })
        .collect()
}

/// The filters of a list, checked.
#[derive(Debug)]
struct CheckedFilter {
    candidate: Option<String>,
    attempts: Option<Vec<Uuid>>,
    status: Option<ResultStatus>,
    items: bool,
}
