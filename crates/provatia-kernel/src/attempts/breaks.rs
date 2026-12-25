//! The breaks a candidate takes from an attempt by themselves
//! (`specs/kernel/breaks`): a suspension for the reason `break`, which its
//! candidate, a client, or the limit of the delivery ends.

use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use provatia_api::member;
use serde::Serialize;
use time::{Duration, OffsetDateTime};
use utoipa::ToSchema;

use super::following::AttemptStatus;
use super::interventions::{self, Effect};
use super::session::{AttemptSession, Restore};
use super::timers;
use super::trail::{self, SuspensionReason, TrailKind};
use crate::api::body::Members;
use crate::api::problem::{ApiError, BreakProblems, CandidateSessionTokenProblems, Code, Problem};
use crate::attempts::authentication::Candidate;
use crate::content::cache::ContentCache;
use crate::events::EventActor;
use crate::id::AttemptId;

/// The breaks of an attempt, as its record and its delivery hold them.
#[derive(Debug, Clone, sqlx::FromRow)]
pub(super) struct Breaks {
    /// Whether the candidate may take breaks.
    #[sqlx(rename = "breaks_granted")]
    granted: bool,
    /// How many seconds they may take together, if the delivery limits them.
    #[sqlx(rename = "break_seconds")]
    limit_seconds: Option<i32>,
    /// How long those that ended took together.
    #[sqlx(rename = "break_milliseconds")]
    taken_milliseconds: i64,
    /// The identifier of the request that started the break the candidate is
    /// on, and when it started.
    #[sqlx(rename = "break_save")]
    current: Option<String>,
    #[sqlx(rename = "break_started_at")]
    started_at: Option<OffsetDateTime>,
}

impl Breaks {
    /// Whether the candidate is on a break.
    pub(super) const fn is_running(&self) -> bool {
        self.started_at.is_some()
    }

    /// What the attempt's record stores of the breaks: how long those that
    /// ended took, and the identifier and the start of the one running.
    pub(super) fn stored(&self) -> (i64, Option<&str>, Option<OffsetDateTime>) {
        (
            self.taken_milliseconds,
            self.current.as_deref(),
            self.started_at,
        )
    }

    /// When the break the candidate is on reaches the limit, if it has one.
    pub(super) fn limit_reached_at(&self) -> Option<OffsetDateTime> {
        self.started_at?.checked_add(self.left_at_start()?)
    }

    /// Starts the break the request `save` asks for, at `now`.
    fn start(&mut self, save: String, now: OffsetDateTime) {
        self.current = Some(save);
        self.started_at = Some(now);
    }

    /// Ends the break the candidate is on, if they are on one, at `now`, and
    /// tells whether they were.
    pub(super) fn end(&mut self, now: OffsetDateTime) -> bool {
        let running = self.is_running();
        let taken = self.running_for(now).whole_milliseconds();
        self.taken_milliseconds = self
            .taken_milliseconds
            .saturating_add(i64::try_from(taken).unwrap_or(i64::MAX));
        self.current = None;
        self.started_at = None;
        running
    }

    /// The time left for breaks when the one running, if any, started, where
    /// they are limited.
    fn left_at_start(&self) -> Option<Duration> {
        let limit = Duration::seconds(i64::from(self.limit_seconds?));
        Some((limit - Duration::milliseconds(self.taken_milliseconds)).max(Duration::ZERO))
    }

    /// How long the break running has lasted at `now`, at most the time that
    /// was left for it.
    fn running_for(&self, now: OffsetDateTime) -> Duration {
        let lasted = self
            .started_at
            .map_or(Duration::ZERO, |started| now - started)
            .max(Duration::ZERO);
        self.left_at_start().map_or(lasted, |left| lasted.min(left))
    }

    /// The seconds left for breaks at `now`, where they are limited.
    fn seconds_left(&self, now: OffsetDateTime) -> Option<f64> {
        let left = self.left_at_start()? - self.running_for(now);
        Some(timers::seconds_until(now + left, now))
    }

