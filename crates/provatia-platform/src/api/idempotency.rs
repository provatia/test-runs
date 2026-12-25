//! Idempotency keys of the staff endpoints that create a resource or act on
//! one (`specs/platform/api-conventions` "Idempotency shared with the
//! kernel"), each kept for 24 hours, apart for each organisation, with the
//! digest of the request that first carried it and the resource that request
//! created or acted on. A repeat, with the same key and body, creates or acts
//! on nothing, and is answered with that resource in its current state,
//! without a secret disclosed once; the same key with another request is
//! refused. The module owns the table `idempotency_keys`.

use std::str::FromStr;
use std::time::Duration;

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use provatia_api::{fingerprint, idempotency_key};
use serde_json::json;
use sqlx::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

use super::problem::{ApiError, Code};
use crate::database::organization_transaction;
use crate::id::OrganizationId;
use crate::queue::{self, Kind};

/// How long a key is honoured after its first request: the kernel's window
/// (`specs/kernel/api-conventions` "Idempotency window").
pub const KEY_LIFETIME: Duration = Duration::from_hours(24);

/// A key as a first request left it.
#[derive(Debug)]
pub struct StoredKey {
    /// The digest of the first request.
    pub request_hash: Vec<u8>,
    /// The identifier, as the API writes it, of the resource it created or
    /// acted on; `None` while its transaction is in progress.
    pub resource: Option<String>,
}

/// Claims `key`, of the organisation `organization`, which `transaction`
/// acts for, for the request whose digest is `request_hash`, deleting it
/// first once expired; returns `None` when the claim is this request's, and
/// otherwise the key as the first request left it, once that request's
/// transaction has ended.
///
/// # Errors
///
/// Returns the database's error.
pub async fn insert(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    key: &str,
    request_hash: &[u8],
) -> Result<Option<StoredKey>, sqlx::Error> {
    sqlx::query(
        "DELETE FROM idempotency_keys
         WHERE key = $1 AND created_at <= now() - make_interval(secs => $2)",
    )
    .bind(key)
    .bind(KEY_LIFETIME.as_secs_f64())
    .execute(&mut *transaction)
    .await?;
    let claimed = sqlx::query(
        "INSERT INTO idempotency_keys (organization_id, key, request_hash)
         VALUES ($1, $2, $3)
         ON CONFLICT DO NOTHING",
    )
    .bind(organization.uuid())
    .bind(key)
    .bind(request_hash)
    .execute(&mut *transaction)
    .await?
    .rows_affected()
        == 1;
    if claimed {
        return Ok(None);
    }
    load(transaction, key).await
}

/// The key `key` of the organisation `transaction` acts for, while it is
/// honoured.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load(
    transaction: &mut PgConnection,
    key: &str,
) -> Result<Option<StoredKey>, sqlx::Error> {
    let stored: Option<(Vec<u8>, Option<String>)> = sqlx::query_as(
        "SELECT request_hash, resource FROM idempotency_keys
         WHERE key = $1 AND created_at > now() - make_interval(secs => $2)",
    )
    .bind(key)
    .bind(KEY_LIFETIME.as_secs_f64())
    .fetch_optional(transaction)
    .await?;
    Ok(stored.map(|(request_hash, resource)| StoredKey {
        request_hash,
        resource,
    }))
}

/// Records `resource`, an identifier as the API writes it, as what the
/// request that claimed `key`, of the organisation `transaction` acts for,
/// created or acted on. The key's deletion is queued with it, at the end of
/// the request's transaction, and not when the key is claimed: the first row
/// of the queue that a long request stored would keep the organisation's
/// other requests waiting for it.
///
/// # Errors
///
/// Returns the database's error.
pub async fn update_resource(
    transaction: &mut PgConnection,
    key: &str,
    resource: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE idempotency_keys SET resource = $2 WHERE key = $1")
        .bind(key)
        .bind(resource)
        .execute(&mut *transaction)
        .await?;
    let expires_at = OffsetDateTime::now_utc() + KEY_LIFETIME;
    queue::insert(transaction, Kind::ExpiredRecords, expires_at).await
}

/// Deletes the expired keys of the organisation `transaction` acts for.
///
/// # Errors
///
/// Returns the database's error.
pub async fn delete_expired(transaction: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM idempotency_keys WHERE created_at <= now() - make_interval(secs => $1)",
    )
    .bind(KEY_LIFETIME.as_secs_f64())
    .execute(transaction)
    .await?;
    Ok(())
}

/// When the first of the idempotency keys of the organisation `transaction`
/// acts for expires, or `None` when it has none.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load_first_expiry(
    transaction: &mut PgConnection,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar("SELECT min(created_at) + make_interval(secs => $1) FROM idempotency_keys")
        .bind(KEY_LIFETIME.as_secs_f64())
        .fetch_one(transaction)
        .await
}

/// The `Idempotency-Key` header of a request, if it carries one.
#[derive(Debug, utoipa::IntoParams)]
#[into_params(parameter_in = Header)]
pub(crate) struct IdempotencyKey {
    /// A key of 1 to 255 visible ASCII characters the client chooses, with
    /// which a repeat of the request within 24 hours creates or acts on
    /// nothing, and is answered with what the first created or acted on.
    #[param(rename = "Idempotency-Key", nullable = false)]
    key: Option<String>,
}

