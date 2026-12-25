//! A staff member's own operations, which a staff session performs
//! whatever its roles: reading their own staff member, with their roles
//! and scopes, setting their locale, changing their password, confirming who
//! they are, and listing and ending their staff sessions.

use std::fmt;

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::http::header::SET_COOKIE;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use provatia_api::{Members, MergePatch, Page, PageQuery, member};
use provatia_service::log;
use provatia_service::sealing::SealingKeys;
use serde::Serialize;
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::assignments::Assignment;
use super::passwords::{Hashing, Password};
use super::sessions::{self, Credentials, SignInError, SignedIn};
use super::{Locale, totp};
use crate::access::{Role, Scope, scopes_of};
use crate::api::change::{Access, Changed, change};
use crate::api::path_id::PathId;
use crate::api::problem::{
    ApiError, Code, JsonProblems, MergePatchProblems, Problem, ServiceProblems,
    StaffSessionProblems,
};
use crate::api::session::{StaffSession, device_cookie, require_confirmation, set_cookie};
use crate::candidates::photos;
use crate::database::{Database, organization_transaction};
use crate::id::{StaffMemberId, StaffSessionId};
use crate::records::{Actor, AuditRecord};
use provatia_api::{EntityTag, IfMatch, Tagged};

/// A staff member as they read themselves.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct Me {
    /// Their identifier.
    id: StaffMemberId,
    /// The email address they sign in with.
    email_address: String,
    /// Their display name.
    display_name: String,
    /// Their roles.
    roles: Vec<Role>,
    /// The scopes their roles give.
    scopes: Vec<Scope>,
    /// The locale they chose for the staff interface, or `null` while
    /// they have chosen none, when the interface follows their browser's
    /// languages.
    #[schema(required = true)]
    locale: Option<Locale>,
    /// The examinations, or rooms of them, they are assigned to.
    assignments: Vec<Assignment>,
    /// Whether their organisation holds its candidates' photos.
    photos_held: bool,
}

/// The staff member of `signed_in`, as they read themselves.
async fn read_own(pool: &PgPool, signed_in: SignedIn) -> Result<Me, sqlx::Error> {
    let mut transaction = organization_transaction(pool, signed_in.organization).await?;
    let me = own(&mut transaction, signed_in).await?;
    transaction.commit().await?;
    Ok(me)
}

/// The staff member of `signed_in`, as they read themselves, read in
/// `transaction`.
async fn own(transaction: &mut PgConnection, signed_in: SignedIn) -> Result<Me, sqlx::Error> {
    let member = super::load(transaction, signed_in.staff_member)
        .await?
        .ok_or(sqlx::Error::RowNotFound)?;
    let photos_held = photos::load_retention(transaction).await?.is_some();
    // Who is signed in is active, and so has both.
    let (Some(email_address), Some(display_name)) = (member.email_address, member.display_name)
    else {
        return Err(sqlx::Error::RowNotFound);
    };
    Ok(Me {
        id: member.id,
        email_address,
        display_name,
        scopes: scopes_of(&member.roles),
        roles: member.roles,
        locale: member.locale,
        assignments: member.assignments,
        photos_held,
    })
}

/// A change to one's own staff member, as a JSON merge patch.
#[derive(Debug, ToSchema)]
pub(crate) struct UpdateOwnStaffMember {
    /// The locale the staff interface shows, or `null`, which removes the
    /// choice; kept when omitted.
    #[schema(value_type = Option<Locale>, required = false)]
    locale: Option<LocaleChange>,
}

/// A change of the locale a staff member chose.
#[derive(Debug, Clone, Copy)]
enum LocaleChange {
    /// They choose this locale.
    To(Locale),
    /// They no longer have a choice.
    Removed,
}

impl LocaleChange {
    /// The locale they have chosen after the change, if any.
    fn chosen(self) -> Option<Locale> {
        match self {
            LocaleChange::To(locale) => Some(locale),
            LocaleChange::Removed => None,
        }
    }
}

