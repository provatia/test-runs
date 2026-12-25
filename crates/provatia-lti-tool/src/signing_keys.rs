//! The tool's signing keys, kept sealed in its database. Each signature and each
//! request for the key set reads which keys apply from the database, by
//! its clock, so that a rotation reaches every instance on time; a key is
//! parsed once per instance.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use provatia_lti::{KeyError, SigningKey};
use provatia_service::sealing::{OpenError, SealingKeys};
use sqlx::PgPool;
use thiserror::Error;

use crate::database::{directory_transaction, next_id};

/// How long after a rotation every instance signs with the new key: the
/// key is published at once, so a learning platform that fetches the key
/// set for a message signed from then on finds it (`specs/lti/tool`
/// "Signing key rotation").
pub(crate) const ACTIVATION_DELAY: Duration = Duration::from_mins(1);

/// How long after a rotation the previous key stays published, for the
/// messages it signed (`specs/lti/tool` "Previous signing key").
const PREVIOUS_KEY_OVERLAP: Duration = Duration::from_mins(10);

/// How [`insert`] stores a new key.
#[derive(Debug, Clone, Copy)]
pub enum Insertion {
    /// As the tool's first, only while no key is stored, so that instances
    /// starting together store one between them.
    First,
    /// As a rotation's, beside the stored keys, deleting those no longer
    /// published. It is published at once and signs from 1 minute after.
    Rotation,
}

/// The keys this instance has parsed, by their identifier in the database.
#[derive(Debug, Default)]
pub struct ParsedKeys(Mutex<HashMap<i64, Arc<SigningKey>>>);

impl ParsedKeys {
    /// The key `id` stored as `sealed`, opened with `keys` and parsed once.
    fn parse(
        &self,
        keys: &SealingKeys,
        id: i64,
        sealed: &[u8],
    ) -> Result<Arc<SigningKey>, SigningKeyError> {
        if let Some(key) = self.lock().get(&id) {
            return Ok(Arc::clone(key));
        }
        let pem = keys
            .open(sealed, &sealing_context(id))
            .map_err(SigningKeyError::Sealed)?;
        let key = SigningKey::from_pem(&String::from_utf8_lossy(&pem));
        let key = Arc::new(key.map_err(SigningKeyError::Stored)?);
        self.lock().insert(id, Arc::clone(&key));
        Ok(key)
    }

