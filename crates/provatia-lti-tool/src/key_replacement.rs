//! Sealing the tool's stored secrets again under the first of two keys,
//! while instances that read both serve, and going on without the secrets
//! of a key that is lost.

use provatia_service::key_replacement::{self, Pass, Replaced};
use provatia_service::sealing::{SealingKey, SealingKeys};
use provatia_service::secret_key;
use sqlx::PgPool;

use crate::database::{directory_transaction, registration_transaction};
use crate::id::RegistrationId;
use crate::registrations::{self, api_credential_context};
use crate::signing_keys::sealing_context;

/// Seals under the first of `keys` each secret of the database that is
/// sealed under `second`, the other, and ends once none is left but what does
/// not open: the signing keys in one transaction, since a rotation leaves few
/// of them, and the API credential of each registration in one that acts for
/// it.
///
/// # Errors
///
/// Returns the database's error.
pub async fn replace(
    pool: &PgPool,
    keys: &SealingKeys,
    second: &SealingKey,
) -> Result<Replaced, sqlx::Error> {
    key_replacement::repeat(async || {
        let mut pass = seal_signing_keys(pool, keys, second).await?;
        for registration in registrations::list(pool).await? {
            pass += seal_api_credential(pool, keys, second, registration).await?;
        }
        Ok(pass)
    })
    .await
}

/// Seals again the signing keys under `second` that no other transaction
/// holds.
async fn seal_signing_keys(
    pool: &PgPool,
    keys: &SealingKeys,
    second: &SealingKey,
) -> Result<Pass, sqlx::Error> {
    let mut done = Pass::default();
    let mut transaction = directory_transaction(pool).await?;
    let found: Vec<(i64, Vec<u8>)> = sqlx::query_as(
        "SELECT signing_key_id, private_key FROM signing_keys
         WHERE substring(private_key FROM 1 FOR 8) = $1
         ORDER BY signing_key_id FOR NO KEY UPDATE SKIP LOCKED",
    )
    .bind(second.id().as_slice())
    .fetch_all(&mut *transaction)
    .await?;
    for (id, stored) in found {
        let context = sealing_context(id);
        let Ok(pem) = second.open(&stored, &context) else {
            done.unopened += 1;
            continue;
        };
        sqlx::query("UPDATE signing_keys SET private_key = $2 WHERE signing_key_id = $1")
            .bind(id)
            .bind(keys.seal(&pem, &context))
            .execute(&mut *transaction)
            .await?;
        done.sealed += 1;
    }
    let column = ("signing_keys", "private_key");
    done.left = key_replacement::count_under(&mut transaction, column, second).await?;
    transaction.commit().await?;
    Ok(done)
}

/// Seals again the API credential of `registration`, if it is sealed under
/// `second` and no other transaction holds its row.
async fn seal_api_credential(
    pool: &PgPool,
    keys: &SealingKeys,
    second: &SealingKey,
    registration: RegistrationId,
) -> Result<Pass, sqlx::Error> {
    let mut done = Pass::default();
    let mut transaction = registration_transaction(pool, registration).await?;
    let found: Option<(String, Vec<u8>)> = sqlx::query_as(
        "SELECT tenant_id, api_credential FROM registrations
         WHERE registration_id = $1 AND substring(api_credential FROM 1 FOR 8) = $2
         FOR NO KEY UPDATE SKIP LOCKED",
    )
    .bind(registration.0)
    .bind(second.id().as_slice())
    .fetch_optional(&mut *transaction)
    .await?;
    if let Some((tenant, stored)) = found {
        let context = api_credential_context(registration, &tenant);
        if let Ok(credential) = second.open(&stored, &context) {
            sqlx::query("UPDATE registrations SET api_credential = $2 WHERE registration_id = $1")
                .bind(registration.0)
                .bind(keys.seal(&credential, &context))
                .execute(&mut *transaction)
                .await?;
            done.sealed = 1;
        } else {
            done.unopened = 1;
        }
    }
    let column = ("registrations", "api_credential");
    done.left = key_replacement::count_under(&mut transaction, column, second).await?;
    transaction.commit().await?;
    Ok(done)
}

/// Records the first of `keys` in the place of a key that is lost, and
/// deletes the signing keys that none of `keys` opens, so that the tool
/// stores a new one when it starts, and returns how many. An API credential
/// stays unreadable until the operator gives another.
///
/// # Errors
///
/// Returns the database's error.
pub async fn replace_lost(pool: &PgPool, keys: &SealingKeys) -> Result<u64, sqlx::Error> {
    let readable: Vec<_> = keys.each().map(|key| key.id().to_vec()).collect();
    let mut transaction = directory_transaction(pool).await?;
    let deleted = sqlx::query(
        "DELETE FROM signing_keys WHERE substring(private_key FROM 1 FOR 8) <> ALL ($1)",
    )
    .bind(readable)
    .execute(&mut *transaction)
    .await?
    .rows_affected();
    secret_key::record(&mut transaction, keys.first()).await?;
    transaction.commit().await?;
    Ok(deleted)
}
