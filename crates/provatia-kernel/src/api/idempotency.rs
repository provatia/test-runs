//! Idempotency keys of requests that create a resource or act on one.
//!
//! A client sends an `Idempotency-Key` header with a request that creates a
//! resource or acts on one. A repeat of the request with the same key
//! within [`KEY_LIFETIME`] is answered with the resource the first request
//! created or acted on, and creates or acts on nothing; the same key with a
//! different request is refused.
//!
//! A key is claimed in the transaction that creates or acts on the
//! resource, with the resource's identifier, so a concurrent repeat waits
//! for that transaction and then finds the resource; a failed request
//! leaves no key. The keys of each tenant are kept on its database, and the
//! operator's apart from them in the tenant directory. A claim deletes only
//! its own key once expired, so that requests with different keys never wait
//! for each other; `crate::expiry` deletes the other expired keys.

use std::time::Duration;

use axum::extract::FromRequestParts;
use axum::http::HeaderMap;
use axum::http::request::Parts;
use provatia_api::idempotency_key;
use uuid::Uuid;

use super::problem::{ApiError, Code};
use crate::database::Transaction;
use crate::id::TenantId;

/// How long a key is honoured after its first request.
pub(crate) const KEY_LIFETIME: Duration = Duration::from_hours(24);

/// The idempotency key of a request, if it carries one.
#[derive(Debug)]
pub(crate) struct IdempotencyKey(Option<String>);

impl IdempotencyKey {
    /// The key of a request with `headers`.
    fn from_headers(headers: &HeaderMap) -> Result<Self, ApiError> {
        Ok(Self(idempotency_key(headers)?))
    }

    /// Claims the key, in the transaction that will create or act on
    /// `resource`, for the request with `fingerprint`. Without a key every
    /// request is new.
    ///
    /// # Errors
    ///
    /// Refuses a key that an earlier request with another fingerprint
    /// claimed, and fails when the database does.
    pub(crate) async fn claim(
        &self,
        transaction: &mut Transaction,
        tenant: TenantId,
        fingerprint: &[u8],
        resource: Uuid,
    ) -> Result<Claim, ApiError> {
        self.claim_among(transaction, Keys::Tenant(tenant), fingerprint, resource)
            .await
    }

    /// Claims the key among the operator's, as [`Self::claim`] does among a
    /// tenant's, in `transaction`, a transaction on the tenant directory.
    ///
    /// # Errors
    ///
    /// As [`Self::claim`].
    pub(crate) async fn claim_for_operator(
        &self,
        transaction: &mut Transaction,
        fingerprint: &[u8],
        resource: Uuid,
    ) -> Result<Claim, ApiError> {
        self.claim_among(transaction, Keys::Operator, fingerprint, resource)
            .await
    }

    /// Claims the key among `keys`, as [`Self::claim`] describes.
    async fn claim_among(
        &self,
        transaction: &mut Transaction,
        keys: Keys,
        fingerprint: &[u8],
        resource: Uuid,
    ) -> Result<Claim, ApiError> {
        let Some(key) = &self.0 else {
            return Ok(Claim::New);
        };
        // Row-level security limits the removal to the tenant's own key.
        let expired = match keys {
            Keys::Tenant(_) => {
                "DELETE FROM idempotency_keys WHERE key = $1 AND created_at < now() - $2"
            }
            Keys::Operator => {
                "DELETE FROM operator_idempotency_keys WHERE key = $1 AND created_at < now() - $2"
            }
        };
        sqlx::query(expired)
            .bind(key)
            .bind(KEY_LIFETIME)
            .execute(&mut **transaction)
            .await?;
        let earlier = match keys {
            Keys::Tenant(_) => {
                "SELECT request_hash, resource_id FROM idempotency_keys WHERE key = $1"
            }
            Keys::Operator => {
                "SELECT request_hash, resource_id FROM operator_idempotency_keys WHERE key = $1"
            }
        };
        // A key found in use may be deleted before it is read, with its
        // resource or as it expires, and is then claimed anew.
        loop {
            let insertion = match keys {
                Keys::Tenant(tenant) => sqlx::query(
                    "INSERT INTO idempotency_keys (tenant_id, key, request_hash, resource_id)
                     VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING",
                )
                .bind(tenant.uuid()),
                Keys::Operator => sqlx::query(
                    "INSERT INTO operator_idempotency_keys (key, request_hash, resource_id)
                     VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
                ),
            };
            let claimed = insertion
                .bind(key)
                .bind(fingerprint)
                .bind(resource)
                .execute(&mut **transaction)
                .await?
                .rows_affected();
            if claimed == 1 {
                return Ok(Claim::New);
            }
            let held: Option<(Vec<u8>, Uuid)> = sqlx::query_as(earlier)
                .bind(key)
                .fetch_optional(&mut **transaction)
                .await?;
            if let Some((request_hash, resource)) = held {
                return repeated(&request_hash, fingerprint, resource).map(Claim::Repeat);
            }
        }
    }

