//! The sign-in endpoints: signing in, which starts a staff session and sets
//! its cookie and a device cookie, and signing out; and those that take a
//! sign-in link, whose secret the staff interface reads from the link's
//! fragment and sends as a bearer token. Through a link the staff member sets
//! a password, starts the enrolment in two-step verification, which discloses
//! its secret, and confirms it with a code, which uses the link up and signs
//! them in.

use std::fmt;

use axum::Json;
use axum::extract::State;
use axum::http::header::{SET_COOKIE, USER_AGENT};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{AppendHeaders, IntoResponse, Response};
use provatia_api::{BearerError, InvalidField, Members, RequestError, bearer_token, member};
use provatia_service::log;
use provatia_service::sealing::SealingKeys;
use serde::Serialize;
use serde_json::json;
use sqlx::PgPool;
use utoipa::ToSchema;

use super::links::{self, LinkError};
use super::passwords::{Hashing, Password};
use super::sessions::{self, Credentials, SignInError, SignedIn};
use super::{device_cookies, totp};
use crate::access::Role;
use crate::api::change::{Access, Changed, change};
use crate::api::problem::{ApiError, Code};
use crate::api::session::{
    StaffSession, device_cookie, removed_cookie, session_cookie, set_cookie, set_device_cookie,
};
use crate::database::{Database, organization_transaction};
use crate::id::{OrganizationId, StaffMemberId};
use crate::metrics::{self, Outcome};
use crate::organizations;
use crate::records::{Actor, AuditRecord};

/// A sign-in: an email address, its password, and a one-time password. Its
/// `Debug` form shows the email address alone.
#[derive(ToSchema)]
struct StartStaffSession {
    /// The email address, compared without regard to case.
    email_address: String,
    /// The password.
    password: String,
    /// The code of 6 digits the staff member's authenticator shows.
    code: String,
}

impl StartStaffSession {
    /// The sign-in `members` hold.
    fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let email_address = members.required("email_address", member::string);
        let password = members.required("password", member::string);
        let code = members.required("code", member::string);
        members.finish(email_address.zip(password).zip(code)).map(
            |((email_address, password), code)| Self {
                email_address,
                password,
                code,
            },
        )
    }
}

impl fmt::Debug for StartStaffSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StartStaffSession")
            .field("email_address", &self.email_address)
            .finish_non_exhaustive()
    }
}

#[utoipa::path(
    post,
    path = "/sign-in",
    operation_id = "sign_in",
    tag = "sign-in",
    summary = "Sign in",
    description = "Starts a staff session for an email address, its password, and the one-time password of the \
                   current time step or the one before, later than the last one accepted, and sets its cookie and a \
                   device cookie, which authorises no request. The staff session whose cookie the request \
                   carries ends. A staff member's failed sign-ins are counted apart \
                   for each device cookie of theirs a browser presents and together for the browsers that present \
                   none; after every tenth failure in a row a count's sign-ins are refused for 15 minutes, and after \
                   the hundredth until the staff member is reset. A sign-in that is not accepted is answered alike \
                   whatever was wrong, a refusal included, and no sooner than half a second.",
    request_body(content = StartStaffSession, content_type = "application/json"),
    responses(
        (status = 204, description = "The staff session started", headers(("Set-Cookie" = String, description = "The staff session's cookie, and the device cookie"))),
        (status = 401, description = "The sign-in is not accepted: `sign_in_failed`", headers(
            ("WWW-Authenticate" = String, description = "The challenge `Cookie realm=\"staff_session\"`, of the cookie an accepted sign-in sets"),
        )),
        (status = 422, description = "A member is missing or is not a string: `invalid_request`"),
        (status = 503, description = "The database did not answer in time, or others leave no turn to check the password, which counts as no failed sign-in: `temporarily_unavailable`; the request may be repeated"),
    ),
)]
pub(crate) async fn sign_in(
    State(pool): State<PgPool>,
    State(key): State<SealingKeys>,
    State(hashing): State<Hashing>,
    headers: HeaderMap,
    members: Members<ApiError>,
) -> Result<Response, ApiError> {
    let request = StartStaffSession::read(members)?;
    let credentials = Credentials {
        password: &request.password,
        code: &request.code,
        device_cookie: device_cookie(&headers),
    };
    let signed_in = async {
        sessions::sign_in(
            &pool,
            &key,
            &hashing,
            &request.email_address,
            &credentials,
            totp::current_step(&pool).await?,
            user_agent(&headers),
        )
        .await
    }
    .await;
    metrics::record_sign_in(match &signed_in {
        Ok(_) => Outcome::Accepted,
        Err(SignInError::Failed) => Outcome::Refused,
        Err(_) => Outcome::Failed,
    });
    let started = signed_in.map_err(|error| match error {
        SignInError::Failed => ApiError::new(
            Code::SignInFailed,
            "the email address, the password, and the one-time password do not sign in \
                 together",
        )
        .with_session_challenge(),
        error => error.into(),
    })?;
    end_former(&pool, &headers).await;
    let cookies = [
        set_cookie(&started.session),
        set_device_cookie(&started.device_cookie),
    ];
    Ok(giving(cookies))
}

