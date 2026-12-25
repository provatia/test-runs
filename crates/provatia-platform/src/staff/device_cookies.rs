//! Device cookies, and the counts of failed sign-ins they keep apart. A
//! successful sign-in, and the use of a sign-in link, gives the browser a
//! device cookie of the staff member, valid for 90 days, which authorises no
//! request. A staff member's failed sign-ins in a row are counted apart for
//! each device cookie of theirs a browser presents and, in one count, for
//! every browser that presents none, in the table `sign_in_counts`, which the
//! module owns: after every tenth, a count's sign-ins are refused for 15
//! minutes, and after the hundredth until the staff member's sign-in is
//! reset, which ends their device cookies and their counts (OWASP, "Slow Down
//! Online Guessing Attacks with Device Cookies", "Protocol").
//!
//! A sign-in takes its place in its count before its password is checked,
//! under the count's row lock, so that a burst of sign-ins sent together
//! has no more checked than the count allows; an accepted sign-in then
//! ends the count, its place included. A change of one's own password, which
//! takes the password and a code too, is counted with the sign-ins.

use std::time::Duration;

use provatia_api::{new_secret, secret_digest};
use sqlx::PgConnection;
use time::OffsetDateTime;

use crate::id::{OrganizationId, StaffMemberId};
use crate::queue::{self, Kind};

/// How long a device cookie is valid: 90 days.
pub const LIFETIME: Duration = Duration::from_hours(90 * 24);

/// The failures in a row after each multiple of which a count's sign-ins
/// are refused for [`REFUSAL`].
const FAILURES_BEFORE_REFUSAL: i32 = 10;

/// How long a count's sign-ins are refused after each tenth failure.
const REFUSAL: Duration = Duration::from_mins(15);

/// The failures in a row after which a count's sign-ins are refused until
/// a reset: NIST SP 800-63B-4, section 3.2.2, sets it as the most a
/// verifier allows.
const FAILURES_UNTIL_RESET: i32 = 100;

/// The count a sign-in took its place in: that of the device cookie of
/// the staff member's that the browser presented, or that of the browsers
/// that present none.
#[derive(Debug)]
pub struct Count {
    /// The digest of the device cookie, or `None` for the browsers that
    /// present none.
    device: Option<Vec<u8>>,
}

/// What a sign-in found of its count.
#[derive(Debug)]
pub enum Counted {
    /// It took its place in the count.
    Taken(Count),
    /// The count's sign-ins are refused, and it took no place.
    Refused {
        /// Whether it is the first sign-in the current refusal refuses,
        /// for which the refusal's audit record is written.
        first: bool,
    },
}

/// Takes the place of a sign-in for `staff_member`, of the organisation
/// `organization`, which `transaction` acts for, in its count, as a
/// failure until [`delete_counted`] ends the count: the count of the device
/// cookie `presented` when it is one of theirs that has not expired, and
/// otherwise that of the browsers that present none. The tenth place in a
/// row refuses the count's sign-ins for 15 minutes, and the hundredth until
/// a reset; while they are refused, the sign-in takes no place.
///
/// # Errors
///
/// Returns the database's error.
pub async fn update_failed_sign_ins(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    staff_member: StaffMemberId,
    presented: Option<&str>,
) -> Result<Counted, sqlx::Error> {
    let device: Option<Vec<u8>> = sqlx::query_scalar(
        "SELECT device_cookie_digest FROM sign_in_counts
         WHERE staff_member_id = $1 AND device_cookie_digest = $2 AND expires_at > now()
         FOR UPDATE",
    )
    .bind(staff_member.uuid())
    .bind(presented.map(secret_digest))
    .fetch_optional(&mut *transaction)
    .await?;
    // The count of the browsers that present none is made or locked by one
    // statement, since an accepted sign-in or a reset may delete it meanwhile.
    let counted = if device.is_some() {
        sqlx::query_as(
            "SELECT failed_sign_ins, coalesce(sign_ins_refused_until > now(), false),
                    refusal_recorded
             FROM sign_in_counts
             WHERE staff_member_id = $1 AND device_cookie_digest = $2",
        )
        .bind(staff_member.uuid())
        .bind(&device)
    } else {
        sqlx::query_as(
            "INSERT INTO sign_in_counts AS counted (staff_member_id, organization_id)
             VALUES ($1, $2)
             ON CONFLICT (organization_id, staff_member_id, device_cookie_digest)
             DO UPDATE SET failed_sign_ins = counted.failed_sign_ins
             RETURNING failed_sign_ins, coalesce(sign_ins_refused_until > now(), false),
                       refusal_recorded",
        )
        .bind(staff_member.uuid())
        .bind(organization.uuid())
    };
    let (failed, refused, recorded): (i32, bool, bool) =
        counted.fetch_one(&mut *transaction).await?;
    if refused || failed >= FAILURES_UNTIL_RESET {
        sqlx::query(
            "UPDATE sign_in_counts SET refusal_recorded = true
             WHERE staff_member_id = $1 AND device_cookie_digest IS NOT DISTINCT FROM $2",
        )
        .bind(staff_member.uuid())
        .bind(&device)
        .execute(transaction)
        .await?;
        return Ok(Counted::Refused { first: !recorded });
    }
    sqlx::query(
        "UPDATE sign_in_counts
         SET failed_sign_ins = failed_sign_ins + 1,
             sign_ins_refused_until = CASE
               WHEN (failed_sign_ins + 1) % $3 = 0 THEN now() + make_interval(secs => $4)
               ELSE sign_ins_refused_until
             END,
             refusal_recorded = refusal_recorded AND (failed_sign_ins + 1) % $3 <> 0
         WHERE staff_member_id = $1 AND device_cookie_digest IS NOT DISTINCT FROM $2",
    )
    .bind(staff_member.uuid())
    .bind(&device)
    .bind(FAILURES_BEFORE_REFUSAL)
    .bind(REFUSAL.as_secs_f64())
    .execute(transaction)
    .await?;
    Ok(Counted::Taken(Count { device }))
}

