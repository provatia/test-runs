//! Staff sessions. A sign-in of an active staff member with an email address,
//! its password, and a one-time password starts one, and so does the code
//! that completes their enrolment through a sign-in link. It ends 1 hour
//! after its last request, counted to the minute; 12 hours after it started;
//! at sign-out; when another starts in the browser that holds it; when its
//! staff member ends it from another; at their reset, their deactivation, or
//! a change of their email address; and at a change of the password made in
//! another.
//!
//! A change of who signs in needs the password and a one-time password within
//! [`CONFIRMATION_VALIDITY`]: those of the start, or of a confirmation since,
//! which gives the staff session another secret, so that a cookie stolen
//! before it is worth nothing after.
//!
//! A sign-in that is not accepted fails alike whatever was wrong, and no
//! sooner than [`REFUSAL_TIME`], so that neither the answer nor its time shows
//! which addresses are staff members'.

use std::fmt;
use std::time::Duration;

use provatia_api::{PageRequest, new_secret, secret_digest, secret_owner};
use provatia_service::sealing::{OpenError, SealingKeys};
use sqlx::{PgConnection, PgPool};
use thiserror::Error;
use time::OffsetDateTime;
use tokio::time::Instant;

use super::device_cookies::{self, Counted};
use super::passwords::{self, HashError, Hashing, Password, Turn};
use super::totp::{self, TotpSecret};
use super::{EmailAddress, EmailAddressError};
use crate::database::organization_transaction;
use crate::id::{OrganizationId, StaffMemberId, StaffSessionId, resource};
use crate::queue::{self, Kind};
use crate::records::{self, Actor, AuditRecord};

/// How long a staff session lasts without a request: the most that NIST SP
/// 800-63B-4, section 2, gives at AAL2.
pub(crate) const IDLE_TIMEOUT: Duration = Duration::from_hours(1);
/// How long a staff session lasts in all: one working day, of the 24 hours
/// that the same section gives at most.
pub(crate) const LIFETIME: Duration = Duration::from_hours(12);
/// How long a password and a one-time password given in a staff session
/// confirm who its staff member is, which OWASP ASVS 5.0.0, 7.5.1 and 7.5.2,
/// asks for without a time. Chosen: long enough to add ten colleagues, and
/// shorter than an unattended session.
pub(crate) const CONFIRMATION_VALIDITY: Duration = Duration::from_mins(10);
/// The longest `User-Agent` header kept of a sign-in, in bytes. Chosen, not
/// measured.
const MAX_USER_AGENT_BYTES: usize = 512;
/// How old the recorded last request of a staff session grows before
/// another is recorded, so that a screen that asks each few seconds writes
/// once a minute. The session ends earlier by at most as much.
const RECORDING_INTERVAL: Duration = Duration::from_mins(1);
/// The least time a sign-in that is not accepted takes: several times that of
/// a hash and of the statements a staff member's address costs beside it.
/// Chosen, not measured.
pub const REFUSAL_TIME: Duration = Duration::from_millis(500);

/// What proves who a staff member is. Its `Debug` form shows none of it.
#[derive(Clone, Copy)]
pub struct Credentials<'a> {
    /// The password.
    pub password: &'a str,
    /// The one-time password.
    pub code: &'a str,
    /// The cookie of the device cookies the browser presented, if any, which
    /// names the count a failure adds to.
    pub device_cookie: Option<&'a str>,
}

impl fmt::Debug for Credentials<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Credentials(..)")
    }
}

/// The secrets of a sign-in accepted: of the staff session it started, and
/// of the device cookies the browser holds from then on.
pub struct Started {
    /// The staff session's secret.
    pub(crate) session: String,
    /// The cookie of the staff member's new device cookie, and of those of
    /// others that the browser presented.
    pub(crate) device_cookie: String,
}

impl fmt::Debug for Started {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Started(..)")
    }
}

