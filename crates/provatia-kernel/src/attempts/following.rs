//! A candidate following the attempt: the request for its state, which
//! waits for a change, woken as [`crate::database::notifications`] describes.

use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use provatia_qti::Identifier;
use provatia_qti_runtime::{ItemKey, Plan, TestContent, TestSession};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::types::Json as Stored;
use time::OffsetDateTime;
use tokio::sync::SemaphorePermit;
use tokio::time::Instant;
use utoipa::ToSchema;

use super::breaks::{Breaks, CandidateBreaks};
use super::plan::stored_key;
use super::session::begin_reading;
use super::timers::{self, RemainingTime, Timers};
use super::{AttemptState, not_found};
use crate::api::problem::{ApiError, CandidateSessionTokenProblems, Invalid, Problem};
use crate::attempts::authentication::Candidate;
use crate::content::cache::ContentCache;
use crate::database::notifications::Subject;
use crate::database::{Database, Opening, Transaction};
use crate::id::AttemptId;
use crate::timestamps::moment;
use provatia_api::parameter;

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

/// The attempt as the candidate follows it, which every JSON response to
/// the candidate carries.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct AttemptStatus {
    attempt: AttemptId,
    state: AttemptState,
    /// The version of the attempt's state, which increases with every change
    /// that ends a wait: a change of its state, of the candidate's position,
    /// the arrival of an adaptive stage included, the end of a timed unit,
    /// or a change of a time limit other than by the passage of time, as when
    /// time is granted; a later request states it as `seen`.
    #[schema(minimum = 0)]
    version: i32,
    /// The key of the item the candidate is at, as the item view gives it,
    /// while the attempt is open and awaits neither a stage nor the opening
    /// of a test part.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    position: Option<String>,
    /// Why the position last changed, the end of the attempt included.
    position_change: PositionChange,
    /// Whether the attempt awaits the next stage of an adaptive section from
    /// its CAT engine, suspended or not: the next item is not yet available,
    /// and the attempt has no position until the stage arrives, which
    /// changes the version.
    awaiting_stage: bool,
    /// The scheduled test part whose opening the attempt awaits, suspended
    /// or not: the attempt has no position until the part opens, which
    /// changes the version.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    awaiting_test_part: Option<AwaitedTestPart>,
    /// The seconds left, to the millisecond, before that part opens, by the
    /// kernel's clock.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 0)]
    seconds_until_opening: Option<f64>,
    /// The scheduled test parts that closed before the attempt started,
    /// which it never enters, and for which no time is added.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    test_parts_closed_before_start: Vec<NamedTestPart>,
    /// The time left in each active timed unit the candidate sees: the
    /// test, the current test part, the sections holding the current item,
    /// outermost first, and its item reference, in that order, where a
    /// maximum time applies. A section whose `visible` is false is left out,
    /// though its time limits apply.
    remaining_times: Vec<RemainingTime>,
    /// The minutes before the end of a time limit at which the delivery has
    /// the candidate warned.
    #[schema(minimum = 1, maximum = 60)]
    time_warning_minutes: i32,
    /// The seconds left, to the millisecond, before the delivery's end, by
    /// the kernel's clock, which no suspension stops, while the attempt is
    /// open and its delivery states an end.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 0)]
    seconds_until_delivery_end: Option<f64>,
    /// The breaks the candidate may take, where the attempt's PNP document
    /// grants them any, while the attempt is open.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    breaks: Option<CandidateBreaks>,
}

impl AttemptStatus {
    /// The status of the attempt `attempt` at version `version`, in the
    /// state `state`, awaiting a stage of an adaptive section when
    /// `awaiting_stage` holds, at the item of `position`, which
    /// `position_change` last changed, with the time each active timed unit
    /// has left and the delivery's warning minutes, the scheduled test part
    /// it awaits and those that closed before it started, and, while it is
    /// open, the time until `ends_at`, its delivery's end, and its `breaks`,
    /// at `now`.
    pub(super) fn new(
        attempt: AttemptId,
        (state, version, awaiting_stage): (AttemptState, i32, bool),
        (position, position_change): (Option<&ItemKey>, PositionChange),
        (remaining_times, time_warning_minutes): (Vec<RemainingTime>, i32),
        (awaiting_test_part, test_parts_closed_before_start): (
            Option<AwaitedTestPart>,
            Vec<NamedTestPart>,
        ),
        (ends_at, breaks): (Option<OffsetDateTime>, &Breaks),
        now: OffsetDateTime,
    ) -> Self {
        Self {
            attempt,
            state,
            version,
            awaiting_stage,
            seconds_until_opening: awaiting_test_part
                .as_ref()
                .map(|part| timers::seconds_until(part.opens_at, now)),
            awaiting_test_part,
            test_parts_closed_before_start,
            position: position.map(ItemKey::to_string),
            position_change,
            remaining_times,
            time_warning_minutes,
            seconds_until_delivery_end: ends_at
                .filter(|_| state != AttemptState::Completed)
                .map(|ends_at| timers::seconds_until(ends_at, now)),
            breaks: breaks
                .told(now)
                .filter(|_| state != AttemptState::Completed),
        }
    }
}

