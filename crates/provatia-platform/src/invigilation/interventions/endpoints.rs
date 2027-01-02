//! The interventions of an invigilator, or a client with
//! `invigilation:write`, in the open attempt of an entry, or of every entry
//! of an examination: suspension, resumption, time granted, and, of one
//! attempt, termination. The kernel carries each out.

use std::sync::OnceLock;

use axum::Json;
use axum::extract::State;
use futures_util::{StreamExt, stream};
use provatia_api::{Members, fingerprint, member};
use provatia_kernel_client::{Attempt, Client, ProblemCode, RequestError};
use serde::Serialize;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::{Act, Extent};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, act_once, authorize};
use crate::api::idempotency::{IdempotencyKey, Once};
use crate::api::kernel;
use crate::api::path_id::{PathId, PathIds};
use crate::api::problem::{ApiError, Code, ENTRY_NOT_ASSIGNED, EntryRefusal, KernelProblems};
use crate::database::organization_transaction;
use crate::examinations::endpoints::{found, published};
use crate::examinations::entries::endpoints::{EntryView, no_entry};
use crate::examinations::entries::{self, Entry, EntryQuery};
use crate::examinations::offered_test::described;
use crate::examinations::{self, Examination, withdrawals};
use crate::id::{EntryId, ExaminationId, OrganizationId};
use crate::kernel::{REQUESTS_AT_ONCE, open_attempts};
use crate::records::Actor;
use crate::staff::assignments::{self, InRoom, Room};
use crate::state::ApiState;

/// The most seconds one request grants: a day, the kernel's limit.
const MAX_SECONDS_GRANTED: i32 = 86_400;

/// A request to grant time.
#[derive(Debug, ToSchema)]
pub(crate) struct GrantTime {
    /// The seconds added to the unit's maximum time, on top of any granted
    /// before.
    #[schema(value_type = i32, minimum = 1, maximum = 86400)]
    seconds: i32,
    /// The QTI identifier of the timed unit, the test, a test part, a
    /// section, or an item reference; the test when omitted.
    #[schema(required = false, nullable = false)]
    unit: Option<String>,
}

impl GrantTime {
    /// The request `members` hold.
    fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let grant = Self::read_from(&mut members);
        members.finish(grant)
    }

    /// The grant of `members`, with each fault recorded in them.
    fn read_from(members: &mut Members<ApiError>) -> Option<Self> {
        let seconds = members.required("seconds", |value| {
            member::integer_within(value, 1..=MAX_SECONDS_GRANTED)
        });
        let unit = members.optional("unit", member::string);
        seconds.map(|seconds| Self { seconds, unit })
    }
}

/// A request to grant time to every open attempt of an examination.
#[derive(Debug, ToSchema)]
struct GrantTimeToEvery {
    /// The seconds added to the unit's maximum time of each attempt, on top
    /// of any granted before.
    #[schema(value_type = i32, minimum = 1, maximum = 86400)]
    seconds: i32,
    /// The QTI identifier of the timed unit, the test, a test part, a
    /// section, or an item reference; the test when omitted.
    #[schema(required = false, nullable = false)]
    unit: Option<String>,
    /// The room whose attempts alone to grant the time to, of 1 to 100
    /// characters; those of every room when omitted.
    #[schema(value_type = Option<String>, required = false, nullable = false, min_length = 1, max_length = 100)]
    room: Option<Room>,
}

impl GrantTimeToEvery {
    /// The request `members` hold.
    fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let grant = GrantTime::read_from(&mut members);
        let room = members.optional("room", member::parsed);
        let GrantTime { seconds, unit } = members.finish(grant)?;
        Ok(Self {
            seconds,
            unit,
            room,
        })
    }
}

/// A request to terminate an attempt.
#[derive(Debug, ToSchema)]
struct Termination {
    /// Why, in 1 to 500 characters, none a control character but tabs and line
    /// breaks: what the candidate did.
    #[schema(min_length = 1, max_length = 500)]
    reason: String,
}