/// The staff member of a staff session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignedIn {
    /// Their organisation.
    pub organization: OrganizationId,
    /// The staff member.
    pub staff_member: StaffMemberId,
}

/// A staff member who gave their password and a one-time password, as
/// [`reauthenticate`] found: the time step of the code, which a change
/// records as used, the password hash that the password was checked against,
/// which a change requires to be the stored one still, and the count that the
/// failures before added to. Its `Debug` form names the staff member alone.
pub struct Reauthenticated {
    staff_member: StaffMemberId,
    count: device_cookies::Count,
    step: i64,
    password_hash: String,
}

impl fmt::Debug for Reauthenticated {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Reauthenticated")
            .field("staff_member", &self.staff_member)
            .finish_non_exhaustive()
    }
}

/// Starts a staff session for the staff member with `email_address`,
/// compared without regard to case, who gives `credentials`, whose code is
/// checked at the time step `step` with the secret sealed under `key`, and
/// returns its secret and that of the device cookie the browser is given. A
/// sign-in that is not accepted takes at least [`REFUSAL_TIME`]. Its password
/// is hashed in a turn of `hashing`. The staff session keeps what its browser
/// says of itself, `user_agent`.
///
/// # Errors
///
/// Returns that the sign-in is not accepted, or why it could not be
/// checked.
pub async fn sign_in(
    pool: &PgPool,
    key: &SealingKeys,
    hashing: &Hashing,
    email_address: &str,
    credentials: &Credentials<'_>,
    step: u64,
    user_agent: Option<&str>,
) -> Result<Started, SignInError> {
    let answered_from = Instant::now() + REFUSAL_TIME;
    let started = start_for(
        pool,
        key,
        hashing,
        email_address,
        credentials,
        step,
        user_agent,
    )
    .await;
    if matches!(&started, Err(SignInError::Failed)) {
        tokio::time::sleep_until(answered_from).await;
    }
    started
}

/// [`sign_in`], whatever the time it takes.
async fn start_for(
    pool: &PgPool,
    key: &SealingKeys,
    hashing: &Hashing,
    email_address: &str,
    credentials: &Credentials<'_>,
    step: u64,
    user_agent: Option<&str>,
) -> Result<Started, SignInError> {
    // Text that is no email address is no staff member's.
    let found = match email_address.parse::<EmailAddress>() {
        Ok(address) => super::load_by_email_address(pool, &address)
            .await?
            .map(|found| (address, found)),
        Err(EmailAddressError) => None,
    };
    let Some((address, (organization, staff_member))) = found else {
        let turn = hashing.turn().await?;
        return Err(refuse_hashing(turn, credentials).await);
    };
    let member = SignedIn {
        organization,
        staff_member,
    };
    let checked = reauthenticate(pool, key, hashing, member, credentials, step).await?;
    let started = start(pool, member, &address, credentials, &checked, user_agent).await;
    if matches!(&started, Err(SignInError::Failed)) {
        record_failure(pool, member).await?;
    }
    started
}

/// The refusal of `credentials` that are not checked, once their password is
/// hashed in `turn`, so that it takes as long as a check does.
async fn refuse_hashing(turn: Turn, credentials: &Credentials<'_>) -> SignInError {
    match passwords::matches(turn, credentials.password.to_owned(), None).await {
        Ok(_) => SignInError::Failed,
        Err(error) => SignInError::Hash(error),
    }
}

/// Writes the audit record of a password or a code of `member` that was not
/// accepted.
async fn record_failure(pool: &PgPool, member: SignedIn) -> Result<(), sqlx::Error> {
    let mut transaction = organization_transaction(pool, member.organization).await?;
    record(&mut transaction, member, "staff.sign_in_failed").await?;
    transaction.commit().await
}