/// Ends the staff session that the browser which sent `headers` held, once
/// another has started in it. The sign-in stands when that fails: its code or
/// its link is used up, and the former staff session ends unused.
async fn end_former(pool: &PgPool, headers: &HeaderMap) {
    let Some(former) = session_cookie(headers) else {
        return;
    };
    if let Err(error) = sessions::end_former(pool, former).await {
        log::error(
            "the former staff session of a browser is not ended",
            [("error", json!(log::chain(&error)))],
        );
    }
}

/// The answer without a body that sets `cookies`.
fn giving(cookies: impl IntoIterator<Item = String>) -> Response {
    let headers: Vec<_> = cookies
        .into_iter()
        .map(|cookie| (SET_COOKIE, cookie))
        .collect();
    (StatusCode::NO_CONTENT, AppendHeaders(headers)).into_response()
}

/// What the browser which sent `headers` says of itself, if anything.
fn user_agent(headers: &HeaderMap) -> Option<&str> {
    headers.get(USER_AGENT)?.to_str().ok()
}

#[utoipa::path(
    post,
    path = "/sign-out",
    operation_id = "sign_out",
    tag = "sign-in",
    summary = "Sign out",
    description = "Ends the request's staff session and removes its cookie.",
    responses(
        (status = 204, description = "The staff session ended", headers(("Set-Cookie" = String, description = "The removal of the staff session's cookie"))),
    ),
    security(("staff_session" = [])),
)]
pub(crate) async fn sign_out(
    State(database): State<Database>,
    session: StaffSession,
) -> Result<Response, ApiError> {
    let SignedIn {
        organization,
        staff_member,
    } = session.signed_in;
    change(
        &database,
        organization,
        Actor::StaffMember(staff_member),
        Access::Own,
        async |transaction| {
            let ended = sessions::sign_out(transaction, &session.secret).await?;
            Ok(Changed::recorded_if(
                ended,
                (StatusCode::NO_CONTENT, [(SET_COOKIE, removed_cookie())]).into_response(),
                AuditRecord::new("staff.sign_out", &staff_member),
            ))
        },
    )
    .await
}

/// The security scheme of a sign-in link.
const REALM: &str = "sign_in_link";

/// A password to set through a sign-in link.
#[derive(Debug, ToSchema)]
struct SetPassword {
    /// The password: any text of 15 to 128 characters, counted, compared,
    /// and hashed in Unicode Normalization Form C, so that an accented
    /// letter typed on another keyboard is the same.
    #[schema(value_type = String, min_length = 15, max_length = 128)]
    password: Password,
}

impl SetPassword {
    /// The password `members` hold.
    fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let password = members.required("password", member::parsed);
        members.finish(password).map(|password| Self { password })
    }
}

/// A code that confirms an enrolment. Its `Debug` form omits it.
#[derive(ToSchema)]
struct ConfirmEnrollment {
    /// The code of 6 digits the disclosed secret gives now.
    code: String,
}

impl ConfirmEnrollment {
    /// The code `members` hold.
    fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let code = members.required("code", member::string);
        members.finish(code).map(|code| Self { code })
    }
}

impl fmt::Debug for ConfirmEnrollment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ConfirmEnrollment(..)")
    }
}