    /// The breaks as the candidate is told of them at `now`: nothing unless
    /// they are granted any.
    pub(super) fn told(&self, now: OffsetDateTime) -> Option<CandidateBreaks> {
        self.granted.then(|| CandidateBreaks {
            seconds_left: self.seconds_left(now),
            current: self.current.clone(),
        })
    }

    /// The break the candidate is on at `now`, as a client observes it.
    pub(super) fn observed(&self, now: OffsetDateTime) -> Option<CurrentBreak> {
        Some(CurrentBreak {
            started_at: self.started_at?,
            seconds_left: self.seconds_left(now),
        })
    }
}

/// The breaks of a candidate who is granted them.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct CandidateBreaks {
    /// The seconds left, to the millisecond, of the time the breaks of the
    /// attempt may take together, where the delivery limits it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 0)]
    seconds_left: Option<f64>,
    /// While the candidate is on a break, the `save` of the request that
    /// started it, by which the return from it names it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    current: Option<String>,
}

/// The break a candidate is on.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct CurrentBreak {
    /// When it started.
    #[serde(with = "time::serde::rfc3339")]
    started_at: OffsetDateTime,
    /// The seconds left, to the millisecond, before the kernel ends it, where
    /// the delivery limits breaks.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 0)]
    seconds_left: Option<f64>,
}

/// A candidate's request for a break.
#[derive(Debug, ToSchema)]
struct TakeBreak {
    /// An identifier the sender chooses for the break, from 1 to 255
    /// characters; a request repeated with it starts no other.
    #[schema(min_length = 1, max_length = 255)]
    save: String,
}

impl TakeBreak {
    fn read(body: Result<Members, ApiError>) -> Result<Self, ApiError> {
        let mut members = body?;
        let save = members.required("save", member::short_string);
        members.finish(save.map(|save| Self { save }))
    }
}

/// A candidate's return from a break.
#[derive(Debug, ToSchema)]
struct ReturnFromBreak {
    /// The break to end: the `current` of the `breaks` the attempt's state
    /// carries.
    #[schema(min_length = 1, max_length = 255)]
    r#break: String,
}

