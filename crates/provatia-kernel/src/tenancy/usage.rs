//! The use of a tenant, by which an operator bills it: how many attempts
//! started in a month, and how many bytes it stores.

use std::str::FromStr;

use provatia_api::EVENT_LIFETIME;
use serde::Serialize;
use thiserror::Error;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::tenants::{self, TenantError, TenantState};
use super::{Directory, TenantLookupError};
use crate::database::tenant_snapshot;
use crate::id::TenantId;

/// What a tenant used in a month, and stores now.
#[derive(Debug, Serialize)]
pub struct TenantUsage {
    /// The month, in UTC.
    month: String,
    /// The attempts that started in the month, previews left out. One whose
    /// candidate was erased or whose delivery was deleted since still
    /// counts.
    attempts_started: i64,
    /// The bytes the tenant's content and candidate files take now, whatever
    /// the month. Assets of the same bytes count once.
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
    let now: OffsetDateTime = sqlx::query_scalar("SELECT now()")
        .fetch_one(&mut *transaction)
        .await?;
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
