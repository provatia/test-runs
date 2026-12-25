//! The staff members of an organisation, which only a staff session whose
//! staff member holds the administrator role creates, lists, retrieves,
//! changes, resets, deactivates, and activates, and whose name it removes:
//! creating one discloses their invitation link, and resetting one a reset
//! link. No change leaves the organisation without an active administrator.

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use provatia_api::{Members, MergePatch, Page, PageQuery, fingerprint, member};
use serde::Serialize;
use sqlx::{PgConnection, PgPool};
use utoipa::ToSchema;

use super::assignments::{self, Assignment, MAX_ASSIGNMENTS, Room};
use super::links::{self};
use super::{
    ChangeError, DisplayName, EmailAddress, NewStaffMember, StaffMember, StaffMemberChange,
    StorageError,
};
use crate::access::Role;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, authorized_administrator, change, change_once};
use crate::api::idempotency::{IdempotencyKey, recorded};
use crate::api::path_id::PathId;
use crate::api::problem::{
    AdministratorChangeProblems, AdministratorProblems, ApiError, Code, ConfirmedChangeProblems,
    JsonProblems, MergePatchProblems, Problem, ServiceProblems,
};
use crate::api::{Created, created};
use crate::database::Database;
use crate::id::{ExaminationId, OrganizationId, StaffMemberId};
use crate::records::AuditRecord;
use crate::state::PublicUrl;
use provatia_api::{EntityTag, IfMatch, Tagged};

/// A staff member just created, with their invitation link.
#[derive(Serialize, ToSchema)]
pub(crate) struct InvitedStaffMember {
    /// The staff member.
    staff_member: StaffMember,
    /// The page of the staff interface at which they set a password and
    /// enrol in two-step verification, usable once within 72 hours, and
    /// disclosed in this response alone: a repeat of the creation omits it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(format = "uri", required = false, nullable = false)]
    invitation_link: Option<String>,
}

/// A staff member whose sign-in was reset, with their reset link.
#[derive(Serialize, ToSchema)]
pub(crate) struct ResetStaffMember {
    /// The staff member.
    staff_member: StaffMember,
    /// The page of the staff interface at which the staff member sets a new
    /// password and enrols in two-step verification again, usable once
    /// within 24 hours, and disclosed in this response alone: a repeat of
    /// the reset omits it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(format = "uri", required = false, nullable = false)]
    reset_link: Option<String>,
}

/// A request to create a staff member.
#[derive(Debug, ToSchema)]
pub(crate) struct CreateStaffMember {
    /// The email address they sign in with, of at most 254 characters,
    /// unique among the installation's staff members without regard to
    /// case.
    #[schema(value_type = String, max_length = 254)]
    email_address: EmailAddress,
    /// Their display name, of 1 to 200 characters.
    #[schema(value_type = String, min_length = 1, max_length = 200)]
    display_name: DisplayName,
    /// Their roles, one or more, each once.
    #[schema(value_type = std::collections::BTreeSet<Role>, min_items = 1)]
    roles: Vec<Role>,
}

impl CreateStaffMember {
    /// The request `members` hold.
    fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let email_address = members.required("email_address", member::parsed);
        let display_name = members.required("display_name", member::parsed);
        let roles = members.required("roles", member::enumerated_set);
        members.finish(email_address.zip(display_name).zip(roles).map(
            |((email_address, display_name), roles)| Self {
                email_address,
                display_name,
                roles,
            },
        ))
    }
}

/// A change to a staff member, as a JSON merge patch: each member given
/// replaces theirs.
#[derive(Debug, ToSchema)]
pub(crate) struct UpdateStaffMember {
    /// The email address they sign in with, of at most 254 characters,
    /// unique among the installation's staff members without regard to
    /// case; kept when omitted.
    #[schema(value_type = Option<String>, max_length = 254, required = false)]
    email_address: Option<EmailAddress>,
    /// Their display name, of 1 to 200 characters; kept when omitted.
    #[schema(value_type = Option<String>, min_length = 1, max_length = 200, required = false)]
    display_name: Option<DisplayName>,
    /// Their roles, one or more, each once; kept when omitted.
    #[schema(value_type = Option<std::collections::BTreeSet<Role>>, min_items = 1, required = false)]
    roles: Option<Vec<Role>>,
    /// The examinations, or rooms of them, they are assigned to, up to
    /// 1,000, in the place of theirs; kept when omitted.
    #[schema(value_type = Option<Vec<Assignment>>, max_items = 1000, required = false)]
    assignments: Option<Vec<(ExaminationId, Option<Room>)>>,
}

