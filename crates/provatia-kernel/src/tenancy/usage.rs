//! The use of a tenant, by which an operator bills it: how many attempts
//! started in a month, and how many bytes it stores.

use std::str::FromStr;

use axum::Json;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use provatia_api::EVENT_LIFETIME;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use utoipa::ToSchema;

use super::tenants::{self, TenantError, TenantState};
use super::{Directory, TenantLookupError};
use crate::api::authentication::Operator;
use crate::api::problem::{ApiError, Invalid, OperatorCredentialProblems, Problem};
use crate::database::{read_time, tenant_snapshot};
use crate::id::TenantId;
use crate::instance::Instance;

/// What a tenant used in a month, and stores now.
#[derive(Debug, Serialize, ToSchema)]
pub struct TenantUsage {
    /// The month, in UTC.
    #[schema(example = "2026-11")]
    month: String,
    /// The attempts that started in the month, previews left out. One whose
    /// candidate was erased or whose delivery was deleted since still
    /// counts.
    #[schema(minimum = 0)]
    attempts_started: i64,
    /// The bytes the tenant's content and candidate files take now, whatever
    /// the month. Assets of the same bytes count once.
    #[schema(minimum = 0)]
    stored_bytes: i64,
}

/// A calendar month in UTC, written as `2026-11`.
#[derive(Debug, Clone)]
pub struct Month {
    text: String,
    /// Its first instant.
    start: OffsetDateTime,
}

impl FromStr for Month {
    type Err = MonthError;

    fn from_str(text: &str) -> Result<Self, MonthError> {
        match OffsetDateTime::parse(&format!("{text}-01T00:00:00Z"), &Rfc3339) {
            Ok(start) => Ok(Self {
                text: text.to_owned(),
                start,
            }),
            Err(_) => Err(MonthError),
        }
    }
}

/// The use of `tenant` in `month`. The attempts are counted by their events,
/// which outlive them, so a month can be read while the events of its first
/// day are kept.
///
/// # Errors
///
/// Fails when the directory has no such tenant, the tenant is being deleted,
/// the month has not begun or its events may be gone, or a database fails.
pub async fn get(
    directory: &Directory,
    tenant: TenantId,
    month: Month,
) -> Result<TenantUsage, TenantUsageError> {
    if tenants::get(directory, tenant).await?.state() == TenantState::Deleting {
        return Err(TenantError::Deleting(tenant).into());
    }
    let database = directory
        .database(tenant)
        .await?
        .ok_or(TenantError::UnknownTenant(tenant))?;
    let mut transaction = tenant_snapshot(&database, tenant).await?;
    let now = read_time(&mut transaction).await?;
    if month.start > now {
        return Err(TenantUsageError::Month("has not begun"));
    }
    if now - month.start >= EVENT_LIFETIME {
        return Err(TenantUsageError::Month(
            "began more than 89 days ago, so its events may be gone",
        ));
    }
    // Every table has an index that leads with the tenant. Where the statistics
    // know few tenants, PostgreSQL would read the rows of all to find those of
    // this one.
    sqlx::query("SET LOCAL enable_seqscan = off")
        .execute(&mut *transaction)
        .await?;
    let (attempts_started, stored_bytes) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM events
                 WHERE type = 'attempt.started' AND NOT preview
                   AND occurred_at >= $1 AND occurred_at < date_add($1, interval '1 month', 'UTC')),
                (SELECT coalesce(sum(bytes), 0)::bigint FROM (
                     SELECT sum(size) FROM (SELECT DISTINCT digest, object_id, size FROM assets) object
                     UNION ALL SELECT sum(octet_length(document)) FROM content_versions
                     UNION ALL SELECT sum(octet_length(bytes)) FROM parts
                     UNION ALL SELECT sum(octet_length(manifest)) FROM package_imports
                     UNION ALL SELECT sum(size) FROM candidate_files) stored (bytes))",
    )
    .bind(month.start)
    .fetch_one(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(TenantUsage {
        month: month.text,
        attempts_started,
        stored_bytes,
    })
}

/// The month whose use is read, as a query parameter.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct TenantUsageQuery {
    /// The month in UTC, as `2026-11`: one that has begun, and whose first
    /// day lies at most 89 days back.
    #[param(value_type = String, example = "2026-11")]
    month: Option<String>,
}

#[utoipa::path(
    get,
    path = "/tenants/{tenant}/usage",
    operation_id = "get_tenant_usage",
    tag = "operator",
    summary = "Read the use of a tenant",
    description = "How many attempts of the tenant started in a month, and how many bytes the tenant stores now, by \
                   which an operator bills it. It names no candidate, content, or delivery.",
    params(
        ("tenant" = TenantId, Path, description = "The tenant"),
        TenantUsageQuery,
    ),
    responses(
        (status = 200, description = "The use of the tenant", body = TenantUsage),
        (status = 400, description = "The path or query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such tenant, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The tenant is being deleted: `tenant_deleting`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The month is missing or not one that can be read: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        OperatorCredentialProblems,
    ),
    security(("operator_credential" = [])),
)]
pub(crate) async fn get_tenant_usage(
    _: Operator,
    State(instance): State<Instance>,
    tenant: Result<Path<String>, PathRejection>,
    query: Result<Query<TenantUsageQuery>, QueryRejection>,
) -> Result<Json<TenantUsage>, ApiError> {
    let id: TenantId = provatia_api::from_path(&tenant?.0)?;
    let month = query?
        .0
        .month
        .ok_or_else(|| "is required".to_owned())
        .and_then(|month| month.parse().map_err(|error: MonthError| error.to_string()))
        .map_err(|detail| ApiError::invalid_request(vec![Invalid::field("month", detail)]))?;
    get(instance.directory(), id, month)
        .await
        .map(Json)
        .map_err(problem)
}

/// Text that is not a month.
#[derive(Debug, Error)]
#[error("must be a year and a month, as 2026-11")]
pub struct MonthError;

/// The use of a tenant that cannot be read.
#[derive(Debug, Error)]
pub enum TenantUsageError {
    /// The tenant is unknown, or is being deleted, so that what is left of it
    /// is not its use.
    #[error("the tenant's use cannot be read")]
    Tenant(#[from] TenantError),
    /// The month has not begun, or its events may be gone.
    #[error("the month {0}")]
    Month(&'static str),
    /// The tenant's database cannot be found.
    #[error("the tenant's database cannot be found")]
    Lookup(#[from] TenantLookupError),
    /// The database failed.
    #[error("the database failed")]
    Database(#[from] sqlx::Error),
}

impl TenantUsageError {
    /// Whether the command was refused, and so what it was given or found
    /// must change before it can succeed.
    #[must_use]
    pub fn is_refusal(&self) -> bool {
        match self {
            Self::Tenant(error) => error.is_refusal(),
            Self::Month(_) => true,
            Self::Lookup(_) | Self::Database(_) => false,
        }
    }
}

/// The problem a failure of the endpoint is answered with.
fn problem(error: TenantUsageError) -> ApiError {
    match error {
        TenantUsageError::Tenant(error) => tenants::problem(error),
        TenantUsageError::Month(detail) => {
            ApiError::invalid_request(vec![Invalid::field("month", detail)])
        }
        TenantUsageError::Lookup(error) => error.into(),
        TenantUsageError::Database(error) => error.into(),
    }
}