impl ReturnFromBreak {
    fn read(body: Result<Members, ApiError>) -> Result<Self, ApiError> {
        let mut members = body?;
        let ended = members.required("break", member::short_string);
        members.finish(ended.map(|ended| Self { r#break: ended }))
    }
}

#[utoipa::path(
    post,
    path = "/attempts/{attempt}/break",
    operation_id = "take_break",
    tag = "candidate",
    summary = "Take a break",
    description = "Suspends the attempt in progress for a break, where its PNP document grants the candidate breaks: \
                   its time stops, and it refuses every request of the candidate but reading its state and \
                   returning. The break ends when the candidate returns, when a client resumes or suspends the \
                   attempt, or when the breaks of the attempt add up to the delivery's `break_seconds`. It carries \
                   an identifier: a request sent again with it, and one sent during a break, start no other and \
                   are answered with the attempt as it stands.",
    params(("attempt" = AttemptId, Path, description = "The attempt the candidate session token is for")),
    request_body(content = TakeBreak, content_type = "application/json"),
    responses(
        (status = 200, description = "The attempt, on a break, or as it stands for a repeated request", body = AttemptStatus),
        (status = 400, description = "The path cannot be decoded, or the body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Not the attempt of the candidate session token, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The breaks of the attempt have taken the time the delivery allows them, or the attempt is suspended by a client or the kernel, or completed: `breaks_used_up`, `attempt_suspended`, `attempt_not_in_progress`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts, which the API conventions give: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The body is invalid: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        BreakProblems,
    ),
    security(("candidate_session_token" = [])),
)]
pub(crate) async fn take(
    candidate: Candidate,
    State(cache): State<Arc<ContentCache>>,
    attempt: Result<Path<String>, PathRejection>,
    body: Result<Members, ApiError>,
) -> Result<Json<AttemptStatus>, ApiError> {
    let verified = candidate.verify(&cache).await?;
    let id = verified.attempt(&attempt?.0)?;
    let TakeBreak { save } = TakeBreak::read(body)?;
    let (mut transaction, mut attempt) = AttemptSession::begin(
        verified.opening,
        &cache,
        (candidate.tenant, id),
        Restore::Current,
    )
    .await?;
    attempt.require_open()?;
    if !attempt.record.breaks.granted {
        return Err(ApiError::new(
            Code::BreaksNotGranted,
            "the PNP document of the attempt grants its candidate no breaks",
        ));
    }
    // A late copy of the request may find the candidate back from the break,
    // or on another.
    let repeated = attempt.record.breaks.is_running()
        || trail::holds(&mut transaction, id, (TrailKind::Suspended, None), &save).await?;
    if !repeated {
        attempt.require_in_progress()?;
        if attempt.record.breaks.left_at_start() == Some(Duration::ZERO) {
            return Err(ApiError::new(
                Code::BreaksUsedUp,
                "the breaks of the attempt have taken the time its delivery allows them",
            ));
        }
        let presented = attempt.presented();
        let before = attempt.item_sessions();
        attempt.suspend()?;
        attempt
            .record
            .breaks
            .start(save.clone(), attempt.record.now);
        interventions::write(
            &mut transaction,
            (candidate.tenant, EventActor::Candidate),
            &mut attempt,
            Effect::BreakTaken { save: &save },
            (&presented, &before),
        )
        .await?;
    }
    let status = attempt.status();
    transaction.commit().await?;
    Ok(Json(status))
}

#[utoipa::path(
    post,
    path = "/attempts/{attempt}/return",
    operation_id = "return_from_break",
    tag = "candidate",
    summary = "Return from a break",
    description = "Ends the break the request names, whichever of the attempt's candidate session tokens started it: \
                   the attempt's time runs again from where it stopped, and the candidate continues at the same \
                   item, or awaits the stage of an adaptive section it awaited, or continues at the stage that \
                   arrived meanwhile. A request that names a break that has ended changes nothing.",
    params(("attempt" = AttemptId, Path, description = "The attempt the candidate session token is for")),
    request_body(content = ReturnFromBreak, content_type = "application/json"),
    responses(
        (status = 200, description = "The attempt, in progress, or as it stands where the break had ended", body = AttemptStatus),
        (status = 400, description = "The path cannot be decoded, or the body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Not the attempt of the candidate session token, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The attempt is suspended by a client or the kernel, or completed: `attempt_suspended`, `attempt_not_in_progress`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts, which the API conventions give: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The body is invalid: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        CandidateSessionTokenProblems,
    ),
    security(("candidate_session_token" = [])),
)]
pub(crate) async fn end(
    candidate: Candidate,
    State(cache): State<Arc<ContentCache>>,
    attempt: Result<Path<String>, PathRejection>,
    body: Result<Members, ApiError>,
) -> Result<Json<AttemptStatus>, ApiError> {
    let verified = candidate.verify(&cache).await?;
    let id = verified.attempt(&attempt?.0)?;
    let ReturnFromBreak { r#break: ended } = ReturnFromBreak::read(body)?;
    let (mut transaction, mut attempt) = AttemptSession::begin(
        verified.opening,
        &cache,
        (candidate.tenant, id),
        Restore::Resumed,
    )
    .await?;
    match &attempt.record.breaks.current {
        // A late copy of a return from an earlier break ends no later one.
        Some(running) if *running == ended => {
            let presented = attempt.presented();
            let before = attempt.item_sessions();
            attempt.resume()?;
            interventions::write(
                &mut transaction,
                (candidate.tenant, EventActor::Candidate),
                &mut attempt,
                Effect::Resumed(Some(SuspensionReason::Break)),
                (&presented, &before),
            )
            .await?;
        }
        Some(_) => {}
        None => attempt.require_in_progress()?,
    }
    let status = attempt.status();
    transaction.commit().await?;
    Ok(Json(status))
}
