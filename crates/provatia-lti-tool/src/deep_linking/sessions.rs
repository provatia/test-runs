//! The deep linking sessions, each of a request whose user chooses in the
//! picker, kept under a random identifier that the picker's URL carries.

use std::time::Duration;

use reqwest::Url;
use sqlx::PgPool;
use sqlx::types::Uuid;

use crate::binding::Binding;
use crate::database::{directory_transaction, registration_transaction};
use crate::deep_links;
use crate::id::{DeepLinkId, RegistrationId};
use crate::pages::strings::Locale;

/// How long a user has to choose: an instructor browses the picker for
/// minutes, and a session older than this is refused and deleted.
pub(super) const LIFETIME: Duration = Duration::from_hours(1);

/// A deep linking request the tool accepted, kept for [`LIFETIME`], its
/// user's choice too, so that a choice posted again finds it.
#[derive(Debug)]
pub(super) struct Session {
    /// The registration of the learning platform that sent it.
    pub(super) registration_id: RegistrationId,
    /// The deployment it was sent for.
    pub(super) deployment_id: String,
    /// Where the browser posts the response.
    pub(super) return_url: Url,
    /// The request's `data`, which the response returns.
    pub(super) data: Option<String>,
    /// The language of its user's pages.
    pub(super) locale: Locale,
    /// The deep link its response returned, once its user has chosen.
    pub(super) deep_link: Option<DeepLinkId>,
}

/// Deletes the sessions of every learning platform older than [`LIFETIME`],
/// which the picker refuses.
///
/// # Errors
///
/// Returns a failure of the database.
pub(crate) async fn delete_expired(pool: &PgPool) -> Result<(), sqlx::Error> {
    let mut transaction = directory_transaction(pool).await?;
    sqlx::query(
        "DELETE FROM deep_linking_sessions WHERE created_at < now() - make_interval(secs => $1)",
    )
    .bind(LIFETIME.as_secs_f64())
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await
}

/// Stores `session` under `id`.
///
/// # Errors
///
/// Returns a failure of the database.
pub(super) async fn insert(pool: &PgPool, id: &str, session: &Session) -> Result<(), sqlx::Error> {
    let mut transaction = registration_transaction(pool, session.registration_id).await?;
    sqlx::query(
        "INSERT INTO deep_linking_sessions
             (session_id, registration_id, deployment_id, return_url, data, locale)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(id)
    .bind(session.registration_id.0)
    .bind(&session.deployment_id)
    .bind(session.return_url.as_str())
    .bind(session.data.as_deref())
    .bind(session.locale)
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await
}

/// The session `id`, if it is stored and younger than [`LIFETIME`], ended or
/// not, which the directory finds by the identifier.
///
/// # Errors
///
/// Returns a failure of the database, or a stored return URL that does not
/// parse.
pub(super) async fn load(pool: &PgPool, id: &str) -> Result<Option<Session>, sqlx::Error> {
    let mut transaction = directory_transaction(pool).await?;
    let row: Option<SessionRow> = sqlx::query_as(
        "SELECT registration_id, deployment_id, return_url, data, locale, deep_link_id
         FROM deep_linking_sessions
         WHERE session_id = $1 AND created_at >= now() - make_interval(secs => $2)",
    )
    .bind(id)
    .bind(LIFETIME.as_secs_f64())
    .fetch_optional(&mut *transaction)
    .await?;
    transaction.commit().await?;
    row.map(SessionRow::into_session).transpose()
}

/// Ends the session `id`, whose user has chosen `binding` for the learning
/// platform of `registration_id`: stores the deep link its response returns,
/// so that it returns no other. Returns that deep link, or the one of an
/// earlier choice, or `None` when the session is no longer stored.
///
/// # Errors
///
/// Returns a failure of the database.
pub(super) async fn update(
    pool: &PgPool,
    id: &str,
    registration_id: RegistrationId,
    binding: &Binding,
) -> Result<Option<DeepLinkId>, sqlx::Error> {
    let mut transaction = registration_transaction(pool, registration_id).await?;
    // Waits for a choice made at the same time.
    let chosen: Option<Option<Uuid>> = sqlx::query_scalar(
        "SELECT deep_link_id FROM deep_linking_sessions WHERE session_id = $1 FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *transaction)
    .await?;
    let Some(None) = chosen else {
        return Ok(chosen.flatten().map(DeepLinkId::from));
    };
    let deep_link = deep_links::insert(&mut *transaction, registration_id, binding).await?;
    sqlx::query("UPDATE deep_linking_sessions SET deep_link_id = $2 WHERE session_id = $1")
        .bind(id)
        .bind(deep_link.uuid())
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(Some(deep_link))
}

/// A session as its row reads.
#[derive(sqlx::FromRow)]
struct SessionRow {
    registration_id: i64,
    deployment_id: String,
    return_url: String,
    data: Option<String>,
    locale: Locale,
    deep_link_id: Option<Uuid>,
}

impl SessionRow {
    fn into_session(self) -> Result<Session, sqlx::Error> {
        let return_url =
            Url::parse(&self.return_url).map_err(|error| sqlx::Error::Decode(Box::new(error)))?;
        Ok(Session {
            registration_id: RegistrationId(self.registration_id),
            deployment_id: self.deployment_id,
            return_url,
            data: self.data,
            locale: self.locale,
            deep_link: self.deep_link_id.map(DeepLinkId::from),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use provatia_lti_tool_testing::{DEPLOYMENT_ID, Installation};

    #[tokio::test]
    async fn expired_sessions_of_every_learning_platform_are_deleted() {
        let tool = Installation::start("http://kernel.invalid").await;
        let pool = &tool.database.pool;
        tool.register_platform("pvk_ten_01m92pkxq2ebc9va3d6mefk9v4_0000000000000000000000000000000000000000000000000000000000000000").await;
        sqlx::query(
            "INSERT INTO deep_linking_sessions
                 (session_id, registration_id, deployment_id, return_url, locale, created_at)
             SELECT session.id, registration_id, $1, 'https://platform.example/return', 'en',
                    now() - session.age
             FROM registrations, (VALUES ('expired', interval '61 minutes'),
                                         ('open', interval '59 minutes'))
                                 AS session (id, age)",
        )
        .bind(DEPLOYMENT_ID)
        .execute(pool)
        .await
        .expect("the sessions");
        delete_expired(pool).await.expect("the deletion");
        let sessions: Vec<String> =
            sqlx::query_scalar("SELECT session_id FROM deep_linking_sessions")
                .fetch_all(pool)
                .await
                .expect("the sessions");
        assert_eq!(sessions, ["open"]);
    }
}