/// Writes the audit record of `action`, a sign-in's, of `member`, who is
/// its actor and its resource, in the organisation `transaction` acts for.
async fn record(
    transaction: &mut PgConnection,
    member: SignedIn,
    action: &'static str,
) -> Result<(), sqlx::Error> {
    records::write(
        transaction,
        member.organization,
        Actor::StaffMember(member.staff_member),
        &[AuditRecord::new(action, &member.staff_member)],
        &[],
    )
    .await
}

/// Starts a staff session for `member`, who gave `address` and
/// `credentials`, as `checked` proves, records the code as used, ends the
/// count, and gives the browser, which says `user_agent` of itself, a new
/// device cookie.
async fn start(
    pool: &PgPool,
    member: SignedIn,
    address: &EmailAddress,
    credentials: &Credentials<'_>,
    checked: &Reauthenticated,
    user_agent: Option<&str>,
) -> Result<Started, SignInError> {
    let mut transaction = organization_transaction(pool, member.organization).await?;
    use_code(&mut transaction, checked, Some(address)).await?;
    device_cookies::delete_counted(&mut transaction, member.staff_member, &checked.count).await?;
    let device =
        device_cookies::insert(&mut transaction, member.organization, member.staff_member).await?;
    record(&mut transaction, member, "staff.sign_in").await?;
    let session = insert(&mut transaction, member, user_agent).await?;
    transaction.commit().await?;
    Ok(Started {
        session,
        device_cookie: device_cookies::cookie_with(
            &device,
            credentials.device_cookie,
            Some(&checked.count),
        ),
    })
}

/// Stores a staff session of `member`, who has proved who they are and is
/// active, and whose organisation `transaction` acts for, in a browser that
/// says `user_agent` of itself, and returns its secret. Its sign-in is
/// recorded by the caller.
pub(crate) async fn insert(
    transaction: &mut PgConnection,
    member: SignedIn,
    user_agent: Option<&str>,
) -> Result<String, sqlx::Error> {
    let secret = new_secret(member.organization);
    let started_at: OffsetDateTime = sqlx::query_scalar(
        "INSERT INTO staff_sessions
         (staff_session_id, organization_id, staff_member_id, secret_digest, user_agent)
         VALUES ($1, $2, $3, $4, $5)
         RETURNING started_at",
    )
    .bind(StaffSessionId::generate())
    .bind(member.organization)
    .bind(member.staff_member)
    .bind(secret_digest(&secret))
    .bind(
        user_agent
            .map(|user_agent| &user_agent[..user_agent.floor_char_boundary(MAX_USER_AGENT_BYTES)]),
    )
    .fetch_one(&mut *transaction)
    .await?;
    queue::insert(transaction, Kind::ExpiredRecords, started_at + IDLE_TIMEOUT).await?;
    Ok(secret)
}

/// Checks `credentials`, at the time step `step`, against the password and
/// the two-step verification secret, sealed under `key`, of `member`, and
/// returns the proof that they gave both. The code is recorded as used only
/// by the change the proof is given to.
///
/// Once it has a turn of `hashing`, without which it counts as no failure, the
/// check takes its place in the count of the device cookie presented, or of
/// the browsers that present none, before the password is looked at; while
/// the count is refused, the check fails as one of a wrong password does. A
/// check that fails is recorded in the audit trail, as is the first refused
/// in each period.
///
/// # Errors
///
/// Returns that either is wrong, that the count is refused, or that `member`
/// has not enrolled, or why they could not be checked.
pub async fn reauthenticate(
    pool: &PgPool,
    key: &SealingKeys,
    hashing: &Hashing,
    member: SignedIn,
    credentials: &Credentials<'_>,
    step: u64,
) -> Result<Reauthenticated, SignInError> {
    let turn = hashing.turn().await?;
    let mut transaction = organization_transaction(pool, member.organization).await?;
    let counted = device_cookies::update_failed_sign_ins(
        &mut transaction,
        member.organization,
        member.staff_member,
        credentials.device_cookie,
    )
    .await?;
    if let Counted::Refused { first: true } = counted {
        record(&mut transaction, member, "staff.sign_in_refused").await?;
    }
    transaction.commit().await?;
    let Counted::Taken(count) = counted else {
        return Err(refuse_hashing(turn, credentials).await);
    };
    let checked = check(pool, key, turn, member, credentials, step, count).await;
    if matches!(&checked, Err(SignInError::Failed)) {
        record_failure(pool, member).await?;
    }
    checked
}