    /// The resource an earlier request with the key and `fingerprint`
    /// created or acted on, read without claiming the key, so that a
    /// request can be refused before it does work outside the database;
    /// `None` without a key, or when no request within [`KEY_LIFETIME`] used
    /// it.
    ///
    /// # Errors
    ///
    /// Refuses a key that an earlier request with another fingerprint
    /// claimed, and fails when the database does.
    pub(crate) async fn earlier(
        &self,
        transaction: &mut Transaction,
        fingerprint: &[u8],
    ) -> Result<Option<Uuid>, ApiError> {
        self.load(transaction)
            .await?
            .map(|(request_hash, resource)| repeated(&request_hash, fingerprint, resource))
            .transpose()
    }

    /// Keeps with the key, claimed in `transaction`, that its request stored
    /// version `version` of the resource.
    ///
    /// # Errors
    ///
    /// Fails when the database does.
    pub(crate) async fn keep_version(
        &self,
        transaction: &mut Transaction,
        version: i32,
    ) -> Result<(), sqlx::Error> {
        if let Some(key) = &self.0 {
            sqlx::query("UPDATE idempotency_keys SET version = $2 WHERE key = $1")
                .bind(key)
                .bind(version)
                .execute(&mut **transaction)
                .await?;
        }
        Ok(())
    }

    /// The version [`Self::keep_version`] kept with the key, if any.
    ///
    /// # Errors
    ///
    /// Fails when the database does.
    pub(crate) async fn kept_version(
        &self,
        transaction: &mut Transaction,
    ) -> Result<Option<i32>, sqlx::Error> {
        let kept = sqlx::query_scalar("SELECT version FROM idempotency_keys WHERE key = $1")
            .bind(&self.0)
            .fetch_optional(&mut **transaction)
            .await?;
        Ok(kept.flatten())
    }

    /// The resource of the earlier request with the key within
    /// [`KEY_LIFETIME`], whatever its fingerprint, so that a request whose
    /// fingerprint needs its body read can be refused before the body is
    /// read unless it may repeat that request.
    ///
    /// # Errors
    ///
    /// Fails when the database does.
    pub(crate) async fn used_for(
        &self,
        transaction: &mut Transaction,
    ) -> Result<Option<Uuid>, sqlx::Error> {
        Ok(self.load(transaction).await?.map(|(_, resource)| resource))
    }

    /// The fingerprint and the resource of the earlier request with the key
    /// within [`KEY_LIFETIME`]; `None` without a key.
    async fn load(
        &self,
        transaction: &mut Transaction,
    ) -> Result<Option<(Vec<u8>, Uuid)>, sqlx::Error> {
        let Some(key) = &self.0 else {
            return Ok(None);
        };
        sqlx::query_as(
            "SELECT request_hash, resource_id FROM idempotency_keys
             WHERE key = $1 AND created_at >= now() - $2",
        )
        .bind(key)
        .bind(KEY_LIFETIME)
        .fetch_optional(&mut **transaction)
        .await
    }
}

impl<S: Send + Sync> FromRequestParts<S> for IdempotencyKey {
    type Rejection = ApiError;

    fn from_request_parts(
        parts: &mut Parts,
        _: &S,
    ) -> impl Future<Output = Result<Self, ApiError>> + Send {
        std::future::ready(Self::from_headers(&parts.headers))
    }
}

/// Whether a request is new or repeats one already completed.
#[derive(Debug)]
pub(crate) enum Claim {
    /// The request is new; the resource is to be created or acted on.
    New,
    /// The request repeats one that created or acted on this resource.
    Repeat(Uuid),
}

/// The problem of a key repeated with a different request, which a caller
/// also answers when a repeat differs from the first request in a value
/// its fingerprint leaves out and the resource holds.
#[must_use]
pub(crate) fn reused() -> ApiError {
    ApiError::new(
        Code::IdempotencyKeyReused,
        "the idempotency key was used for a different request",
    )
}

/// Deletes the keys of the requests that created or acted on `resources`,
/// as when their removal must leave nothing derived from the requests.
pub(crate) async fn delete(
    transaction: &mut Transaction,
    resources: &[Uuid],
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM idempotency_keys WHERE resource_id = ANY ($1)")
        .bind(resources)
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

/// The keys a key is claimed among.
#[derive(Debug, Clone, Copy)]
enum Keys {
    /// A tenant's, on its database.
    Tenant(TenantId),
    /// The operator's, in the tenant directory.
    Operator,
}

/// `resource`, which an earlier request with the fingerprint
/// `request_hash` created or acted on, when the request with `fingerprint`
/// repeats it.
fn repeated(request_hash: &[u8], fingerprint: &[u8], resource: Uuid) -> Result<Uuid, ApiError> {
    if request_hash == fingerprint {
        Ok(resource)
    } else {
        Err(reused())
    }
}
