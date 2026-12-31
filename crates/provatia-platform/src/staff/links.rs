//! Sign-in links: an invitation, issued with a staff member, or again by an
//! import to one who has not enrolled, and usable for 72 hours, or a reset,
//! issued later and usable for 24 hours, with which the staff member sets a
//! password and enrols in two-step verification, which uses the link up.
//! Issuing a reset removes the staff member's password and secret and ends
//! their staff sessions and device cookies, so that they sign in again only
//! through the link. A staff member has one link at most, the last issued. A
//! link is a URL of the staff interface whose fragment holds a secret of the
//! staff member's organisation, so that the secret reaches no server in the URL
//! and the request that uses it names its organisation before any row is read;
//! the database keeps only the secret's digest.

use std::time::Duration;

use provatia_api::{new_secret, secret_digest, secret_owner};
use provatia_service::sealing::{OpenError, SealingKeys};
use reqwest::Url;
use sqlx::PgConnection;
use thiserror::Error;
use time::OffsetDateTime;

use super::totp::{self, TotpSecret};
use super::{device_cookies, sessions};
use crate::access::Role;
use crate::id::{OrganizationId, StaffMemberId, resource};
use crate::queue::{self, Kind};

/// How long an invitation can be used: a link issued on a Friday is usable
/// on the Monday.
const INVITATION_VALIDITY: Duration = Duration::from_hours(72);

/// How long a reset link can be used.
const RESET_VALIDITY: Duration = Duration::from_hours(24);

/// The path, under the staff interface's base URL, of the page that takes
/// an invitation.
const INVITATION_PAGE: &str = "invitation";

/// The path, under the staff interface's base URL, of the page that takes
/// a reset link.
const RESET_PAGE: &str = "reset";

provatia_api::named_values! {
    /// The kind of a sign-in link.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum LinkKind("a kind of sign-in link", "The kind of a sign-in link.") {
        /// An invitation, issued with the staff member, or again by an import
        /// to one who has not enrolled.
        Invitation = "invitation",
        /// A reset, issued later.
        Reset = "reset",
    }
}

impl LinkKind {
    /// How long a link of the kind can be used.
    const fn validity(self) -> Duration {
        match self {
            Self::Invitation => INVITATION_VALIDITY,
            Self::Reset => RESET_VALIDITY,
        }
    }
}

/// Issues an invitation for `staff_member` of the organisation
/// `transaction` acts for, and returns its secret.
pub(crate) async fn issue_invitation(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    staff_member: StaffMemberId,
) -> Result<String, sqlx::Error> {
    issue(
        transaction,
        organization,
        staff_member,
        LinkKind::Invitation,
    )
    .await
}

/// Issues an invitation for each of `staff_members` of the organisation
/// `transaction` acts for, none of whom has a sign-in link, and returns
/// their secrets.
pub(super) async fn issue_invitations(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    staff_members: &[StaffMemberId],
) -> Result<Vec<(StaffMemberId, String)>, sqlx::Error> {
    let links: Vec<_> = staff_members
        .iter()
        .map(|staff_member| (*staff_member, new_secret(organization)))
        .collect();
    insert_each(transaction, organization, &links, LinkKind::Invitation).await?;
    Ok(links)
}

/// Those of `staff_members`, of the organisation `transaction` acts for, who
/// have not enrolled, each with when their sign-in link expires, if they have
/// one that works.
pub(super) async fn list_not_enrolled(
    transaction: &mut PgConnection,
    staff_members: &[StaffMemberId],
) -> Result<Vec<(StaffMemberId, Option<OffsetDateTime>)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT member.staff_member_id, link.expires_at
         FROM staff_members AS member
         LEFT JOIN sign_in_links AS link
           ON link.staff_member_id = member.staff_member_id AND link.expires_at > now()
         WHERE member.staff_member_id = ANY($1) AND member.totp_secret IS NULL",
    )
    .bind(staff_members)
    .fetch_all(transaction)
    .await
}