impl UpdateStaffMember {
    /// The change `members` hold.
    fn read(MergePatch(mut members): MergePatch<ApiError>) -> Result<Self, ApiError> {
        let email_address = members.optional("email_address", member::parsed);
        let display_name = members.optional("display_name", member::parsed);
        let roles = members.optional("roles", member::enumerated_set);
        let assignments = members.optional_each("assignments", 0..=MAX_ASSIGNMENTS, |entry| {
            let examination = entry.required("examination", member::identifier);
            let room = entry.required("room", |value| {
                if value.is_null() {
                    Ok(None)
                } else {
                    member::parsed(value).map(Some)
                }
            });
            examination.zip(room)
        });
        members.finish(Some(Self {
            email_address,
            display_name,
            roles,
            assignments,
        }))
    }

    /// Whether the change gives `current` another email address or other
    /// roles, and so changes who can sign in and what they can do then.
    fn changes_who_signs_in(&self, current: &StaffMember) -> bool {
        let addressed = self
            .email_address
            .as_ref()
            .is_some_and(|address| Some(address.as_str()) != current.email_address.as_deref());
        let empowered = self.roles.as_ref().is_some_and(|roles| {
            roles.len() != current.roles.len()
                || roles.iter().any(|role| !current.roles.contains(role))
        });
        addressed || empowered
    }
}