/// Whether the link can be used, and whether the password is blocked, are
/// read before the password is hashed, so that neither an unknown link nor
/// a blocked password costs a hash; whether the link can be used is read
/// again as the hash is stored.
#[utoipa::path(
    post,
    path = "/sign-in-link/password",
    operation_id = "set_password_through_sign_in_link",
    tag = "sign-in",
    summary = "Set a password through a sign-in link",
    description = "Sets the password of the staff member the sign-in link was issued for, which the assessment \
                   platform stores only as its Argon2id hash. Refuses one that, without regard to case, is among \
                   the commonly used passwords the assessment platform holds, or is made of nothing but digits, \
                   marks, and words of the name `Provatia`, the organisation's name, the staff member's display \
                   name, and their email address, as `northfield-ani-2027` is for Ani in the organisation \
                   Northfield.",
    request_body(content = SetPassword, content_type = "application/json"),
    responses(
        (status = 204, description = "The password is set"),
        (status = 422, description = "The password has fewer than 15 characters or more than 128: `invalid_request`; or it is a commonly used password, or made of names known of the staff member: `password_too_common`"),
        (status = 503, description = "The database did not answer in time, or others leave no turn to check the password: `temporarily_unavailable`; the request may be repeated"),
    ),
    security(("sign_in_link" = [])),
)]
pub(crate) async fn set_password(
    State(database): State<Database>,
    State(hashing): State<Hashing>,
    headers: HeaderMap,
    members: Members<ApiError>,
) -> Result<StatusCode, ApiError> {
    let (organization, secret) = link_secret(&headers)?;
    let SetPassword { password } = SetPassword::read(members)?;
    let staff_member = staff_member_of(database.pool(), organization, secret).await?;
    super::refuse_guessed(database.pool(), organization, staff_member, &password).await?;
    let hash = password.hash(&hashing).await?;
    change(
        &database,
        organization,
        Actor::StaffMember(staff_member),
        Access::Own,
        async |transaction| {
            links::store_password(transaction, secret, &hash)
                .await
                .map_err(refusal)?;
            Ok(Changed::recorded(
                StatusCode::NO_CONTENT,
                AuditRecord::new("staff.set_password", &staff_member),
            ))
        },
    )
    .await
}

/// The two-step verification secret an enrolment discloses, once, and whom
/// it is for.
#[derive(Serialize, ToSchema)]
pub(crate) struct Enrollment {
    /// The name of the organisation.
    organization_name: String,
    /// The staff member's roles, one or more.
    roles: Vec<Role>,
    /// The secret in Base32 without padding, to type into an authenticator.
    secret: String,
    /// The secret's key URI, `otpauth://totp/…`, for a QR code.
    key_uri: String,
}

#[utoipa::path(
    post,
    path = "/sign-in-link/enrollment",
    operation_id = "start_enrollment_through_sign_in_link",
    tag = "sign-in",
    summary = "Start an enrolment in two-step verification",
    description = "Once a password is set through the sign-in link, generates a two-step verification secret of 160 \
                   bits for its staff member, which replaces any the link disclosed before, and discloses it, with \
                   the name of their organisation and their roles.",
    responses(
        (status = 200, description = "The secret, disclosed in this response alone", body = Enrollment),
        (status = 409, description = "No password was set through the link: `password_not_set`"),
    ),
    security(("sign_in_link" = [])),
)]
pub(crate) async fn start_enrollment(
    State(database): State<Database>,
    State(key): State<SealingKeys>,
    headers: HeaderMap,
) -> Result<Json<Enrollment>, ApiError> {
    let (organization, secret) = link_secret(&headers)?;
    let staff_member = staff_member_of(database.pool(), organization, secret).await?;
    change(
        &database,
        organization,
        Actor::StaffMember(staff_member),
        Access::Own,
        async |transaction| {
            let (totp_secret, account, roles) =
                links::start_enrollment(transaction, &key, organization, secret)
                    .await
                    .map_err(refusal)?;
            Ok(Changed::recorded(
                Json(Enrollment {
                    organization_name: organizations::load_name(transaction).await?,
                    roles,
                    secret: totp_secret.base32(),
                    key_uri: totp_secret.key_uri(&account).into(),
                }),
                AuditRecord::new("staff.start_enrollment", &staff_member),
            ))
        },
    )
    .await
}