impl IdempotencyKey {
    /// The request with this key, whose digest is `fingerprint`.
    pub(crate) fn of(self, fingerprint: Vec<u8>) -> Once {
        Once {
            key: self.key,
            fingerprint,
            earlier_fingerprints: Vec::new(),
        }
    }

    /// The request with this key, whose digest is the first of `digests`,
    /// one for each key that keys it: an earlier request may have any.
    pub(crate) fn of_either(self, digests: Vec<[u8; 32]>) -> Once {
        let mut digests = digests.into_iter().map(Vec::from);
        Once {
            key: self.key,
            fingerprint: digests.next().unwrap_or_default(),
            earlier_fingerprints: digests.collect(),
        }
    }
}

impl<S: Send + Sync> FromRequestParts<S> for IdempotencyKey {
    type Rejection = ApiError;

    fn from_request_parts(
        parts: &mut Parts,
        _: &S,
    ) -> impl Future<Output = Result<Self, ApiError>> + Send {
        std::future::ready(
            idempotency_key(&parts.headers)
                .map(|key| Self { key })
                .map_err(ApiError::from),
        )
    }
}

/// A request to be made once, as its idempotency key, if any, and its
/// digest identify it.
#[derive(Debug, Clone)]
pub(crate) struct Once {
    key: Option<String>,
    fingerprint: Vec<u8>,
    /// The digests the same request had under an earlier key.
    earlier_fingerprints: Vec<Vec<u8>>,
}

impl Once {
    /// A request that carries no key, each of which is new.
    pub(crate) const fn without_key() -> Self {
        Self {
            key: None,
            fingerprint: Vec::new(),
            earlier_fingerprints: Vec::new(),
        }
    }

    /// The idempotency key of the request to the kernel that this request
    /// makes for `purpose`: with a key, a digest of it and of the
    /// organisation `organization`, so that a repeat makes the kernel's
    /// request again under the same key, and the kernel answers it as it
    /// answered the first; without one, a key of its own.
    pub(crate) fn kernel_key(&self, organization: OrganizationId, purpose: &str) -> String {
        match &self.key {
            Some(key) => base16ct::lower::encode_string(&fingerprint(
                purpose,
                &[organization.uuid().as_bytes(), key.as_bytes()],
            )),
            None => Uuid::now_v7().to_string(),
        }
    }

    /// The resource an earlier request with the key and the same digest
    /// created or acted on, read before the request does work outside the
    /// database, such as asking the kernel; `None` without a key, or when
    /// no completed request carried it.
    ///
    /// # Errors
    ///
    /// Refuses the key of another request with `idempotency_key_reused`,
    /// or returns the database's error.
    pub(crate) async fn earlier(
        &self,
        pool: &sqlx::PgPool,
        organization: OrganizationId,
    ) -> Result<Option<String>, ApiError> {
        let Some(key) = &self.key else {
            return Ok(None);
        };
        let mut transaction = organization_transaction(pool, organization).await?;
        let stored = load(&mut transaction, key).await?;
        transaction.commit().await?;
        match stored {
            Some(stored) => self.repeated(stored),
            None => Ok(None),
        }
    }

    /// Claims the key in `transaction`, the transaction of the change, for
    /// the organisation `organization`: `None` when the request is new, or
    /// the resource of the earlier request it repeats, once that request
    /// has committed.
    ///
    /// # Errors
    ///
    /// As [`Self::earlier`].
    pub(crate) async fn claim(
        &self,
        transaction: &mut PgConnection,
        organization: OrganizationId,
    ) -> Result<Option<String>, ApiError> {
        let Some(key) = &self.key else {
            return Ok(None);
        };
        match insert(transaction, organization, key, &self.fingerprint).await? {
            Some(stored) => self.repeated(stored),
            None => Ok(None),
        }
    }

    /// Records `resource`, an identifier as the API writes it, as what the
    /// request that claimed the key created or acted on.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub(crate) async fn settle(
        &self,
        transaction: &mut PgConnection,
        resource: &str,
    ) -> Result<(), sqlx::Error> {
        match &self.key {
            Some(key) => update_resource(transaction, key, resource).await,
            None => Ok(()),
        }
    }

    /// The resource of `stored`, which this request repeats when its digest
    /// is the same.
    fn repeated(&self, stored: StoredKey) -> Result<Option<String>, ApiError> {
        if stored.request_hash != self.fingerprint
            && !self.earlier_fingerprints.contains(&stored.request_hash)
        {
            return Err(reused());
        }
        // A claim made in a transaction that has committed holds its
        // resource; one that has not is not seen.
        Ok(stored.resource)
    }
}

/// The refusal of a key that another request carried.
pub(crate) fn reused() -> ApiError {
    ApiError::new(
        Code::IdempotencyKeyReused,
        "the idempotency key was used for a different request",
    )
}

/// The identifier `resource` a key holds, read as one of `T`.
///
/// # Errors
///
/// Returns 500 when it is none, which no key the assessment platform
/// wrote holds.
pub(crate) fn recorded<T: FromStr>(resource: &str) -> Result<T, ApiError> {
    resource.parse().map_err(|_| {
        ApiError::internal(
            "an idempotency key holds no identifier of its resource",
            [("resource", json!(resource))],
        )
    })
}
