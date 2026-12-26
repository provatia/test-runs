//! A candidate following the attempt: the request for its state, which
//! waits for a change, woken as [`crate::database::notifications`] describes.

use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use provatia_api::parameter;
use serde::Deserialize;
use tokio::sync::SemaphorePermit;
use tokio::time::Instant;

use super::authentication::Candidate;
use crate::api::problem::{ApiError, CandidateSessionTokenProblems, Invalid, Problem};
use crate::attempts::session::begin_reading;
use crate::attempts::status::{self, AttemptStatus};
use crate::content::cache::ContentCache;
use crate::database::notifications::Subject;
use crate::database::{Database, Opening};
use crate::id::AttemptId;

/// How long after a time limit or the delivery's end was due a waiting
/// request applies it itself: longer than the deadline worker of an
/// instance takes, which looks every second, unless many fall due at once.
/// Chosen, not measured.
const OVERDUE: Duration = Duration::from_secs(5);

/// The state a request last saw, and how long to wait for a change from it.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct FollowQuery {
    /// The `version` of the state the request last saw.
    #[param(value_type = Option<u32>, nullable = false, minimum = 0)]
    seen: Option<String>,
    /// How many seconds to wait for the state to change from `seen`, up to
    /// 55; the request returns at once when omitted or 0.
    #[param(value_type = Option<u32>, nullable = false, minimum = 0, maximum = 55)]
    wait: Option<String>,
}

impl FollowQuery {
    /// The version seen and the wait, or a problem naming each invalid
    /// parameter.
    fn validate(self) -> Result<(Option<i32>, Duration), ApiError> {
        let seen = self
            .seen
            .map(|seen| {
                seen.parse::<i32>()
                    .ok()
                    .filter(|seen| *seen >= 0)
                    .ok_or_else(|| {
                        Invalid::field("seen", "must be a version, a whole number from 0")
                    })
            })
            .transpose();
        let wait = parameter::wait(self.wait.as_deref()).map_err(Invalid::from);
        match (seen, wait) {
            (Ok(seen), Ok(wait)) => Ok((seen, wait)),
            (seen, wait) => Err(ApiError::invalid_request(
                [seen.err(), wait.err()].into_iter().flatten().collect(),
            )),
        }
    }
}

#[utoipa::path(
    get,
    path = "/attempts/{attempt}/state",
    operation_id = "get_attempt_state",
    tag = "candidate",
    summary = "Follow the attempt's state",
    description = "The attempt's state and the candidate's position. With `seen` and `wait`, the request returns at \
                   once if the state has changed since the version seen, and otherwise stays open until the state or \
                   the position changes or the wait elapses. An open request holds no database connection.",
    params(("attempt" = AttemptId, Path, description = "The attempt the candidate session token is for"), FollowQuery),
    responses(
        (status = 200, description = "The attempt's state", body = AttemptStatus),
        (status = 400, description = "The path or query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Not the attempt of the candidate session token, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`seen` or `wait` is invalid: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        CandidateSessionTokenProblems,
    ),
    security(("candidate_session_token" = [])),
)]
pub(crate) async fn state(
    candidate: Candidate,
    State(cache): State<Arc<ContentCache>>,
    attempt: Result<Path<String>, PathRejection>,
    query: Result<Query<FollowQuery>, QueryRejection>,
) -> Result<Json<AttemptStatus>, ApiError> {
    let verified = candidate.verify(&cache).await?;
    let id = verified.attempt(&attempt?.0)?;
    let (seen, wait) = query?.0.validate()?;
    let deadline = Instant::now() + wait;
    let waiter = candidate.database.waiting().wait_for(Subject::Attempt(id));
    // Held while the state is read, when the request applies what is due.
    let mut turn: Option<SemaphorePermit<'_>> = None;
    // The first read is made in the transaction the token was verified in.
    let mut opening = Some(verified.opening);
    loop {
        let change = waiter.next_change();
        let reading = opening
            .take()
            .unwrap_or_else(|| Opening::from(&candidate.database));
        // The read's state is freed before the wait: a request that waits
        // keeps the memory of the largest step its future holds in place.
        let (status, left) = Box::pin(read_status(reading, &candidate, &cache, id)).await?;
        drop(turn);
        let remaining = deadline.saturating_duration_since(Instant::now());
        if seen != Some(status.version) || remaining.is_zero() || waiter.stopped() {
            return Ok(Json(status));
        }
        // A wait that elapses leads to the last read, which returns the
        // state unchanged; a wake that finds it unchanged waits again.
        turn = tokio::select! {
            _changed = tokio::time::timeout(remaining, change) => None,
            turn = overdue(&candidate.database, left) => turn,
        };
    }
}

/// Waits until a time limit or the delivery's end, due in `left`, is
/// [`OVERDUE`] past with no worker having applied it, and then for the turn
/// of the request to apply it, which the read that follows does.
async fn overdue(database: &Database, left: Option<time::Duration>) -> Option<SemaphorePermit<'_>> {
    let Some(left) = left else {
        return std::future::pending().await;
    };
    tokio::time::sleep((left + OVERDUE).try_into().unwrap_or_default()).await;
    database.overdue_turns().acquire().await.ok()
}

/// [`status::load_status`], in the transaction `opening` begins, and how long until
/// a time limit of the attempt, or its delivery's end, is next due.
async fn read_status(
    opening: Opening<'_>,
    candidate: &Candidate,
    cache: &Arc<ContentCache>,
    id: AttemptId,
) -> Result<(AttemptStatus, Option<time::Duration>), ApiError> {
    let (mut transaction, left) = begin_reading(opening, cache, (candidate.tenant, id)).await?;
    let status = status::load_status(&mut transaction, id).await?;
    transaction.commit().await?;
    Ok((status, left))
}