impl Termination {
    /// The request `members` hold.
    fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let reason = members.required("reason", withdrawals::reason);
        members.finish(reason.map(|reason| Self { reason }))
    }
}

/// What a request asks for: an act, time for a unit that may be left to the
/// test, or a termination with its reason.
#[derive(Debug)]
enum Requested {
    Act(Act),
    GrantTime(GrantTime),
    Terminate(Termination),
}

impl Requested {
    /// The digest that tells the request from another under its idempotency
    /// key, on `target`, an entry, or an examination and the room named.
    fn fingerprint(&self, target: &[&[u8]]) -> Vec<u8> {
        match self {
            Self::Act(act) => {
                fingerprint("intervene", &[target, &[act.kind().as_bytes()]].concat())
            }
            Self::GrantTime(grant) => fingerprint(
                "grant time",
                &[
                    target,
                    &[
                        &grant.seconds.to_be_bytes(),
                        grant.unit.as_deref().unwrap_or_default().as_bytes(),
                    ],
                ]
                .concat(),
            ),
            Self::Terminate(Termination { reason }) => {
                fingerprint("terminate", &[target, &[reason.as_bytes()]].concat())
            }
        }
    }

    /// The act on an attempt of `examination`, of `organization`, whose test,
    /// read with `client`, is the unit time is granted to when the request
    /// names none.
    async fn act(
        &self,
        state: &ApiState,
        client: &Client,
        organization: OrganizationId,
        examination: &Examination,
    ) -> Result<Act, ApiError> {
        let GrantTime { seconds, unit } = match self {
            Self::Act(act) => return Ok(act.clone()),
            Self::Terminate(_) => return Ok(Act::Terminate),
            Self::GrantTime(grant) => grant,
        };
        let unit = match unit {
            Some(unit) => unit.clone(),
            None => described(state, client, organization, examination)
                .await
                .map_err(|error| kernel::failure(&error))?
                .qti_identifier
                .as_str()
                .to_owned(),
        };
        Ok(Act::GrantTime {
            unit,
            seconds: *seconds,
        })
    }
}

/// What an intervention in every attempt of an examination did: a repeat
/// with the idempotency key of a request that completed changes none, and
/// answers with none changed and none refused.
#[derive(Debug, Default, Serialize, ToSchema)]
pub(crate) struct Intervened {
    /// The attempts the request changed. One that stood so already, or has
    /// ended meanwhile, is neither among them nor in `not_changed`.
    changed: usize,
    /// Of these, those whose candidate is on a break: after a resumption, on
    /// the one that the suspension had taken over, which it gave back.
    on_break: usize,
    /// The attempts that a resumption left suspended, since each was suspended
    /// by itself, or with its room alone where the request resumes every room.
    still_suspended: usize,
    /// Each entry whose attempt the request could not change, with its
    /// reason: `kernel_unavailable` for each not yet asked for once the
    /// kernel does not answer. A suspension or a resumption with another
    /// idempotency key, or none, then acts on the attempts left. Time is
    /// granted to each of these entries whose attempt an observation shows
    /// without it, since a grant to the examination adds it again to the
    /// others.
    not_changed: Vec<EntryRefusal>,
    /// Of the resumption of a whole examination, its `closes_at` from then on,
    /// until when its candidates start attempts; left out once that has passed.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    closes_at: Option<OffsetDateTime>,
}

/// The refusal of an intervention in an entry without an open attempt.
fn no_open_attempt(entry: EntryId) -> ApiError {
    ApiError::new(
        Code::NoOpenAttempt,
        format!("the entry {entry} has no open attempt"),
    )
}

/// The refusal of time for a unit without a time limit.
fn no_time_limit() -> ApiError {
    ApiError::new(
        Code::NoTimeLimit,
        "the request names no timed unit of the test with a time limit",
    )
}

