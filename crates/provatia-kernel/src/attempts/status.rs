//! What an attempt tells whoever follows it: where it stands, its position,
//! what it waits for, and its time, read without its test session.

use provatia_qti::Identifier;
use provatia_qti_runtime::{ItemKey, Plan, TestContent, TestSession, TestState};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::types::Json as Stored;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::breaks::{Breaks, CandidateBreaks};
use super::plan::stored_key;
use super::timers::{self, RemainingTime, Timers};
use super::{AttemptState, not_found};
use crate::api::problem::ApiError;
use crate::database::Transaction;
use crate::id::AttemptId;
use crate::timestamps::moment;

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
    pub(super) version: i32,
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
    /// Whether that end comes before the time limits of the test and its test
    /// parts can have ended the attempt, were it to run on without a stop: once
    /// the test's has elapsed, or that of the current test part and of every
    /// one after it. True where neither the test nor each of those parts has a
    /// limit that ends it. Absent where `seconds_until_delivery_end` is.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    delivery_end_comes_first: Option<bool>,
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
    /// `position_change` last changed, with its `timers` and the delivery's
    /// warning minutes, the scheduled test part it awaits and those that
    /// closed before it started, and, while it is open, the time until
    /// `ends_at`, its delivery's end, and its `breaks`, at `now`.
    pub(super) fn new(
        attempt: AttemptId,
        (state, version, awaiting_stage): (AttemptState, i32, bool),
        (position, position_change): (Option<&ItemKey>, PositionChange),
        (timers, time_warning_minutes): (&Timers, i32),
        (awaiting_test_part, test_parts_closed_before_start): (
            Option<AwaitedTestPart>,
            Vec<NamedTestPart>,
        ),
        (ends_at, breaks): (Option<OffsetDateTime>, &Breaks),
        now: OffsetDateTime,
    ) -> Self {
        let ends_at = ends_at.filter(|_| state != AttemptState::Completed);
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
            remaining_times: timers.shown_at(now),
            time_warning_minutes,
            seconds_until_delivery_end: ends_at.map(|ends_at| timers::seconds_until(ends_at, now)),
            delivery_end_comes_first: ends_at.map(|ends_at| timers.outlast(ends_at, now)),
            breaks: breaks
                .told(now)
                .filter(|_| state != AttemptState::Completed),
        }
    }
}

provatia_api::named_values! {
    /// Why the candidate's position last changed.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum PositionChange(
        "a change of the position",
        "Why the candidate's position last changed."
    ) {
        /// The attempt started at its first item.
        Started = "started",
        /// The candidate moved.
        Moved = "moved",
        /// The maximum time of a timed unit elapsed, or a scheduled test part
        /// closed, which moved the candidate past it or, where nothing
        /// followed, ended the attempt.
        TimeLimitElapsed = "time_limit_elapsed",
        /// The candidate ended the attempt, or moved out of its last test
        /// part.
        Ended = "ended",
        /// A client terminated the attempt.
        Terminated = "terminated",
        /// The delivery's end completed the attempt.
        DeliveryEnded = "delivery_ended",
        /// The scheduled test part the attempt awaited opened, and the
        /// candidate is at its first item.
        TestPartOpened = "test_part_opened",
        /// The CAT engine of the adaptive section that the attempt awaited a
        /// stage of ended the section.
        SectionEnded = "section_ended",
        /// The CAT engine of the adaptive section that the attempt awaited a
        /// stage of failed for as long as a candidate waits, which ended the
        /// section.
        SectionCutShort = "section_cut_short",
    }
}

impl PositionChange {
    /// The change that a move of the candidate makes, which leaves the test
    /// session in `state`.
    pub(crate) fn of_move_to(state: TestState) -> Self {
        if state == TestState::Closed {
            Self::Ended
        } else {
            Self::Moved
        }
    }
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
    /// Its place among the parts of the test, counted from 1, by which a
    /// candidate knows one that declares no title.
    #[schema(minimum = 1)]
    number: usize,
}

/// The place of the test part `identifier` in the test `content`, from 1.
pub(super) fn part_number(content: &TestContent, identifier: &Identifier) -> usize {
    let parts = &content.test().test_parts;
    let before = parts
        .iter()
        .take_while(|part| part.identifier != *identifier);
    1 + before.count()
}

impl NamedTestPart {
    /// The test part `identifier` of `content`, with its title and number.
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
            number: part_number(content, identifier),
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
                    (provatia_time(attempt.time_runs_from)).moment AS now ",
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
    let timers = Timers::from_stored(record.timers)?;
    Ok(AttemptStatus::new(
        id,
        (record.state, record.version, record.awaiting_stage),
        (position.as_ref(), record.position_change),
        (&timers, record.time_warning_minutes),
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