/// Ends `count`, of `staff_member` of the organisation `transaction` acts
/// for, after an accepted sign-in: the device cookie it counted is deleted,
/// since the sign-in gives the browser another, or the count of the
/// browsers that present none starts again.
///
/// # Errors
///
/// Returns the database's error.
pub async fn delete_counted(
    transaction: &mut PgConnection,
    staff_member: StaffMemberId,
    count: &Count,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM sign_in_counts
         WHERE staff_member_id = $1 AND device_cookie_digest IS NOT DISTINCT FROM $2",
    )
    .bind(staff_member.uuid())
    .bind(&count.device)
    .execute(transaction)
    .await?;
    Ok(())
}

/// Starts `count`, of `staff_member` of the organisation `transaction` acts
/// for, again after a password and a code accepted outside a sign-in, which
/// leaves the browser the device cookie it has.
///
/// # Errors
///
/// Returns the database's error.
pub async fn update_accepted(
    transaction: &mut PgConnection,
    staff_member: StaffMemberId,
    count: &Count,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE sign_in_counts
         SET failed_sign_ins = 0, sign_ins_refused_until = NULL, refusal_recorded = false
         WHERE staff_member_id = $1 AND device_cookie_digest IS NOT DISTINCT FROM $2",
    )
    .bind(staff_member.uuid())
    .bind(&count.device)
    .execute(transaction)
    .await?;
    Ok(())
}

/// Inserts a device cookie of `staff_member`, of the organisation
/// `organization`, which `transaction` acts for, and returns its secret.
///
/// # Errors
///
/// Returns the database's error.
pub async fn insert(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    staff_member: StaffMemberId,
) -> Result<String, sqlx::Error> {
    let secret = new_secret(organization);
    sqlx::query(
        "INSERT INTO sign_in_counts
         (organization_id, staff_member_id, device_cookie_digest, expires_at)
         VALUES ($1, $2, $3, now() + make_interval(secs => $4))",
    )
    .bind(organization.uuid())
    .bind(staff_member.uuid())
    .bind(secret_digest(&secret))
    .bind(LIFETIME.as_secs_f64())
    .execute(&mut *transaction)
    .await?;
    let expires_at = OffsetDateTime::now_utc() + LIFETIME;
    queue::insert(transaction, Kind::ExpiredRecords, expires_at).await?;
    Ok(secret)
}

/// Deletes every device cookie of `staff_member`, of the organisation
/// `transaction` acts for, with its count, and their count of the browsers
/// that present none, as a reset does.
///
/// # Errors
///
/// Returns the database's error.
pub async fn delete(
    transaction: &mut PgConnection,
    staff_member: StaffMemberId,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM sign_in_counts WHERE staff_member_id = $1")
        .bind(staff_member.uuid())
        .execute(transaction)
        .await?;
    Ok(())
}

/// Deletes the expired device cookies of the organisation `transaction`
/// acts for.
///
/// # Errors
///
/// Returns the database's error.
pub async fn delete_expired(transaction: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM sign_in_counts WHERE expires_at <= now()")
        .execute(transaction)
        .await?;
    Ok(())
}

/// When the first of the device cookies of the organisation `transaction` acts
/// for expires, or `None` when it has none.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load_first_expiry(
    transaction: &mut PgConnection,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar("SELECT min(expires_at) FROM sign_in_counts")
        .fetch_one(transaction)
        .await
}
