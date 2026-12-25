//! The quit password of an examination taken in Safe Exam Browser: what an
//! invigilator types to leave the browser before the end, and to unlock it
//! where it has locked itself, as it does when a session broken off is
//! opened again. It is drawn once, when a draft's configuration is first
//! written or its password first read, and stays, since the configuration
//! holds its SHA-256, and the Config Key and the Browser Exam Keys that
//! staff list follow from the configuration. The module owns the table
//! `quit_passwords`.

use axum::Json;
use axum::extract::State;
use provatia_service::sealing::SealingKeys;
use serde::Serialize;
use sqlx::PgConnection;
use utoipa::ToSchema;

use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, change};
use crate::api::path_id::PathId;
use crate::api::problem::{
    ApiError, Code, InvigilationWriteExaminationProblems, Problem, ServiceProblems,
};
use crate::examinations::endpoints::found;
use crate::examinations::{self, ExaminationState, access_codes};
use crate::id::{ExaminationId, OrganizationId};
use crate::records::AuditRecord;
use crate::staff::assignments;
use crate::state::ApiState;

/// The symbols of a quit password: 60 bits, since its SHA-256 stands in a
/// file that whoever has an access code is given.
const SYMBOLS: usize = 12;
/// The symbols between two hyphens.
const GROUP: usize = 4;

/// The quit password of an examination as staff read it.
#[derive(Serialize, ToSchema)]
pub(crate) struct QuitPassword {
    /// The password, 12 symbols of the digits and the small letters other
    /// than `i`, `l`, `o`, and `u`, typed as it is written, with its hyphens.
    #[schema(min_length = 14, max_length = 14, example = "k7m2-qxr9-4tnd")]
    quit_password: String,
}

/// A quit password, in small letters, which take no shift key in a field
/// that shows none of what is typed, and in groups that are read at a
/// glance.
fn draw() -> String {
    let symbols = access_codes::draw(SYMBOLS).to_ascii_lowercase();
    let groups: Vec<_> = symbols
        .as_bytes()
        .chunks(GROUP)
        .map(|group| std::str::from_utf8(group).expect("the symbols are ASCII"))
        .collect();
    groups.join("-")
}

/// The quit password of `examination`, of `organization`, which
/// `transaction` acts for, drawn where a draft has none, or has one sealed
/// under a key lost since (`specs/platform/operations` "Quit password after
/// the loss of the key").
///
/// # Errors
///
/// Returns 409 and `no_quit_password` for an examination that is published
/// and whose password was sealed under a lost key, or the database's error.
pub(crate) async fn held(
    transaction: &mut PgConnection,
    key: &SealingKeys,
    (organization, examination): (OrganizationId, ExaminationId),
) -> Result<String, ApiError> {
    let of = (organization, examination);
    if let Some(password) = load(transaction, key, of).await? {
        return Ok(password);
    }
    // Two requests at once draw one password, and none is drawn once the
    // configuration is published.
    let locked = examinations::lock(transaction, examination).await?;
    if let Some(password) = load(transaction, key, of).await? {
        return Ok(password);
    }
    if locked.is_none_or(|locked| locked.state != ExaminationState::Draft) {
        return Err(none(format!(
            "the quit password of the examination {examination} was sealed under a key that is \
             lost"
        )));
    }
    let password = draw();
    let sealed = key.seal(
        password.as_bytes(),
        &sealing_context(organization, examination),
    );
    sqlx::query(
        "INSERT INTO quit_passwords (organization_id, examination_id, sealed_password)
         VALUES ($1, $2, $3)
         ON CONFLICT (organization_id, examination_id)
         DO UPDATE SET sealed_password = excluded.sealed_password",
    )
    .bind(organization.uuid())
    .bind(examination.uuid())
    .bind(sealed)
    .execute(transaction)
    .await?;
    Ok(password)
}

/// The stored quit password of `examination`, of `organization`, if it has
/// one that opens with `key`.
async fn load(
    transaction: &mut PgConnection,
    key: &SealingKeys,
    (organization, examination): (OrganizationId, ExaminationId),
) -> Result<Option<String>, sqlx::Error> {
    let sealed: Option<Vec<u8>> =
        sqlx::query_scalar("SELECT sealed_password FROM quit_passwords WHERE examination_id = $1")
            .bind(examination.uuid())
            .fetch_optional(transaction)
            .await?;
    Ok(sealed.and_then(|sealed| {
        let password = key
            .open(&sealed, &sealing_context(organization, examination))
            .ok()?;
        Some(String::from_utf8(password).expect("a quit password is ASCII"))
    }))
}

/// The context a quit password is sealed for, so that it opens for its
/// examination alone.
pub(crate) fn sealing_context(organization: OrganizationId, examination: ExaminationId) -> Vec<u8> {
    [
        b"quit_password".as_slice(),
        organization.uuid().as_bytes(),
        examination.uuid().as_bytes(),
    ]
    .concat()
}

/// The refusal of a quit password there is none to read of, for `detail`.
fn none(detail: String) -> ApiError {
    ApiError::new(Code::NoQuitPassword, detail)
}

#[utoipa::path(
    get,
    path = "/examinations/{examination}/safe-exam-browser-quit-password",
    operation_id = "disclose_quit_password",
    tag = "invigilation",
    summary = "Disclose the quit password of Safe Exam Browser",
    description = "The password that quits Safe Exam Browser before the end of an examination taken in it, and \
                   unlocks it where it has locked itself, for the invigilator to type on a candidate's computer. \
                   It is the examination's own, from the draft on. Each disclosure is recorded in the audit \
                   trail. In an examination with rooms, an invigilator or a coordinator who is not an administrator \
                   reads it only with an assignment that covers one of its entries.",
    params(("examination" = ExaminationId, Path, description = "The examination")),
    responses(
        (status = 200, description = "The quit password", body = QuitPassword),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        InvigilationWriteExaminationProblems,
        (status = 404, description = "No examination of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The examination is not taken in Safe Exam Browser; or it is published, and its password was sealed under a key that is lost: `no_quit_password`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = ["invigilation:write"]), ("platform_credential" = ["invigilation:write"])),
)]
pub(crate) async fn disclose(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(examination): PathId<ExaminationId>,
) -> Result<Json<QuitPassword>, ApiError> {
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    change(
        &state.database,
        organization,
        actor,
        Access::Scope(Scope::InvigilationWrite),
        async |transaction| {
            let read = found(transaction, examination).await?;
            assignments::require_examination(transaction, actor, examination).await?;
            if !read.safe_exam_browser {
                return Err(none(format!(
                    "the examination {examination} is not taken in Safe Exam Browser"
                )));
            }
            let quit_password =
                held(transaction, &state.secret_keys, (organization, examination)).await?;
            Ok(Changed::recorded(
                Json(QuitPassword { quit_password }),
                AuditRecord::new("examination.disclose_quit_password", &examination),
            ))
        },
    )
    .await
}
