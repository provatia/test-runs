//! A client's interventions in an attempt: suspending and resuming it,
//! granting time, and terminating it.
//!
//! An intervention locks the attempt record, as every change to the attempt
//! does, so it applies between two of the candidate's changes, never within
//! one. It claims its idempotency key after, as external scoring does, so
//! that requests with one key wait for one another and not in a circle. A
//! repeat with the idempotency key of an intervention applied acts on
//! nothing and returns the attempt as it stands.

use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use provatia_api::{fingerprint, member};
use provatia_qti::Identifier;
use provatia_qti_runtime::TestInputError;
use serde::{Deserialize, Serialize};
use serde_json::json;
use utoipa::ToSchema;

use super::observation::{self, Attempt};
use crate::api::body::{self, Members};
use crate::api::idempotency::{Claim, IdempotencyKey};
use crate::api::problem::{ApiCredentialProblems, ApiError, Code, Invalid, Problem};
use crate::attempts::effects::{self, Effect};
use crate::attempts::session::{AttemptSession, Restore};
use crate::attempts::status::PositionChange;
use crate::attempts::trail::SuspensionReason;
use crate::attempts::{AttemptState, not_found};
use crate::content::cache::ContentCache;
use crate::id::AttemptId;
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;
use crate::timestamps::timestamp;

/// The limit on the seconds one request grants a timed unit: a day, a
/// chosen value; a longer extension takes several grants, which add up.
const MAX_GRANT_SECONDS: i32 = 86_400;

/// A request to suspend an attempt; a request without a body gives no
/// reason.
#[derive(Debug, ToSchema)]
struct SuspendAttempt {
    /// Why the client suspends the attempt, which its trail, its
    /// `attempt.suspended` event, and its `suspension_reason` while it is
    /// suspended give: `safe_exam_browser_required`, for a request of its
    /// candidate the client refused as from outside Safe Exam Browser.
    #[schema(required = false, nullable = false)]
    reason: Option<ClientReason>,
}

/// The reasons a client suspends an attempt for.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = ClientSuspensionReason)]
enum ClientReason {
    /// It refused a request of the candidate as from outside Safe Exam
    /// Browser.
    SafeExamBrowserRequired,
}

impl member::Enumeration for ClientReason {}

impl From<ClientReason> for SuspensionReason {
    fn from(reason: ClientReason) -> Self {
        match reason {
            ClientReason::SafeExamBrowserRequired => Self::SafeExamBrowserRequired,
        }
    }
}

impl SuspendAttempt {
    fn read(body: Result<Option<Members>, ApiError>) -> Result<Self, ApiError> {
        let Some(mut members) = body? else {
            return Ok(Self { reason: None });
        };
        let reason = members.optional("reason", member::enumerated::<ClientReason>);
        members.finish(Some(Self { reason }))
    }
}

