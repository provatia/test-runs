//! The schedule of a delivery's test parts: when each opens and closes
//! (`specs/kernel/deliveries` "Schedule of test parts"), which the session
//! of each attempt keeps from its start.

use std::collections::BTreeMap;

use provatia_api::{json_pointer, member};
use provatia_qti::Identifier;
use provatia_qti_runtime::{PartWindow, TestContent};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;

use crate::api::body::Members;
use crate::api::problem::{ApiError, Invalid};
use crate::database::Transaction;
use crate::timestamps::timestamp;

/// The most test parts a schedule names. Chosen, as a bound on the body: a
/// test of a testing programme has a handful.
pub(crate) const MAX_SCHEDULED_PARTS: usize = 100;

/// When one test part opens and closes, by the kernel's clock. An attempt
/// that starts while the part is open begins in it, with the time left until
/// it closes, and one that starts later passes over it, its items closed
/// without a response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub(crate) struct ScheduledPart {
    /// The QTI identifier of the test part.
    #[schema(value_type = String)]
    pub(crate) test_part: Identifier,
    /// When the part opens, an RFC 3339 time: an attempt that comes to it
    /// before awaits it, its time standing still.
    #[serde(with = "time::serde::rfc3339")]
    pub(crate) opens_at: OffsetDateTime,
    /// When the part closes, an RFC 3339 time after `opens_at`: the kernel
    /// ends it with the responses recorded, whether or not the candidate is
    /// connected. It closes later for an attempt by its additional time; by
    /// the time granted to the part, or to the test while the attempt is in
    /// the part; and by the time the attempt was suspended in the part, stood
    /// still there in an outage of the kernel, or stayed in the one before
    /// after `opens_at`.
    #[serde(with = "time::serde::rfc3339")]
    pub(crate) closes_at: OffsetDateTime,
}

/// The schedule the member `part_schedule` of `members` gives, if any:
/// each entry a part's identifier and times, each `closes_at` after its
/// `opens_at`, and each `opens_at` no earlier than the `closes_at` before.
pub(crate) fn read(members: &mut Members) -> Option<Vec<ScheduledPart>> {
    let mut previous_close = None;
    members.optional_each("part_schedule", 1..=MAX_SCHEDULED_PARTS, |entry| {
        let test_part = entry.required("test_part", member::parsed::<Identifier>);
        let opens_at = entry.required("opens_at", member::rfc3339_time);
        let closes_at = entry.required("closes_at", member::rfc3339_time);
        let (test_part, opens_at, closes_at) = (test_part?, opens_at?, closes_at?);
        let before = previous_close.replace(closes_at);
        if closes_at <= opens_at {
            entry.fault("closes_at", "must be after opens_at");
            return None;
        }
        if before.is_some_and(|before| opens_at < before) {
            entry.fault(
                "opens_at",
                "must not be before the closes_at of the test part before",
            );
            return None;
        }
        Some(ScheduledPart {
            test_part,
            opens_at,
            closes_at,
        })
    })
}

/// Refuses `schedule` unless it names each test part of `content` once,
/// in the test's order, naming the entry of a part the test does not hold.
pub(crate) fn check(schedule: &[ScheduledPart], content: &TestContent) -> Result<(), ApiError> {
    let parts: Vec<&Identifier> = content
        .test()
        .test_parts
        .iter()
        .map(|part| &part.identifier)
        .collect();
    let unknown = schedule
        .iter()
        .position(|scheduled| !parts.contains(&&scheduled.test_part));
    let invalid = match unknown {
        Some(index) => Invalid::field(
            json_pointer(&["part_schedule", &index.to_string(), "test_part"]),
            format!(
                "names {}, which is not a test part of the test",
                schedule[index].test_part
            ),
        ),
        None if schedule
            .iter()
            .map(|scheduled| &scheduled.test_part)
            .ne(parts.iter().copied()) =>
        {
            Invalid::field(
                json_pointer(&["part_schedule"]),
                format!(
                    "must give times to each test part of the test once, in its order: {}",
                    parts
                        .iter()
                        .map(|part| part.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            )
        }
        None => return Ok(()),
    };
    Err(ApiError::invalid_request(vec![invalid]))
}

/// The windows of `schedule`, by test part, as the runtime keeps them.
pub(crate) fn windows(schedule: &[ScheduledPart]) -> BTreeMap<Identifier, PartWindow> {
    schedule
        .iter()
        .map(|scheduled| {
            (
                scheduled.test_part.clone(),
                PartWindow {
                    opens: timestamp(scheduled.opens_at),
                    closes: timestamp(scheduled.closes_at),
                },
            )
        })
        .collect()
}

/// `schedule` for an attempt that starts now: each part later by as long as
/// each outage of the kernel lasted in it, so that the start has missed no more
/// of the part than the kernel served.
pub(crate) async fn after_outages(
    transaction: &mut Transaction,
    schedule: &[ScheduledPart],
) -> Result<Vec<ScheduledPart>, sqlx::Error> {
    let mut schedule = schedule.to_vec();
    let Some(first) = schedule.first() else {
        return Ok(schedule);
    };
    let outages: Vec<(OffsetDateTime, OffsetDateTime)> = sqlx::query_as(
        "SELECT began_at, ended_at FROM outages WHERE ended_at > $1 ORDER BY ended_at",
    )
    .bind(first.opens_at)
    .fetch_all(&mut **transaction)
    .await?;
    for part in &mut schedule {
        for &(began_at, ended_at) in &outages {
            if began_at < part.closes_at && ended_at > part.opens_at {
                let lasted = ended_at - began_at.max(part.opens_at);
                part.opens_at += lasted;
                part.closes_at += lasted;
            }
        }
    }
    Ok(schedule)
}

/// The close of the last test part of `schedule`, after which no attempt
/// starts.
pub(crate) fn last_close(schedule: &[ScheduledPart]) -> Option<OffsetDateTime> {
    schedule.last().map(|scheduled| scheduled.closes_at)
}