/// Takes back the sign-in links of those of `staff_members`, of the
/// organisation `transaction` acts for, who have not enrolled, with a
/// password set through one, and returns these staff members.
pub(super) async fn take_back(
    transaction: &mut PgConnection,
    staff_members: &[StaffMemberId],
) -> Result<Vec<StaffMemberId>, sqlx::Error> {
    // Waits for an enrolment under way, which locks its staff member, and
    // leaves no link to another, so that whoever is not enrolled now stays so.
    let taken_back: Vec<StaffMemberId> = sqlx::query_scalar(
        "UPDATE staff_members SET password_hash = NULL
         WHERE staff_member_id = ANY($1) AND totp_secret IS NULL
         RETURNING staff_member_id",
    )
    .bind(staff_members)
    .fetch_all(&mut *transaction)
    .await?;
    sqlx::query("DELETE FROM sign_in_links WHERE staff_member_id = ANY($1)")
        .bind(&taken_back)
        .execute(transaction)
        .await?;
    Ok(taken_back)
}

/// Issues a reset link for `staff_member` of the organisation
/// `transaction` acts for, in place of any link of theirs, removes their
/// password and two-step verification secret, and ends their staff
/// sessions, their device cookies, and the count of their failed
/// sign-ins; returns the link's secret, or `None` when the organisation has
/// no such staff member.
///
/// # Errors
///
/// Returns the database's error.
pub async fn issue_reset(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    staff_member: StaffMemberId,
) -> Result<Option<String>, sqlx::Error> {
    let cleared = sqlx::query(
        "UPDATE staff_members SET password_hash = NULL, totp_secret = NULL, totp_last_step = NULL
         WHERE staff_member_id = $1",
    )
    .bind(staff_member)
    .execute(&mut *transaction)
    .await?;
    if cleared.rows_affected() == 0 {
        return Ok(None);
    }
    sessions::delete(transaction, staff_member).await?;
    device_cookies::delete(transaction, staff_member).await?;
    delete(transaction, staff_member).await?;
    issue(transaction, organization, staff_member, LinkKind::Reset)
        .await
        .map(Some)
}

/// The invitation link of `secret` on the staff interface at `public_url`:
/// its page `invitation`, with the secret as the fragment.
#[must_use]
pub fn invitation_url(public_url: &Url, secret: &str) -> Url {
    link_url(public_url, INVITATION_PAGE, secret)
}

/// The reset link of `secret` on the staff interface at `public_url`: its
/// page `reset`, with the secret as the fragment.
#[must_use]
pub fn reset_url(public_url: &Url, secret: &str) -> Url {
    link_url(public_url, RESET_PAGE, secret)
}

/// The organisation the sign-in link of `secret` belongs to, if `secret`
/// is of the form of one.
pub(crate) fn organization_of(secret: &str) -> Option<OrganizationId> {
    secret_owner::<resource::Organization>(secret)
}

/// The staff member the sign-in link of `secret` was issued for, while it
/// can be used, in the organisation `transaction` acts for. They and then
/// the link stay locked until the transaction ends, in the order in which an
/// administrator's change of them takes the link back.
///
/// # Errors
///
/// Returns that `secret` is no sign-in link that can be used, or the
/// database's error.
pub(crate) async fn usable(
    transaction: &mut PgConnection,
    secret: &str,
) -> Result<StaffMemberId, LinkError> {
    let staff_member = sqlx::query_scalar(
        "SELECT staff_member_id
         FROM staff_members JOIN sign_in_links USING (organization_id, staff_member_id)
         WHERE secret_digest = $1 AND expires_at > now()
         FOR NO KEY UPDATE OF staff_members FOR UPDATE OF sign_in_links",
    )
    .bind(secret_digest(secret))
    .fetch_optional(transaction)
    .await?;
    staff_member.ok_or(LinkError::Unusable)
}

/// Stores `hash`, the hash of a password, as the password of the staff
/// member the sign-in link of `secret` was issued for, while it can be
/// used.
///
/// # Errors
///
/// Returns that `secret` is no sign-in link that can be used, or the
/// database's error.
pub(crate) async fn store_password(
    transaction: &mut PgConnection,
    secret: &str,
    hash: &str,
) -> Result<(), LinkError> {
    let staff_member = usable(transaction, secret).await?;
    sqlx::query("UPDATE staff_members SET password_hash = $2 WHERE staff_member_id = $1")
        .bind(staff_member)
        .bind(hash)
        .execute(transaction)
        .await?;
    Ok(())
}

