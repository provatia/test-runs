//! The observation of an examination: each entry's state and how far its
//! open attempt is, which invigilators and proctoring services follow.

use std::collections::{BTreeMap, HashMap};
use std::slice;

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use provatia_api::{InvalidField, Page, PageQuery, member};
use provatia_kernel_client::{
    Attempt, AttemptId, AttemptState, Client, ProblemCode, RequestError, SuspensionReason,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{PgConnection, Postgres, QueryBuilder};
use time::{Duration, OffsetDateTime};
use utoipa::ToSchema;

use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::authorized;
use crate::api::path_id::{PathId, PathIds};
use crate::api::problem::{ApiError, ENTRY_NOT_ASSIGNED, KernelProblems};
use crate::api::{filter_text, kernel};
use crate::candidates::{CandidateRecord, photos};
use crate::database::organization_transaction;
use crate::examinations::endpoints::found;
use crate::examinations::entries::endpoints::{no_entry, readable_records};
use crate::examinations::entries::{self, Entry, EntryQuery, EntryStanding, EntryState};
use crate::examinations::{Examination, ExaminationState};
use crate::id::{CandidateRecordId, EntryId, ExaminationId, OrganizationId};
use crate::invigilation::interventions::{self, Extent, Intervention, terminated};
use crate::kernel::open_attempts::Attempts;
use crate::records;
use crate::staff::assignments;
use crate::state::ApiState;
use crate::text::deserialize_name;

/// The time left in an active timed unit of an attempt.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = RemainingTime)]
struct RemainingTimeView {
    /// The QTI identifier of the test, the test part, the section, or the
    /// item reference.
    identifier: String,
    /// The seconds left, to the millisecond.
    #[schema(minimum = 0)]
    seconds: f64,
}

/// The break the candidate of an attempt is on.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = ObservedBreak)]
struct ObservedBreakView {
    /// When it started.
    #[serde(with = "time::serde::rfc3339")]
    started_at: OffsetDateTime,
    /// The seconds left of the attempt's breaks, to the millisecond, after
    /// which the attempt goes on by itself; absent without a limit.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 0)]
    seconds_left: Option<f64>,
}

/// The suspension that an attempt stands still by.
#[derive(Debug, Serialize, ToSchema)]
struct SuspendedBy {
    /// Who asked for it: the identifier of a staff member or of a platform
    /// credential, or `assessment_platform`.
    actor: String,
    /// When they did.
    #[serde(with = "time::serde::rfc3339")]
    asked_at: OffsetDateTime,
    /// Whom it suspended the attempt with.
    extent: Extent,
}

/// How far an open attempt is.
#[derive(Debug, Serialize, ToSchema)]
struct ObservedAttempt {
    /// The attempt, in the kernel.
    #[schema(value_type = crate::id::AttemptId)]
    id: AttemptId,
    /// Where it stands: `in_progress`, `suspended`, or `completed` when the
    /// assessment platform is still to learn of the completion.
    #[schema(value_type = String)]
    state: AttemptState,
    /// How many of its items have been presented to the candidate.
    items_presented: u32,
    /// How many of its items hold a response the candidate gave.
    items_responded: u32,
    /// The time left in each active timed unit, none more than until the
    /// examination's `ends_at`.
    remaining_times: Vec<RemainingTimeView>,
    /// The seconds left before the attempt ends: in the first of its timed
    /// units, the whole test where it has a limit, or until the examination's
    /// `ends_at`, whichever is less; absent where neither limits it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 0)]
    seconds_left: Option<f64>,
    /// Whether the examination's `ends_at` comes before the first of its timed
    /// units is over, with the time granted to it.
    cut_short: bool,
    /// Why it is suspended, while it is for a reason:
    /// `safe_exam_browser_required`, for a request of its candidate from
    /// outside Safe Exam Browser, or `break`, for a break its candidate
    /// takes.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<String>, required = false, nullable = false)]
    suspension_reason: Option<SuspensionReason>,
    /// The break its candidate is on, while they are on one.
    #[serde(rename = "break", skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    current_break: Option<ObservedBreakView>,
    /// Whether its candidate was on a break as it was suspended. The
    /// resumption of this entry ends that break, and one of the room or the
    /// examination gives it back.
    break_held: bool,
    /// What suspended it, while it is suspended but for a break, and a request
    /// of staff did, or the assessment platform by itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    suspended_by: Option<SuspendedBy>,
    /// Since when the CAT engine that chooses its next items fails, while its
    /// candidate waits for them.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    cat_engine_failed_at: Option<OffsetDateTime>,
    /// Since when nothing has been heard of its candidate, while it is in
    /// progress, or suspended but for a break, and that is more than 90
    /// seconds: the page is closed, the computer dead, or the network gone. It
    /// ends within 22 seconds of their next request.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    last_heard_at: Option<OffsetDateTime>,
}

/// The seconds that `examination` had until its `ends_at` when it was read, if
/// it states one.
fn seconds_until_end(examination: &Examination) -> Option<f64> {
    let ends_at = examination.settings.window.ends_at()?;
    Some(
        (ends_at - examination.read_at)
            .max(Duration::ZERO)
            .as_seconds_f64(),
    )
}

/// The seconds left of `limit`, those of a timed unit, where there is one,
/// and of `until_end`, those until the examination's end: the less of both.
fn seconds_left(limit: Option<f64>, until_end: Option<f64>) -> Option<f64> {
    match (limit, until_end) {
        (Some(limit), Some(end)) => Some(limit.min(end)),
        (limit, end) => limit.or(end),
    }
}

/// How many seconds the time left of a timed unit and that until the
/// examination's end may be apart where both are over at once: an attempt is
/// read up to 2 seconds before the examination, by the kernel's clock. Chosen,
/// not measured.
const READ_APART: f64 = 5.0;

/// Whether an examination that ends in `until_end` seconds ends before the
/// timed unit that has `limit` seconds left is over.
fn is_cut_short(limit: Option<f64>, until_end: Option<f64>) -> bool {
    limit
        .zip(until_end)
        .is_some_and(|(limit, end)| limit > end + READ_APART)
}

impl ObservedAttempt {
    /// `attempt`, of an examination that ends in `until_end` seconds, if it
    /// states an end, and the suspension of which that holds it is among
    /// `suspending`.
    fn new(
        attempt: Attempt,
        until_end: Option<f64>,
        suspending: &HashMap<AttemptId, Intervention>,
    ) -> Self {
        let first = attempt.remaining_times.first().map(|unit| unit.seconds);
        let suspended_by = (suspending.get(&attempt.id))
            .filter(|_| holding_up(&attempt) == Some(EntryStanding::Suspended))
            .and_then(|by| {
                Some(SuspendedBy {
                    actor: by.actor.to_string(),
                    asked_at: by.asked_at,
                    extent: by.act.extent()?,
                })
            });
        let cut_short = is_cut_short(first, until_end);
        Self {
            id: attempt.id,
            state: attempt.state,
            items_presented: attempt.items_presented,
            items_responded: attempt.items_responded,
            remaining_times: attempt
                .remaining_times
                .into_iter()
                .map(|unit| RemainingTimeView {
                    identifier: unit.identifier.as_str().to_owned(),
                    seconds: until_end.map_or(unit.seconds, |end| unit.seconds.min(end)),
                })
                .collect(),
            seconds_left: seconds_left(first, until_end),
            cut_short,
            suspension_reason: attempt.suspension_reason,
            current_break: attempt.current_break.map(|taken| ObservedBreakView {
                started_at: taken.started_at,
                seconds_left: taken.seconds_left,
            }),
            break_held: attempt.break_held,
            suspended_by,
            cat_engine_failed_at: attempt.cat_engine_failed_at,
            last_heard_at: attempt.last_heard_at,
        }
    }
}

/// An entry of an examination under observation.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ObservedEntry {
    /// Its identifier.
    id: EntryId,
    /// The candidate record it enters.
    candidate_record: CandidateRecordId,
    /// The candidate's name, for a request with `candidates:read`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    name: Option<String>,
    /// The candidate's reference, for a request with `candidates:read`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    reference: Option<String>,
    /// The entry's number, by which a page that names no candidate shows it,
    /// drawn at random with its first access code.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 1, maximum = 999_999)]
    entry_number: Option<i32>,
    /// The room its candidate sits in, or `null` for none.
    #[schema(required = true)]
    room: Option<String>,
    /// The entry's state.
    state: EntryState,
    /// When it began to wait for admission, while it waits.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    waiting_began_at: Option<OffsetDateTime>,
    /// Whether its candidate's record holds a photo, while it waits, for a
    /// request with `admission:write`, which reads the photo.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    has_photo: Option<bool>,
    /// Its open attempt, when it has one, also while the entry waits for
    /// another browser.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    attempt: Option<ObservedAttempt>,
}