/// The answer to the kernel's refusal `error` of `act` on the open attempt
/// of `entry`, or to its failure.
fn refusal(act: &Act, entry: EntryId, error: &RequestError) -> ApiError {
    let RequestError::Problem(problem) = &error else {
        return kernel::failure(error);
    };
    match problem.code {
        // Completed, or erased, since the entry was read.
        ProblemCode::AttemptNotInProgress | ProblemCode::NotFound => no_open_attempt(entry),
        ProblemCode::AttemptSuspended => ApiError::new(
            Code::AttemptSuspended,
            format!("the attempt of the entry {entry} is suspended already"),
        ),
        ProblemCode::AttemptNotSuspended => ApiError::new(
            Code::AttemptNotSuspended,
            format!("the attempt of the entry {entry} is not suspended"),
        ),
        ProblemCode::TimedUnitEnded => ApiError::new(
            Code::TimedUnitEnded,
            format!("the time of the unit is over for the attempt of the entry {entry}"),
        ),
        ProblemCode::InvalidRequest
            if matches!(act, Act::GrantTime { .. })
                && problem
                    .errors
                    .iter()
                    .any(|entry| entry.field.as_deref() == Some("/unit")) =>
        {
            no_time_limit()
        }
        _ => kernel::failure(error),
    }
}

/// Who intervenes in the attempts of an examination, and what with.
struct Intervening<'a> {
    state: &'a ApiState,
    client: Client,
    organization: OrganizationId,
    actor: Actor,
    /// The examination, whose delivery the attempts are of.
    examination: Examination,
    /// The request, whose idempotency key those to the kernel follow.
    once: Once,
}

impl Intervening<'_> {
    /// Has the kernel carry out `act` on the open attempt of `entry`, and
    /// records it, with `reason` where it has one, once for the request
    /// `recorded_once`. Who asks is stored before the kernel is asked, so that
    /// an act whose answer is lost is recorded by the queue's worker. Returns
    /// the attempt as the kernel changed it, or `None` where it was suspended
    /// already, with more than it is from now on.
    async fn act(
        &self,
        entry: &Entry,
        (act, reason): (&Act, Option<&str>),
        recorded_once: &Once,
    ) -> Result<Option<Attempt>, ApiError> {
        let Some(attempt) = entry.attempt.as_ref().filter(|_| entry.open_attempt) else {
            return Err(no_open_attempt(entry.id));
        };
        let pool = self.state.pool();
        let kernel_key = self
            .once
            .kernel_key(self.organization, &act.purpose(attempt));
        let mut transaction = organization_transaction(pool, self.organization).await?;
        // Erased since it was read, or not until the intervention is stored.
        if (entries::lock_existing(&mut transaction, &[entry.id]).await?).is_empty() {
            return Err(no_entry(self.examination.id, entry.id));
        }
        let (intervention, first) = super::insert(
            &mut transaction,
            self.organization,
            (entry.id, attempt),
            (act, reason),
            self.actor,
            &kernel_key,
        )
        .await?;
        transaction.commit().await?;
        let changed = match intervention.ask(&self.client).await {
            Ok(changed) => Some(changed),
            Err(error) => {
                let mut narrows = false;
                // An earlier request for it may have been carried out.
                if first && error.is_not_carried_out() {
                    let mut transaction = organization_transaction(pool, self.organization).await?;
                    if error.is_refused_with(&ProblemCode::AttemptSuspended) {
                        let held = super::list_suspending(&mut transaction, &[entry.id]).await?;
                        narrows =
                            (held.get(attempt)).is_some_and(|by| act.extent() < by.act.extent());
                    }
                    if !narrows {
                        super::delete(&mut transaction, &intervention).await?;
                    }
                    transaction.commit().await?;
                }
                if !narrows {
                    return Err(refusal(act, entry.id, &error));
                }
                None
            }
        };
        if let Some(delivery) = &self.examination.delivery {
            self.state.readings.forget(delivery);
        }
        act_once(
            &self.state.database,
            self.organization,
            self.actor,
            Access::Scope(Scope::InvigilationWrite),
            recorded_once,
            entry.id.to_string(),
            async |transaction| {
                // Recorded already when an earlier request with the key lost
                // the kernel's answer, and the queue's worker settled it.
                if !super::update_recorded_at(transaction, intervention.id).await? {
                    return Ok(Changed::unchanged(()));
                }
                let (record, mut events) = intervention.records(self.examination.id);
                if changed.is_none() {
                    events.clear();
                }
                Ok(Changed::new((), record, events))
            },
            async |_| Ok(()),
        )
        .await?;
        Ok(changed)
    }
}

