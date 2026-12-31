//! Outages (`specs/platform/outages`): of the assessment platform, the times
//! in which no instance of it served, as [`provatia_service::outages`] tells of
//! them, after which the hours of examinations move; and of the kernel, as its
//! event log tells of them, which staff read with an examination. The module
//! owns the tables `serving` and `kernel_outages`.

use provatia_service::outages;
use provatia_service::{Background, log};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use utoipa::ToSchema;

use crate::database::{act_for, directory_transaction};
use crate::examinations;
use crate::id::OrganizationId;
use crate::organizations;

/// A time in which the kernel did not serve.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub(crate) struct KernelOutage {
    /// When it began.
    #[serde(with = "time::serde::rfc3339")]
    pub(crate) began_at: OffsetDateTime,
    /// When it ended.
    #[serde(with = "time::serde::rfc3339")]
    pub(crate) ended_at: OffsetDateTime,
}

/// Notes on the database of `pool` that this instance serves it, and goes on
/// for as long as the task returned is kept, so that whatever starts after the
/// first note finds the hours moved.
///
/// # Errors
///
/// Returns the database's error of the first note.
pub(crate) async fn keep_noting(pool: PgPool) -> Result<Background, sqlx::Error> {
    outages::keep_noting(move |starts| {
        let pool = pool.clone();
        async move { note(&pool, starts).await }
    })
    .await
}

/// Notes on the database of `pool` that an instance serves it, or `starts` to,
/// and moves the hours of every organisation's examinations after the outage
/// that this ends, if one does.
async fn note(pool: &PgPool, starts: bool) -> Result<(), sqlx::Error> {
    let mut transaction = directory_transaction(pool).await?;
    let Some(outage) = outages::note(&mut transaction, starts).await? else {
        return transaction.commit().await;
    };
    let mut moved = 0;
    for organization in organizations::list_ids(&mut transaction).await? {
        act_for(&mut transaction, organization).await?;
        moved += examinations::postpone(&mut transaction, organization, outage).await?;
    }
    transaction.commit().await?;
    let told = json!(outage);
    log::warning(
        "no instance served, or the database's clock was set forward; what an examination had left of its hours, it \
         has after that: after a clock set forward, staff set them back in its settings",
        [
            ("began_at", told["began_at"].clone()),
            ("ended_at", told["ended_at"].clone()),
            ("examinations_moved", json!(moved)),
        ],
    );
    Ok(())
}

/// The time by which the hours of an examination are judged
/// (`migrations/0014_outages.sql`), for work that reads no examination to bring
/// it along.
pub(crate) async fn read_time(
    transaction: &mut PgConnection,
) -> Result<OffsetDateTime, sqlx::Error> {
    sqlx::query_scalar("SELECT provatia_time()")
        .fetch_one(transaction)
        .await
}

/// Records `outage` of the kernel for `organization`, which `transaction` acts
/// for.
pub(crate) async fn insert(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    outage: &KernelOutage,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO kernel_outages (organization_id, began_at, ended_at) VALUES ($1, $2, $3)
         ON CONFLICT DO NOTHING",
    )
    .bind(organization)
    .bind(outage.began_at)
    .bind(outage.ended_at)
    .execute(transaction)
    .await?;
    Ok(())
}
