//! Device cookies, and the counts of failed sign-ins they keep apart. A
//! successful sign-in, and the use of a sign-in link, gives the browser a
//! device cookie of the staff member, valid for 90 days, which authorises no
//! request. One cookie of the browser holds those of the colleagues who share
//! it. A staff member's failed sign-ins in a row are counted apart for each
//! device cookie of theirs a browser presents and, in one count, for every
//! browser that presents none, in the table `sign_in_counts`, which the module
//! owns: after every tenth, a count's sign-ins are refused for 15 minutes, and
//! after the hundredth until the staff member's sign-in is reset, which ends
//! their device cookies and their counts (OWASP, "Slow Down Online Guessing
//! Attacks with Device Cookies", "Protocol").
//!
//! A sign-in takes its place in its count before its password is checked,
//! under the count's row lock, so that a burst of sign-ins sent together
//! has no more checked than the count allows; an accepted sign-in then
//! ends the count, its place included. A change of one's own password, which
//! takes the password and a code too, is counted with the sign-ins.

use std::iter;
use std::time::Duration;

use provatia_api::{new_secret, secret_digest};
use sqlx::PgConnection;
use time::OffsetDateTime;

use crate::id::{OrganizationId, StaffMemberId};
use crate::queue::{self, Kind};

/// How long a device cookie is valid: 90 days.
pub(crate) const LIFETIME: Duration = Duration::from_hours(90 * 24);

/// The most device cookies a browser holds, those of the staff members who
/// signed in there last. Ten are 1 kB of each of its requests.
const MAX_HELD: usize = 10;

/// What parts the device cookies a browser holds, which none has within it.
const SEPARATOR: &str = ".";

/// The failures in a row after each multiple of which a count's sign-ins
/// are refused for [`REFUSAL`].
const FAILURES_BEFORE_REFUSAL: i32 = 10;

/// How long a count's sign-ins are refused after each tenth failure.
const REFUSAL: Duration = Duration::from_mins(15);

/// The failures in a row after which a count's sign-ins are refused until
/// a reset: NIST SP 800-63B-4, section 3.2.2, sets it as the most a
/// verifier allows.
const FAILURES_UNTIL_RESET: i32 = 100;

/// The secrets of the device cookies that a browser which presented
/// `cookie` holds, the last given first.
fn held(cookie: Option<&str>) -> impl Iterator<Item = &str> {
    cookie
        .into_iter()
        .flat_map(|cookie| cookie.split(SEPARATOR))
        .take(MAX_HELD)
}

/// The cookie that gives a browser which presented `presented` the device
/// cookie of `secret`, in place of the one a sign-in was counted with in
/// `counted`, if any, and of the oldest past [`MAX_HELD`].
pub(crate) fn cookie_with(
    secret: &str,
    presented: Option<&str>,
    counted: Option<&Count>,
) -> String {
    let replaced = counted.and_then(|count| count.device.as_ref());
    let kept = held(presented).filter(|other| Some(&secret_digest(other)) != replaced);
    iter::once(secret)
        .chain(kept)
        .take(MAX_HELD)
        .collect::<Vec<_>>()
        .join(SEPARATOR)
}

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
/// cookie of theirs that `presented` holds, unless it has expired, and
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
         WHERE staff_member_id = $1 AND device_cookie_digest = ANY($2) AND expires_at > now()
         FOR UPDATE",
    )
    .bind(staff_member)
    .bind(held(presented).map(secret_digest).collect::<Vec<_>>())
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
        .bind(staff_member)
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
        .bind(staff_member)
        .bind(organization)
    };
    let (failed, refused, recorded): (i32, bool, bool) =
        counted.fetch_one(&mut *transaction).await?;
    if refused || failed >= FAILURES_UNTIL_RESET {
        sqlx::query(
            "UPDATE sign_in_counts SET refusal_recorded = true
             WHERE staff_member_id = $1 AND device_cookie_digest IS NOT DISTINCT FROM $2",
        )
        .bind(staff_member)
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
    .bind(staff_member)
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
pub(crate) async fn delete_counted(
    transaction: &mut PgConnection,
    staff_member: StaffMemberId,
    count: &Count,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM sign_in_counts
         WHERE staff_member_id = $1 AND device_cookie_digest IS NOT DISTINCT FROM $2",
    )
    .bind(staff_member)
    .bind(&count.device)
    .execute(transaction)
    .await?;
    Ok(())
}

/// Starts `count`, of `staff_member` of the organisation `transaction` acts
/// for, again after a password and a code accepted outside a sign-in, which
/// leaves the browser the device cookie it has.
pub(crate) async fn update_accepted(
    transaction: &mut PgConnection,
    staff_member: StaffMemberId,
    count: &Count,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE sign_in_counts
         SET failed_sign_ins = 0, sign_ins_refused_until = NULL, refusal_recorded = false
         WHERE staff_member_id = $1 AND device_cookie_digest IS NOT DISTINCT FROM $2",
    )
    .bind(staff_member)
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
    let expires_at = sqlx::query_scalar(
        "INSERT INTO sign_in_counts
         (organization_id, staff_member_id, device_cookie_digest, expires_at)
         VALUES ($1, $2, $3, now() + make_interval(secs => $4))
         RETURNING expires_at",
    )
    .bind(organization)
    .bind(staff_member)
    .bind(secret_digest(&secret))
    .bind(LIFETIME.as_secs_f64())
    .fetch_one(&mut *transaction)
    .await?;
    queue::insert(transaction, Kind::ExpiredRecords, expires_at).await?;
    Ok(secret)
}

/// Deletes every device cookie of `staff_member`, of the organisation
/// `transaction` acts for, with its count, and their count of the browsers
/// that present none, as a reset does.
pub(crate) async fn delete(
    transaction: &mut PgConnection,
    staff_member: StaffMemberId,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM sign_in_counts WHERE staff_member_id = $1")
        .bind(staff_member)
        .execute(transaction)
        .await?;
    Ok(())
}

/// Deletes the expired device cookies of the organisation `transaction`
/// acts for.
pub(crate) async fn delete_expired(transaction: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM sign_in_counts WHERE expires_at <= now()")
        .execute(transaction)
        .await?;
    Ok(())
}

/// When the first of the device cookies of the organisation `transaction` acts
/// for expires, or `None` when it has none.
pub(crate) async fn load_first_expiry(
    transaction: &mut PgConnection,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar("SELECT min(expires_at) FROM sign_in_counts")
        .fetch_one(transaction)
        .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_browser_holds_the_device_cookies_of_the_last_ten_to_sign_in_there() {
        let given: Vec<String> = (1..=11).map(|number| format!("org_{number}")).collect();
        let cookie = given
            .iter()
            .fold(None, |presented: Option<String>, secret| {
                Some(cookie_with(secret, presented.as_deref(), None))
            });
        assert!(held(cookie.as_deref()).eq(given[1..].iter().rev()));
    }

    #[test]
    fn a_sign_in_replaces_its_own_device_cookie_alone() {
        let counted = Count {
            device: Some(secret_digest("org_rina")),
        };
        let cookie = cookie_with("org_new", Some("org_ani.org_rina.org_budi"), Some(&counted));
        assert_eq!(cookie, "org_new.org_ani.org_budi");
    }
}