impl UpdateOwnStaffMember {
    /// The change `members` hold.
    fn read(MergePatch(mut members): MergePatch<ApiError>) -> Result<Self, ApiError> {
        let locale = members.optional("locale", |value| {
            if value.is_null() {
                Ok(LocaleChange::Removed)
            } else {
                member::enumerated(value).map(LocaleChange::To)
            }
        });
        members.finish(Some(Self { locale }))
    }
}

/// A change of one's own password, with the current password and a
/// one-time password. Its `Debug` form shows none of them.
#[derive(ToSchema)]
pub(crate) struct ChangePassword {
    /// The password the staff member has now.
    current_password: String,
    /// The new password: any text of 15 to 128 characters but a commonly
    /// used password or one made of names known of the staff member.
    #[schema(value_type = String, min_length = 15, max_length = 128)]
    password: Password,
    /// The code of 6 digits the staff member's authenticator shows.
    code: String,
}

impl ChangePassword {
    /// The change `members` hold.
    fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let current_password = members.required("current_password", member::string);
        let password = members.required("password", member::parsed);
        let code = members.required("code", member::string);
        members
            .finish(current_password.zip(password).zip(code))
            .map(|((current_password, password), code)| Self {
                current_password,
                password,
                code,
            })
    }
}

impl fmt::Debug for ChangePassword {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ChangePassword(..)")
    }
}

#[utoipa::path(
    get,
    path = "/me",
    operation_id = "get_own_staff_member",
    tag = "staff",
    summary = "Retrieve one's own staff member",
    description = "The staff member of the request's staff session, with their roles, the scopes the roles give, \
                   their locale, their assignments, and whether their organisation holds its candidates' photos.",
    responses(
        (status = 200, description = "The staff member", body = Me, headers(
            ("ETag" = String, description = "The entity tag of what a change of the staff member changes"),
        )),
        StaffSessionProblems,
        ServiceProblems,
    ),
    security(("staff_session" = [])),
)]
pub(crate) async fn read(
    State(pool): State<PgPool>,
    session: StaffSession,
) -> Result<Tagged<Me>, ApiError> {
    let me = read_own(&pool, session.signed_in).await?;
    Ok(Tagged::of::<UpdateOwnStaffMember>(me))
}

