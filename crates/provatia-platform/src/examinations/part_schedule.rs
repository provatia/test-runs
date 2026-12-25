//! The schedule of an examination's test parts (`specs/platform/examinations`
//! "Schedule of test parts"): read from a request and checked against the
//! test the examination offers as the kernel checks its delivery's
//! (`specs/kernel/deliveries` "Schedule of test parts"), kept with the
//! examination as the API writes it, and given to its delivery.

use provatia_api::{InvalidField, Members, RequestError, json_pointer, member};
use provatia_kernel_client::{
    ContentDescription, QtiIdentifier, ScheduledPart as Delivered, TestId,
};
use provatia_qti::Identifier;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::{OffsetDateTime, UtcOffset};
use utoipa::ToSchema;

use super::held;
use crate::api::problem::ApiError;
use crate::id::OrganizationId;
use crate::state::ApiState;

/// The member that holds the schedule of an examination's test parts.
pub(crate) const PART_SCHEDULE: &str = "part_schedule";

/// The test parts a schedule names at most, as the kernel takes them.
const MAX_SCHEDULED_PARTS: usize = 100;

/// When one test part of an examination's test opens and closes, as the
/// API writes it and the database holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ScheduledPart {
    /// The QTI identifier of the test part.
    #[schema(value_type = String, min_length = 1, max_length = 1024)]
    pub test_part: Identifier,
    /// When the part opens, an RFC 3339 time: no attempt enters it before.
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub opens_at: OffsetDateTime,
    /// When the part closes, an RFC 3339 time after `opens_at`: later for
    /// a candidate by their additional time, and by the time their attempt
    /// was suspended or granted in the part.
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub closes_at: OffsetDateTime,
}

impl ScheduledPart {
    /// The part as the kernel's client gives it to a delivery.
    #[must_use]
    pub fn delivered(&self) -> Delivered {
        Delivered {
            test_part: QtiIdentifier::from(self.test_part.as_str().to_owned()),
            opens_at: self.opens_at,
            closes_at: self.closes_at,
        }
    }
}

/// The schedule the member `part_schedule` of `members` gives, 1 to 100
/// parts, when it is present: each `closes_at` after its `opens_at`, and
/// each `opens_at` no earlier than the `closes_at` before, each time in
/// UTC. Each fault is recorded at the member that holds it, as
/// `/part_schedule/1/opens_at`.
pub(crate) fn read(members: &mut Members<ApiError>) -> Option<Vec<ScheduledPart>> {
    let mut previous_close = None;
    members.optional_each(PART_SCHEDULE, 1..=MAX_SCHEDULED_PARTS, |entry| {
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
            opens_at: opens_at.to_offset(UtcOffset::UTC),
            closes_at: closes_at.to_offset(UtcOffset::UTC),
        })
    })
}

/// The schedule a change gives, as [`read`] reads it, or an empty one,
/// which is none, for `null`.
pub(crate) fn read_change(members: &mut Members<ApiError>) -> Option<Vec<ScheduledPart>> {
    if members.optional(PART_SCHEDULE, |value| Ok(value.is_null())) == Some(true) {
        return Some(Vec::new());
    }
    read(members)
}

/// The schedule `value`, as the database holds it.
///
/// # Panics
///
/// Panics if `value` holds no schedule, which only the settings of an
/// examination write.
#[must_use]
pub fn from_database(value: Value) -> Vec<ScheduledPart> {
    serde_json::from_value(value).expect("the database holds a schedule of test parts")
}

/// Checks `schedule` against the version `version` of `test`, of the
/// tenant of `organization`, as [`unscheduled`] does.
///
/// # Errors
///
/// Refuses each fault with `invalid_request`, naming the member; answers as
/// [`held::described`].
pub(crate) async fn check(
    state: &ApiState,
    organization: OrganizationId,
    (test, version): (&TestId, u32),
    schedule: &[ScheduledPart],
) -> Result<(), ApiError> {
    if schedule.is_empty() {
        return Ok(());
    }
    let described = held::described(state, organization, (test, version)).await?;
    let faults = unscheduled(&described, schedule);
    if faults.is_empty() {
        Ok(())
    } else {
        Err(RequestError::Invalid(faults).into())
    }
}

