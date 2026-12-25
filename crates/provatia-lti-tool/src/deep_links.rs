//! The deliveries deep linking chose, which bind the resource links that
//! name them.

use std::time::Duration;

use sqlx::{PgExecutor, PgPool};
use time::OffsetDateTime;

use crate::binding::Binding;
use crate::database::registration_transaction;
use crate::id::{DeepLinkId, RegistrationId};

/// When the deep link `id` was created, by the clock of the instance that
/// created it, to the millisecond, as its UUIDv7 holds it; `None` for an
/// identifier the tool never gave, which holds no time, or one after 9999.
pub(crate) fn created_at(id: DeepLinkId) -> Option<OffsetDateTime> {
    let (seconds, nanoseconds) = id.uuid().get_timestamp()?.to_unix();
    let since_epoch = Duration::new(seconds, nanoseconds);
    let nanoseconds = i128::try_from(since_epoch.as_nanos()).ok()?;
    OffsetDateTime::from_unix_timestamp_nanos(nanoseconds).ok()
}

/// What a deep link chose, and when, by the clock of the instance that
/// created it: a link bound later keeps its binding.
#[derive(Debug)]
pub struct DeepLink {
    /// The delivery and attempt limit it binds its links to.
    pub binding: Binding,
    /// When it was stored.
    pub created_at: OffsetDateTime,
}

/// Stores, through `executor`, which acts for the registration
/// `registration_id`, that deep linking for its learning platform chose
/// `binding`, returning the identifier its links name it by.
///
/// # Errors
///
/// Returns a failure of the database.
pub async fn insert(
    executor: impl PgExecutor<'_>,
    registration_id: RegistrationId,
    binding: &Binding,
) -> Result<DeepLinkId, sqlx::Error> {
    let id = DeepLinkId::generate();
    sqlx::query(
        "INSERT INTO deep_links
             (deep_link_id, registration_id, delivery_id, attempt_limit, created_at)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(id.uuid())
    .bind(registration_id.0)
    .bind(binding.delivery.as_str())
    .bind(binding.stored_attempt_limit()?)
    .bind(OffsetDateTime::now_utc())
    .execute(executor)
    .await?;
    Ok(id)
}

/// The deep link `id` of the learning platform of `registration_id`, if it
/// is stored; a deep link of another learning platform is not.
///
/// # Errors
///
/// Returns a failure of the database, or a stored attempt limit below 1.
pub async fn load(
    pool: &PgPool,
    registration_id: RegistrationId,
    id: DeepLinkId,
) -> Result<Option<DeepLink>, sqlx::Error> {
    let mut transaction = registration_transaction(pool, registration_id).await?;
    let row: Option<(String, Option<i32>, OffsetDateTime)> = sqlx::query_as(
        "SELECT delivery_id, attempt_limit, created_at FROM deep_links
         WHERE deep_link_id = $1 AND registration_id = $2",
    )
    .bind(id.uuid())
    .bind(registration_id.0)
    .fetch_optional(&mut *transaction)
    .await?;
    transaction.commit().await?;
    row.map(|(delivery, attempt_limit, created_at)| {
        Ok(DeepLink {
            binding: Binding::from_stored(delivery, attempt_limit)?,
            created_at,
        })
    })
    .transpose()
}
