//! Staff members: their email addresses, display names, and roles, the
//! creation of an administrator by the operator, their passwords, and the
//! sign-in links with which they set one.

pub(crate) mod assignments;
pub mod device_cookies;
pub(crate) mod import;
pub mod links;
pub(crate) mod members;
pub(crate) mod own;
pub mod passwords;
pub mod sessions;
pub(crate) mod sign_in;
pub mod totp;

use provatia_api::text::{TextError, bounded};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::slice;
use std::str::FromStr;
use thiserror::Error;
use utoipa::ToSchema;

use provatia_api::PageRequest;
use sqlx::{PgConnection, PgPool, QueryBuilder};
use time::OffsetDateTime;

use self::assignments::{Assignment, Room, assignments_column};
use self::links::LinkKind;
use self::passwords::Password;
use crate::access::Role;
use crate::api::problem::{ApiError, Code};
use crate::api::push_starting;
use crate::database::{directory_transaction, organization_transaction};
use crate::id::{ExaminationId, OrganizationId, StaffMemberId};
use crate::organizations;
use crate::text::{self, plain};

/// The characters a display name holds at most.
const MAX_DISPLAY_NAME_CHARACTERS: usize = 200;
/// The characters an email address holds at most: RFC 5321, section
/// 4.5.3.1.3, bounds a path at 256 octets with its punctuation, and the two
/// angle brackets around the address leave 254.
const MAX_EMAIL_ADDRESS_CHARACTERS: usize = 254;

/// A staff member's email address: up to 254 characters, of a local part,
/// `@`, and a domain, with no space and no control character. The assessment
/// platform sends no mail, so it is a name to sign in with and is not
/// checked further.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmailAddress(String);

impl EmailAddress {
    /// The address, as [`plain`] text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for EmailAddress {
    type Err = EmailAddressError;

    fn from_str(address: &str) -> Result<Self, Self::Err> {
        let address = plain(address);
        let parts = address.rsplit_once('@');
        let formed = parts.is_some_and(|(local, domain)| !local.is_empty() && !domain.is_empty())
            && address.chars().count() <= MAX_EMAIL_ADDRESS_CHARACTERS
            && !address
                .chars()
                .any(|character| character.is_whitespace() || character.is_control());
        if formed {
            Ok(Self(address))
        } else {
            Err(EmailAddressError)
        }
    }
}

/// Text that is not an email address.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error(
    "an email address is a local part, @, and a domain, of up to {} characters, with no space and no control character",
    MAX_EMAIL_ADDRESS_CHARACTERS
)]
pub struct EmailAddressError;

/// A staff member's display name: 1 to 200 characters, none a control
/// character.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayName(String);

impl DisplayName {
    /// The name's text.
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for DisplayName {
    type Err = TextError;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        bounded(&text::name(name), MAX_DISPLAY_NAME_CHARACTERS).map(Self)
    }
}

provatia_api::named_values! {
    /// The locale the staff interface shows a staff member.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum Locale("a locale", "A locale of the staff interface.") {
        /// English.
        English = "en",
        /// Indonesian.
        Indonesian = "id",
    }
}

/// The roles of `staff_member`, of the organisation `transaction` acts
/// for.
///
/// # Errors
///
/// Returns the database's error, or that a role stored is none of this
/// release's, as a decode error.
pub(crate) async fn roles(
    transaction: &mut PgConnection,
    staff_member: StaffMemberId,
) -> Result<Vec<Role>, sqlx::Error> {
    sqlx::query_scalar("SELECT roles FROM staff_members WHERE staff_member_id = $1")
        .bind(staff_member)
        .fetch_one(transaction)
        .await
}

/// Sets the locale `staff_member`, of the organisation `transaction` acts
/// for, chose, or removes their choice when `locale` is `None`, and returns
/// whether that changed it.
pub(crate) async fn update_locale(
    transaction: &mut PgConnection,
    staff_member: StaffMemberId,
    locale: Option<Locale>,
) -> Result<bool, sqlx::Error> {
    let updated = sqlx::query(
        "UPDATE staff_members SET locale = $2
         WHERE staff_member_id = $1 AND locale IS DISTINCT FROM $2",
    )
    .bind(staff_member)
    .bind(locale)
    .execute(transaction)
    .await?;
    Ok(updated.rows_affected() == 1)
}