impl ObservedEntry {
    fn new(
        entry: &Entry,
        record: Option<&CandidateRecord>,
        waiting: Option<&Waiting>,
        attempt: Option<ObservedAttempt>,
    ) -> Self {
        Self {
            id: entry.id,
            candidate_record: entry.candidate_record,
            name: record.map(|record| record.name.clone()),
            reference: record.map(|record| record.reference.clone()),
            entry_number: entry.number,
            room: entry.room.clone(),
            state: entry.state,
            waiting_began_at: waiting.map(|waiting| waiting.since),
            has_photo: waiting.and_then(|waiting| waiting.has_photo),
            attempt,
        }
    }
}

/// The entries an observation is limited to.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct ObservationFilter {
    /// Only the entries in this room.
    #[serde(default, deserialize_with = "deserialize_name")]
    #[param(nullable = false)]
    room: Option<String>,
    /// Only the entries that stand so.
    #[param(value_type = Option<EntryStanding>, inline, nullable = false)]
    standing: Option<String>,
    /// Only the entries whose candidate's name or reference starts with
    /// this text, compared without regard to case.
    #[serde(default, deserialize_with = "deserialize_name")]
    #[param(nullable = false)]
    starts_with: Option<String>,
}

impl ObservationFilter {
    /// The standing asked for, or each invalid parameter.
    fn check(&self) -> Result<Option<EntryStanding>, Vec<InvalidField>> {
        let standing = self
            .standing
            .as_ref()
            .map(|standing| member::enumerated(&Value::from(standing.as_str())))
            .transpose()
            .map_err(|detail| InvalidField::new("standing", detail));
        let room = filter_text("room", self.room.as_deref());
        let starts_with = filter_text("starts_with", self.starts_with.as_deref());
        match (standing, room, starts_with) {
            (Ok(standing), Ok(()), Ok(())) => Ok(standing),
            (standing, room, starts_with) => Err([standing.err(), room.err(), starts_with.err()]
                .into_iter()
                .flatten()
                .collect()),
        }
    }
}