#[utoipa::path(
    post,
    path = "/sign-in-link/enrollment/confirmation",
    operation_id = "confirm_enrollment_through_sign_in_link",
    tag = "sign-in",
    summary = "Confirm an enrolment in two-step verification",
    description = "Completes the enrolment when the code is the one the disclosed secret gives for the current time \
                   step of 30 seconds or the one before. The secret becomes the staff member's, the link is used up, \
                   the browser is given a device cookie of the staff member, and a staff session starts as at a \
                   sign-in, unless the staff member is deactivated: its cookie is set, and the staff session whose \
                   cookie the request carries ends.",
    request_body(content = ConfirmEnrollment, content_type = "application/json"),
    responses(
        (status = 204, description = "The enrolment is complete", headers(("Set-Cookie" = String, description = "The staff session's cookie, if one started, and the device cookie"))),
        (status = 409, description = "No enrolment was started through the link: `enrollment_not_started`"),
        (status = 422, description = "The code is not one the secret gives now: `invalid_request`"),
    ),
    security(("sign_in_link" = [])),
)]
pub(crate) async fn confirm_enrollment(
    State(database): State<Database>,
    State(key): State<SealingKeys>,
    headers: HeaderMap,
    members: Members<ApiError>,
) -> Result<Response, ApiError> {
    let (organization, secret) = link_secret(&headers)?;
    let ConfirmEnrollment { code } = ConfirmEnrollment::read(members)?;
    let staff_member = staff_member_of(database.pool(), organization, secret).await?;
    let (session, device) = change(
        &database,
        organization,
        Actor::StaffMember(staff_member),
        Access::Own,
        async |transaction| {
            let step = totp::current_step(&mut *transaction).await?;
            let is_active =
                links::confirm_enrollment(transaction, &key, organization, secret, &code, step)
                    .await
                    .map_err(refusal)?;
            let device = device_cookies::insert(transaction, organization, staff_member).await?;
            let mut records = vec![AuditRecord::new("staff.enroll", &staff_member)];
            let mut session = None;
            if is_active {
                let member = SignedIn {
                    organization,
                    staff_member,
                };
                session = Some(sessions::insert(transaction, member, user_agent(&headers)).await?);
                records.push(AuditRecord::new("staff.sign_in", &staff_member));
            }
            Ok(Changed::of_each((session, device), records, Vec::new()))
        },
    )
    .await?;
    if session.is_some() {
        metrics::record_sign_in(Outcome::Accepted);
        end_former(database.pool(), &headers).await;
    }
    let session = session.as_deref().map(set_cookie);
    let device = device_cookies::cookie_with(&device, device_cookie(&headers), None);
    Ok(giving(
        session.into_iter().chain([set_device_cookie(&device)]),
    ))
}

/// The staff member the sign-in link of `secret` was issued for, while it
/// can be used: the actor of a change made through it.
async fn staff_member_of(
    pool: &PgPool,
    organization: OrganizationId,
    secret: &str,
) -> Result<StaffMemberId, ApiError> {
    let mut transaction = organization_transaction(pool, organization).await?;
    let staff_member = links::usable(&mut transaction, secret)
        .await
        .map_err(refusal)?;
    transaction.commit().await?;
    Ok(staff_member)
}

/// The organisation and the secret of the sign-in link the request carries
/// as its bearer token.
fn link_secret(headers: &HeaderMap) -> Result<(OrganizationId, &str), ApiError> {
    let secret = bearer_token(headers).ok_or_else(|| unauthenticated(None))?;
    let organization = links::organization_of(secret)
        .ok_or_else(|| unauthenticated(Some(BearerError::InvalidToken)))?;
    Ok((organization, secret))
}

/// The problem a use of a sign-in link that failed is answered with.
fn refusal(error: LinkError) -> ApiError {
    match error {
        LinkError::Unusable => unauthenticated(Some(BearerError::InvalidToken)),
        LinkError::PasswordNotSet => ApiError::new(
            Code::PasswordNotSet,
            "a password is set through the sign-in link before the enrolment starts",
        ),
        LinkError::EnrollmentNotStarted => ApiError::new(
            Code::EnrollmentNotStarted,
            "the enrolment is started through the sign-in link before a code confirms it",
        ),
        LinkError::WrongCode => RequestError::Invalid(vec![InvalidField::new(
            "/code",
            "is not a code the disclosed secret gives now",
        )])
        .into(),
        LinkError::Sealed(_) | LinkError::Unreadable => {
            ApiError::internal(&error.to_string(), [("error", json!(log::chain(&error)))])
        }
        LinkError::Database(error) => error.into(),
    }
}

/// The refusal of a request without a usable sign-in link, with `error`
/// when it carried a bearer token.
fn unauthenticated(error: Option<BearerError>) -> ApiError {
    ApiError::new(
        Code::Unauthenticated,
        "the request needs an Authorization header of the form Bearer <secret of a sign-in \
         link>, with a link that has not expired or been used",
    )
    .with_challenge(REALM, error)
}