/// Locks `staff_member`, of the organisation `transaction` acts for, until
/// the transaction ends, so that a change read before it is made is not
/// overtaken by another.
pub(crate) async fn lock(
    transaction: &mut PgConnection,
    staff_member: StaffMemberId,
) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT FROM staff_members WHERE staff_member_id = $1 FOR NO KEY UPDATE")
        .bind(staff_member)
        .execute(transaction)
        .await?;
    Ok(())
}

/// A staff member, as an administrator reads them.
#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct StaffMember {
    /// Their identifier.
    #[sqlx(rename = "staff_member_id")]
    pub id: StaffMemberId,
    /// The email address they sign in with, as it was given; `null` once it
    /// is removed.
    #[schema(required = true)]
    pub(crate) email_address: Option<String>,
    /// Their display name; `null` once it is removed.
    #[schema(required = true)]
    pub(crate) display_name: Option<String>,
    /// Their roles, one or more.
    pub(crate) roles: Vec<Role>,
    /// The locale they chose, which they alone read.
    #[serde(skip)]
    pub(crate) locale: Option<Locale>,
    /// Whether they hold a two-step verification secret, which an
    /// enrolment through a sign-in link gives and a reset removes.
    pub(crate) enrolled: bool,
    /// Whether they are active: a deactivated staff member cannot sign in.
    pub(crate) active: bool,
    /// The sign-in link of theirs that awaits use, without the link, which
    /// only the response that issued it discloses; `null` when none has
    /// been issued, or it was used or expired.
    #[sqlx(json(nullable))]
    #[schema(required = true)]
    pub(crate) sign_in_link: Option<AwaitedLink>,
    /// The examinations, or rooms of them, they are assigned to, which an
    /// administrator gives, or the creation of an examination: in an
    /// examination one of whose entries has a room, an invigilator or a
    /// coordinator who is not an administrator acts on the entries these
    /// cover alone.
    #[sqlx(json)]
    pub(crate) assignments: Vec<Assignment>,
    /// When they were created.
    #[serde(with = "time::serde::rfc3339")]
    pub(crate) created_at: OffsetDateTime,
}

/// The columns of a [`StaffMember`], of the table `staff_members`; a sign-in
/// link is read only while it can be used.
macro_rules! staff_member_columns {
    () => {
        concat!(
            "staff_member_id, email_address, display_name, roles, locale,
             totp_secret IS NOT NULL AS enrolled, deactivated_at IS NULL AS active,
             (SELECT jsonb_build_object('kind', link.kind, 'expires_at', link.expires_at)
              FROM sign_in_links AS link
              WHERE link.staff_member_id = staff_members.staff_member_id
                AND link.expires_at > now()) AS sign_in_link, ",
            assignments_column!(),
            " AS assignments, created_at"
        )
    };
}

/// A sign-in link that awaits use, as the API writes it.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[schema(as = AwaitedSignInLink)]
pub(crate) struct AwaitedLink {
    /// Whether it is an invitation or a reset.
    pub(crate) kind: LinkKind,
    /// When it expires.
    #[serde(with = "time::serde::rfc3339")]
    pub(crate) expires_at: OffsetDateTime,
}

/// The staff member `staff_member` of the organisation `transaction` acts
/// for, if it has one.
///
/// # Errors
///
/// Returns the database's error, or that a role stored is none of this
/// release's.
pub(crate) async fn load(
    transaction: &mut PgConnection,
    staff_member: StaffMemberId,
) -> Result<Option<StaffMember>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        staff_member_columns!(),
        " FROM staff_members WHERE staff_member_id = $1"
    ))
    .bind(staff_member)
    .fetch_optional(transaction)
    .await
}