#[utoipa::path(
    post,
    path = "/attempts/{attempt}/suspension",
    operation_id = "suspend_attempt",
    tag = "attempts",
    summary = "Suspend an attempt",
    description = "Suspends the attempt in progress: its time stops, and it refuses every request of the candidate \
                   but reading its state until it is resumed. The suspension of an attempt on its candidate's \
                   break ends the break, and the candidate waits for a client to resume the attempt. A request \
                   may send no body, or give the reason of the suspension.",
    params(
        ("attempt" = AttemptId, Path, description = "The attempt"),
        ("Idempotency-Key" = Option<String>, Header, nullable = false, description = "Makes a repeated request act on nothing; see the API conventions"),
    ),
    request_body(content = Option<SuspendAttempt>, content_type = "application/json"),
    responses(
        (status = 200, description = "The attempt, suspended, or as it stands for a repeated request", body = Attempt),
        (status = 400, description = "The path cannot be decoded, or the body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such attempt, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The attempt is suspended already, but for a break of its candidate, or completed: `attempt_suspended`, `attempt_not_in_progress`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts, which the API conventions give: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "A body is sent and is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The body or the idempotency key is invalid, or the key was used for a different request: `invalid_request`, `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["attempts:write"])),
)]
pub(crate) async fn suspend(
    credential: Credential,
    State(cache): State<Arc<ContentCache>>,
    idempotency_key: IdempotencyKey,
    attempt: Result<Path<String>, PathRejection>,
    body: Result<Option<Members>, ApiError>,
) -> Result<Json<Attempt>, ApiError> {
    credential.require(Scope::AttemptsWrite)?;
    let id: AttemptId = provatia_api::from_path(&attempt?.0)?;
    let SuspendAttempt { reason } = SuspendAttempt::read(body)?;
    let intervention = Intervention {
        operation: "suspend attempt",
        request: reason
            .map(|reason| json!(reason).to_string().into_bytes())
            .into_iter()
            .collect(),
        restore: Restore::Current,
    };
    intervention
        .apply((&credential, &cache), idempotency_key, id, |attempt| {
            // The suspension of an attempt on a break takes it over: the
            // break ends, and the attempt stays suspended.
            if !attempt.record.breaks.end(attempt.record.now) {
                attempt.require_in_progress()?;
                attempt.suspend()?;
            }
            Ok(Effect::Suspended(reason.map(Into::into)))
        })
        .await
}

#[utoipa::path(
    post,
    path = "/attempts/{attempt}/resumption",
    operation_id = "resume_attempt",
    tag = "attempts",
    summary = "Resume an attempt",
    description = "Resumes the suspended attempt, which ends a break of its candidate: its time runs again from where it stopped, and the candidate \
                   continues at the same item, or awaits the stage of an adaptive section it awaited, or \
                   continues at the stage that arrived meanwhile.",
    params(
        ("attempt" = AttemptId, Path, description = "The attempt"),
        ("Idempotency-Key" = Option<String>, Header, nullable = false, description = "Makes a repeated request act on nothing; see the API conventions"),
    ),
    responses(
        (status = 200, description = "The attempt, in progress, or as it stands for a repeated request", body = Attempt),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such attempt, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The attempt is in progress, or completed: `attempt_not_suspended`, `attempt_not_in_progress`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The idempotency key is invalid or was used for a different request: `invalid_request`, `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["attempts:write"])),
)]
pub(crate) async fn resume(
    credential: Credential,
    State(cache): State<Arc<ContentCache>>,
    idempotency_key: IdempotencyKey,
    attempt: Result<Path<String>, PathRejection>,
) -> Result<Json<Attempt>, ApiError> {
    credential.require(Scope::AttemptsWrite)?;
    let id: AttemptId = provatia_api::from_path(&attempt?.0)?;
    let intervention = Intervention {
        operation: "resume attempt",
        request: Vec::new(),
        restore: Restore::Resumed,
    };
    intervention
        .apply((&credential, &cache), idempotency_key, id, |attempt| {
            attempt.require_open()?;
            if attempt.record.state == AttemptState::InProgress {
                return Err(ApiError::new(
                    Code::AttemptNotSuspended,
                    "the attempt is in progress, not suspended",
                ));
            }
            let on_break = attempt.record.breaks.is_running();
            attempt.resume()?;
            Ok(Effect::Resumed(on_break.then_some(SuspensionReason::Break)))
        })
        .await
}

/// Time granted to one timed unit of an attempt.
#[derive(Debug, ToSchema)]
struct GrantTime {
    /// The QTI identifier of the timed unit: the test, a test part, a
    /// section, or an item reference with a maximum time.
    #[schema(value_type = String, min_length = 1, max_length = 1024)]
    unit: Identifier,
    /// The seconds added to the unit's maximum time, from 1 to 86,400.
    #[schema(minimum = 1, maximum = 86_400)]
    seconds: i32,
}

