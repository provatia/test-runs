//! Entries: each places one candidate record in one examination, at most once,
//! holds the access code with which the candidate enters it once the
//! examination is published, and records each attempt that the candidate starts
//! in the kernel. The module owns the tables `entries` and `entry_attempts`.

pub(crate) mod additional_times;
mod attempts;
pub(crate) mod endpoints;
pub(crate) mod given_scores;
pub(crate) mod import;
mod query;
mod storage;

use std::collections::BTreeMap;

use provatia_kernel_client::AttemptId;
use serde::Serialize;
use serde_json::json;
use sqlx::postgres::PgRow;
use sqlx::{FromRow, Row};
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::context::{CONTEXT_VALUES, ContextValues};
use crate::id::{CandidateRecordId, EntryId, ExaminationId};
use crate::kernel::HeldIdentifier;
use crate::records::event_type::EventType;
use crate::records::{Actor, AuditRecord, Event, field_change};

pub(crate) use self::attempts::{
    AdmittedAttempt, AnsweredAttempt, AttemptEnd, Choice, CompletedAttempt, Unsettled,
};
pub(crate) use self::attempts::{
    ReadOutcomes, admitted_columns, awaits_given, awaits_scale, counts, is_final,
    list_answered_attempts, list_attempts_of, list_attempts_of_each, list_completed_attempts,
    list_ended_by_close, list_granting_breaks, list_kept_revisions, list_silences,
    list_unfinalized_attempts, list_unfollowed_attempts, load_any_started, load_last_end,
    load_open_attempt, update_chosen, update_completed_at, update_outcomes, update_silences,
    update_skipped, update_told,
};
pub use self::attempts::{StartedAttempt, insert_attempt};
pub(crate) use self::given_scores::remove_scores;
pub use self::given_scores::{GivenScores, update_given_scores};
pub(crate) use self::query::{
    EntryQuery, count_awaiting, count_by_parts, count_not_taken, count_without, list,
    list_exported, list_used, to_release, unreleased,
};
pub(crate) use self::storage::{
    EntrySettings, count_by_room, count_in_room, delete, end_unanswered_start, list_access_codes,
    list_by_attempt, list_by_references, list_first, list_numbers, list_settings, list_starting,
    list_unanswered_starts, list_unopened, list_unreleased, list_with_open_attempt,
    load_by_access_code, load_by_attempt, load_first_release, load_id_by_candidate, load_releaser,
    lock, lock_by_references, lock_each, lock_existing, lock_first_in_room, lock_in_state,
    lock_present, rename_rooms, update_additional_seconds, update_context_values, update_held,
    update_room, update_rooms, update_settings, update_starting_until, update_state, update_stated,
};
pub use self::storage::{insert, load, update_access_code, update_numbers, update_released};

/// The audit actions of a change to an entry, one for each thing it changes.
const SET_CONTEXT: &str = "entry.set_context";
pub(crate) const SET_ADDITIONAL_TIME: &str = "entry.set_additional_time";
pub(crate) const SET_ROOM: &str = "entry.set_room";

/// The audit record of a change of the context values of `entry` to `values`,
/// which names each variable that has another.
fn context_set(entry: &Entry, values: &ContextValues) -> AuditRecord {
    let held = |values: &ContextValues| json!({ CONTEXT_VALUES: values.to_members() });
    let changes = field_change::between(&held(&entry.context_values), &held(values), &|_| false);
    AuditRecord::new(SET_CONTEXT, &entry.id).naming(changes)
}

/// The member of an entry that holds the seconds it adds to timed units.
pub(crate) const ADDITIONAL_SECONDS: &str = "additional_seconds";

provatia_api::named_values! {
    /// The state of an entry (`specs/platform/admission` "Entry states").
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum EntryState("a state of an entry", "The state of an entry.") {
        /// The candidate has not entered their access code, or made no attempt
        /// before their admission ended.
        Absent = "absent",
        /// The candidate waits to be admitted.
        Waiting = "waiting",
        /// The candidate is admitted, and takes their open attempt or starts
        /// one.
        Admitted = "admitted",
        /// The candidate was refused, and has made no attempt.
        Refused = "refused",
        /// The candidate's attempt is completed.
        Completed = "completed",
        /// The entry is withdrawn from the examination.
        Withdrawn = "withdrawn",
    }
}

