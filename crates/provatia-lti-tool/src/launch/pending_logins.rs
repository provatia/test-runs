//! The logins the tool has begun and not completed.

use std::time::Duration;

use provatia_lti::PendingLogin;
use sqlx::PgPool;

use crate::database::{directory_transaction, registration_transaction};
use crate::id::RegistrationId;

/// How long a learning platform has to answer an authentication request.
pub(super) const LIFETIME: Duration = Duration::from_mins(10);

/// The maximum number of logins of one registration that wait at once,
/// which "Waiting logins are bounded" in `specs/lti/messages` sets and
/// derives: it keeps a flood of unauthenticated login initiations from
/// growing the table without refusing a launch the kernel could serve.
const MAX_WAITING: i64 = 100_000;

/// A login that waits for its launch, as the launch's page needs it.
#[derive(Debug)]
pub(super) struct WaitingLogin {
    /// The registration of the learning platform it was begun for.
    pub(super) registration_id: RegistrationId,
    /// The frame whose postMessage storage keeps its state beside the
    /// cookie, if the learning platform offered one.
    pub(super) storage_target: Option<String>,
}

/// Deletes the logins of every learning platform older than [`LIFETIME`],
/// which no launch takes out.
///
/// # Errors
///
/// Returns a failure of the database.
pub(crate) async fn delete_expired(pool: &PgPool) -> Result<(), sqlx::Error> {
    let mut transaction = directory_transaction(pool).await?;
    sqlx::query("DELETE FROM pending_logins WHERE created_at < now() - make_interval(secs => $1)")
        .bind(LIFETIME.as_secs_f64())
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await
}

/// Stores `login`, begun for the learning platform of `registration_id`
/// with its state kept in the postMessage storage of `storage_target` too,
/// if any, unless [`MAX_WAITING`] logins of it wait.
/// Returns whether it was stored.
///
/// # Errors
///
/// Returns a failure of the database.
pub(super) async fn insert(
    pool: &PgPool,
    registration_id: RegistrationId,
    login: &PendingLogin,
    storage_target: Option<&str>,
) -> Result<bool, sqlx::Error> {
    let mut transaction = registration_transaction(pool, registration_id).await?;
    // Logins of one registration are counted and stored one at a time, so
    // concurrent ones cannot pass the bound together.
    sqlx::query("SELECT 1 FROM registrations WHERE registration_id = $1 FOR NO KEY UPDATE")
        .bind(registration_id.0)
        .execute(&mut *transaction)
        .await?;
    let stored = sqlx::query(
        "INSERT INTO pending_logins (state, nonce, registration_id, storage_target)
         SELECT $1, $2, $3, $5
         WHERE (SELECT count(*) FROM pending_logins
                WHERE registration_id = $3
                  AND created_at >= now() - make_interval(secs => $6)) < $4",
    )
    .bind(&login.state)
    .bind(&login.nonce)
    .bind(registration_id.0)
    .bind(MAX_WAITING)
    .bind(storage_target)
    .bind(LIFETIME.as_secs_f64())
    .execute(&mut *transaction)
    .await?
    .rows_affected()
        == 1;
    transaction.commit().await?;
    Ok(stored)
}

/// The login begun with `state`, if it is stored and younger than
/// [`LIFETIME`], which the directory finds by the state.
///
/// # Errors
///
/// Returns a failure of the database.
pub(super) async fn load(pool: &PgPool, state: &str) -> Result<Option<WaitingLogin>, sqlx::Error> {
    let mut transaction = directory_transaction(pool).await?;
    let row: Option<(i64, Option<String>)> = sqlx::query_as(
        "SELECT registration_id, storage_target FROM pending_logins
         WHERE state = $1 AND created_at >= now() - make_interval(secs => $2)",
    )
    .bind(state)
    .bind(LIFETIME.as_secs_f64())
    .fetch_optional(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(row.map(|(registration_id, storage_target)| WaitingLogin {
        registration_id: RegistrationId(registration_id),
        storage_target,
    }))
}

/// Deletes and returns the login begun with `state`, if it is stored and
/// younger than [`LIFETIME`], so that it is completed at most once. The
/// directory takes it out by the state, before the registration is known.
///
/// # Errors
///
/// Returns a failure of the database.
pub(super) async fn delete(
    pool: &PgPool,
    state: &str,
) -> Result<Option<(RegistrationId, PendingLogin)>, sqlx::Error> {
    let mut transaction = directory_transaction(pool).await?;
    let deleted: Option<(i64, String, String)> = sqlx::query_as(
        "DELETE FROM pending_logins
         WHERE state = $1 AND created_at >= now() - make_interval(secs => $2)
         RETURNING registration_id, state, nonce",
    )
    .bind(state)
    .bind(LIFETIME.as_secs_f64())
    .fetch_optional(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(deleted.map(|(registration_id, state, nonce)| {
        (
            RegistrationId(registration_id),
            PendingLogin { state, nonce },
        )
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use provatia_lti_tool_testing::Installation;

    #[tokio::test]
    async fn expired_logins_of_every_learning_platform_are_deleted() {
        let tool = Installation::start("http://kernel.invalid").await;
        let pool = &tool.database.pool;
        tool.register_platform("pvk_ten_01m92pkxq2ebc9va3d6mefk9v4_0000000000000000000000000000000000000000000000000000000000000000").await;
        sqlx::query(
            "INSERT INTO pending_logins (state, nonce, registration_id, created_at)
             SELECT login.state, login.nonce, registration_id, now() - login.age
             FROM registrations, (VALUES ('expired', 'n-1', interval '11 minutes'),
                                         ('waiting', 'n-2', interval '9 minutes'))
                                 AS login (state, nonce, age)",
        )
        .execute(pool)
        .await
        .expect("the logins");
        delete_expired(pool).await.expect("the deletion");
        let states: Vec<String> = sqlx::query_scalar("SELECT state FROM pending_logins")
            .fetch_all(pool)
            .await
            .expect("the logins");
        assert_eq!(states, ["waiting"]);
    }
}