/// Intervenes in the open attempt of the entry of `target`, its examination
/// and its identifier, as `requested`.
async fn intervene(
    state: &ApiState,
    authenticated: &Authenticated,
    key: IdempotencyKey,
    (examination, entry): (ExaminationId, EntryId),
    requested: Requested,
) -> Result<Json<EntryView>, ApiError> {
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let pool = state.pool();
    authorize(pool, organization, actor, Scope::InvigilationWrite).await?;
    let once = key.of(requested.fingerprint(&[entry.uuid().as_bytes()]));
    let repeat = once.earlier(pool, organization).await?.is_some();
    let mut transaction = organization_transaction(pool, organization).await?;
    let held_in = if repeat {
        found(&mut transaction, examination).await?
    } else {
        published(&mut transaction, examination).await?
    };
    let entry = entries::load(&mut transaction, entry)
        .await?
        .filter(|entry| entry.examination == examination)
        .ok_or_else(|| no_entry(examination, entry))?;
    assignments::require_entry(&mut transaction, actor, &entry).await?;
    let client = if repeat {
        None
    } else {
        Some(kernel::client_in(state, &mut transaction, organization).await?)
    };
    transaction.commit().await?;
    if let Some(client) = client {
        let act = requested
            .act(state, &client, organization, &held_in)
            .await?;
        let intervening = Intervening {
            state,
            client,
            organization,
            actor,
            examination: held_in,
            once,
        };
        let reason = match &requested {
            Requested::Terminate(Termination { reason }) => Some(reason.as_str()),
            Requested::Act(_) | Requested::GrantTime(_) => None,
        };
        intervening
            .act(&entry, (&act, reason), &intervening.once)
            .await?;
    }
    Ok(Json(EntryView::new(entry, None)))
}