/// What a change of the password of `member` to `password` needs: the proof
/// [`reauthenticate`] gives, and the hash of `password`. The hash comes first,
/// since a change without a turn for it counts as no failure, and the proof
/// takes a place in the count.
///
/// # Errors
///
/// As [`reauthenticate`].
pub async fn check_password_change(
    pool: &PgPool,
    key: &SealingKeys,
    hashing: &Hashing,
    member: SignedIn,
    credentials: &Credentials<'_>,
    step: u64,
    password: Password,
) -> Result<(Reauthenticated, String), SignInError> {
    let hash = password.hash(hashing).await?;
    let checked = reauthenticate(pool, key, hashing, member, credentials, step).await?;
    Ok((checked, hash))
}

/// [`reauthenticate`], once the check has its place in `count`.
async fn check(
    pool: &PgPool,
    key: &SealingKeys,
    turn: Turn,
    member: SignedIn,
    credentials: &Credentials<'_>,
    step: u64,
    count: device_cookies::Count,
) -> Result<Reauthenticated, SignInError> {
    let stored = stored_secrets(pool, member).await?;
    let hash = stored
        .as_ref()
        .and_then(|secrets| secrets.password_hash.clone());
    let password_matches = passwords::matches(turn, credentials.password.to_owned(), hash).await?;
    let Some(secrets) = stored.filter(|_| password_matches) else {
        return Err(SignInError::Failed);
    };
    let (Some(password_hash), Some(sealed), Some(last_step)) = (
        secrets.password_hash,
        secrets.totp_secret,
        secrets.totp_last_step,
    ) else {
        return Err(SignInError::Failed);
    };
    let opened = key
        .open(
            &sealed,
            &totp::sealing_context(member.organization, member.staff_member),
        )
        .map_err(SignInError::Sealed)?;
    let totp_secret = TotpSecret::from_bytes(&opened).ok_or(SignInError::Unreadable)?;
    let step = totp_secret
        .accepted_step(credentials.code, step, u64::try_from(last_step).ok())
        .and_then(|step| i64::try_from(step).ok())
        .ok_or(SignInError::Failed)?;
    Ok(Reauthenticated {
        staff_member: member.staff_member,
        count,
        step,
        password_hash,
    })
}

/// Records that the staff member who gave their password and a code in
/// `checked` confirmed who they are in their staff session `session`, of
/// `organization`, which `transaction` acts for: records the code as used,
/// starts the count of failures again, and returns the secret the staff
/// session has from then on, in place of its former one.
///
/// # Errors
///
/// Returns that the code was used or the staff session ended meanwhile, or
/// the database's error.
pub(crate) async fn confirm(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    checked: &Reauthenticated,
    session: StaffSessionId,
) -> Result<String, SignInError> {
    use_code(transaction, checked, None).await?;
    device_cookies::update_accepted(transaction, checked.staff_member, &checked.count).await?;
    let secret = new_secret(organization);
    let renewed = sqlx::query(
        "UPDATE staff_sessions SET secret_digest = $3, confirmed_at = now()
         WHERE staff_session_id = $1 AND staff_member_id = $2",
    )
    .bind(session)
    .bind(checked.staff_member)
    .bind(secret_digest(&secret))
    .execute(transaction)
    .await?;
    if renewed.rows_affected() == 1 {
        Ok(secret)
    } else {
        Err(SignInError::Failed)
    }
}

