//! Start codes: in an examination that states `start_code_minutes`, a
//! coordinator releases the start code, an invigilator reads it and
//! announces it to the room, and a candidate types it beside Start. Each
//! code is drawn from a secret, drawn at the first release, and the number
//! of the period since that release, so that it changes every period
//! without being stored. The module owns the table `start_codes`.

use aws_lc_rs::hmac;
use axum::Json;
use axum::extract::State;
use provatia_api::fingerprint;
use provatia_service::sealing::SealingKeys;
use serde::Serialize;
use sqlx::PgConnection;
use time::{Duration, OffsetDateTime};
use utoipa::ToSchema;

use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, act_once, authorized};
use crate::api::idempotency::IdempotencyKey;
use crate::api::path_id::PathId;
use crate::api::problem::{
    ApiError, Code, CoordinationWriteChangeProblems, InvigilationReadExaminationProblems, Problem,
    ServiceProblems,
};
use crate::examinations::endpoints::found;
use crate::examinations::{self, Examination, ExaminationState, access_codes};
use crate::id::{ExaminationId, OrganizationId};
use crate::records::{Actor, AuditRecord};
use crate::staff::assignments;
use crate::state::ApiState;

/// The symbols of a start code: 30 bits.
const SYMBOLS: usize = 6;
/// How long before an examination's `opens_at` its start code is released
/// at the earliest (`specs/platform/admission` "Releasing a start code").
const RELEASED_BEFORE_OPENING: Duration = Duration::minutes(30);

/// The start code of an examination as staff read it.
#[derive(Clone, PartialEq, Eq, Serialize, ToSchema)]
pub(crate) struct StartCode {
    /// The code of the current period: 6 symbols of the alphabet of access
    /// codes.
    #[schema(min_length = 6, max_length = 6, example = "K7M2QX")]
    pub code: String,
    /// When the next period begins, with another code.
    #[serde(with = "time::serde::rfc3339")]
    pub changes_at: OffsetDateTime,
}

/// The periods of a released start code: what its codes are drawn
/// from.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Periods {
    secret: Vec<u8>,
    released_at: OffsetDateTime,
    period: Duration,
}

impl Periods {
    /// The number of the period `now` is in, counted from the release.
    fn period_at(&self, now: OffsetDateTime) -> u64 {
        let elapsed = (now - self.released_at).whole_seconds().max(0);
        u64::try_from(elapsed / self.period.whole_seconds()).unwrap_or(0)
    }

    /// The code of the period `period`: the symbols of the first bytes of
    /// the HMAC-SHA256 of its number under the secret.
    fn code(&self, period: u64) -> String {
        let tag = hmac::sign(
            &hmac::Key::new(hmac::HMAC_SHA256, &self.secret),
            &period.to_be_bytes(),
        );
        access_codes::symbols_of(&tag.as_ref()[..SYMBOLS])
    }

    /// The code of the period `now` is in, and when it changes.
    #[must_use]
    fn at(&self, now: OffsetDateTime) -> StartCode {
        let period = self.period_at(now);
        // An examination's window is far shorter than `i32::MAX` periods.
        let next = i32::try_from(period + 1).unwrap_or(i32::MAX);
        StartCode {
            code: self.code(period),
            changes_at: self.released_at + self.period * next,
        }
    }

    /// Whether a candidate who typed `typed` at `now` typed the code of the
    /// current period or of the one before, read as an access code is.
    #[must_use]
    fn accepts(&self, typed: &str, now: OffsetDateTime) -> bool {
        let Some(typed) = access_codes::read_symbols(typed, SYMBOLS) else {
            return false;
        };
        let period = self.period_at(now);
        let accepted = |period: u64| {
            aws_lc_rs::constant_time::verify_slices_are_equal(
                typed.as_bytes(),
                self.code(period).as_bytes(),
            )
            .is_ok()
        };
        accepted(period) || period.checked_sub(1).is_some_and(accepted)
    }
}

impl std::fmt::Debug for Periods {
    /// Names the release without its secret.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Periods")
            .field("released_at", &self.released_at)
            .field("period", &self.period)
            .finish_non_exhaustive()
    }
}

/// The released start code of `examination`, of the organisation
/// `organization`, which `transaction` acts for, whose code changes every
/// `minutes`; `None` before its release, or when its secret was sealed
/// under a key lost since (`specs/platform/operations` "Loss of the key").
///
/// # Errors
///
/// Returns the database's error.
async fn load(
    transaction: &mut PgConnection,
    key: &SealingKeys,
    (organization, examination): (OrganizationId, ExaminationId),
    minutes: i32,
) -> Result<Option<Periods>, sqlx::Error> {
    let row: Option<(Vec<u8>, OffsetDateTime)> = sqlx::query_as(
        "SELECT sealed_secret, released_at FROM start_codes WHERE examination_id = $1",
    )
    .bind(examination.uuid())
    .fetch_optional(transaction)
    .await?;
    Ok(row.and_then(|(sealed, released_at)| {
        let secret = key
            .open(&sealed, &sealing_context(organization, examination))
            .ok()?;
        Some(Periods {
            secret,
            released_at,
            period: Duration::minutes(i64::from(minutes)),
        })
    }))
}