/// The room whose entries an observation counts, or a report is of.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct RoomFilter {
    /// Only the entries in this room.
    #[serde(default, deserialize_with = "deserialize_name")]
    #[param(nullable = false)]
    pub(super) room: Option<String>,
}

/// What an entry that waits for admission says of its wait.
struct Waiting {
    /// When it began.
    since: OffsetDateTime,
    /// Whether the candidate's record holds a photo, for a request that may
    /// read it.
    has_photo: Option<bool>,
}

/// The wait of each of `entries` that waits for admission, by entry, as a
/// request of the scopes `held` reads it.
async fn list_waiting(
    transaction: &mut PgConnection,
    held: &[Scope],
    entries: &[Entry],
) -> Result<HashMap<EntryId, Waiting>, sqlx::Error> {
    let (waiting, records): (Vec<_>, Vec<_>) = entries
        .iter()
        .filter(|entry| entry.state == EntryState::Waiting)
        .map(|entry| (entry.id, entry.candidate_record))
        .unzip();
    if waiting.is_empty() {
        return Ok(HashMap::new());
    }
    let since = records::list_waiting_since(transaction, &waiting).await?;
    let photos = photos::list_readable(transaction, held, &records).await?;
    Ok(waiting
        .into_iter()
        .zip(records)
        .filter_map(|(entry, record)| {
            let since = *since.get(&entry)?;
            let has_photo = photos.as_ref().map(|photos| photos.contains(&record));
            Some((entry, Waiting { since, has_photo }))
        })
        .collect())
}