/// The fault of `schedule` unless it names each test part of the test
/// `described` once, in the test's order, as the kernel refuses it: the
/// first entry of a part the test does not hold, named as
/// `/part_schedule/0/test_part`, or else the schedule, named as
/// `/part_schedule`. A schedule that is empty is none, and has no fault.
pub(crate) fn unscheduled(
    described: &ContentDescription,
    schedule: &[ScheduledPart],
) -> Vec<InvalidField> {
    if schedule.is_empty() {
        return Vec::new();
    }
    let parts: Vec<&str> = described
        .structure
        .iter()
        .flat_map(|test| &test.parts)
        .map(|part| part.identifier.as_str())
        .collect();
    let unknown = schedule
        .iter()
        .position(|scheduled| !parts.contains(&scheduled.test_part.as_str()));
    let fault = match unknown {
        Some(index) => InvalidField::new(
            json_pointer(&[PART_SCHEDULE, &index.to_string(), "test_part"]),
            format!(
                "names {}, which is not a test part of the test",
                schedule[index].test_part
            ),
        ),
        None if schedule
            .iter()
            .map(|scheduled| scheduled.test_part.as_str())
            .ne(parts.iter().copied()) =>
        {
            InvalidField::new(
                json_pointer(&[PART_SCHEDULE]),
                format!(
                    "must give times to each test part of the test once, in its order: {}",
                    parts.join(", ")
                ),
            )
        }
        None => return Vec::new(),
    };
    vec![fault]
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// The description of a test of the parts `math` and `english`.
    fn subtests() -> ContentDescription {
        let part = |identifier: &str| {
            json!({
                "identifier": identifier,
                "navigation_mode": "linear",
                "submission_mode": "individual",
                "time_limits": {},
                "sections": [],
            })
        };
        serde_json::from_value(json!({
            "title": "SIMAK UI",
            "qti_identifier": "simak",
            "root": "rot_01m92px12qfcma3avvey6jgs5a",
            "path": "test.xml",
            "outcomes": [],
            "interactions": [],
            "context_variables": [],
            "adaptive_sections": [],
            "features": [],
            "items": [], "vendor_extensions": [], "misfit_rules": [],
            "structure": { "time_limits": {}, "parts": [part("math"), part("english")] },
        }))
        .expect("a description")
    }

    /// The fields at fault of a schedule of the parts `parts`.
    fn faults(parts: &[&str]) -> Vec<String> {
        let schedule: Vec<ScheduledPart> = parts
            .iter()
            .zip(0..)
            .map(|(part, hour)| {
                let opens_at = OffsetDateTime::UNIX_EPOCH + time::Duration::hours(hour);
                ScheduledPart {
                    test_part: part.parse().expect("an identifier"),
                    opens_at,
                    closes_at: opens_at + time::Duration::HOUR,
                }
            })
            .collect();
        unscheduled(&subtests(), &schedule)
            .into_iter()
            .map(|fault| fault.field)
            .collect()
    }

    #[test]
    fn a_schedule_names_each_part_of_the_test_once_in_its_order() {
        assert_eq!(faults(&["math", "english"]), [] as [&str; 0]);
        assert_eq!(faults(&[]), [] as [&str; 0]);
        assert_eq!(faults(&["math", "physics"]), ["/part_schedule/1/test_part"]);
        assert_eq!(faults(&["math"]), ["/part_schedule"]);
        assert_eq!(faults(&["english", "math"]), ["/part_schedule"]);
        assert_eq!(faults(&["math", "math", "english"]), ["/part_schedule"]);
    }

    #[test]
    fn a_schedule_is_kept_as_the_api_writes_it() {
        let written = json!([
            { "test_part": "math", "opens_at": "2027-03-14T01:30:00Z", "closes_at": "2027-03-14T02:25:00Z" },
        ]);
        let schedule = from_database(written.clone());
        assert_eq!(schedule[0].test_part.as_str(), "math");
        assert_eq!(serde_json::to_value(&schedule).expect("JSON"), written);
    }
}