/// A page of the staff members of the organisation `transaction` acts for,
/// by identifier, so oldest first, as `page` asks; of those alone whose
/// display name or email address starts with `starting`, if given.
///
/// # Errors
///
/// Returns the database's error, or that a role stored is none of this
/// release's.
pub(crate) async fn list(
    transaction: &mut PgConnection,
    starting: Option<&str>,
    page: PageRequest,
) -> Result<Vec<StaffMember>, sqlx::Error> {
    let mut statement = QueryBuilder::new(concat!(
        "SELECT ",
        staff_member_columns!(),
        " FROM staff_members WHERE staff_member_id > "
    ));
    statement.push_bind(page.after().unwrap_or_default());
    if let Some(starting) = starting {
        let address = plain(starting);
        let columns = [
            ("name_searched", starting),
            ("email_address_searched", address.as_str()),
        ];
        push_starting(&mut statement, columns);
    }
    statement
        .push(" ORDER BY staff_member_id LIMIT ")
        .push_bind(page.rows_to_fetch());
    statement.build_query_as().fetch_all(transaction).await
}

/// The organisation and the identifier of the staff member of the
/// installation, of whichever organisation, with `email_address`, compared
/// without regard to case, if one has it.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load_by_email_address(
    pool: &PgPool,
    email_address: &EmailAddress,
) -> Result<Option<(OrganizationId, StaffMemberId)>, sqlx::Error> {
    let mut directory = directory_transaction(pool).await?;
    let found = sqlx::query_as(
        "SELECT organization_id, staff_member_id FROM staff_members
         WHERE email_address_searched = lower($1 COLLATE pg_c_utf8)",
    )
    .bind(email_address.as_str())
    .fetch_optional(&mut *directory)
    .await?;
    directory.commit().await?;
    Ok(found)
}

/// A change to a staff member: each field given replaces theirs.
#[derive(Debug)]
pub struct StaffMemberChange<'a> {
    /// Their display name.
    pub display_name: Option<&'a DisplayName>,
    /// Their roles, one or more.
    pub roles: Option<&'a [Role]>,
    /// Their assignments.
    pub assignments: Option<&'a [(ExaminationId, Option<Room>)]>,
}

/// Changes `staff_member`, of the organisation `organization`, which
/// `transaction` acts for, as `change` says, and returns them, with whether
/// they changed, which they do not when they were so already; `None` when
/// the organisation has no such staff member.
///
/// # Errors
///
/// Returns that the change would leave the organisation without an active
/// administrator who has enrolled, or the database's error.
pub async fn update(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    staff_member: StaffMemberId,
    change: &StaffMemberChange<'_>,
) -> Result<Option<(StaffMember, bool)>, ChangeError> {
    lock_administration(transaction, organization).await?;
    // Writes the display name and the roles, where they change.
    let changed = sqlx::query(
        "UPDATE staff_members
         SET display_name = coalesce($2, display_name), roles = coalesce($3, roles)
         WHERE staff_member_id = $1
         AND (display_name, roles)
             IS DISTINCT FROM (coalesce($2, display_name), coalesce($3, roles))",
    )
    .bind(staff_member)
    .bind(change.display_name.map(DisplayName::as_str))
    .bind(change.roles)
    .execute(&mut *transaction)
    .await?
    .rows_affected()
        > 0;
    if changed {
        keep_an_administrator(transaction).await?;
    }
    let assigned = match change.assignments {
        Some(assignments) if changed || exists(transaction, staff_member).await? => {
            assignments::replace(transaction, staff_member, assignments).await?
        }
        _ => false,
    };
    Ok(load(transaction, staff_member)
        .await?
        .map(|member| (member, changed || assigned)))
}