/// Whether the staff member of the staff session `session`, of the
/// organisation `transaction` acts for, signed in with it or confirmed who
/// they are in it within [`CONFIRMATION_VALIDITY`].
pub(crate) async fn is_confirmed(
    transaction: &mut PgConnection,
    session: StaffSessionId,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT FROM staff_sessions
             WHERE staff_session_id = $1 AND confirmed_at > now() - make_interval(secs => $2)
         )",
    )
    .bind(session)
    .bind(CONFIRMATION_VALIDITY.as_secs_f64())
    .fetch_one(transaction)
    .await
}

/// Stores `hash` as the password of the staff member who gave their
/// password and a code in `checked`, confirms their staff session `session`
/// as [`confirm`] does, whose new secret it returns, and ends every other of
/// theirs.
///
/// # Errors
///
/// As [`confirm`].
pub async fn change_password(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    checked: &Reauthenticated,
    hash: &str,
    session: StaffSessionId,
) -> Result<String, SignInError> {
    let secret = confirm(transaction, organization, checked, session).await?;
    sqlx::query("UPDATE staff_members SET password_hash = $2 WHERE staff_member_id = $1")
        .bind(checked.staff_member)
        .bind(hash)
        .execute(&mut *transaction)
        .await?;
    delete_others(transaction, checked.staff_member, session).await?;
    Ok(secret)
}

/// The staff session of `secret` and its staff member, or `None` when `secret`
/// is no staff session or the session has ended. The session's last request
/// becomes now when the one recorded is a minute old.
///
/// # Errors
///
/// Returns the database's error.
pub async fn authenticate(
    pool: &PgPool,
    secret: &str,
) -> Result<Option<(StaffSessionId, SignedIn)>, sqlx::Error> {
    let Some(organization) = secret_owner::<resource::Organization>(secret) else {
        return Ok(None);
    };
    let mut transaction = organization_transaction(pool, organization).await?;
    let found: Option<(StaffSessionId, StaffMemberId)> = sqlx::query_as(
        "WITH session AS (
             SELECT staff_session_id, staff_member_id FROM staff_sessions
             WHERE secret_digest = $1
               AND last_request_at > now() - make_interval(secs => $2)
               AND started_at > now() - make_interval(secs => $3)
         ), recorded AS (
             UPDATE staff_sessions SET last_request_at = now()
             WHERE secret_digest = $1
               AND last_request_at <= now() - make_interval(secs => $4)
               AND EXISTS (SELECT FROM session)
         )
         SELECT staff_session_id, staff_member_id FROM session",
    )
    .bind(secret_digest(secret))
    .bind(IDLE_TIMEOUT.as_secs_f64())
    .bind(LIFETIME.as_secs_f64())
    .bind(RECORDING_INTERVAL.as_secs_f64())
    .fetch_optional(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(found.map(|(session, staff_member)| {
        let signed_in = SignedIn {
            organization,
            staff_member,
        };
        (session, signed_in)
    }))
}

/// A staff session as its staff member sees it.
#[derive(Debug, sqlx::FromRow)]
pub(crate) struct OwnSession {
    /// Its identifier.
    #[sqlx(rename = "staff_session_id")]
    pub(crate) id: StaffSessionId,
    /// When its staff member signed in.
    pub(crate) started_at: OffsetDateTime,
    /// When it made its last request, up to a minute before it did.
    pub(crate) last_request_at: OffsetDateTime,
    /// What the browser said of itself at the sign-in, if anything.
    pub(crate) user_agent: Option<String>,
}