/// Intervenes in every open attempt of `examination`, of `room` alone when
/// it is named, that is not as `requested` already.
async fn intervene_in_each(
    state: &ApiState,
    authenticated: &Authenticated,
    key: IdempotencyKey,
    (examination, room): (ExaminationId, Option<Room>),
    requested: Requested,
) -> Result<Json<Intervened>, ApiError> {
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let pool = state.pool();
    authorize(pool, organization, actor, Scope::InvigilationWrite).await?;
    let once = key.of(requested.fingerprint(&[
        examination.uuid().as_bytes(),
        room.as_ref().map_or("", Room::as_str).as_bytes(),
    ]));
    if once.earlier(pool, organization).await?.is_some() {
        return Ok(Json(Intervened::default()));
    }
    let mut transaction = organization_transaction(pool, organization).await?;
    let held_in = published(&mut transaction, examination).await?;
    // A staff member bound to rooms acts on the attempts open in them alone.
    let rooms = assignments::coverage(&mut transaction, actor, examination)
        .await?
        .limited_to(room.map(|room| room.as_str().to_owned()));
    let extent = match rooms {
        Some(_) => Extent::Room,
        None => Extent::Examination,
    };
    // Recorded before the attempts are listed, so that an attempt started
    // after the list is suspended by its start (`admission::candidate`);
    // the suspension of some rooms holds no start.
    let by = (organization, actor);
    let closes_at = match (&requested, &rooms) {
        (Requested::Act(Act::Suspend(_)), None) => {
            examinations::suspend(&mut transaction, by, examination).await?;
            None
        }
        (Requested::Act(Act::ResumeKeepingBreak), None) => {
            examinations::resume(&mut transaction, by, examination).await?
        }
        _ => None,
    };
    let mut entered = entries::list(
        &mut transaction,
        &EntryQuery {
            rooms: rooms.as_deref(),
            ..EntryQuery::of(examination)
        },
    )
    .await?;
    let client = kernel::client_in(state, &mut transaction, organization).await?;
    transaction.commit().await?;
    entered.retain(|entry| entry.open_attempt);
    let act = match requested
        .act(state, &client, organization, &held_in)
        .await?
    {
        Act::Suspend(_) => Act::Suspend(extent),
        act => act,
    };
    let mut still_suspended = 0;
    if let (Act::ResumeKeepingBreak, Some(delivery)) = (&act, &held_in.delivery) {
        // The kernel would refuse each of the others.
        let suspended = open_attempts::list_to_resume(&client, delivery)
            .await
            .map_err(|error| kernel::failure(&error))?;
        entered.retain(|entry| {
            let attempt = entry.attempt.as_ref();
            attempt.is_some_and(|attempt| suspended.contains(attempt))
        });
        let was_whole = extent == Extent::Examination && held_in.suspended_at.is_some();
        let mut transaction = organization_transaction(pool, organization).await?;
        still_suspended =
            leave_narrower(&mut transaction, (extent, was_whole), &mut entered).await?;
        transaction.commit().await?;
    }
    let intervening = Intervening {
        state,
        client,
        organization,
        actor,
        examination: held_in,
        once,
    };
    let report = Intervened {
        still_suspended,
        closes_at,
        ..act_on_each(&intervening, &act, entered).await?
    };
    // The key is kept once each act is recorded in its own transaction, so
    // that a repeat acts on no attempt twice.
    act_once(
        &state.database,
        organization,
        actor,
        Access::Scope(Scope::InvigilationWrite),
        &intervening.once,
        examination.to_string(),
        async |_| Ok(Changed::unchanged(Json(report))),
        async |_| Ok(Json(Intervened::default())),
    )
    .await
}

/// Leaves out of `entered`, whose attempts are suspended, each that a
/// suspension of fewer than `extent` holds, and returns how many these are:
/// none where no suspension so wide is in effect, which `was_whole` says of
/// the whole examination (`specs/platform/invigilation` "Suspension that a
/// wider one took over").
async fn leave_narrower(
    transaction: &mut PgConnection,
    (extent, was_whole): (Extent, bool),
    entered: &mut Vec<Entry>,
) -> Result<usize, sqlx::Error> {
    let of: Vec<EntryId> = entered.iter().map(|entry| entry.id).collect();
    let suspending = super::list_suspending(transaction, &of).await?;
    let extent_of = |entry: &Entry| {
        let by = suspending.get(entry.attempt.as_ref()?)?;
        by.act.extent()
    };
    if was_whole || (entered.iter()).any(|entry| extent_of(entry) >= Some(extent)) {
        // Another client of the kernel suspended one that has none.
        entered.retain(|entry| extent_of(entry).is_none_or(|of| of >= extent));
    }
    Ok(of.len() - entered.len())
}