#[utoipa::path(
    patch,
    path = "/me",
    operation_id = "update_own_staff_member",
    tag = "staff",
    summary = "Change one's own staff member",
    description = "Sets the locale the staff member of the request's staff session chose, or with `null` removes \
                   the choice, and returns the staff member.",
    params(IfMatch),
    request_body(content = UpdateOwnStaffMember, content_type = "application/merge-patch+json"),
    responses(
        (status = 200, description = "The staff member, changed", body = Me, headers(
            ("ETag" = String, description = "The entity tag of what a change of the staff member changes"),
        )),
        (status = 400, description = "The body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        StaffSessionProblems,
        (status = 403, description = "The request comes from another origin than the assessment platform's: `cross_origin_request`", body = Problem, content_type = "application/problem+json"),
        MergePatchProblems,
        (status = 422, description = "The locale is not `en` or `id`, or a member is unknown: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = [])),
)]
pub(crate) async fn update(
    State(database): State<Database>,
    session: StaffSession,
    if_match: IfMatch,
    patch: MergePatch<ApiError>,
) -> Result<Tagged<Me>, ApiError> {
    let asked = UpdateOwnStaffMember::read(patch)?;
    let signed_in = session.signed_in;
    let staff_member = signed_in.staff_member;
    change(
        &database,
        signed_in.organization,
        Actor::StaffMember(staff_member),
        Access::Own,
        async |transaction| {
            super::lock(transaction, staff_member).await?;
            if_match.check(&EntityTag::of::<UpdateOwnStaffMember>(
                &own(transaction, signed_in).await?,
            ))?;
            let changed = match asked.locale {
                Some(locale) => {
                    super::update_locale(transaction, staff_member, locale.chosen()).await?
                }
                None => false,
            };
            let me = Tagged::of::<UpdateOwnStaffMember>(own(transaction, signed_in).await?);
            let record = AuditRecord::new("staff.set_locale", &staff_member);
            Ok(Changed::recorded_if(changed, me, record))
        },
    )
    .await
}

/// The new password is checked against the blocklist before either
/// password is hashed, so that a blocked one costs no hash.
#[utoipa::path(
    post,
    path = "/me/password",
    operation_id = "change_own_password",
    tag = "staff",
    summary = "Change one's own password",
    description = "Changes the password of the staff member of the request's staff session, given the current \
                   password and the one-time password of the current time step or the one before, later than the \
                   last one accepted, ends every other staff session of theirs, and gives this one another cookie. A wrong current password and a \
                   wrong code are refused alike, are counted with the failed sign-ins, and are refused while sign-ins \
                   are.",
    request_body(content = ChangePassword, content_type = "application/json"),
    responses(
        (status = 204, description = "The password is changed, and the staff member's other staff sessions ended", headers(("Set-Cookie" = String, description = "The staff session's cookie from now on; the former one ends"))),
        (status = 400, description = "The body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        StaffSessionProblems,
        (status = 403, description = "The current password or the code is wrong: `reauthentication_failed`; or the request comes from another origin than the assessment platform's: `cross_origin_request`", body = Problem, content_type = "application/problem+json"),
        JsonProblems,
        (status = 422, description = "A member is missing, or the new password has fewer than 15 characters or more than 128: `invalid_request`; or the new password is a commonly used one, or made of names known of the staff member: `password_too_common`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
        (status = 503, description = "The database did not answer in time, or others leave no turn to check the password: `temporarily_unavailable`; the request may be repeated", body = Problem, content_type = "application/problem+json", headers(
            ("Retry-After" = u64, description = "The seconds after which to repeat the request"),
        )),
    ),
    security(("staff_session" = [])),
)]
pub(crate) async fn change_password(
    State(database): State<Database>,
    State(key): State<SealingKeys>,
    State(hashing): State<Hashing>,
    headers: HeaderMap,
    session: StaffSession,
    members: Members<ApiError>,
) -> Result<Response, ApiError> {
    let request = ChangePassword::read(members)?;
    let signed_in = session.signed_in;
    super::refuse_guessed(
        database.pool(),
        signed_in.organization,
        signed_in.staff_member,
        &request.password,
    )
    .await?;
    let credentials = Credentials {
        password: &request.current_password,
        code: &request.code,
        device_cookie: device_cookie(&headers),
    };
    let (checked, hash) = sessions::check_password_change(
        database.pool(),
        &key,
        &hashing,
        signed_in,
        &credentials,
        totp::current_step(),
        request.password,
    )
    .await
    .map_err(refusal)?;
    change(
        &database,
        signed_in.organization,
        Actor::StaffMember(signed_in.staff_member),
        Access::Own,
        async |transaction| {
            let secret = sessions::change_password(
                transaction,
                signed_in.organization,
                &checked,
                &hash,
                session.id,
            )
            .await
            .map_err(refusal)?;
            Ok(Changed::recorded(
                (StatusCode::NO_CONTENT, [(SET_COOKIE, set_cookie(&secret))]).into_response(),
                AuditRecord::new("staff.change_password", &signed_in.staff_member),
            ))
        },
    )
    .await
}

/// The problem a change of password or a confirmation that failed is answered
/// with.
fn refusal(error: SignInError) -> ApiError {
    match error {
        SignInError::Failed => ApiError::new(
            Code::ReauthenticationFailed,
            "the password and the one-time password do not identify the staff member",
        ),
        SignInError::Database(error) => error.into(),
        SignInError::Hash(error) => error.into(),
        SignInError::Sealed(_) | SignInError::Unreadable => {
            ApiError::internal(&error.to_string(), [("error", json!(log::chain(&error)))])
        }
    }
}

/// What a staff member confirms who they are with. Its `Debug` form shows
/// none of it.
#[derive(ToSchema)]
pub(crate) struct Confirm {
    /// The staff member's password.
    password: String,
    /// The code of 6 digits the staff member's authenticator shows.
    code: String,
}

impl Confirm {
    /// The confirmation `members` hold.
    fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let password = members.required("password", member::string);
        let code = members.required("code", member::string);
        members
            .finish(password.zip(code))
            .map(|(password, code)| Self { password, code })
    }
}

