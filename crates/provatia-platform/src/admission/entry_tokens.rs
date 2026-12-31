//! Entry tokens: the secrets with which a candidate's browser follows its
//! entry, starts or takes its attempt once admitted, and reads its released
//! results. What each is good for is its standing, which the entry's
//! admission, refusal, and completion change. The module owns the table
//! `entry_tokens`.

use std::time::Duration;

use provatia_api::{new_secret, secret_digest, secret_owner};
use sqlx::PgConnection;
use time::OffsetDateTime;

use crate::id::{EntryId, ExaminationId, OrganizationId, resource};
use crate::queue::{self, Kind};

/// How long an entry token lasts from its issue.
pub(crate) const ENTRY_TOKEN_LIFETIME: Duration = Duration::from_hours(12);

provatia_api::named_values! {
    /// What an entry token is good for.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Standing(
        "a standing of an entry token",
        "What an entry token is good for."
    ) {
        /// Its browser waits for the entry's admission.
        Waiting = "waiting",
        /// Its browser was admitted, and starts or takes the attempt with it.
        Admitted = "admitted",
        /// Its access code was accepted with no attempt to wait for, as after
        /// the end of admission, so it reads the entry, its released results,
        /// and the result to choose.
        Reading = "reading",
        /// Nothing but to read so: the entry was refused while its browser
        /// waited, or its admission ended or it was withdrawn before its
        /// candidate started an attempt.
        Refused = "refused",
        /// Nothing but to read so: the entry's attempt was completed while
        /// its browser waited to be admitted to it, or by a move, or the
        /// entry was withdrawn afterwards.
        Completed = "completed",
        /// Nothing but to read so: the entry waits or goes on with a later
        /// one, of another browser, or its access code was replaced.
        Replaced = "replaced",
    }
}

provatia_api::named_values! {
    /// How an entry token ended.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum EntryTokenEnd("an end of an entry token", "How an entry token ended.") {
        /// Its entry was refused, or its admission ended or it was withdrawn
        /// before its candidate started an attempt.
        Refused = "refused",
        /// The entry's attempt was completed, while the entry token waited to
        /// be admitted to it or by a move to another examination, or the entry
        /// was withdrawn afterwards.
        Completed = "completed",
        /// The access code entered again, a readmission, or a new access code
        /// of the entry replaced it.
        Replaced = "replaced",
    }
}

impl Standing {
    /// How the entry token ended, if it has. It authorises no request then,
    /// and is kept until it expires to say so to its browser, which may
    /// have asked nothing at that moment.
    pub(crate) const fn end(self) -> Option<EntryTokenEnd> {
        match self {
            Self::Waiting | Self::Admitted | Self::Reading => None,
            Self::Refused => Some(EntryTokenEnd::Refused),
            Self::Completed => Some(EntryTokenEnd::Completed),
            Self::Replaced => Some(EntryTokenEnd::Replaced),
        }
    }
}

/// An entry token, without its secret.
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::FromRow)]
pub struct EntryToken {
    /// The entry it was issued for.
    #[sqlx(rename = "entry_id")]
    pub(crate) entry: EntryId,
    /// What it is good for.
    pub(crate) standing: Standing,
}

/// Issues an entry token of `entry`, of the organisation `organization`,
/// which `transaction` acts for, with `standing`, and returns its secret.
///
/// # Errors
///
/// Returns the database's error.
pub async fn insert(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    entry: EntryId,
    standing: Standing,
) -> Result<String, sqlx::Error> {
    let secret = new_secret(organization);
    let expires_at = sqlx::query_scalar(
        "INSERT INTO entry_tokens (organization_id, secret_digest, entry_id, standing, expires_at)
         VALUES ($1, $2, $3, $4, now() + make_interval(secs => $5))
         RETURNING expires_at",
    )
    .bind(organization)
    .bind(secret_digest(&secret))
    .bind(entry)
    .bind(standing)
    .bind(ENTRY_TOKEN_LIFETIME.as_secs_f64())
    .fetch_one(&mut *transaction)
    .await?;
    queue::insert(transaction, Kind::ExpiredRecords, expires_at).await?;
    Ok(secret)
}