/// Starts the enrolment in two-step verification of the staff member the
/// sign-in link of `secret` was issued for, once they have set a password:
/// a new secret, sealed under `key`, waits on the link until a code
/// confirms it, in place of any earlier one. Returns the secret, to
/// disclose, the staff member's email address, to name the account, and
/// their roles.
///
/// # Errors
///
/// Returns that `secret` is no sign-in link that can be used, that no
/// password was set through it, or the database's error.
pub(crate) async fn start_enrollment(
    transaction: &mut PgConnection,
    key: &SealingKeys,
    organization: OrganizationId,
    secret: &str,
) -> Result<(TotpSecret, String, Vec<Role>), LinkError> {
    let staff_member = usable(transaction, secret).await?;
    let (email_address, roles, has_password): (String, Vec<Role>, bool) = sqlx::query_as(
        "SELECT email_address, roles, password_hash IS NOT NULL FROM staff_members
         WHERE staff_member_id = $1",
    )
    .bind(staff_member)
    .fetch_one(&mut *transaction)
    .await?;
    if !has_password {
        return Err(LinkError::PasswordNotSet);
    }
    let totp_secret = TotpSecret::generate();
    let context = totp::sealing_context(organization, staff_member);
    sqlx::query("UPDATE sign_in_links SET totp_secret = $2 WHERE secret_digest = $1")
        .bind(secret_digest(secret))
        .bind(key.seal(totp_secret.as_bytes(), &context))
        .execute(transaction)
        .await?;
    Ok((totp_secret, email_address, roles))
}

/// Completes the enrolment started through the sign-in link of `secret`
/// when `code` is a code its secret gives at the time step `step`: the
/// secret becomes the staff member's, the code's step the last accepted,
/// and the link is used up. Returns whether the staff member is active, as
/// one whom a reset link reached while deactivated is not.
///
/// # Errors
///
/// Returns that `secret` is no sign-in link that can be used, that no
/// enrolment was started through it, that `code` is not a code of its
/// secret now, that the secret does not open with `key`, or the
/// database's error.
pub(crate) async fn confirm_enrollment(
    transaction: &mut PgConnection,
    key: &SealingKeys,
    organization: OrganizationId,
    secret: &str,
    code: &str,
    step: u64,
) -> Result<bool, LinkError> {
    let staff_member = usable(transaction, secret).await?;
    let sealed: Option<Vec<u8>> =
        sqlx::query_scalar("SELECT totp_secret FROM sign_in_links WHERE secret_digest = $1")
            .bind(secret_digest(secret))
            .fetch_one(&mut *transaction)
            .await?;
    let sealed = sealed.ok_or(LinkError::EnrollmentNotStarted)?;
    let opened = key
        .open(&sealed, &totp::sealing_context(organization, staff_member))
        .map_err(LinkError::Sealed)?;
    let totp_secret = TotpSecret::from_bytes(&opened).ok_or(LinkError::Unreadable)?;
    let accepted = totp_secret
        .accepted_step(code, step, None)
        .and_then(|step| i64::try_from(step).ok())
        .ok_or(LinkError::WrongCode)?;
    let is_active = sqlx::query_scalar(
        "UPDATE staff_members SET totp_secret = $2, totp_last_step = $3 WHERE staff_member_id = $1
         RETURNING deactivated_at IS NULL",
    )
    .bind(staff_member)
    .bind(&sealed)
    .bind(accepted)
    .fetch_one(&mut *transaction)
    .await?;
    sqlx::query("DELETE FROM sign_in_links WHERE secret_digest = $1")
        .bind(secret_digest(secret))
        .execute(transaction)
        .await?;
    Ok(is_active)
}

/// Deletes the sign-in link of `staff_member`, of the organisation
/// `transaction` acts for, if they have one.
pub(crate) async fn delete(
    transaction: &mut PgConnection,
    staff_member: StaffMemberId,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM sign_in_links WHERE staff_member_id = $1")
        .bind(staff_member)
        .execute(transaction)
        .await?;
    Ok(())
}