impl fmt::Debug for Confirm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Confirm(..)")
    }
}

#[utoipa::path(
    post,
    path = "/me/confirmation",
    operation_id = "confirm_own_staff_member",
    tag = "staff",
    summary = "Confirm who one is",
    description = "Confirms who the staff member of the request's staff session is, given their password and the \
                   one-time password of the current time step or the one before, later than the last one accepted. \
                   For 10 minutes the staff session then makes the requests that need a confirmation, as it does \
                   for 10 minutes after its sign-in. A wrong password and a wrong code are refused alike, are \
                   counted with the failed sign-ins, and are refused while sign-ins are.",
    request_body(content = Confirm, content_type = "application/json"),
    responses(
        (status = 204, description = "The staff member confirmed who they are", headers(("Set-Cookie" = String, description = "The staff session's cookie from now on; the former one ends"))),
        (status = 400, description = "The body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        StaffSessionProblems,
        (status = 403, description = "The password or the code is wrong: `reauthentication_failed`; or the request comes from another origin than the assessment platform's: `cross_origin_request`", body = Problem, content_type = "application/problem+json"),
        JsonProblems,
        (status = 422, description = "A member is missing, unknown, or no string: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
        (status = 503, description = "The database did not answer in time, or others leave no turn to check the password: `temporarily_unavailable`; the request may be repeated", body = Problem, content_type = "application/problem+json", headers(
            ("Retry-After" = u64, description = "The seconds after which to repeat the request"),
        )),
    ),
    security(("staff_session" = [])),
)]
pub(crate) async fn confirm(
    State(database): State<Database>,
    State(key): State<SealingKeys>,
    State(hashing): State<Hashing>,
    headers: HeaderMap,
    session: StaffSession,
    members: Members<ApiError>,
) -> Result<Response, ApiError> {
    let request = Confirm::read(members)?;
    let signed_in = session.signed_in;
    let credentials = Credentials {
        password: &request.password,
        code: &request.code,
        device_cookie: device_cookie(&headers),
    };
    let checked = sessions::reauthenticate(
        database.pool(),
        &key,
        &hashing,
        signed_in,
        &credentials,
        totp::current_step(),
    )
    .await
    .map_err(refusal)?;
    change(
        &database,
        signed_in.organization,
        Actor::StaffMember(signed_in.staff_member),
        Access::Own,
        async |transaction| {
            let secret =
                sessions::confirm(transaction, signed_in.organization, &checked, session.id)
                    .await
                    .map_err(refusal)?;
            Ok(Changed::recorded(
                (StatusCode::NO_CONTENT, [(SET_COOKIE, set_cookie(&secret))]).into_response(),
                AuditRecord::new("staff.confirm", &signed_in.staff_member),
            ))
        },
    )
    .await
}

/// One of the staff sessions a staff member has.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct OwnStaffSession {
    /// Its identifier.
    id: StaffSessionId,
    /// When the staff member signed in.
    #[serde(with = "time::serde::rfc3339")]
    started_at: OffsetDateTime,
    /// When it made its last request, up to a minute before it did.
    #[serde(with = "time::serde::rfc3339")]
    last_request_at: OffsetDateTime,
    /// The `User-Agent` header of the sign-in, which names the browser and
    /// the system, its first 512 bytes, or `null` when there was none.
    #[schema(required = true)]
    user_agent: Option<String>,
    /// Whether it is the one that makes the request.
    current: bool,
}