/// Gives `staff_member`, of the organisation `transaction` acts for,
/// `email_address`, and returns whether that changed it. A change deletes
/// their sign-in link, which was handed over for the earlier address, and
/// ends their staff sessions; their password and their two-step
/// verification secret stay.
///
/// # Errors
///
/// Returns that another staff member of the installation has the email
/// address, or the database's error.
pub(crate) async fn update_email_address(
    transaction: &mut PgConnection,
    staff_member: StaffMemberId,
    email_address: &EmailAddress,
) -> Result<bool, StorageError> {
    let updated = sqlx::query(
        "UPDATE staff_members SET email_address = $2
         WHERE staff_member_id = $1 AND email_address <> $2",
    )
    .bind(staff_member)
    .bind(email_address.as_str())
    .execute(&mut *transaction)
    .await?;
    if updated.rows_affected() == 0 {
        return Ok(false);
    }
    links::delete(transaction, staff_member).await?;
    sessions::delete(transaction, staff_member).await?;
    Ok(true)
}

/// Whether the organisation `transaction` acts for has the staff member
/// `staff_member`.
async fn exists(
    transaction: &mut PgConnection,
    staff_member: StaffMemberId,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT EXISTS (SELECT FROM staff_members WHERE staff_member_id = $1)")
        .bind(staff_member)
        .fetch_one(transaction)
        .await
}

/// Deactivates `staff_member`, of the organisation `organization`, which
/// `transaction` acts for, when `deactivated`, ending their staff sessions
/// and deleting any sign-in link of theirs, or activates them again;
/// returns them, with whether they changed, which they do not when they
/// were so already, or `None` when the organisation has no such staff
/// member.
///
/// # Errors
///
/// Returns that the deactivation would leave the organisation without an
/// active administrator who has enrolled, or the database's error.
pub async fn update_deactivated(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    staff_member: StaffMemberId,
    deactivated: bool,
) -> Result<Option<(StaffMember, bool)>, ChangeError> {
    lock_administration(transaction, organization).await?;
    let changed: Option<StaffMember> = sqlx::query_as(concat!(
        "UPDATE staff_members SET deactivated_at = CASE WHEN $2 THEN now() END
         WHERE staff_member_id = $1 AND (deactivated_at IS NOT NULL) <> $2
         RETURNING ",
        staff_member_columns!()
    ))
    .bind(staff_member)
    .bind(deactivated)
    .fetch_optional(&mut *transaction)
    .await?;
    let Some(mut changed) = changed else {
        return Ok(load(transaction, staff_member)
            .await?
            .map(|unchanged| (unchanged, false)));
    };
    if deactivated {
        sessions::delete(transaction, staff_member).await?;
        links::delete(transaction, staff_member).await?;
        changed.sign_in_link = None;
        keep_an_administrator(transaction).await?;
    }
    Ok(Some((changed, true)))
}

/// Removes the email address and the display name of `staff_member`, of the
/// organisation `organization`, which `transaction` acts for, for good,
/// with what they signed in with, once they are deactivated; returns them,
/// with whether that changed them, which it does not when they are active
/// or were so already, or `None` when the organisation has no such staff
/// member.
///
/// # Errors
///
/// Returns the database's error.
pub async fn remove_name(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    staff_member: StaffMemberId,
) -> Result<Option<(StaffMember, bool)>, sqlx::Error> {
    lock_administration(transaction, organization).await?;
    let removed = sqlx::query(
        "UPDATE staff_members
         SET email_address = NULL, display_name = NULL,
             password_hash = NULL, totp_secret = NULL, totp_last_step = NULL
         WHERE staff_member_id = $1 AND deactivated_at IS NOT NULL AND display_name IS NOT NULL",
    )
    .bind(staff_member)
    .execute(&mut *transaction)
    .await?
    .rows_affected()
        > 0;
    if removed {
        // A reset gives a deactivated staff member a link too.
        links::delete(transaction, staff_member).await?;
    }
    Ok(load(transaction, staff_member)
        .await?
        .map(|member| (member, removed)))
}

/// A staff member to create.
#[derive(Debug)]
pub struct NewStaffMember<'a> {
    /// The email address they sign in with.
    pub email_address: &'a EmailAddress,
    /// Their display name.
    pub display_name: &'a DisplayName,
    /// Their roles, one or more.
    pub roles: &'a [Role],
}