/// Deletes the expired sign-in links of the organisation `transaction`
/// acts for.
pub(crate) async fn delete_expired(transaction: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM sign_in_links WHERE expires_at <= now()")
        .execute(transaction)
        .await?;
    Ok(())
}

/// When the first of the sign-in links of the organisation `transaction` acts
/// for expires, or `None` when it has none.
pub(crate) async fn load_first_expiry(
    transaction: &mut PgConnection,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar("SELECT min(expires_at) FROM sign_in_links")
        .fetch_one(transaction)
        .await
}

/// A sign-in link that cannot be used, or a use of one that failed.
#[derive(Debug, Error)]
pub(crate) enum LinkError {
    /// The text is no sign-in link, or the link expired or was used.
    #[error("the sign-in link cannot be used")]
    Unusable,
    /// No password was set through the link, so no enrolment starts.
    #[error("no password was set through the sign-in link")]
    PasswordNotSet,
    /// No enrolment was started through the link, so none is confirmed.
    #[error("no enrolment was started through the sign-in link")]
    EnrollmentNotStarted,
    /// The code is not one the enrolment's secret gives now.
    #[error("the code is not one the secret gives now")]
    WrongCode,
    /// A secret stored does not open with the configured key.
    #[error("the two-step verification secret does not open")]
    Sealed(#[source] OpenError),
    /// A secret stored opens, but is not a two-step verification secret.
    #[error("the secret stored is not a two-step verification secret")]
    Unreadable,
    /// The database failed.
    #[error("the sign-in link cannot be read or used")]
    Database(#[from] sqlx::Error),
}

/// Issues a sign-in link of the kind `kind` for `staff_member` of the
/// organisation `transaction` acts for, and returns its secret.
async fn issue(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    staff_member: StaffMemberId,
    kind: LinkKind,
) -> Result<String, sqlx::Error> {
    let link = [(staff_member, new_secret(organization))];
    insert_each(transaction, organization, &link, kind).await?;
    let [(_, secret)] = link;
    Ok(secret)
}

/// Inserts `links`, each a staff member of the organisation `organization`,
/// which `transaction` acts for, with the secret of their sign-in link of
/// the kind `kind`.
async fn insert_each(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    links: &[(StaffMemberId, String)],
    kind: LinkKind,
) -> Result<(), sqlx::Error> {
    let staff_members: Vec<StaffMemberId> = links.iter().map(|(member, _)| *member).collect();
    let digests: Vec<_> = links
        .iter()
        .map(|(_, secret)| secret_digest(secret))
        .collect();
    let expiries: Vec<OffsetDateTime> = sqlx::query_scalar(
        "INSERT INTO sign_in_links
           (organization_id, staff_member_id, kind, secret_digest, expires_at)
         SELECT $1, given.staff_member_id, $2, given.secret_digest,
                now() + make_interval(secs => $3)
         FROM unnest($4::uuid[], $5::bytea[]) AS given (staff_member_id, secret_digest)
         RETURNING expires_at",
    )
    .bind(organization)
    .bind(kind)
    .bind(kind.validity().as_secs_f64())
    .bind(&staff_members)
    .bind(&digests)
    .fetch_all(&mut *transaction)
    .await?;
    // One moment, as they are issued in one transaction.
    if let Some(expires_at) = expiries.first() {
        queue::insert(transaction, Kind::ExpiredRecords, *expires_at).await?;
    }
    Ok(())
}

/// The link of `secret` on the staff interface at `public_url`: its page
/// `page`, with the secret as the fragment.
///
/// # Panics
///
/// Panics if `page` does not join `public_url`, which it does.
fn link_url(public_url: &Url, page: &str, secret: &str) -> Url {
    let mut url = public_url
        .join(page)
        .expect("a relative path joins a base URL");
    url.set_fragment(Some(secret));
    url
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_holds_its_secret_in_the_fragment_of_its_page() {
        let public_url = Url::parse("https://platform.example/").expect("a URL");
        assert_eq!(
            invitation_url(&public_url, "org_01_abc").as_str(),
            "https://platform.example/invitation#org_01_abc"
        );
        assert_eq!(
            reset_url(&public_url, "org_01_abc").as_str(),
            "https://platform.example/reset#org_01_abc"
        );
    }
}