#[utoipa::path(
    get,
    path = "/me/staff-sessions",
    operation_id = "list_own_staff_sessions",
    tag = "staff",
    summary = "List one's own staff sessions",
    description = "The staff sessions of the staff member of the request's staff session that have not ended, \
                   oldest first, a page at a time.",
    params(PageQuery),
    responses(
        (status = 200, description = "A page of staff sessions", body = Page<OwnStaffSession>),
        (status = 400, description = "The query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        StaffSessionProblems,
        (status = 422, description = "The limit or the cursor is invalid: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = [])),
)]
pub(crate) async fn list_sessions(
    State(pool): State<PgPool>,
    session: StaffSession,
    page: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<OwnStaffSession>>, ApiError> {
    let page = page?.0.validate()?;
    let SignedIn {
        organization,
        staff_member,
    } = session.signed_in;
    let mut transaction = organization_transaction(&pool, organization).await?;
    let rows = sessions::list(&mut transaction, staff_member, page).await?;
    transaction.commit().await?;
    let sessions = rows
        .into_iter()
        .map(|own| OwnStaffSession {
            id: own.id,
            started_at: own.started_at,
            last_request_at: own.last_request_at,
            user_agent: own.user_agent,
            current: own.id == session.id,
        })
        .collect();
    Ok(Json(page.page(sessions, |own: &OwnStaffSession| {
        own.id.uuid().as_u128()
    })))
}

#[utoipa::path(
    delete,
    path = "/me/staff-sessions/{staff_session}",
    operation_id = "end_own_staff_session",
    tag = "staff",
    summary = "End one of one's own staff sessions",
    description = "Ends a staff session of the staff member of the request's staff session, whose next request is \
                   refused.",
    params(("staff_session" = StaffSessionId, Path, description = "The staff session")),
    responses(
        (status = 204, description = "The staff session ended"),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        StaffSessionProblems,
        (status = 403, description = "The staff member did not confirm who they are within the last 10 minutes: `confirmation_required`; or the request comes from another origin than the assessment platform's: `cross_origin_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "The staff member has no staff session with the identifier that has not ended, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = [])),
)]
pub(crate) async fn end_session(
    State(database): State<Database>,
    session: StaffSession,
    PathId(ended): PathId<StaffSessionId>,
) -> Result<StatusCode, ApiError> {
    let signed_in = session.signed_in;
    change(
        &database,
        signed_in.organization,
        Actor::StaffMember(signed_in.staff_member),
        Access::Own,
        async |transaction| {
            require_confirmation(transaction, session.id).await?;
            if !sessions::delete_own(transaction, signed_in.staff_member, ended).await? {
                return Err(ApiError::not_found(format!("no staff session is {ended}")));
            }
            Ok(Changed::recorded(
                StatusCode::NO_CONTENT,
                AuditRecord::new(END_SESSION, &ended),
            ))
        },
    )
    .await
}

/// The action of the audit record of a staff session its staff member ended.
const END_SESSION: &str = "staff.end_session";

/// How many staff sessions were ended.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct EndedStaffSessions {
    /// How many had not ended before.
    ended: usize,
}

#[utoipa::path(
    post,
    path = "/me/staff-sessions/end-others",
    operation_id = "end_other_own_staff_sessions",
    tag = "staff",
    summary = "End one's other staff sessions",
    description = "Ends every staff session of the staff member of the request's staff session but that one.",
    responses(
        (status = 200, description = "How many ended", body = EndedStaffSessions),
        StaffSessionProblems,
        (status = 403, description = "The staff member did not confirm who they are within the last 10 minutes: `confirmation_required`; or the request comes from another origin than the assessment platform's: `cross_origin_request`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = [])),
)]
pub(crate) async fn end_other_sessions(
    State(database): State<Database>,
    session: StaffSession,
) -> Result<Json<EndedStaffSessions>, ApiError> {
    let signed_in = session.signed_in;
    change(
        &database,
        signed_in.organization,
        Actor::StaffMember(signed_in.staff_member),
        Access::Own,
        async |transaction| {
            require_confirmation(transaction, session.id).await?;
            let ended =
                sessions::delete_others(transaction, signed_in.staff_member, session.id).await?;
            Ok(Changed::of_each(
                Json(EndedStaffSessions { ended: ended.len() }),
                ended
                    .iter()
                    .map(|ended| AuditRecord::new(END_SESSION, ended))
                    .collect(),
                Vec::new(),
            ))
        },
    )
    .await
}