/// A page of the staff sessions of `staff_member`, of the organisation
/// `transaction` acts for, that have not ended, oldest first.
pub(crate) async fn list(
    transaction: &mut PgConnection,
    staff_member: StaffMemberId,
    page: PageRequest,
) -> Result<Vec<OwnSession>, sqlx::Error> {
    sqlx::query_as(
        "SELECT staff_session_id, started_at, last_request_at, user_agent FROM staff_sessions
         WHERE staff_member_id = $1 AND staff_session_id > $2
           AND last_request_at > now() - make_interval(secs => $3)
           AND started_at > now() - make_interval(secs => $4)
         ORDER BY staff_session_id LIMIT $5",
    )
    .bind(staff_member)
    .bind(page.after().unwrap_or_default())
    .bind(IDLE_TIMEOUT.as_secs_f64())
    .bind(LIFETIME.as_secs_f64())
    .bind(page.rows_to_fetch())
    .fetch_all(transaction)
    .await
}

/// Ends the staff session `session` of `staff_member`, of the organisation
/// `transaction` acts for, and returns whether it had not ended.
pub(crate) async fn delete_own(
    transaction: &mut PgConnection,
    staff_member: StaffMemberId,
    session: StaffSessionId,
) -> Result<bool, sqlx::Error> {
    let ended = sqlx::query(
        "DELETE FROM staff_sessions
         WHERE staff_member_id = $1 AND staff_session_id = $2
           AND last_request_at > now() - make_interval(secs => $3)
           AND started_at > now() - make_interval(secs => $4)",
    )
    .bind(staff_member)
    .bind(session)
    .bind(IDLE_TIMEOUT.as_secs_f64())
    .bind(LIFETIME.as_secs_f64())
    .execute(transaction)
    .await?;
    Ok(ended.rows_affected() == 1)
}

/// Ends the staff sessions of `staff_member`, of the organisation
/// `transaction` acts for, but `kept`, and returns those that had not ended.
pub(crate) async fn delete_others(
    transaction: &mut PgConnection,
    staff_member: StaffMemberId,
    kept: StaffSessionId,
) -> Result<Vec<StaffSessionId>, sqlx::Error> {
    sqlx::query_scalar(
        "DELETE FROM staff_sessions
         WHERE staff_member_id = $1 AND staff_session_id <> $2
           AND last_request_at > now() - make_interval(secs => $3)
           AND started_at > now() - make_interval(secs => $4)
         RETURNING staff_session_id",
    )
    .bind(staff_member)
    .bind(kept)
    .bind(IDLE_TIMEOUT.as_secs_f64())
    .bind(LIFETIME.as_secs_f64())
    .fetch_all(transaction)
    .await
}

/// Deletes the staff sessions of the organisation `transaction` acts for
/// that have ended by [`IDLE_TIMEOUT`] or [`LIFETIME`].
pub(crate) async fn delete_expired(transaction: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM staff_sessions
         WHERE last_request_at <= now() - make_interval(secs => $1)
            OR started_at <= now() - make_interval(secs => $2)",
    )
    .bind(IDLE_TIMEOUT.as_secs_f64())
    .bind(LIFETIME.as_secs_f64())
    .execute(transaction)
    .await?;
    Ok(())
}

/// When the first of the staff sessions of the organisation `transaction` acts
/// for expires, or `None` when it has none.
pub(crate) async fn load_first_expiry(
    transaction: &mut PgConnection,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT min(least(last_request_at + make_interval(secs => $1),
                          started_at + make_interval(secs => $2)))
         FROM staff_sessions",
    )
    .bind(IDLE_TIMEOUT.as_secs_f64())
    .bind(LIFETIME.as_secs_f64())
    .fetch_one(transaction)
    .await
}

/// Ends the staff session of `secret`, of the organisation `transaction`
/// acts for, and returns whether it had not ended.
pub(crate) async fn sign_out(
    transaction: &mut PgConnection,
    secret: &str,
) -> Result<bool, sqlx::Error> {
    let ended = sqlx::query("DELETE FROM staff_sessions WHERE secret_digest = $1")
        .bind(secret_digest(secret))
        .execute(transaction)
        .await?;
    Ok(ended.rows_affected() == 1)
}