impl GrantTime {
    fn read(body: Result<Members, ApiError>) -> Result<Self, ApiError> {
        let mut members = body?;
        let unit = members.required("unit", body::qti_identifier);
        let seconds = members.required("seconds", |value| {
            member::integer_within(value, 1..=MAX_GRANT_SECONDS)
        });
        members.finish(
            unit.zip(seconds)
                .map(|(unit, seconds)| Self { unit, seconds }),
        )
    }
}

#[utoipa::path(
    post,
    path = "/attempts/{attempt}/time",
    operation_id = "grant_time",
    tag = "attempts",
    summary = "Grant time",
    description = "Adds time to the maximum time of one timed unit of the open attempt, in progress or suspended, on \
                   top of any granted before. A unit that has ended, that the candidate has left for good, or that \
                   the attempt does not present is granted none. A grant after which the unit's time would end \
                   past the end of the year 9999, counted from now with the time left in a unit the candidate is in \
                   and with the whole maximum time of one the candidate is not in, is refused.",
    params(
        ("attempt" = AttemptId, Path, description = "The attempt"),
        ("Idempotency-Key" = Option<String>, Header, nullable = false, description = "Makes a repeated request act on nothing; see the API conventions"),
    ),
    request_body(content = GrantTime, content_type = "application/json"),
    responses(
        (status = 200, description = "The attempt, with the time it now has left, or as it stands for a repeated request", body = Attempt),
        (status = 400, description = "The path cannot be decoded, or the body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such attempt, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The attempt is completed, or the candidate has no time in the unit any more: `attempt_not_in_progress`, `timed_unit_ended`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts, which the API conventions give: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The body or the idempotency key is invalid, or the unit is no timed unit of the test with a maximum time, or its time would end past the end of the year 9999: `invalid_request`, `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["attempts:write"])),
)]
pub(crate) async fn grant_time(
    credential: Credential,
    State(cache): State<Arc<ContentCache>>,
    idempotency_key: IdempotencyKey,
    attempt: Result<Path<String>, PathRejection>,
    body: Result<Members, ApiError>,
) -> Result<Json<Attempt>, ApiError> {
    credential.require(Scope::AttemptsWrite)?;
    let id: AttemptId = provatia_api::from_path(&attempt?.0)?;
    let request = GrantTime::read(body)?;
    let intervention = Intervention {
        operation: "grant time",
        request: vec![
            request.unit.as_str().as_bytes().to_vec(),
            request.seconds.to_be_bytes().to_vec(),
        ],
        restore: Restore::Granted(&request.unit),
    };
    intervention
        .apply((&credential, &cache), idempotency_key, id, |attempt| {
            attempt.require_open()?;
            let now = attempt.record.now;
            let time = Duration::from_secs(u64::from(request.seconds.cast_unsigned()));
            attempt
                .session
                .grant_time(&attempt.record.content, timestamp(now), &request.unit, time)
                .map_err(|rejection| match &rejection {
                    TestInputError::UnknownScope(_) | TestInputError::NoMaximum(_) => {
                        ApiError::invalid_request(vec![Invalid::field(
                            provatia_api::json_pointer(&["unit"]),
                            rejection.to_string(),
                        )])
                    }
                    TestInputError::UnitEnded(_) => {
                        ApiError::new(Code::TimedUnitEnded, rejection.to_string())
                    }
                    _ => effects::rejected("time cannot be granted", &rejection),
                })?;
            // The unit would otherwise have its time end at a moment
            // the kernel's clock cannot name, and so never elapse: a
            // unit the candidate is in after the time left in it, and
            // one the candidate is not in after its whole maximum time,
            // the least it allows once entered.
            let content = &attempt.record.content;
            let left = attempt
                .session
                .remaining(content, timestamp(now))
                .get(&request.unit)
                .copied()
                .flatten()
                .or_else(|| attempt.session.maximum_time(content, &request.unit));
            let unnamed = left.is_some_and(|left| {
                time::Duration::try_from(left)
                    .ok()
                    .and_then(|left| now.checked_add(left))
                    .is_none()
            });
            if unnamed {
                return Err(ApiError::invalid_request(vec![Invalid::field(
                    provatia_api::json_pointer(&["seconds"]),
                    "would make the unit's time end past the end of the year 9999",
                )]));
            }
            attempt.change_limits();
            Ok(Effect::TimeGranted {
                unit: &request.unit,
                seconds: request.seconds,
            })
        })
        .await
}

