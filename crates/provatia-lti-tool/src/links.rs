//! Resource links and the deliveries they are bound to.

use sqlx::PgPool;
use thiserror::Error;
use time::OffsetDateTime;

use crate::binding::Binding;
use crate::database::registration_transaction;
use crate::deep_links::{self, DeepLink};
use crate::id::{DeepLinkId, RegistrationId};

/// A resource link, by its learning platform's registration, its
/// deployment, and its identifier, which is unique within the deployment.
#[derive(Debug)]
pub struct Link<'a> {
    /// The registration of the link's learning platform.
    pub registration_id: RegistrationId,
    /// The deployment, one of those the registration lists.
    pub deployment_id: &'a str,
    /// The resource link's identifier, the `id` of its claim.
    pub resource_link_id: &'a str,
}

/// A link as it is bound.
#[derive(Debug)]
pub(crate) struct BoundLink {
    pub(crate) deployment_id: String,
    pub(crate) resource_link_id: String,
    pub(crate) binding: Binding,
    /// When the command bound it, or its deep link was created.
    pub(crate) bound_at: OffsetDateTime,
}

/// Binds `link` to `binding`, which a deep link chose at `chosen_at`, in place
/// of a binding made earlier; one made later stays, as the command's after the
/// deep link was created. `None` is the command's, made now. Every time is the
/// database's, whichever instance or machine it was asked from.
///
/// # Errors
///
/// Refuses a deployment the learning platform's registration does not
/// list, and returns a failure of the database.
pub async fn insert(
    pool: &PgPool,
    link: &Link<'_>,
    binding: &Binding,
    chosen_at: Option<OffsetDateTime>,
) -> Result<(), BindingError> {
    let attempt_limit = binding.stored_attempt_limit()?;
    let mut transaction = registration_transaction(pool, link.registration_id).await?;
    sqlx::query(
        "INSERT INTO links (registration_id, deployment_id, resource_link_id, delivery_id,
                            attempt_limit, bound_at)
         VALUES ($1, $2, $3, $4, $5, coalesce($6, now()))
         ON CONFLICT (registration_id, deployment_id, resource_link_id) DO UPDATE
         SET delivery_id = excluded.delivery_id, attempt_limit = excluded.attempt_limit,
             bound_at = excluded.bound_at
         WHERE links.bound_at < excluded.bound_at",
    )
    .bind(link.registration_id.0)
    .bind(link.deployment_id)
    .bind(link.resource_link_id)
    .bind(binding.delivery.as_str())
    .bind(attempt_limit)
    .bind(chosen_at)
    .execute(&mut *transaction)
    .await
    .map_err(|error| match &error {
        sqlx::Error::Database(database) if database.is_foreign_key_violation() => {
            BindingError::UnknownDeployment
        }
        _ => BindingError::Database(error),
    })?;
    Ok(transaction.commit().await?)
}

/// What `link` is bound to, if it is bound.
///
/// # Errors
///
/// Returns a failure of the database, or a stored attempt limit below 1.
pub async fn load(pool: &PgPool, link: &Link<'_>) -> Result<Option<Binding>, sqlx::Error> {
    let mut transaction = registration_transaction(pool, link.registration_id).await?;
    let row: Option<(String, Option<i32>)> = sqlx::query_as(
        "SELECT delivery_id, attempt_limit FROM links
         WHERE registration_id = $1 AND deployment_id = $2 AND resource_link_id = $3",
    )
    .bind(link.registration_id.0)
    .bind(link.deployment_id)
    .bind(link.resource_link_id)
    .fetch_optional(&mut *transaction)
    .await?;
    transaction.commit().await?;
    row.map(|(delivery, attempt_limit)| Binding::from_stored(delivery, attempt_limit))
        .transpose()
}

/// The first `limit` links bound of the learning platform of
/// `registration_id`, ordered by deployment and identifier, or those that
/// follow the link `after`, by the same two.
///
/// # Errors
///
/// Returns a failure of the database, or a stored attempt limit below 1.
pub(crate) async fn list(
    pool: &PgPool,
    registration_id: RegistrationId,
    after: Option<(&str, &str)>,
    limit: usize,
) -> Result<Vec<BoundLink>, sqlx::Error> {
    let limit = i64::try_from(limit).map_err(|error| sqlx::Error::Encode(Box::new(error)))?;
    let (after_deployment, after_link) = after.unzip();
    let mut transaction = registration_transaction(pool, registration_id).await?;
    let rows: Vec<(String, String, String, Option<i32>, OffsetDateTime)> = sqlx::query_as(
        "SELECT deployment_id, resource_link_id, delivery_id, attempt_limit, bound_at FROM links
         WHERE registration_id = $1
             AND ($2::text IS NULL OR (deployment_id, resource_link_id) > ($2, $3))
         ORDER BY deployment_id, resource_link_id LIMIT $4",
    )
    .bind(registration_id.0)
    .bind(after_deployment)
    .bind(after_link)
    .bind(limit)
    .fetch_all(&mut *transaction)
    .await?;
    transaction.commit().await?;
    rows.into_iter()
        .map(
            |(deployment_id, resource_link_id, delivery, attempt_limit, bound_at)| {
                Ok(BoundLink {
                    deployment_id,
                    resource_link_id,
                    binding: Binding::from_stored(delivery, attempt_limit)?,
                    bound_at,
                })
            },
        )
        .collect()
}