/// Creates `member` in the organisation `transaction` acts for, with an
/// invitation; returns them and the invitation's secret. The audit record
/// `staff.create` of the creation's actor is left to the change that
/// creates them.
///
/// # Errors
///
/// Returns that another staff member of the installation has the email
/// address, or the database's error.
pub async fn invite(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    member: &NewStaffMember<'_>,
) -> Result<(StaffMember, String), StorageError> {
    let staff_member = insert_each(transaction, organization, slice::from_ref(member))
        .await?
        .into_iter()
        .find_map(|created| created)
        .ok_or(StorageError::EmailAddressInUse)?;
    let secret = links::issue_invitation(transaction, organization, staff_member).await?;
    let invited = load(transaction, staff_member)
        .await
        .and_then(|invited| invited.ok_or(sqlx::Error::RowNotFound))?;
    Ok((invited, secret))
}

/// A staff member who cannot be created, or given another email address.
#[derive(Debug, Error)]
pub enum StorageError {
    /// Another staff member of the installation has the email address.
    #[error("another staff member has the email address")]
    EmailAddressInUse,
    /// The database failed.
    #[error("the staff member cannot be stored")]
    Database(#[source] sqlx::Error),
}

impl From<sqlx::Error> for StorageError {
    fn from(error: sqlx::Error) -> Self {
        match &error {
            sqlx::Error::Database(database)
                if database.constraint() == Some("staff_members_email_address") =>
            {
                StorageError::EmailAddressInUse
            }
            _ => StorageError::Database(error),
        }
    }
}

/// A change to a staff member that is refused, or that failed.
#[derive(Debug, Error)]
pub enum ChangeError {
    /// The change would leave the organisation without an active
    /// administrator who has enrolled.
    #[error(
        "the change would leave the organisation without an active administrator who has enrolled"
    )]
    LastAdministrator,
    /// The database failed.
    #[error("the staff member cannot be changed")]
    Database(#[from] sqlx::Error),
}

/// Locks the staff administration of the organisation `organization`,
/// which `transaction` acts for, until the transaction ends, so that two
/// changes, each leaving an active administrator but the other, do not
/// together leave none. The organisation's row is locked against other
/// changes of it only, so that rows referring to it are still written.
async fn lock_administration(
    transaction: &mut PgConnection,
    organization: OrganizationId,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "SELECT organization_id FROM organizations WHERE organization_id = $1 FOR NO KEY UPDATE",
    )
    .bind(organization)
    .execute(transaction)
    .await?;
    Ok(())
}

/// Refuses unless the organisation `transaction` acts for keeps an active
/// administrator who has enrolled: the link of one who has not may be lost
/// or expire, and nobody there could then give them another.
async fn keep_an_administrator(transaction: &mut PgConnection) -> Result<(), ChangeError> {
    let kept: bool = sqlx::query_scalar(
        "SELECT EXISTS (
           SELECT FROM staff_members
           WHERE 'administrator' = ANY (roles)
             AND deactivated_at IS NULL AND totp_secret IS NOT NULL
         )",
    )
    .fetch_one(transaction)
    .await?;
    if kept {
        Ok(())
    } else {
        Err(ChangeError::LastAdministrator)
    }
}