#[utoipa::path(
    post,
    path = "/staff-members",
    operation_id = "create_staff_member",
    tag = "staff-members",
    summary = "Create a staff member",
    description = "Creates a staff member of the organisation with no password, and returns them with their \
                   invitation link.",
    params(IdempotencyKey),
    request_body(content = CreateStaffMember, content_type = "application/json"),
    responses(
        (status = 201, description = "The staff member, with their invitation link", body = InvitedStaffMember, headers(("Location" = String, description = "The path of the staff member"))),
        (status = 400, description = "The body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ConfirmedChangeProblems,
        (status = 409, description = "Another staff member of the installation has the email address, compared without regard to case: `email_address_in_use`", body = Problem, content_type = "application/problem+json"),
        JsonProblems,
        (status = 422, description = "A member is missing or invalid, or unknown: `invalid_request`; or the `Idempotency-Key` header is invalid: `invalid_request`, or names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = [])),
)]
pub(crate) async fn create(
    State(database): State<Database>,
    State(PublicUrl(public_url)): State<PublicUrl>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    members: Members<ApiError>,
) -> Result<Created<InvitedStaffMember>, ApiError> {
    let once = key.of(members.fingerprint("create staff member", &[]));
    let request = CreateStaffMember::read(members)?;
    let organization = authenticated.organization();
    change_once(
        &database,
        organization,
        authenticated.actor(),
        Access::Administration,
        &once,
        async |transaction| {
            authenticated.require_confirmation(transaction).await?;
            let member = NewStaffMember {
                email_address: &request.email_address,
                display_name: &request.display_name,
                roles: &request.roles,
            };
            let (staff_member, secret) = super::invite(transaction, organization, &member).await?;
            let id = staff_member.id;
            Ok((
                id.to_string(),
                Changed::recorded(
                    (
                        StatusCode::CREATED,
                        Json(InvitedStaffMember {
                            staff_member,
                            invitation_link: Some(
                                links::invitation_url(&public_url, &secret).into(),
                            ),
                        }),
                    ),
                    AuditRecord::new("staff.create", &id),
                ),
            ))
        },
        async |transaction, staff_member| {
            let staff_member: StaffMemberId = recorded(&staff_member)?;
            let created = super::load(transaction, staff_member)
                .await?
                .ok_or_else(|| ApiError::not_found(format!("no staff member is {staff_member}")))?;
            Ok((
                StatusCode::CREATED,
                Json(InvitedStaffMember {
                    staff_member: created,
                    invitation_link: None,
                }),
            ))
        },
    )
    .await
    .map(|(_, Json(value))| {
        created(
            format!("/v1/staff-members/{}", value.staff_member.id),
            value,
        )
    })
}

#[utoipa::path(
    get,
    path = "/staff-members",
    operation_id = "list_staff_members",
    tag = "staff-members",
    summary = "List staff members",
    description = "The organisation's staff members, oldest first, a page at a time.",
    params(PageQuery),
    responses(
        (status = 200, description = "A page of staff members", body = Page<StaffMember>),
        (status = 400, description = "The query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        AdministratorProblems,
        (status = 422, description = "The limit or the cursor is invalid: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = [])),
)]
pub(crate) async fn list(
    State(pool): State<PgPool>,
    authenticated: Authenticated,
    page: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<StaffMember>>, ApiError> {
    let page = page?.0.validate()?;
    let organization = authenticated.organization();
    let mut transaction =
        authorized_administrator(&pool, organization, authenticated.actor()).await?;
    let rows = super::list(&mut transaction, page).await?;
    transaction.commit().await?;
    let page = page.page(rows, |member| member.id.uuid().as_u128());
    Ok(Json(page))
}

#[utoipa::path(
    get,
    path = "/staff-members/{staff_member}",
    operation_id = "get_staff_member",
    tag = "staff-members",
    summary = "Retrieve a staff member",
    params(("staff_member" = StaffMemberId, Path, description = "The staff member")),
    responses(
        (status = 200, description = "The staff member", body = StaffMember, headers(
            ("ETag" = String, description = "The entity tag of what a change of the staff member changes"),
        )),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        AdministratorProblems,
        (status = 404, description = "No staff member of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = [])),
)]
pub(crate) async fn get(
    State(pool): State<PgPool>,
    authenticated: Authenticated,
    PathId(staff_member): PathId<StaffMemberId>,
) -> Result<Tagged<StaffMember>, ApiError> {
    let organization = authenticated.organization();
    let mut transaction =
        authorized_administrator(&pool, organization, authenticated.actor()).await?;
    let found = super::load(&mut transaction, staff_member).await?;
    transaction.commit().await?;
    found
        .map(Tagged::of::<UpdateStaffMember>)
        .ok_or_else(|| ApiError::not_found(format!("no staff member is {staff_member}")))
}

#[utoipa::path(
    patch,
    path = "/staff-members/{staff_member}",
    operation_id = "update_staff_member",
    tag = "staff-members",
    summary = "Change a staff member",
    description = "Replaces the email address, the display name, the roles, the assignments, or any of them, of a \
                   staff member of the organisation, and returns the staff member; a patch with none of them changes \
                   nothing. Another email address ends their staff sessions and deletes any sign-in link of theirs, \
                   and leaves their password and two-step verification secret: they sign in with the new one, or, \
                   not enrolled yet, through the link of a reset.",
    params(("staff_member" = StaffMemberId, Path, description = "The staff member"), IfMatch),
    request_body(content = UpdateStaffMember, content_type = "application/merge-patch+json"),
    responses(
        (status = 200, description = "The staff member, changed", body = StaffMember, headers(
            ("ETag" = String, description = "The entity tag of what a change of the staff member changes"),
        )),
        (status = 400, description = "The path cannot be decoded, or the body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ConfirmedChangeProblems,
        (status = 404, description = "No staff member of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Another staff member of the installation has the email address, compared without regard to case: `email_address_in_use`; the roles would leave the organisation without an active administrator: `last_administrator`; or the staff member's name is removed: `former_staff_member`", body = Problem, content_type = "application/problem+json"),
        MergePatchProblems,
        (status = 422, description = "A member is invalid or unknown, or an assignment names an examination the organisation does not hold: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = [])),
)]
pub(crate) async fn update(
    State(database): State<Database>,
    authenticated: Authenticated,
    named: Result<PathId<StaffMemberId>, ApiError>,
    if_match: IfMatch,
    patch: MergePatch<ApiError>,
) -> Result<Tagged<StaffMember>, ApiError> {
    let PathId(staff_member) = named?;
    let request = UpdateStaffMember::read(patch)?;
    let organization = authenticated.organization();
    let unknown = || ApiError::not_found(format!("no staff member is {staff_member}"));
    change(
        &database,
        organization,
        authenticated.actor(),
        Access::Administration,
        async |transaction| {
            let current = to_change(transaction, organization, staff_member).await?;
            if_match.check(&EntityTag::of::<UpdateStaffMember>(&current))?;
            if request.changes_who_signs_in(&current) {
                authenticated.require_confirmation(transaction).await?;
            }
            if let Some(assignments) = &request.assignments {
                assignments::refuse_unknown(transaction, assignments).await?;
            }
            let addressed = match &request.email_address {
                Some(email_address) => {
                    super::update_email_address(transaction, staff_member, email_address).await?
                }
                None => false,
            };
            let (member, changed) = super::update(
                transaction,
                organization,
                staff_member,
                &StaffMemberChange {
                    display_name: request.display_name.as_ref(),
                    roles: request.roles.as_deref(),
                    assignments: request.assignments.as_deref(),
                },
            )
            .await
            .map_err(refusal)?
            .ok_or_else(unknown)?;
            let records = [
                (addressed, "staff.change_email_address"),
                (changed, "staff.update"),
            ]
            .into_iter()
            .filter(|(made, _)| *made)
            .map(|(_, action)| AuditRecord::new(action, &staff_member))
            .collect();
            Ok(Changed::of_each(
                Tagged::of::<UpdateStaffMember>(member),
                records,
                Vec::new(),
            ))
        },
    )
    .await
}

#[utoipa::path(
    post,
    path = "/staff-members/{staff_member}/reset",
    operation_id = "reset_staff_member",
    tag = "staff-members",
    summary = "Reset a staff member's sign-in",
    description = "Issues a reset link for a staff member of the organisation, in place of any sign-in link of \
                   theirs, removes their password and two-step verification secret, and ends their staff sessions, \
                   their device cookies, and the counts of their failed sign-ins, so that they sign in again only \
                   once they have used the link.",
    params(("staff_member" = StaffMemberId, Path, description = "The staff member"), IdempotencyKey),
    responses(
        (status = 200, description = "The staff member, with their reset link", body = ResetStaffMember),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ConfirmedChangeProblems,
        (status = 404, description = "No staff member of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The staff member's name is removed: `former_staff_member`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The `Idempotency-Key` header is invalid: `invalid_request`, or names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = [])),
)]
pub(crate) async fn reset(
    State(database): State<Database>,
    State(PublicUrl(public_url)): State<PublicUrl>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    PathId(staff_member): PathId<StaffMemberId>,
) -> Result<Json<ResetStaffMember>, ApiError> {
    let once = key.of(fingerprint(
        "reset staff member",
        &[staff_member.uuid().as_bytes()],
    ));
    let organization = authenticated.organization();
    let unknown = || ApiError::not_found(format!("no staff member is {staff_member}"));
    change_once(
        &database,
        organization,
        authenticated.actor(),
        Access::Administration,
        &once,
        async |transaction| {
            to_change(transaction, organization, staff_member).await?;
            authenticated.require_confirmation(transaction).await?;
            let secret = links::issue_reset(transaction, organization, staff_member)
                .await?
                .ok_or_else(unknown)?;
            let reset = super::load(transaction, staff_member)
                .await?
                .ok_or_else(unknown)?;
            Ok((
                staff_member.to_string(),
                Changed::recorded(
                    Json(ResetStaffMember {
                        staff_member: reset,
                        reset_link: Some(links::reset_url(&public_url, &secret).into()),
                    }),
                    AuditRecord::new("staff.reset", &staff_member),
                ),
            ))
        },
        async |transaction, _| {
            let reset = super::load(transaction, staff_member)
                .await?
                .ok_or_else(unknown)?;
            Ok(Json(ResetStaffMember {
                staff_member: reset,
                reset_link: None,
            }))
        },
    )
    .await
}

#[utoipa::path(
    post,
    path = "/staff-members/{staff_member}/deactivation",
    operation_id = "deactivate_staff_member",
    tag = "staff-members",
    summary = "Deactivate a staff member",
    description = "Deactivates a staff member of the organisation, which ends their staff sessions, deletes any \
                   sign-in link of theirs, and refuses their sign-ins until they are activated again; every record \
                   that names them keeps naming them. Deactivating one already deactivated changes nothing.",
    params(("staff_member" = StaffMemberId, Path, description = "The staff member"), IdempotencyKey),
    responses(
        (status = 200, description = "The staff member, deactivated", body = StaffMember),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        AdministratorChangeProblems,
        (status = 404, description = "No staff member of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The staff member is the organisation's last active administrator: `last_administrator`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The `Idempotency-Key` header is invalid: `invalid_request`, or names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = [])),
)]
pub(crate) async fn deactivate(
    State(database): State<Database>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    PathId(staff_member): PathId<StaffMemberId>,
) -> Result<Json<StaffMember>, ApiError> {
    set_deactivated(&database, authenticated, key, staff_member, true).await
}

#[utoipa::path(
    post,
    path = "/staff-members/{staff_member}/activation",
    operation_id = "activate_staff_member",
    tag = "staff-members",
    summary = "Activate a staff member",
    description = "Activates a deactivated staff member of the organisation again, who then signs in as before, \
                   with their password and two-step verification. Activating one who is active changes nothing.",
    params(("staff_member" = StaffMemberId, Path, description = "The staff member"), IdempotencyKey),
    responses(
        (status = 200, description = "The staff member, active", body = StaffMember),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        AdministratorChangeProblems,
        (status = 404, description = "No staff member of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The staff member's name is removed: `former_staff_member`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The `Idempotency-Key` header is invalid: `invalid_request`, or names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = [])),
)]
pub(crate) async fn activate(
    State(database): State<Database>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    PathId(staff_member): PathId<StaffMemberId>,
) -> Result<Json<StaffMember>, ApiError> {
    set_deactivated(&database, authenticated, key, staff_member, false).await
}

/// Deactivates the staff member `staff_member` when `deactivated`, or
/// activates them, for the administrator `authenticated`, and answers with
/// them; a request that changes nothing leaves no record.
async fn set_deactivated(
    database: &Database,
    authenticated: Authenticated,
    key: IdempotencyKey,
    staff_member: StaffMemberId,
    deactivated: bool,
) -> Result<Json<StaffMember>, ApiError> {
    let action = if deactivated {
        "staff.deactivate"
    } else {
        "staff.activate"
    };
    let once = key.of(fingerprint(action, &[staff_member.uuid().as_bytes()]));
    let organization = authenticated.organization();
    let unknown = || ApiError::not_found(format!("no staff member is {staff_member}"));
    change_once(
        database,
        organization,
        authenticated.actor(),
        Access::Administration,
        &once,
        async |transaction| {
            if !deactivated {
                to_change(transaction, organization, staff_member).await?;
            }
            let (member, changed) =
                super::update_deactivated(transaction, organization, staff_member, deactivated)
                    .await
                    .map_err(refusal)?
                    .ok_or_else(unknown)?;
            let answer = Json(member);
            Ok((
                staff_member.to_string(),
                Changed::recorded_if(changed, answer, AuditRecord::new(action, &staff_member)),
            ))
        },
        async |transaction, _| {
            let member = super::load(transaction, staff_member)
                .await?
                .ok_or_else(unknown)?;
            Ok(Json(member))
        },
    )
    .await
}

#[utoipa::path(
    delete,
    path = "/staff-members/{staff_member}/name",
    operation_id = "remove_staff_member_name",
    tag = "staff-members",
    summary = "Remove the name of a staff member who left",
    description = "Removes the display name and the email address of a deactivated staff member of the organisation \
                   for good. Every record that names them by their identifier keeps naming them, a signature of a \
                   report keeps the name they signed it with, and another staff member may have the email address. \
                   They are not changed, reset, or activated again. Removing the name of one who has none changes \
                   nothing.",
    params(("staff_member" = StaffMemberId, Path, description = "The staff member")),
    responses(
        (status = 200, description = "The staff member, without a name", body = StaffMember),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        AdministratorChangeProblems,
        (status = 404, description = "No staff member of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The staff member is active: `staff_member_active`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = [])),
)]
pub(crate) async fn remove_name(
    State(database): State<Database>,
    authenticated: Authenticated,
    PathId(staff_member): PathId<StaffMemberId>,
) -> Result<Json<StaffMember>, ApiError> {
    let organization = authenticated.organization();
    change(
        &database,
        organization,
        authenticated.actor(),
        Access::Administration,
        async |transaction| {
            let (member, removed) = super::remove_name(transaction, organization, staff_member)
                .await?
                .ok_or_else(|| ApiError::not_found(format!("no staff member is {staff_member}")))?;
            if member.active {
                return Err(ApiError::new(
                    Code::StaffMemberActive,
                    "the name of a staff member is removed once they are deactivated",
                ));
            }
            Ok(Changed::recorded_if(
                removed,
                Json(member),
                AuditRecord::new("staff.remove_name", &staff_member),
            ))
        },
    )
    .await
}

/// The staff member `staff_member` of the organisation `organization`, which
/// `transaction` acts for, of whom no other change comes before the
/// transaction ends.
///
/// # Errors
///
/// Returns 404 when the organisation has no such staff member, 409 and
/// `former_staff_member` when their name is removed, or the database's error.
async fn to_change(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    staff_member: StaffMemberId,
) -> Result<StaffMember, ApiError> {
    super::lock_administration(transaction, organization).await?;
    let member = super::load(transaction, staff_member)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("no staff member is {staff_member}")))?;
    if member.display_name.is_none() {
        return Err(ApiError::new(
            Code::FormerStaffMember,
            "the staff member's name is removed, and they are changed no more",
        ));
    }
    Ok(member)
}

impl From<StorageError> for ApiError {
    fn from(error: StorageError) -> Self {
        match error {
            StorageError::EmailAddressInUse => {
                Self::new(Code::EmailAddressInUse, error.to_string())
            }
            StorageError::Database(error) => error.into(),
        }
    }
}

/// The problem a change to a staff member that is refused, or that failed,
/// is answered with.
fn refusal(error: ChangeError) -> ApiError {
    match error {
        ChangeError::LastAdministrator => ApiError::new(
            Code::LastAdministrator,
            "the change would leave the organisation without an active administrator",
        ),
        ChangeError::Database(error) => error.into(),
    }
}