/// Draws the secret of the start code of `examination`, of the organisation
/// `organization`, which `transaction` acts for, released at `now`, in the
/// place of one that does not open with `key`.
async fn insert(
    transaction: &mut PgConnection,
    key: &SealingKeys,
    (organization, examination): (OrganizationId, ExaminationId),
    now: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    let mut secret = [0; 32];
    getrandom::fill(&mut secret).expect("the operating system supplies random bytes");
    let sealed = key.seal(&secret, &sealing_context(organization, examination));
    // Writes the release, or replaces one whose secret no longer opens.
    sqlx::query(
        "INSERT INTO start_codes (organization_id, examination_id, sealed_secret, released_at)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (organization_id, examination_id)
         DO UPDATE SET sealed_secret = excluded.sealed_secret, released_at = excluded.released_at",
    )
    .bind(organization.uuid())
    .bind(examination.uuid())
    .bind(sealed)
    .bind(now)
    .execute(transaction)
    .await?;
    Ok(())
}

/// The context a start code's secret is sealed for, so that it opens for
/// its examination alone.
pub(crate) fn sealing_context(organization: OrganizationId, examination: ExaminationId) -> Vec<u8> {
    [
        b"start_code".as_slice(),
        organization.uuid().as_bytes(),
        examination.uuid().as_bytes(),
    ]
    .concat()
}

/// Refuses a start of an attempt in `examination`, of the organisation
/// `organization`, which `transaction` acts for, at `now` with the start
/// code `typed`, where the examination asks for one: before its release,
/// and with a code of neither the current period nor the one before
/// (`specs/platform/admission` "Start with a start code").
///
/// # Errors
///
/// Returns 409 and `start_code_not_released`, 422 and `start_code_wrong`,
/// or the database's error.
pub(crate) async fn require(
    transaction: &mut PgConnection,
    key: &SealingKeys,
    (organization, examination, minutes): (OrganizationId, ExaminationId, Option<i32>),
    typed: Option<&str>,
    now: OffsetDateTime,
) -> Result<(), ApiError> {
    let Some(minutes) = minutes else {
        return Ok(());
    };
    let released = load(transaction, key, (organization, examination), minutes)
        .await?
        .ok_or_else(|| not_released(examination))?;
    if typed.is_some_and(|typed| released.accepts(typed, now)) {
        Ok(())
    } else {
        Err(ApiError::new(
            Code::StartCodeWrong,
            "the start code is not the one the invigilator announces",
        ))
    }
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/start-code",
    operation_id = "release_start_code",
    tag = "invigilation",
    summary = "Release the start code",
    description = "Releases the start code of a published examination that states `start_code_minutes`, from 30 \
                   minutes before its `opens_at` until its `closes_at`, and returns the code of the current \
                   period and when it changes. The first release begins the periods; a later one returns the \
                   code as it stands. In an examination with rooms, an invigilator or a coordinator who is not an \
                   administrator releases it only with an assignment that covers one of its entries.",
    params(("examination" = ExaminationId, Path, description = "The examination"), IdempotencyKey),
    responses(
        (status = 200, description = "The start code of the current period", body = StartCode),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        CoordinationWriteChangeProblems,
        (status = 404, description = "No examination of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The examination states no start code, is not published, or is outside the time of its release: `start_code_closed`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The `Idempotency-Key` header is invalid: `invalid_request`, or names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = ["coordination:write"]), ("platform_credential" = ["coordination:write"])),
)]
pub(crate) async fn release(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    idempotency: IdempotencyKey,
    PathId(examination): PathId<ExaminationId>,
) -> Result<Json<StartCode>, ApiError> {
    let once = idempotency.of(fingerprint(
        "release start code",
        &[examination.uuid().as_bytes()],
    ));
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let key = &state.secret_keys;
    act_once(
        &state.database,
        organization,
        actor,
        Access::Scope(Scope::CoordinationWrite),
        &once,
        examination.to_string(),
        async |transaction| {
            let held = held_for(transaction, actor, examination).await?;
            let now = OffsetDateTime::now_utc();
            let minutes = releasable(&held, now)?;
            // Two releases at once draw one secret.
            examinations::lock(transaction, examination).await?;
            let of = (organization, examination);
            if let Some(released) = load(transaction, key, of, minutes).await? {
                return Ok(Changed::unchanged(Json(released.at(now))));
            }
            insert(transaction, key, of, now).await?;
            let released = load(transaction, key, of, minutes)
                .await?
                .expect("the secret just sealed opens");
            let record = AuditRecord::new("examination.release_start_code", &examination);
            Ok(Changed::recorded(Json(released.at(now)), record))
        },
        // A repeat answers with the code as it stands.
        async |transaction| {
            let held = found(transaction, examination).await?;
            let minutes = held
                .start_code_minutes
                .ok_or_else(|| not_released(examination))?;
            let released = load(transaction, key, (organization, examination), minutes)
                .await?
                .ok_or_else(|| not_released(examination))?;
            Ok(Json(released.at(OffsetDateTime::now_utc())))
        },
    )
    .await
}

#[utoipa::path(
    get,
    path = "/examinations/{examination}/start-code",
    operation_id = "get_start_code",
    tag = "invigilation",
    summary = "Read the start code",
    description = "Returns the start code of the current period of an examination whose start code is released, \
                   and when it changes, for the invigilator to announce. In an examination with rooms, an invigilator \
                   or a coordinator who is not an administrator reads it only with an assignment that covers one of \
                   its entries.",
    params(("examination" = ExaminationId, Path, description = "The examination")),
    responses(
        (status = 200, description = "The start code of the current period", body = StartCode),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        InvigilationReadExaminationProblems,
        (status = 404, description = "No examination of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "No coordinator has released the start code: `start_code_not_released`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = ["invigilation:read"]), ("platform_credential" = ["invigilation:read"])),
)]
pub(crate) async fn get(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(examination): PathId<ExaminationId>,
) -> Result<Json<StartCode>, ApiError> {
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let (mut transaction, _) =
        authorized(state.pool(), organization, actor, Scope::InvigilationRead).await?;
    let held = held_for(&mut transaction, actor, examination).await?;
    let released = match held.start_code_minutes {
        Some(minutes) => {
            load(
                &mut transaction,
                &state.secret_keys,
                (organization, examination),
                minutes,
            )
            .await?
        }
        None => None,
    };
    transaction.commit().await?;
    let released = released.ok_or_else(|| not_released(examination))?;
    Ok(Json(released.at(OffsetDateTime::now_utc())))
}