provatia_api::named_values! {
    /// Where an entry stands as its examination is observed: its state, and,
    /// while it is admitted, its open attempt as the kernel holds it
    /// (`specs/platform/invigilation` "Observing an examination").
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum EntryStanding("a standing of an entry", "Where an entry stands.") {
        /// It waits for admission, also with an attempt open at another
        /// computer.
        Waiting = "waiting",
        /// It is admitted, and its open attempt is suspended for another
        /// reason than a break.
        Suspended = "suspended",
        /// It is admitted, and its candidate is on a break.
        OnBreak = "on_break",
        /// It is admitted, and nothing was heard of its candidate, whose
        /// attempt is in progress, for more than 90 seconds.
        CutOff = "cut_off",
        /// It is admitted, and its candidate waits for a CAT engine that
        /// fails.
        AwaitingEngine = "awaiting_engine",
        /// It is admitted, and its open attempt goes on.
        Writing = "writing",
        /// It is admitted, and has no open attempt.
        NotStarted = "not_started",
        /// Its candidate has not entered their access code, or made no attempt
        /// before their admission ended.
        Absent = "absent",
        /// Its candidate was refused, and has made no attempt.
        Refused = "refused",
        /// Its attempt is completed.
        Completed = "completed",
        /// It is withdrawn.
        Withdrawn = "withdrawn",
    }
}

/// An entry.
#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct Entry {
    /// Its identifier.
    #[sqlx(rename = "entry_id")]
    pub id: EntryId,
    /// Its examination.
    #[sqlx(rename = "examination_id")]
    pub examination: ExaminationId,
    /// The candidate record it enters.
    #[sqlx(rename = "candidate_record_id")]
    pub candidate_record: CandidateRecordId,
    /// Its state.
    pub(crate) state: EntryState,
    /// The attempt its candidate last started, in the kernel.
    #[sqlx(rename = "attempt_id", try_from = "HeldIdentifier")]
    pub attempt: Option<AttemptId>,
    /// The attempts its candidate has started.
    pub(crate) attempts: i64,
    /// Whether one of them is open: not known to be completed.
    pub(crate) open_attempt: bool,
    /// When its results were released, if they were.
    pub(crate) released_at: Option<OffsetDateTime>,
    /// Who holds its results back, or held them back until their release.
    #[sqlx(flatten)]
    pub(crate) hold: Held,
    /// Its number, from its examination's publication on.
    pub(crate) number: Option<i32>,
    /// The seconds its attempts add to each timed unit named, by the
    /// unit's identifier.
    #[sqlx(json)]
    pub(crate) additional_seconds: BTreeMap<String, u32>,
    /// The values of context variables its attempts start with in the place
    /// of the examination's.
    #[sqlx(try_from = "String")]
    pub(crate) context_values: ContextValues,
    /// The scores from elsewhere it holds.
    #[sqlx(json)]
    pub(crate) outcomes: GivenScores,
    /// The room its candidate sits in, if staff gave it one.
    pub(crate) room: Option<String>,
    /// When it was added.
    pub(crate) created_at: OffsetDateTime,
}

/// That staff hold the results of an entry back: no release takes them but one
/// that names the entry.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub(crate) struct Hold {
    /// Since when.
    #[serde(with = "time::serde::rfc3339")]
    held_at: OffsetDateTime,
    /// Who holds them back: the identifier of a staff member or of a platform
    /// credential.
    #[schema(value_type = String)]
    held_by: Actor,
    /// Why, where they said so.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    reason: Option<String>,
}

/// The hold that the columns of an entry state, if they state one.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Held(pub(crate) Option<Hold>);

impl FromRow<'_, PgRow> for Held {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        let Some(held_at) = row.try_get("held_at")? else {
            return Ok(Self(None));
        };
        Ok(Self(Some(Hold {
            held_at,
            held_by: Actor::read(row.try_get("held_by")?, row.try_get("held_by_id")?)?,
            reason: row.try_get("hold_reason")?,
        })))
    }
}

/// The entries of an examination in one room, or in none.
#[derive(Debug, Default, Serialize, ToSchema, sqlx::FromRow)]
pub(crate) struct RoomEntries {
    /// How many there are, without those withdrawn.
    #[schema(minimum = 0)]
    pub(super) entries: i64,
    /// How many of them have no attempt, nor one that is starting, and so are
    /// given another room by a change of rooms.
    #[schema(minimum = 0)]
    without_attempt: i64,
}

impl Entry {
    /// Whether staff hold its results back, which are not released.
    pub(crate) const fn is_held(&self) -> bool {
        self.hold.0.is_some() && self.released_at.is_none()
    }

    /// Whether giving it `scores`, none of which it holds, replaces one that
    /// its released results were computed with.
    pub(crate) fn needs_reason(&self, scores: &GivenScores) -> bool {
        self.released_at.is_some()
            && (scores.keys()).any(|outcome| self.outcomes.contains_key(outcome))
    }

    /// The event that the attempt its candidate last started is completed, and
    /// the entry with it.
    pub(crate) fn completed_event(&self) -> Event {
        Event {
            kind: EventType::EntryCompleted,
            resource: self.id.to_string(),
            state: json!({
                "examination": self.examination,
                "state": EntryState::Completed,
                "attempt": self.attempt,
            }),
        }
    }
}