#[utoipa::path(
    post,
    path = "/attempts/{attempt}/termination",
    operation_id = "terminate_attempt",
    tag = "attempts",
    summary = "Terminate an attempt",
    description = "Completes the open attempt, in progress or suspended, with the responses recorded so far: every \
                   item session closes, outcome processing runs, and the result is created.",
    params(
        ("attempt" = AttemptId, Path, description = "The attempt"),
        ("Idempotency-Key" = Option<String>, Header, nullable = false, description = "Makes a repeated request act on nothing; see the API conventions"),
    ),
    responses(
        (status = 200, description = "The attempt, completed, or as it stands for a repeated request", body = Attempt),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such attempt, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The attempt is completed: `attempt_not_in_progress`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The idempotency key is invalid or was used for a different request: `invalid_request`, `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["attempts:write"])),
)]
pub(crate) async fn terminate(
    credential: Credential,
    State(cache): State<Arc<ContentCache>>,
    idempotency_key: IdempotencyKey,
    attempt: Result<Path<String>, PathRejection>,
) -> Result<Json<Attempt>, ApiError> {
    credential.require(Scope::AttemptsWrite)?;
    let id: AttemptId = provatia_api::from_path(&attempt?.0)?;
    let intervention = Intervention {
        operation: "terminate attempt",
        request: Vec::new(),
        restore: Restore::Ending,
    };
    intervention
        .apply((&credential, &cache), idempotency_key, id, |attempt| {
            attempt.require_open()?;
            attempt.record.change = PositionChange::Terminated;
            attempt.terminate()?;
            Ok(Effect::Terminated)
        })
        .await
}

/// A client's intervention in an attempt.
struct Intervention<'a> {
    /// The request, as its idempotency key's fingerprint names it.
    operation: &'static str,
    /// The members of the request's body, as the fingerprint holds them.
    request: Vec<Vec<u8>>,
    /// The items the intervention restores.
    restore: Restore<'a>,
}

impl Intervention<'_> {
    /// Applies `change`, by `credential`, whose scope the handler checked,
    /// to the attempt `id`, restored as of the kernel's time, unless the
    /// idempotency key repeats the request; writes its effect; and returns
    /// the attempt as it then stands.
    async fn apply<'r>(
        self,
        (credential, cache): (&Credential, &Arc<ContentCache>),
        idempotency_key: IdempotencyKey,
        id: AttemptId,
        change: impl FnOnce(&mut AttemptSession) -> Result<Effect<'r>, ApiError>,
    ) -> Result<Json<Attempt>, ApiError> {
        let tenant = credential.tenant;
        let (mut transaction, mut attempt) =
            AttemptSession::begin(&credential.database, cache, (tenant, id), self.restore).await?;
        let written = id.to_string();
        let parts: Vec<&[u8]> = std::iter::once(written.as_bytes())
            .chain(self.request.iter().map(Vec::as_slice))
            .collect();
        let claim = idempotency_key
            .claim(
                &mut transaction,
                tenant,
                &fingerprint(self.operation, &parts),
                id.uuid(),
            )
            .await?;
        if let Claim::New = claim {
            let before = attempt.before_change();
            let effect = change(&mut attempt)?;
            effects::write(
                &mut transaction,
                (tenant, credential.actor()),
                &mut attempt,
                effect,
                &before,
            )
            .await?;
        }
        let attempt = observation::load(&mut transaction, id)
            .await?
            .ok_or_else(|| not_found(id))?;
        transaction.commit().await?;
        Ok(Json(attempt))
    }
}