/// Carries out `act` on the open attempt of each of `entered`. One that is
/// as the act leaves it already, or was completed or erased meanwhile, is
/// neither changed nor refused.
async fn act_on_each(
    intervening: &Intervening<'_>,
    act: &Act,
    entered: Vec<Entry>,
) -> Result<Intervened, ApiError> {
    let each = Once::without_key();
    // Why no other attempt is asked for: the kernel answers none of them, or
    // the test they share has no such unit.
    let stopped: OnceLock<(Code, String)> = OnceLock::new();
    let outcomes: Vec<(EntryId, Result<Option<Attempt>, ApiError>)> = stream::iter(entered)
        .map(async |entry| {
            if let Some((code, detail)) = stopped.get() {
                return (entry.id, Err(ApiError::new(*code, detail.clone())));
            }
            (entry.id, intervening.act(&entry, (act, None), &each).await)
        })
        .buffered(REQUESTS_AT_ONCE)
        .inspect(|(_, outcome)| {
            if let Err(error) = outcome
                && matches!(error.code(), Code::KernelUnavailable | Code::NoTimeLimit)
            {
                stopped.get_or_init(|| (error.code(), error.detail().to_owned()));
            }
        })
        .collect()
        .await;
    if let Some((Code::NoTimeLimit, _)) = stopped.get() {
        return Err(no_time_limit());
    }
    let mut report = Intervened::default();
    for (entry, outcome) in outcomes {
        match outcome {
            Ok(attempt) => {
                report.changed += 1;
                if attempt.is_some_and(|attempt| attempt.current_break.is_some()) {
                    report.on_break += 1;
                }
            }
            Err(error)
                if matches!(
                    error.code(),
                    Code::NoOpenAttempt
                        | Code::NotFound
                        | Code::AttemptSuspended
                        | Code::AttemptNotSuspended
                ) => {}
            Err(error) => report.not_changed.push(EntryRefusal::new(entry, error)),
        }
    }
    Ok(report)
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/entries/{entry}/suspension",
    operation_id = "suspend_attempt",
    tag = "invigilation",
    summary = "Suspend an attempt",
    description = "Suspends the entry's open attempt in the kernel: its time stops, and its candidate's \
                   requests are refused until it is resumed. It takes over a break of the candidate, who then cannot \
                   return by themselves, and the time from then on counts as no break. An attempt that is \
                   suspended with its room, or with the whole examination, is suspended by itself from then on, \
                   and stays so as these are resumed.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        ("entry" = EntryId, Path, description = "The entry"),
        IdempotencyKey,
    ),
    responses(
        (status = 200, description = "The entry, whose attempt is suspended", body = EntryView),
        (status = 403, description = ENTRY_NOT_ASSIGNED),
        (status = 409, description = "The entry has no open attempt: `no_open_attempt`; or it is suspended by itself already, but for a break: `attempt_suspended`; or the examination is a draft: `examination_not_published`; or closed: `examination_closed`"),
        KernelProblems,
    ),
    security(("staff_session" = ["invigilation:write"]), ("platform_credential" = ["invigilation:write"])),
)]
pub(crate) async fn suspend(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    PathIds(examination, entry): PathIds<ExaminationId, EntryId>,
) -> Result<Json<EntryView>, ApiError> {
    let target = (examination, entry);
    intervene(
        &state,
        &authenticated,
        key,
        target,
        Requested::Act(Act::Suspend(Extent::Entry)),
    )
    .await
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/entries/{entry}/resumption",
    operation_id = "resume_attempt",
    tag = "invigilation",
    summary = "Resume an attempt",
    description = "Resumes the entry's suspended attempt, whose time runs again from where it stopped, also \
                   one whose candidate is on a break, or was as it was suspended: the break ends.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        ("entry" = EntryId, Path, description = "The entry"),
        IdempotencyKey,
    ),
    responses(
        (status = 200, description = "The entry, whose attempt is in progress", body = EntryView),
        (status = 403, description = ENTRY_NOT_ASSIGNED),
        (status = 409, description = "The entry has no open attempt: `no_open_attempt`; or it is not suspended: `attempt_not_suspended`; or the examination is a draft: `examination_not_published`; or closed: `examination_closed`"),
        KernelProblems,
    ),
    security(("staff_session" = ["invigilation:write"]), ("platform_credential" = ["invigilation:write"])),
)]
pub(crate) async fn resume(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    PathIds(examination, entry): PathIds<ExaminationId, EntryId>,
) -> Result<Json<EntryView>, ApiError> {
    let target = (examination, entry);
    intervene(
        &state,
        &authenticated,
        key,
        target,
        Requested::Act(Act::Resume),
    )
    .await
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/entries/{entry}/time",
    operation_id = "grant_time",
    tag = "invigilation",
    summary = "Grant time to an attempt",
    description = "Adds time to the maximum time of one timed unit of the entry's open attempt, the test \
                   when the request names none, on top of any granted before.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        ("entry" = EntryId, Path, description = "The entry"),
        IdempotencyKey,
    ),
    request_body(content = GrantTime, content_type = "application/json"),
    responses(
        (status = 200, description = "The entry, whose attempt has the time granted", body = EntryView),
        (status = 403, description = ENTRY_NOT_ASSIGNED),
        (status = 409, description = "The entry has no open attempt: `no_open_attempt`; or the request names no timed unit of the test with a time limit: `no_time_limit`; or one whose time is over for the attempt: `timed_unit_ended`; or the examination is a draft: `examination_not_published`; or closed: `examination_closed`"),
        KernelProblems,
    ),
    security(("staff_session" = ["invigilation:write"]), ("platform_credential" = ["invigilation:write"])),
)]
pub(crate) async fn grant_time(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    named: Result<PathIds<ExaminationId, EntryId>, ApiError>,
    members: Members<ApiError>,
) -> Result<Json<EntryView>, ApiError> {
    let PathIds(examination, entry) = named?;
    let target = (examination, entry);
    let grant = GrantTime::read(members)?;
    intervene(
        &state,
        &authenticated,
        key,
        target,
        Requested::GrantTime(grant),
    )
    .await
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/entries/{entry}/termination",
    operation_id = "terminate_attempt",
    tag = "invigilation",
    summary = "Terminate an attempt",
    description = "Completes the entry's open attempt with the responses saved so far. The entry is \
                   `completed` once the assessment platform has followed the kernel's event of it. This is the \
                   measure for misconduct: the attempt has no score report, and the entry no rank and no further \
                   attempt, until whoever may release results lifts it. The report of the examination and the \
                   record of the entry hold the reason. An entry whose candidate cannot go on for another cause, as \
                   one taken ill, is moved to another examination instead.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        ("entry" = EntryId, Path, description = "The entry"),
        IdempotencyKey,
    ),
    request_body(content = Termination, content_type = "application/json"),
    responses(
        (status = 200, description = "The entry, whose attempt stays `attempt_open` until the assessment platform follows the kernel's event of its completion", body = EntryView),
        (status = 403, description = ENTRY_NOT_ASSIGNED),
        (status = 409, description = "The entry has no open attempt: `no_open_attempt`; or the examination is a draft: `examination_not_published`; or closed: `examination_closed`"),
        KernelProblems,
    ),
    security(("staff_session" = ["invigilation:write"]), ("platform_credential" = ["invigilation:write"])),
)]
pub(crate) async fn terminate(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    named: Result<PathIds<ExaminationId, EntryId>, ApiError>,
    members: Members<ApiError>,
) -> Result<Json<EntryView>, ApiError> {
    let PathIds(examination, entry) = named?;
    let target = (examination, entry);
    let termination = Termination::read(members)?;
    intervene(
        &state,
        &authenticated,
        key,
        target,
        Requested::Terminate(termination),
    )
    .await
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/suspension",
    operation_id = "suspend_examination",
    tag = "invigilation",
    summary = "Suspend an examination",
    description = "Suspends every attempt in progress of the examination, as the suspension of each alone \
                   does, and answers with the number suspended and each entry whose attempt could not be. \
                   A request that names a room acts on the attempts of that room alone. In an examination with rooms, \
                   an invigilator or a coordinator who is not an administrator acts on the attempts their assignments \
                   cover alone. A suspension of every room holds each start until the resumption of every room, and \
                   the end of admission with it, for 24 hours at most. A \
                   repeat with the idempotency key of a request that completed changes none, and answers so. A \
                   request may send no body.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        IdempotencyKey,
    ),
    request_body(content = Option<InRoom>, content_type = "application/json"),
    responses(
        (status = 200, description = "What the suspension did", body = Intervened),
        (status = 409, description = "The examination is a draft: `examination_not_published`; or closed: `examination_closed`"),
    ),
    security(("staff_session" = ["invigilation:write"]), ("platform_credential" = ["invigilation:write"])),
)]
pub(crate) async fn suspend_each(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    PathId(examination): PathId<ExaminationId>,
    members: Result<Option<Members<ApiError>>, ApiError>,
) -> Result<Json<Intervened>, ApiError> {
    let InRoom { room } = InRoom::read(members?)?;
    intervene_in_each(
        &state,
        &authenticated,
        key,
        (examination, room),
        Requested::Act(Act::Suspend(Extent::Examination)),
    )
    .await
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/resumption",
    operation_id = "resume_examination",
    tag = "invigilation",
    summary = "Resume an examination",
    description = "Resumes every attempt that was suspended with the examination, and leaves one that was \
                   suspended by itself or with its room, before or since; where none was suspended with the \
                   examination, it resumes each of these. It leaves one whose candidate is on a break, and gives \
                   back a break that the suspension took over: the candidate is on it again, with the time of \
                   breaks that was left then. It answers with the number resumed, how many of these are on a break \
                   again, how many it left suspended, and each entry whose attempt could not be. \
                   A request that names a room acts on the attempts of that room alone, those suspended with it or \
                   with the examination. In an examination with rooms, \
                   an invigilator or a coordinator who is not an administrator acts on the attempts their assignments \
                   cover alone. The resumption of every room moves the `closes_at` of the examination and of each \
                   room later by as long as they were suspended, where it is near and by its `ends_at` at the \
                   latest. A repeat with the idempotency key of a request that completed changes none, and \
                   answers so. A request may send no body.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        IdempotencyKey,
    ),
    request_body(content = Option<InRoom>, content_type = "application/json"),
    responses(
        (status = 200, description = "What the resumption did", body = Intervened),
        (status = 409, description = "The examination is a draft: `examination_not_published`; or closed: `examination_closed`"),
        KernelProblems,
    ),
    security(("staff_session" = ["invigilation:write"]), ("platform_credential" = ["invigilation:write"])),
)]
pub(crate) async fn resume_each(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    PathId(examination): PathId<ExaminationId>,
    members: Result<Option<Members<ApiError>>, ApiError>,
) -> Result<Json<Intervened>, ApiError> {
    let InRoom { room } = InRoom::read(members?)?;
    intervene_in_each(
        &state,
        &authenticated,
        key,
        (examination, room),
        Requested::Act(Act::ResumeKeepingBreak),
    )
    .await
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/time",
    operation_id = "grant_time_to_examination",
    tag = "invigilation",
    summary = "Grant time to an examination",
    description = "Adds time to one timed unit, the test when the request names none, of every open \
                   attempt of the examination, and answers with the number granted it and each entry whose attempt could not be. \
                   A request that names a room acts on the attempts of that room alone. In an examination with rooms, \
                   an invigilator or a coordinator who is not an administrator acts on the attempts their assignments \
                   cover alone. A repeat with the idempotency key of a request that completed changes none, and \
                   answers so.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        IdempotencyKey,
    ),
    request_body(content = GrantTimeToEvery, content_type = "application/json"),
    responses(
        (status = 200, description = "What the grant did", body = Intervened),
        (status = 409, description = "The request names no timed unit of the test with a time limit: `no_time_limit`; or the examination is a draft: `examination_not_published`; or closed: `examination_closed`"),
        KernelProblems,
    ),
    security(("staff_session" = ["invigilation:write"]), ("platform_credential" = ["invigilation:write"])),
)]
pub(crate) async fn grant_time_to_each(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    named: Result<PathId<ExaminationId>, ApiError>,
    members: Members<ApiError>,
) -> Result<Json<Intervened>, ApiError> {
    let PathId(examination) = named?;
    let GrantTimeToEvery {
        seconds,
        unit,
        room,
    } = GrantTimeToEvery::read(members)?;
    intervene_in_each(
        &state,
        &authenticated,
        key,
        (examination, room),
        Requested::GrantTime(GrantTime { seconds, unit }),
    )
    .await
}