#[utoipa::path(
    get,
    path = "/examinations/{examination}/observation",
    operation_id = "observe_examination",
    tag = "invigilation",
    summary = "Observe an examination",
    description = "Each entry of the examination, oldest first, a page at a time, with its state, since when it \
                   waits while it does, and, for an open attempt, where it stands, how many items were presented \
                   and responded to, the time left in each active timed unit, named by its QTI identifier, and \
                   before the attempt ends, who suspended it, since when a CAT engine that its candidate waits for \
                   fails, and since when nothing was heard of its candidate, once that is more than 90 seconds. It \
                   holds no content of the test, and each candidate's name and reference only when the request also \
                   has `candidates:read`, and, only when it also has `admission:write`, whether the record of who \
                   waits holds a photo. The attempts are those the kernel held open at most 2 seconds before, so one completed since has no attempt. \
                   It is limited to the entries of a room, to those that stand so, and to those whose candidate's \
                   name or reference starts with a text, when given; in an examination with rooms, an invigilator or \
                   a coordinator who is not an administrator observes the entries their assignments cover alone.",
    params(("examination" = ExaminationId, Path, description = "The examination"), ObservationFilter, PageQuery),
    responses(
        (status = 200, description = "A page of entries", body = Page<ObservedEntry>),
        KernelProblems,
    ),
    security(("staff_session" = ["invigilation:read"]), ("platform_credential" = ["invigilation:read"])),
)]
pub(crate) async fn observe(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(examination): PathId<ExaminationId>,
    filter: Result<Query<ObservationFilter>, QueryRejection>,
    page: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<ObservedEntry>>, ApiError> {
    let Query(filter) = filter?;
    let (page, standing) = page?.0.validate_with(filter.check())?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let (mut transaction, held) =
        authorized(state.pool(), organization, actor, Scope::InvigilationRead).await?;
    let held_in = found(&mut transaction, examination).await?;
    let rooms = assignments::coverage(&mut transaction, actor, examination)
        .await?
        .limited_to(filter.room);
    // How an open attempt stands is the kernel's to say, which is asked with
    // no transaction open.
    let mut attempts = None;
    if matches!(
        standing,
        Some(
            EntryStanding::Suspended
                | EntryStanding::OnBreak
                | EntryStanding::CutOff
                | EntryStanding::AwaitingEngine
                | EntryStanding::Writing
        )
    ) {
        transaction.commit().await?;
        attempts = Some(open_attempts(&state, organization, &held_in).await?);
        transaction = organization_transaction(state.pool(), organization).await?;
    }
    let held_up = match (standing, attempts.as_deref()) {
        (Some(EntryStanding::Writing), Some(attempts)) => held_up(attempts, None),
        (standing, Some(attempts)) => held_up(attempts, standing),
        (_, None) => Vec::new(),
    };
    let rows = entries::list(
        &mut transaction,
        &EntryQuery {
            rooms: rooms.as_deref(),
            starting: filter.starts_with.as_deref(),
            standing: standing.map(|standing| (standing, held_up.as_slice())),
            page: Some(page),
            ..EntryQuery::of(examination)
        },
    )
    .await?;
    let page = page.page(rows, |entry| entry.id.uuid().as_u128());
    let records = readable_records(&mut transaction, &held, &page.data).await?;
    let waiting = list_waiting(&mut transaction, &held, &page.data).await?;
    let open: Vec<EntryId> = (page.data.iter())
        .filter(|entry| entry.open_attempt)
        .map(|entry| entry.id)
        .collect();
    let suspending = interventions::list_suspending(&mut transaction, &open).await?;
    // Read only for a page that has an open attempt, so that a draft or a
    // closed examination is observed without the kernel.
    let reading = match &held_in.delivery {
        Some(delivery)
            if attempts.is_none() && page.data.iter().any(|entry| entry.open_attempt) =>
        {
            let client = kernel::client_in(&state, &mut transaction, organization).await?;
            Some((delivery.clone(), client))
        }
        _ => None,
    };
    let until_end = seconds_until_end(&held_in);
    transaction.commit().await?;
    let attempts = match (attempts, reading) {
        (Some(attempts), _) => attempts,
        (None, Some((delivery, client))) => state
            .readings
            .read(&client, &delivery)
            .await
            .map_err(|error| kernel::failure(&error))?,
        (None, None) => Attempts::default(),
    };
    let observed = |entry: Entry| {
        let attempt = entry
            .attempt
            .as_ref()
            .filter(|_| entry.open_attempt)
            .and_then(|attempt| attempts.get(attempt));
        let record = records.get(&entry.candidate_record);
        ObservedEntry::new(
            &entry,
            record,
            waiting.get(&entry.id),
            attempt.map(|attempt| ObservedAttempt::new(attempt.clone(), until_end, &suspending)),
        )
    };
    Ok(Json(Page {
        data: page.data.into_iter().map(observed).collect(),
        next_cursor: page.next_cursor,
    }))
}

/// The open attempts of the delivery of `examination`, as the kernel held
/// them at most 2 seconds before; none for an examination without one.
async fn open_attempts(
    state: &ApiState,
    organization: OrganizationId,
    examination: &Examination,
) -> Result<Attempts, ApiError> {
    let Some(delivery) = &examination.delivery else {
        return Ok(Attempts::default());
    };
    let client = kernel::client(state, organization).await?;
    state
        .readings
        .read(&client, delivery)
        .await
        .map_err(|error| kernel::failure(&error))
}

/// What keeps the candidate of `attempt` from writing, if anything does.
fn holding_up(attempt: &Attempt) -> Option<EntryStanding> {
    if attempt.state == AttemptState::Suspended {
        Some(if attempt.current_break.is_some() {
            EntryStanding::OnBreak
        } else {
            EntryStanding::Suspended
        })
    } else if attempt.last_heard_at.is_some() {
        Some(EntryStanding::CutOff)
    } else {
        (attempt.cat_engine_failed_at).map(|_| EntryStanding::AwaitingEngine)
    }
}

/// Those of `attempts` whose candidate is kept from writing; those alone who
/// are by `standing`, where it is given.
fn held_up(
    attempts: &BTreeMap<AttemptId, Attempt>,
    standing: Option<EntryStanding>,
) -> Vec<AttemptId> {
    attempts
        .values()
        .filter(|attempt| {
            holding_up(attempt).is_some_and(|by| standing.is_none_or(|asked| by == asked))
        })
        .map(|attempt| attempt.id.clone())
        .collect()
}

/// How many entries of an examination stand each way, and what the open
/// attempts of those admitted give every one of them at once.
#[derive(Debug, Default, Serialize, ToSchema, sqlx::FromRow)]
pub(crate) struct ObservationCounts {
    /// Those that wait for admission.
    #[schema(minimum = 0)]
    waiting: i64,
    /// Those of the `waiting` whose attempt is open: candidates who entered
    /// their access code again, such as at another computer, and go on with it
    /// once they are admitted.
    #[schema(minimum = 0)]
    waiting_to_go_on: i64,
    /// Those admitted whose open attempt is suspended for another reason
    /// than a break.
    #[schema(minimum = 0)]
    suspended: i64,
    /// Those admitted whose candidate is on a break.
    #[schema(minimum = 0)]
    on_break: i64,
    /// Those admitted of whose candidate nothing was heard for more than 90
    /// seconds, though their attempt is in progress.
    #[schema(minimum = 0)]
    cut_off: i64,
    /// Those admitted whose candidate waits for a CAT engine that fails.
    #[schema(minimum = 0)]
    awaiting_engine: i64,
    /// Those admitted whose open attempt goes on.
    #[schema(minimum = 0)]
    writing: i64,
    /// Those admitted with no open attempt.
    #[schema(minimum = 0)]
    not_started: i64,
    /// Those whose candidate has not entered their access code, or made no
    /// attempt before their admission ended.
    #[schema(minimum = 0)]
    absent: i64,
    /// Those of the `absent` whose access code is accepted at this moment, by
    /// the hours of their room where it has its own: the candidates who are
    /// still to come.
    #[schema(minimum = 0)]
    still_to_come: i64,
    /// Those whose candidate was refused, and has made no attempt.
    #[schema(minimum = 0)]
    refused: i64,
    /// Those whose attempt is completed.
    #[schema(minimum = 0)]
    completed: i64,
    /// Those of the `completed` whose access code is accepted at this moment
    /// for a further attempt, by the hours of their room where it has its
    /// own.
    #[schema(minimum = 0)]
    may_start_again: i64,
    /// Those not withdrawn whose candidate may still keep or cancel the result
    /// of the last attempt they completed, which the close of the examination
    /// keeps.
    #[schema(minimum = 0)]
    may_cancel_result: i64,
    /// Those withdrawn.
    #[schema(minimum = 0)]
    withdrawn: i64,
    /// Whether the examination is suspended, and starts no attempt: from a
    /// suspension of every room until the resumption of every room, also once
    /// each attempt was resumed by itself.
    examination_suspended: bool,
    /// The most `seconds_left` of an attempt in progress, when one has any.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 0)]
    longest_remaining_seconds: Option<f64>,
    /// Those of an open attempt whose `cut_short` is true.
    #[schema(minimum = 0)]
    cut_short: i64,
    /// The QTI identifiers of the timed units active in the open attempts,
    /// each once, in the order the attempts give them.
    timed_units: Vec<String>,
}

#[utoipa::path(
    get,
    path = "/examinations/{examination}/observation/counts",
    operation_id = "count_observation",
    tag = "invigilation",
    summary = "Count the entries of an observation",
    description = "How many entries of the examination stand each way, as an observation lists them, with the \
                   most time left in an attempt in progress and the timed units active in the open attempts, as \
                   the kernel held them at most 2 seconds before. It is limited to the entries of a room, when \
                   given, and to those an observation of the staff member shows.",
    params(("examination" = ExaminationId, Path, description = "The examination"), RoomFilter),
    responses(
        (status = 200, description = "The counts", body = ObservationCounts),
        KernelProblems,
    ),
    security(("staff_session" = ["invigilation:read"]), ("platform_credential" = ["invigilation:read"])),
)]
pub(crate) async fn count(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(examination): PathId<ExaminationId>,
    filter: Result<Query<RoomFilter>, QueryRejection>,
) -> Result<Json<ObservationCounts>, ApiError> {
    let Query(filter) = filter?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let (mut transaction, _) =
        authorized(state.pool(), organization, actor, Scope::InvigilationRead).await?;
    let held_in = found(&mut transaction, examination).await?;
    let rooms = assignments::coverage(&mut transaction, actor, examination)
        .await?
        .limited_to(filter.room);
    // Only a published examination has open attempts, which the kernel is
    // asked for with no transaction open.
    let attempts = if held_in.state == ExaminationState::Published {
        transaction.commit().await?;
        let attempts = open_attempts(&state, organization, &held_in).await?;
        transaction = organization_transaction(state.pool(), organization).await?;
        attempts
    } else {
        Attempts::default()
    };
    let counts = count_standings(&mut transaction, &held_in, rooms.as_deref(), &attempts).await?;
    transaction.commit().await?;
    Ok(Json(counts))
}