    /// Forgets the keys not among `published`, as deleted keys are.
    fn retain(&self, published: &[(i64, Vec<u8>)]) {
        self.lock()
            .retain(|id, _| published.iter().any(|(listed, _)| listed == id));
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<i64, Arc<SigningKey>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The context the signing key of the row `id` is sealed for, so that it
/// opens in that row alone.
pub(crate) fn sealing_context(id: i64) -> Vec<u8> {
    format!("signing key {id}").into_bytes()
}

/// Generates a signing key and stores it as `insertion` says, sealed under
/// `keys`, returning its identifier, or `None` when it stored none. A first key is generated only
/// when no key is stored, and stored only if no instance has stored one
/// meanwhile.
///
/// # Errors
///
/// Returns why the key cannot be generated or stored.
pub async fn insert(
    pool: &PgPool,
    keys: &SealingKeys,
    insertion: Insertion,
) -> Result<Option<String>, SigningKeyError> {
    if matches!(insertion, Insertion::First) && has_signing_key(pool).await? {
        return Ok(None);
    }
    let key = generate().await?;
    let mut transaction = directory_transaction(pool).await?;
    let id = next_id(&mut transaction, ("signing_keys", "signing_key_id")).await?;
    let sealed = keys.seal(key.as_pem().as_bytes(), &sealing_context(id));
    let stored = match insertion {
        Insertion::First => {
            sqlx::query("LOCK TABLE signing_keys IN EXCLUSIVE MODE")
                .execute(&mut *transaction)
                .await?;
            sqlx::query(
                "INSERT INTO signing_keys (signing_key_id, private_key)
                 OVERRIDING SYSTEM VALUE
                 SELECT $1, $2 WHERE NOT EXISTS (SELECT 1 FROM signing_keys)",
            )
            .bind(id)
            .bind(sealed)
            .execute(&mut *transaction)
            .await?
            .rows_affected()
                == 1
        }
        Insertion::Rotation => {
            sqlx::query(
                "DELETE FROM signing_keys k WHERE EXISTS (
                     SELECT 1 FROM signing_keys n
                     WHERE n.signing_key_id > k.signing_key_id
                       AND n.created_at < now() - make_interval(secs => $1))",
            )
            .bind(PREVIOUS_KEY_OVERLAP.as_secs_f64())
            .execute(&mut *transaction)
            .await?;
            sqlx::query(
                "INSERT INTO signing_keys (signing_key_id, private_key)
                 OVERRIDING SYSTEM VALUE VALUES ($1, $2)",
            )
            .bind(id)
            .bind(sealed)
            .execute(&mut *transaction)
            .await?;
            true
        }
    };
    transaction.commit().await?;
    Ok(stored.then(|| key.key_id().to_owned()))
}

/// The key that signs now: the newest stored at least 1 minute ago, or,
/// while none is, the oldest, the tool's first key, opened with `keys`.
///
/// # Errors
///
/// Returns a failure of the database, or a stored key that does not open or
/// parse.
pub async fn load(
    pool: &PgPool,
    keys: &SealingKeys,
    parsed: &ParsedKeys,
) -> Result<Arc<SigningKey>, SigningKeyError> {
    let mut transaction = directory_transaction(pool).await?;
    let (id, sealed): (i64, Vec<u8>) = sqlx::query_as(
        "SELECT signing_key_id, private_key FROM signing_keys
         ORDER BY created_at <= now() - make_interval(secs => $1) DESC,
                  CASE WHEN created_at <= now() - make_interval(secs => $1)
                       THEN signing_key_id END DESC NULLS LAST,
                  signing_key_id
         LIMIT 1",
    )
    .bind(ACTIVATION_DELAY.as_secs_f64())
    .fetch_optional(&mut *transaction)
    .await?
    .ok_or(SigningKeyError::NoneStored)?;
    transaction.commit().await?;
    parsed.parse(keys, id, &sealed)
}

/// The keys the tool publishes, newest first: each key with no newer one,
/// and each whose next newer key was stored less than 10 minutes ago,
/// opened with `keys`. `parsed` forgets every other key, since none of them
/// signs again.
///
/// # Errors
///
/// Returns a failure of the database, or a stored key that does not open or
/// parse.
pub async fn list(
    pool: &PgPool,
    keys: &SealingKeys,
    parsed: &ParsedKeys,
) -> Result<Vec<Arc<SigningKey>>, SigningKeyError> {
    let mut transaction = directory_transaction(pool).await?;
    let stored: Vec<(i64, Vec<u8>)> = sqlx::query_as(
        "SELECT k.signing_key_id, k.private_key FROM signing_keys k
         WHERE NOT EXISTS (
             SELECT 1 FROM signing_keys n
             WHERE n.signing_key_id > k.signing_key_id
               AND n.created_at < now() - make_interval(secs => $1))
         ORDER BY k.signing_key_id DESC",
    )
    .bind(PREVIOUS_KEY_OVERLAP.as_secs_f64())
    .fetch_all(&mut *transaction)
    .await?;
    transaction.commit().await?;
    parsed.retain(&stored);
    stored
        .iter()
        .map(|(id, sealed)| parsed.parse(keys, *id, sealed))
        .collect()
}

/// The tool has no usable signing key: none can be generated or stored, or
/// a stored one does not open or parse. The tool cannot sign without one, so it
/// does not serve.
#[derive(Debug, Error)]
pub enum SigningKeyError {
    /// A key cannot be generated.
    #[error("a signing key cannot be generated")]
    Generation(#[source] KeyError),
    /// A stored key does not open.
    #[error("a stored signing key cannot be opened")]
    Sealed(#[source] OpenError),
    /// A stored key does not parse as a signing key.
    #[error("a stored signing key does not parse")]
    Stored(#[source] KeyError),
    /// No key is stored, as when every key is deleted after the tool
    /// started.
    #[error("no signing key is stored")]
    NoneStored,
    /// The database failed.
    #[error("the signing keys cannot be read or stored")]
    Database(#[from] sqlx::Error),
}

async fn has_signing_key(pool: &PgPool) -> Result<bool, sqlx::Error> {
    let mut transaction = directory_transaction(pool).await?;
    let stored = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM signing_keys)")
        .fetch_one(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(stored)
}

/// A new key, generated off the asynchronous runtime's workers, since RSA
/// key generation takes long.
async fn generate() -> Result<SigningKey, SigningKeyError> {
    tokio::task::spawn_blocking(SigningKey::generate)
        .await
        .unwrap_or_else(|error| std::panic::resume_unwind(error.into_panic()))
        .map_err(SigningKeyError::Generation)
}

#[cfg(test)]
mod tests {
    use super::*;

    use provatia_service::sealing::SealingKey;

    #[test]
    fn a_listing_forgets_the_parsed_keys_it_does_not_publish() {
        let key = SigningKey::generate().expect("a key");
        let keys = SealingKeys::from(SealingKey::new([7; 32]));
        let sealed = |id| keys.seal(key.as_pem().as_bytes(), &sealing_context(id));
        let parsed = ParsedKeys::default();
        for id in [1, 2] {
            parsed.parse(&keys, id, &sealed(id)).expect("a parsed key");
        }
        parsed.retain(&[(2, sealed(2))]);
        assert_eq!(parsed.lock().keys().copied().collect::<Vec<_>>(), [2]);
    }
}