/// Ends the staff session of `secret`, whoever's it is, and records its
/// sign-out: another has started in the browser that held it. A `secret` of
/// none that lasts changes nothing.
pub(crate) async fn end_former(pool: &PgPool, secret: &str) -> Result<(), sqlx::Error> {
    let Some((_, member)) = authenticate(pool, secret).await? else {
        return Ok(());
    };
    let mut transaction = organization_transaction(pool, member.organization).await?;
    if sign_out(&mut transaction, secret).await? {
        record(&mut transaction, member, "staff.sign_out").await?;
    }
    transaction.commit().await
}

/// Ends every staff session of `staff_member`, of the organisation
/// `transaction` acts for.
pub(crate) async fn delete(
    transaction: &mut PgConnection,
    staff_member: StaffMemberId,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM staff_sessions WHERE staff_member_id = $1")
        .bind(staff_member)
        .execute(transaction)
        .await?;
    Ok(())
}

/// Records the code `checked` holds as the last one accepted for its staff
/// member, so that it is accepted once, while they are active, their
/// password is the one checked, which a reset takes with the secret, and
/// their email address is `address`, if a sign-in gave one. A deactivation, a
/// reset, a change of password, and one of the email address each change the
/// staff member's row before they end their staff sessions, so a sign-in one
/// overtakes fails here, and one that overtakes it has its staff session
/// ended.
async fn use_code(
    transaction: &mut PgConnection,
    checked: &Reauthenticated,
    address: Option<&EmailAddress>,
) -> Result<(), SignInError> {
    let recorded = sqlx::query(
        "UPDATE staff_members SET totp_last_step = $2
         WHERE staff_member_id = $1 AND totp_last_step < $2 AND deactivated_at IS NULL
           AND password_hash = $3
           AND email_address_searched
               = coalesce(lower($4 COLLATE pg_c_utf8), email_address_searched)",
    )
    .bind(checked.staff_member)
    .bind(checked.step)
    .bind(&checked.password_hash)
    .bind(address.map(EmailAddress::as_str))
    .execute(transaction)
    .await?;
    if recorded.rows_affected() == 1 {
        Ok(())
    } else {
        Err(SignInError::Failed)
    }
}

/// What a sign-in checks of a staff member.
struct StoredSecrets {
    password_hash: Option<String>,
    totp_secret: Option<Vec<u8>>,
    totp_last_step: Option<i64>,
}

/// The password hash and the two-step verification secret of `member`, if
/// an active staff member is `member`.
async fn stored_secrets(
    pool: &PgPool,
    member: SignedIn,
) -> Result<Option<StoredSecrets>, sqlx::Error> {
    let mut transaction = organization_transaction(pool, member.organization).await?;
    let stored = sqlx::query_as(
        "SELECT password_hash, totp_secret, totp_last_step FROM staff_members
         WHERE staff_member_id = $1 AND deactivated_at IS NULL",
    )
    .bind(member.staff_member)
    .fetch_optional(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(stored.map(
        |(password_hash, totp_secret, totp_last_step)| StoredSecrets {
            password_hash,
            totp_secret,
            totp_last_step,
        },
    ))
}

/// A sign-in that is not accepted, or that could not be checked.
#[derive(Debug, Error)]
pub enum SignInError {
    /// The email address, the password, or the one-time password is wrong,
    /// or the staff member has not enrolled.
    #[error("the sign-in is not accepted")]
    Failed,
    /// The password was not hashed, and so not checked.
    #[error("the password was not checked")]
    Hash(#[from] HashError),
    /// The two-step verification secret does not open with the key.
    #[error("the two-step verification secret does not open")]
    Sealed(#[source] OpenError),
    /// The two-step verification secret opens, but is not one.
    #[error("the secret stored is not a two-step verification secret")]
    Unreadable,
    /// The database failed.
    #[error("the sign-in cannot be checked")]
    Database(#[from] sqlx::Error),
}