/// Inserts `members` in the organisation `organization`, which `transaction`
/// acts for, in the order of their email addresses, so that two that insert
/// the same ones at once wait for each other one way, and returns the
/// identifier of each: `None` for one whose address another staff member of
/// the installation has.
async fn insert_each(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    members: &[NewStaffMember<'_>],
) -> Result<Vec<Option<StaffMemberId>>, sqlx::Error> {
    let identifiers: Vec<StaffMemberId> =
        members.iter().map(|_| StaffMemberId::generate()).collect();
    let addresses: Vec<&str> = members
        .iter()
        .map(|member| member.email_address.as_str())
        .collect();
    let names: Vec<&str> = members
        .iter()
        .map(|member| member.display_name.as_str())
        .collect();
    let roles: Vec<String> = members
        .iter()
        .map(|member| {
            member
                .roles
                .iter()
                .map(|role| role.name())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    let inserted: HashSet<StaffMemberId> = sqlx::query_scalar(
        "INSERT INTO staff_members
           (organization_id, staff_member_id, email_address, display_name, roles)
         SELECT $1, given.staff_member_id, given.email_address, given.display_name,
                string_to_array(given.roles, ' ')
         FROM unnest($2::uuid[], $3::text[], $4::text[], $5::text[])
              AS given (staff_member_id, email_address, display_name, roles)
         ORDER BY lower(given.email_address COLLATE pg_c_utf8)
         ON CONFLICT DO NOTHING
         RETURNING staff_member_id",
    )
    .bind(organization)
    .bind(&identifiers)
    .bind(&addresses)
    .bind(&names)
    .bind(&roles)
    .fetch_all(transaction)
    .await?
    .into_iter()
    .collect();
    Ok(identifiers
        .into_iter()
        .map(|identifier| inserted.contains(&identifier).then_some(identifier))
        .collect())
}

/// Refuses `password` for `staff_member` of `organization` when it is a
/// commonly used one, or made of names whoever knows them knows.
///
/// # Errors
///
/// Refuses it with `password_too_common`, or returns the database's error.
async fn refuse_guessed(
    pool: &PgPool,
    organization: OrganizationId,
    staff_member: StaffMemberId,
    password: &Password,
) -> Result<(), ApiError> {
    let mut transaction = organization_transaction(pool, organization).await?;
    let member = load(&mut transaction, staff_member)
        .await?
        .ok_or(sqlx::Error::RowNotFound)?;
    let organization_name = organizations::load_name(&mut transaction).await?;
    transaction.commit().await?;
    let names: Vec<&str> = [
        Some(organization_name.as_str()),
        member.display_name.as_deref(),
        member.email_address.as_deref(),
    ]
    .into_iter()
    .flatten()
    .collect();
    if password.is_blocked(&names) {
        return Err(ApiError::new(
            Code::PasswordTooCommon,
            "the password is a commonly used one, or made of the name Provatia, the organisation's name, \
             the display name, or the email address",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    use provatia_api::text::TextError;

    /// platform/staff#Email address of 255 characters
    #[test]
    fn an_email_address_has_a_local_part_and_a_domain_and_no_space_or_control_character() {
        for written in [
            "rina@example.org",
            " rina@example.org\u{200B}",
            "rina@\u{AD}example\u{200D}.org",
        ] {
            let read = written.parse::<EmailAddress>().map(|address| address.0);
            assert_eq!(read, Ok("rina@example.org".to_owned()));
        }
        for refused in [
            "rina",
            "@example.org",
            "rina@",
            "rina @example.org",
            "rina\0@example.org",
            "",
        ] {
            assert_eq!(
                refused.parse::<EmailAddress>(),
                Err(EmailAddressError),
                "{refused:?}"
            );
        }
        let of = |characters: usize| format!("{}@example.org", "r".repeat(characters - 12));
        assert!(of(254).parse::<EmailAddress>().is_ok());
        assert_eq!(of(255).parse::<EmailAddress>(), Err(EmailAddressError));
    }

    #[test]
    fn a_display_name_has_1_to_200_characters() {
        let refused = Err(TextError::Length {
            max_characters: 200,
        });
        assert!("é".repeat(200).parse::<DisplayName>().is_ok());
        assert_eq!("".parse::<DisplayName>(), refused);
        assert_eq!("é".repeat(201).parse::<DisplayName>(), refused);
    }

    #[test]
    fn a_display_name_is_held_in_one_spelling() {
        let spelled = ["Rene\u{301}e", "Ren\u{e9}e"].map(str::parse::<DisplayName>);
        assert!(spelled[0].is_ok());
        assert_eq!(spelled[0], spelled[1]);
    }
}