/// What `link` is bound to as its launch shows it, if it is bound: when the
/// launch names `deep_link`, a deep link of its learning platform created
/// after the link was bound, the link is bound to what that chose first. A
/// launch that binds nothing sends one statement, which locks nothing.
///
/// # Errors
///
/// Refuses a `deep_link` created after the link was bound that is not stored,
/// as after a restoration from an earlier backup, since what the link was
/// bound to before is not what was chosen for it. Refuses a deployment the
/// learning platform's registration does not list, and returns a failure of
/// the database, or a stored attempt limit below 1.
pub async fn binding_at_launch(
    pool: &PgPool,
    link: &Link<'_>,
    deep_link: Option<DeepLinkId>,
) -> Result<Option<Binding>, BindingError> {
    let found = load_launched(pool, link, deep_link).await?;
    let Some(newer) = found.newer else {
        return Ok(found.binding);
    };
    insert(pool, link, &newer.binding, Some(newer.created_at)).await?;
    // Read again, since a binding made meanwhile, later than the deep link,
    // stays.
    Ok(load(pool, link).await?)
}

/// Why a link is not bound. It keeps the delivery it was bound to, if any.
#[derive(Debug, Error)]
pub enum BindingError {
    /// The deployment is not registered for the learning platform.
    #[error("the deployment is not registered for the learning platform")]
    UnknownDeployment,
    /// The launch names a deep link that is not stored.
    #[error("the deep link the launch names is not stored")]
    UnknownDeepLink,
    /// The database failed.
    #[error("the database failed")]
    Database(#[from] sqlx::Error),
}

/// What a launch finds of its link.
struct LaunchedLink {
    /// What the link is bound to, if it is bound.
    binding: Option<Binding>,
    /// What the deep link the launch names chose, when the link was bound
    /// before that or never.
    newer: Option<DeepLink>,
}

/// What `link` is bound to, with what `deep_link` chose since, read in one
/// statement; or the refusal of a `deep_link` later than the binding that is
/// not stored.
async fn load_launched(
    pool: &PgPool,
    link: &Link<'_>,
    deep_link: Option<DeepLinkId>,
) -> Result<LaunchedLink, BindingError> {
    type Row = (
        Option<String>,
        Option<i32>,
        Option<OffsetDateTime>,
        Option<String>,
        Option<i32>,
        Option<OffsetDateTime>,
    );
    let mut transaction = registration_transaction(pool, link.registration_id).await?;
    let (bound, bound_limit, bound_at, chosen, chosen_limit, created_at): Row = sqlx::query_as(
        "SELECT links.delivery_id, links.attempt_limit, links.bound_at,
                named.delivery_id, named.attempt_limit, named.created_at
         FROM (VALUES ($1::bigint, $2::text, $3::text))
             AS launched (registration_id, deployment_id, resource_link_id)
         LEFT JOIN links USING (registration_id, deployment_id, resource_link_id)
         LEFT JOIN deep_links AS named
             ON named.deep_link_id = $4 AND named.registration_id = launched.registration_id",
    )
    .bind(link.registration_id.0)
    .bind(link.deployment_id)
    .bind(link.resource_link_id)
    .bind(deep_link.map(DeepLinkId::uuid))
    .fetch_one(&mut *transaction)
    .await?;
    transaction.commit().await?;
    let is_newer = |created_at| bound_at.is_none_or(|bound_at| bound_at < created_at);
    let newer = match (chosen.zip(created_at), deep_link) {
        (Some((delivery, created_at)), _) if is_newer(created_at) => Some(DeepLink {
            binding: Binding::from_stored(delivery, chosen_limit)?,
            created_at,
        }),
        (None, Some(id)) if deep_links::created_at(id).is_none_or(is_newer) => {
            return Err(BindingError::UnknownDeepLink);
        }
        _ => None,
    };
    Ok(LaunchedLink {
        binding: bound
            .map(|delivery| Binding::from_stored(delivery, bound_limit))
            .transpose()?,
        newer,
    })
}