/// Why the candidate's position last changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub(crate) enum PositionChange {
    /// The attempt started at its first item.
    Started,
    /// The candidate moved, out of the last test part included.
    Moved,
    /// The maximum time of a timed unit elapsed, which ended it: in a test
    /// part navigated in linear mode, the candidate moved past a section,
    /// and when the unit was the test, the attempt ended.
    TimeLimitElapsed,
    /// The candidate ended the attempt.
    Ended,
    /// A client terminated the attempt.
    Terminated,
    /// The delivery's end completed the attempt.
    DeliveryEnded,
    /// The scheduled test part the attempt awaited opened, and the
    /// candidate is at its first item.
    TestPartOpened,
}

/// A test part as the candidate is told of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub(crate) struct NamedTestPart {
    /// The test part's QTI identifier.
    #[schema(value_type = String)]
    identifier: Identifier,
    /// Its title, where it declares one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    title: Option<String>,
}

impl NamedTestPart {
    /// The test part `identifier` of `content`, with its title.
    pub(super) fn of(content: &TestContent, identifier: &Identifier) -> Self {
        let title = content
            .test()
            .test_parts
            .iter()
            .find(|part| part.identifier == *identifier)
            .and_then(|part| part.title.clone());
        Self {
            identifier: identifier.clone(),
            title,
        }
    }
}

/// The scheduled test part whose opening an attempt awaits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub(crate) struct AwaitedTestPart {
    #[serde(flatten)]
    part: NamedTestPart,
    /// When it opens.
    #[serde(with = "time::serde::rfc3339")]
    opens_at: OffsetDateTime,
}

impl AwaitedTestPart {
    /// The test part of `content` whose opening `session` awaits, if any.
    pub(super) fn of<P: Plan>(session: &TestSession<P>, content: &TestContent) -> Option<Self> {
        let (part, opens) = session.awaited_opening()?;
        Some(Self {
            part: NamedTestPart::of(content, part),
            opens_at: moment(opens)?,
        })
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

/// [`load_status`], in the transaction `opening` begins, and how long until
/// a time limit of the attempt, or its delivery's end, is next due.
async fn read_status(
    opening: Opening<'_>,
    candidate: &Candidate,
    cache: &Arc<ContentCache>,
    id: AttemptId,
) -> Result<(AttemptStatus, Option<time::Duration>), ApiError> {
    let (mut transaction, left) = begin_reading(opening, cache, (candidate.tenant, id)).await?;
    let status = load_status(&mut transaction, id).await?;
    transaction.commit().await?;
    Ok((status, left))
}

/// The attempt `id` as the candidate follows it, read from its record.
pub(super) async fn load_status(
    transaction: &mut Transaction,
    id: AttemptId,
) -> Result<AttemptStatus, ApiError> {
    let record: FollowedRecord = sqlx::query_as(concat!(
        "SELECT attempt.state, attempt.awaiting_stage, attempt.version, planned.item_key,
                    attempt.position_change, attempt.timers, attempt.awaiting_test_part,
                    attempt.test_parts_closed_before_start, attempt.breaks_granted,
                    attempt.break_milliseconds, attempt.break_save, attempt.break_started_at,
                    delivery.ends_at, delivery.time_warning_minutes, delivery.break_seconds,
                    clock_timestamp() AS now ",
        from_attempts_at_position!(
            "JOIN deliveries delivery ON delivery.tenant_id = attempt.tenant_id
                     AND delivery.delivery_id = attempt.delivery_id
                 WHERE attempt.attempt_id = $1"
        )
    ))
    .bind(id)
    .fetch_optional(&mut **transaction)
    .await?
    .ok_or_else(|| not_found(id))?;
    let position = record.item_key.as_deref().map(stored_key).transpose()?;
    let remaining_times = Timers::from_stored(record.timers)?.shown_at(record.now);
    Ok(AttemptStatus::new(
        id,
        (record.state, record.version, record.awaiting_stage),
        (position.as_ref(), record.position_change),
        (remaining_times, record.time_warning_minutes),
        (
            record.awaiting_test_part.map(|awaited| awaited.0),
            record.test_parts_closed_before_start.0,
        ),
        (record.ends_at, &record.breaks),
        record.now,
    ))
}

/// What a candidate's request for the attempt's state reads of its record
/// and of its delivery, with the key of the item at its position and the
/// kernel's time.
#[derive(sqlx::FromRow)]
struct FollowedRecord {
    now: OffsetDateTime,
    state: AttemptState,
    awaiting_stage: bool,
    version: i32,
    item_key: Option<String>,
    position_change: PositionChange,
    timers: Value,
    awaiting_test_part: Option<Stored<AwaitedTestPart>>,
    test_parts_closed_before_start: Stored<Vec<NamedTestPart>>,
    #[sqlx(flatten)]
    breaks: Breaks,
    ends_at: Option<OffsetDateTime>,
    time_warning_minutes: i32,
}
