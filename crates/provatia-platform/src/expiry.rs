//! The deletion of an organisation's expired records: its entry tokens, its
//! staff sessions, its sign-in links, its device cookies, its idempotency
//! keys, and its events, once expired, which the queue's worker runs for each
//! organisation as work of the kind
//! [`Kind::ExpiredRecords`](crate::queue::Kind::ExpiredRecords).

use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;

use crate::admission::entry_tokens;
use crate::api::idempotency;
use crate::database::organization_transaction;
use crate::id::OrganizationId;
use crate::records;
use crate::staff::{device_cookies, links, sessions};

/// Deletes the expired records of `organization`.
///
/// # Errors
///
/// Returns the database's error.
pub async fn delete_expired(
    pool: &PgPool,
    organization: OrganizationId,
) -> Result<(), sqlx::Error> {
    let mut transaction = organization_transaction(pool, organization).await?;
    entry_tokens::delete_expired(&mut transaction).await?;
    sessions::delete_expired(&mut transaction).await?;
    links::delete_expired(&mut transaction).await?;
    device_cookies::delete_expired(&mut transaction).await?;
    idempotency::delete_expired(&mut transaction).await?;
    transaction.commit().await?;
    records::delete_expired_events(pool, organization).await
}

/// When the first of the records of the organisation `transaction` acts for
/// expires, at the latest when an event recorded from now on does, so that
/// recording one queues nothing.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load_due(transaction: &mut PgConnection) -> Result<OffsetDateTime, sqlx::Error> {
    let first = [
        entry_tokens::load_first_expiry(&mut *transaction).await?,
        sessions::load_first_expiry(&mut *transaction).await?,
        links::load_first_expiry(&mut *transaction).await?,
        device_cookies::load_first_expiry(&mut *transaction).await?,
        idempotency::load_first_expiry(&mut *transaction).await?,
    ];
    let event = records::load_first_event_expiry(transaction).await?;
    Ok(first.into_iter().flatten().fold(event, OffsetDateTime::min))
}