/// The entry token `secret`, or `None` when it is none or has expired.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load(
    transaction: &mut PgConnection,
    secret: &str,
) -> Result<Option<EntryToken>, sqlx::Error> {
    sqlx::query_as(
        "SELECT entry_id, standing FROM entry_tokens
         WHERE secret_digest = $1 AND expires_at > now()",
    )
    .bind(secret_digest(secret))
    .fetch_optional(transaction)
    .await
}

/// The entry token `secret`, or `None` when it is none or has expired, which
/// holds the attempt its browser takes from then on if it is admitted. Its
/// entry is locked first, as by whatever ends its tokens.
pub(crate) async fn load_holding(
    transaction: &mut PgConnection,
    secret: &str,
) -> Result<Option<EntryToken>, sqlx::Error> {
    sqlx::query_as(
        "WITH entry AS (
             SELECT entry_id FROM entries
             WHERE entry_id = (SELECT entry_id FROM entry_tokens WHERE secret_digest = $1)
             FOR NO KEY UPDATE
         )
         UPDATE entry_tokens AS token SET holds_attempt = token.standing = 'admitted'
         FROM entry
         WHERE token.entry_id = entry.entry_id
           AND token.secret_digest = $1 AND token.expires_at > now()
         RETURNING token.entry_id, token.standing",
    )
    .bind(secret_digest(secret))
    .fetch_optional(transaction)
    .await
}

/// Ends as replaced each entry token of `entry` that has not ended, but the
/// one that holds its open attempt if `holder_stays`.
pub(crate) async fn replace(
    transaction: &mut PgConnection,
    entry: EntryId,
    holder_stays: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE entry_tokens SET standing = 'replaced'
         WHERE entry_id = $1 AND standing IN ('waiting', 'admitted', 'reading')
           AND NOT ($2 AND holds_attempt)",
    )
    .bind(entry)
    .bind(holder_stays)
    .execute(transaction)
    .await?;
    Ok(())
}

/// Gives the entry token of each of `entries` with the standing `from`, if
/// any, the standing `to`.
pub(crate) async fn update_standing(
    transaction: &mut PgConnection,
    entries: &[EntryId],
    from: Standing,
    to: Standing,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE entry_tokens SET standing = $3 WHERE entry_id = ANY($1) AND standing = $2")
        .bind(entries)
        .bind(from)
        .bind(to)
        .execute(transaction)
        .await?;
    Ok(())
}

/// The entries of `examination`, of the organisation `transaction` acts
/// for, that a browser may be following: those with an entry token.
pub(crate) async fn list_followed(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Vec<EntryId>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT DISTINCT token.entry_id FROM entries AS entry
         JOIN entry_tokens AS token USING (organization_id, entry_id)
         WHERE entry.examination_id = $1",
    )
    .bind(examination)
    .fetch_all(transaction)
    .await
}

/// Deletes the expired entry tokens of the organisation `transaction` acts
/// for.
pub(crate) async fn delete_expired(transaction: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM entry_tokens WHERE expires_at <= now()")
        .execute(transaction)
        .await?;
    Ok(())
}

/// When the first of the entry tokens of the organisation `transaction` acts
/// for expires, or `None` when it has none.
pub(crate) async fn load_first_expiry(
    transaction: &mut PgConnection,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar("SELECT min(expires_at) FROM entry_tokens")
        .fetch_one(transaction)
        .await
}

/// The organisation the entry token `secret` names, if it is written as
/// one is issued.
pub(crate) fn organization_of(secret: &str) -> Option<OrganizationId> {
    secret_owner::<resource::Organization>(secret)
}