/// The counts of the entries of `examination`, of the organisation
/// `transaction` acts for, in `rooms` when given, whose open attempts are
/// `attempts`: one statement, whose arrays hold the attempts of the
/// reading the observations share.
async fn count_standings(
    transaction: &mut PgConnection,
    examination: &Examination,
    rooms: Option<&[String]>,
    attempts: &BTreeMap<AttemptId, Attempt>,
) -> Result<ObservationCounts, sqlx::Error> {
    let until_end = seconds_until_end(examination);
    let (timed, seconds): (Vec<String>, Vec<f64>) = attempts
        .values()
        .filter(|attempt| attempt.state == AttemptState::InProgress)
        .filter_map(|attempt| {
            let first = attempt.remaining_times.first().map(|unit| unit.seconds);
            Some((attempt.id.to_string(), seconds_left(first, until_end)?))
        })
        .unzip();
    let cut_short: Vec<String> = (attempts.values())
        .filter(|attempt| {
            let first = attempt.remaining_times.first();
            is_cut_short(first.map(|unit| unit.seconds), until_end)
        })
        .map(|attempt| attempt.id.to_string())
        .collect();
    let (of_units, units) = active_units(attempts);
    let mut statement = QueryBuilder::new(
        "WITH scope AS (
             SELECT entry.entry_id, entry.state, entry.room, open.attempt_id
             FROM entries AS entry
             LEFT JOIN LATERAL (SELECT attempt.attempt_id FROM entry_attempts AS attempt
                                WHERE attempt.entry_id = entry.entry_id
                                  AND attempt.completed_at IS NULL
                                LIMIT 1) AS open ON true
             WHERE entry.examination_id = ",
    );
    statement.push_bind(examination.id);
    if let Some(rooms) = rooms {
        statement
            .push(" AND entry.room = ANY(")
            .push_bind(rooms.to_vec())
            .push(")");
    }
    statement.push(") SELECT ");
    push_standings(&mut statement, examination, attempts);
    statement
        .push(", ")
        .push_bind(examination.holds_starts())
        .push(" AS examination_suspended, count(*) FILTER (WHERE attempt_id = ANY(")
        .push_bind(cut_short)
        .push(
            ")) AS cut_short,
                    (SELECT max(timed.seconds) FROM unnest(",
        )
        .push_bind(timed)
        .push("::text[], ")
        .push_bind(seconds)
        .push(
            "::float8[]) AS timed (attempt_id, seconds)
                     WHERE timed.attempt_id IN (SELECT attempt_id FROM scope))
                        AS longest_remaining_seconds,
                    (SELECT coalesce(array_agg(identifier ORDER BY first), '{}')
                     FROM (SELECT unit.identifier, min(unit.position) AS first
                           FROM unnest(",
        )
        .push_bind(of_units)
        .push("::text[], ")
        .push_bind(units)
        .push(
            "::text[]) WITH ORDINALITY AS unit (attempt_id, identifier, position)
                           WHERE unit.attempt_id IN (SELECT attempt_id FROM scope)
                           GROUP BY unit.identifier) AS active) AS timed_units
             FROM scope",
        );
    statement.build_query_as().fetch_one(transaction).await
}

/// Adds to `statement` how many entries of `examination` in its `scope` stand
/// each way, where `attempts` are the open ones.
fn push_standings(
    statement: &mut QueryBuilder<Postgres>,
    examination: &Examination,
    attempts: &BTreeMap<AttemptId, Attempt>,
) {
    let named = |standing| -> Vec<String> {
        held_up(attempts, standing)
            .iter()
            .map(ToString::to_string)
            .collect()
    };
    let attempt_limit = i64::from(examination.settings.attempt_limit);
    statement.push(
        "count(*) FILTER (WHERE state = 'waiting') AS waiting,
                    count(*) FILTER (WHERE state = 'waiting' AND attempt_id IS NOT NULL)
                        AS waiting_to_go_on,",
    );
    for standing in [
        EntryStanding::Suspended,
        EntryStanding::OnBreak,
        EntryStanding::CutOff,
        EntryStanding::AwaitingEngine,
    ] {
        statement
            .push(" count(*) FILTER (WHERE state = 'admitted' AND attempt_id = ANY(")
            .push_bind(named(Some(standing)))
            .push(format!(")) AS {standing},"));
    }
    statement
        .push(
            " count(*) FILTER (WHERE state = 'admitted' AND attempt_id IS NOT NULL
                                       AND attempt_id <> ALL(",
        )
        .push_bind(named(None))
        .push(
            ")) AS writing,
                    count(*) FILTER (WHERE state = 'admitted' AND attempt_id IS NULL)
                        AS not_started,
                    count(*) FILTER (WHERE state = 'refused') AS refused,
                    count(*) FILTER (WHERE state = 'withdrawn') AS withdrawn,
                    count(*) FILTER (WHERE state = 'absent') AS absent,
                    count(*) FILTER (WHERE state = 'absent' AND ",
        );
    push_accepted(statement, examination);
    statement.push(
        ") AS still_to_come,
                    count(*) FILTER (WHERE state = 'completed') AS completed,
                    count(*) FILTER (WHERE state = 'completed' AND ",
    );
    push_accepted(statement, examination);
    statement
        .push(" AND ")
        .push_bind(attempt_limit > 1)
        .push(" AND (SELECT count(*) < ")
        .push_bind(attempt_limit)
        .push(concat!(
            " AND NOT bool_or(",
            terminated!("made"),
            ") FROM entry_attempts AS made WHERE made.entry_id = scope.entry_id))
                        AS may_start_again,
                    count(*) FILTER (WHERE state <> 'withdrawn' AND "
        ))
        .push_bind(examination.choosing())
        .push(
            " AND (SELECT made.chosen IS NULL FROM entry_attempts AS made
                   WHERE made.entry_id = scope.entry_id AND made.completed_at IS NOT NULL
                   ORDER BY made.started_at DESC, made.attempt_id DESC LIMIT 1))
                        AS may_cancel_result",
        );
}

/// Adds to `statement` whether `examination`, as it was read, accepts the
/// access code of an entry for a new attempt, by the hours of its `room`.
fn push_accepted(statement: &mut QueryBuilder<Postgres>, examination: &Examination) {
    let takes_candidates = examination.state == ExaminationState::Published
        && examination.window_in(None).is_open_at(examination.read_at);
    statement
        .push_bind(takes_candidates)
        .push(" AND (room = ANY(")
        .push_bind(examination.rooms_shut())
        .push(")) IS NOT TRUE");
}

/// The identifiers of the attempts of each timed unit active in `attempts`, and
/// beside each the unit's.
fn active_units(attempts: &BTreeMap<AttemptId, Attempt>) -> (Vec<String>, Vec<String>) {
    let units = attempts.values().flat_map(|attempt| {
        let units = attempt.remaining_times.iter();
        units.map(|unit| (attempt.id.to_string(), unit.identifier.as_str().to_owned()))
    });
    units.unzip()
}

#[utoipa::path(
    get,
    path = "/examinations/{examination}/entries/{entry}/observation",
    operation_id = "observe_entry",
    tag = "invigilation",
    summary = "Observe an entry",
    description = "The entry as an observation of its examination lists it, with its open attempt as the kernel \
                   holds it now.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        ("entry" = EntryId, Path, description = "The entry"),
    ),
    responses(
        (status = 200, description = "The entry", body = ObservedEntry),
        (status = 403, description = ENTRY_NOT_ASSIGNED),
        KernelProblems,
    ),
    security(("staff_session" = ["invigilation:read"]), ("platform_credential" = ["invigilation:read"])),
)]
pub(crate) async fn observe_entry(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathIds(examination, entry): PathIds<ExaminationId, EntryId>,
) -> Result<Json<ObservedEntry>, ApiError> {
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let (mut transaction, held) =
        authorized(state.pool(), organization, actor, Scope::InvigilationRead).await?;
    let entry = entries::load(&mut transaction, entry)
        .await?
        .filter(|entry| entry.examination == examination)
        .ok_or_else(|| no_entry(examination, entry))?;
    assignments::require_entry(&mut transaction, actor, &entry).await?;
    let held_in = found(&mut transaction, examination).await?;
    let until_end = seconds_until_end(&held_in);
    let records = readable_records(&mut transaction, &held, slice::from_ref(&entry)).await?;
    let waiting = list_waiting(&mut transaction, &held, slice::from_ref(&entry)).await?;
    let suspending = interventions::list_suspending(&mut transaction, &[entry.id]).await?;
    let client = if entry.open_attempt {
        Some(kernel::client_in(&state, &mut transaction, organization).await?)
    } else {
        None
    };
    transaction.commit().await?;
    let attempt = if let Some(client) = client {
        open_attempt(&client, &entry).await?
    } else {
        None
    };
    let record = records.get(&entry.candidate_record);
    Ok(Json(ObservedEntry::new(
        &entry,
        record,
        waiting.get(&entry.id),
        attempt.map(|attempt| ObservedAttempt::new(attempt, until_end, &suspending)),
    )))
}

/// The open attempt of `entry` as the kernel holds it, read with `client`:
/// none when the entry has no open attempt, or when an erasure removed it
/// since the entry was read.
async fn open_attempt(client: &Client, entry: &Entry) -> Result<Option<Attempt>, ApiError> {
    let Some(attempt) = entry.attempt.as_ref().filter(|_| entry.open_attempt) else {
        return Ok(None);
    };
    match client.get_attempt(attempt).await {
        Ok(attempt) => Ok(Some(attempt)),
        Err(error) => match &error {
            RequestError::Problem(problem) if problem.code == ProblemCode::NotFound => Ok(None),
            _ => Err(kernel::failure(&error)),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// platform/invigilation#Time granted before a common end
    #[test]
    fn a_time_limit_that_is_over_as_the_examination_ends_is_not_cut_short() {
        for (limit, until_end, is_cut) in [
            // A test part that closes then, in an attempt read 2 seconds before.
            (Some(602.0), Some(600.0), false),
            (Some(660.0), Some(600.0), true),
            (Some(540.0), Some(600.0), false),
            (None, Some(600.0), false),
            (Some(660.0), None, false),
        ] {
            let told = is_cut_short(limit, until_end);
            assert_eq!(told, is_cut, "{limit:?} {until_end:?}");
        }
    }
}