/// The examination `examination`, of the organisation `transaction` acts
/// for, once `actor` may release or read its start code
/// (`specs/platform/access` "Operations on an examination within the
/// assignments").
async fn held_for(
    transaction: &mut PgConnection,
    actor: Actor,
    examination: ExaminationId,
) -> Result<Examination, ApiError> {
    let held = found(transaction, examination).await?;
    assignments::require_examination(transaction, actor, examination).await?;
    Ok(held)
}

/// The minutes of the start code of `examination` once it may be released
/// at `now`.
fn releasable(examination: &Examination, now: OffsetDateTime) -> Result<i32, ApiError> {
    let window =
        examination.window.opens_at() - RELEASED_BEFORE_OPENING..examination.window.closes_at();
    match examination.start_code_minutes {
        Some(minutes)
            if examination.state == ExaminationState::Published && window.contains(&now) =>
        {
            Ok(minutes)
        }
        _ => Err(ApiError::new(
            Code::StartCodeClosed,
            format!(
                "the examination {} states no start code, is not published, or is outside the \
                 time its start code is released in",
                examination.id
            ),
        )),
    }
}

/// The refusal of a start code that no coordinator has released.
fn not_released(examination: ExaminationId) -> ApiError {
    ApiError::new(
        Code::StartCodeNotReleased,
        format!("no coordinator has released the start code of the examination {examination}"),
    )
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::*;

    fn released() -> Periods {
        Periods {
            secret: vec![7; 32],
            released_at: datetime!(2027-03-01 07:50 UTC),
            period: Duration::minutes(15),
        }
    }

    // `specs/platform/admission#Code released before the examination`
    #[test]
    fn a_code_changes_at_each_period_counted_from_the_release() {
        let released = released();
        let first = released.at(datetime!(2027-03-01 07:50 UTC));
        assert_eq!(first.changes_at, datetime!(2027-03-01 08:05 UTC));
        assert_eq!(first.code.len(), SYMBOLS);
        assert!(
            first
                .code
                .bytes()
                .all(|symbol| access_codes::ALPHABET.contains(&symbol))
        );
        let second = released.at(datetime!(2027-03-01 08:06 UTC));
        assert_eq!(second.changes_at, datetime!(2027-03-01 08:20 UTC));
        assert_ne!(second.code, first.code);
        assert!(released.at(datetime!(2027-03-01 08:04:59 UTC)) == first);
    }

    // `specs/platform/admission#Code of two periods before`
    #[test]
    fn a_code_of_this_period_or_the_last_is_accepted_in_any_case() {
        let released = released();
        let first = released.at(datetime!(2027-03-01 08:01 UTC)).code;
        assert!(released.accepts(&first.to_lowercase(), datetime!(2027-03-01 08:06 UTC)));
        assert!(released.accepts(&first, datetime!(2027-03-01 08:19 UTC)));
        assert!(!released.accepts(&first, datetime!(2027-03-01 08:21 UTC)));
        assert!(!released.accepts("", datetime!(2027-03-01 08:01 UTC)));
        let other = Periods {
            secret: vec![8; 32],
            ..released.clone()
        };
        assert!(!other.accepts(&first, datetime!(2027-03-01 08:01 UTC)));
    }
}
