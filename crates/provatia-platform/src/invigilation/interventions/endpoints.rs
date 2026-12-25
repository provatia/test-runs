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
use utoipa::ToSchema;

use super::Act;
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, act_once, authorize};
use crate::api::idempotency::{IdempotencyKey, Once};
use crate::api::kernel;
use crate::api::path_id::{PathId, PathIds};
use crate::api::problem::{
    ApiError, Code, EntryRefusal, InvigilationWriteAssignedChangeProblems,
    InvigilationWriteChangeProblems, JsonProblems, KernelProblems, Problem, ServiceProblems,
};
use crate::database::organization_transaction;
use crate::examinations::endpoints::{found, published};
use crate::examinations::entries::endpoints::{EntryView, no_entry};
use crate::examinations::entries::{self, Entry, EntryQuery};
use crate::examinations::offered_test::described;
use crate::examinations::{self, Examination};
use crate::id::{EntryId, ExaminationId, OrganizationId};
use crate::kernel::{REQUESTS_AT_ONCE, open_attempts};
use crate::records::Actor;
use crate::staff::assignments::{self, Room};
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

/// A request to intervene in every attempt of an examination; a request
/// without a body acts on every room.
#[derive(Debug, Default, ToSchema)]
pub(crate) struct InterveneInEvery {
    /// The room whose attempts alone to act on, of 1 to 100 characters;
    /// those of every room when omitted.
    #[schema(value_type = Option<String>, required = false, nullable = false, min_length = 1, max_length = 100)]
    room: Option<Room>,
}

impl InterveneInEvery {
    /// The request `members` hold, if the request has a body.
    fn read(members: Option<Members<ApiError>>) -> Result<Self, ApiError> {
        let Some(mut members) = members else {
            return Ok(Self::default());
        };
        let room = members.optional("room", member::parsed);
        members.finish(Some(Self { room }))
    }
}

/// A request to grant time to every open attempt of an examination.
#[derive(Debug, ToSchema)]
pub(crate) struct GrantTimeToEvery {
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

/// What a request asks for: an act, or time for a unit that may be left to
/// the test.
#[derive(Debug)]
enum Requested {
    Act(Act),
    GrantTime(GrantTime),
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
        }
    }

    /// The act on an attempt of `examination`, of `organization`, whose test,
    /// read with `client`, is the unit time is granted to when the request
    /// names none.
    async fn act(
        self,
        state: &ApiState,
        client: &Client,
        organization: OrganizationId,
        examination: &Examination,
    ) -> Result<Act, ApiError> {
        let GrantTime { seconds, unit } = match self {
            Self::Act(act) => return Ok(act),
            Self::GrantTime(grant) => grant,
        };
        let unit = match unit {
            Some(unit) => unit,
            None => described(state, client, organization, examination)
                .await
                .map_err(|error| kernel::failure(&error))?
                .qti_identifier
                .as_str()
                .to_owned(),
        };
        Ok(Act::GrantTime { unit, seconds })
    }
}

/// What an intervention in every attempt of an examination did: a repeat
/// with the idempotency key of a request that completed changes none, and
/// answers with none changed and none refused.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct Intervened {
    /// The attempts the request changed.
    changed: usize,
    /// Each entry whose attempt the request could not change, with its
    /// reason.
    not_changed: Vec<EntryRefusal>,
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
    /// records it, once for the request `recorded_once`. Who asks is stored
    /// before the kernel is asked, so that an act whose answer is lost is
    /// recorded by the queue's worker.
    async fn act(
        &self,
        entry: &Entry,
        act: &Act,
        recorded_once: &Once,
    ) -> Result<Attempt, ApiError> {
        let Some(attempt) = entry.attempt.as_ref().filter(|_| entry.open_attempt) else {
            return Err(no_open_attempt(entry.id));
        };
        let pool = self.state.pool();
        let kernel_key = self
            .once
            .kernel_key(self.organization, &act.purpose(attempt));
        let mut transaction = organization_transaction(pool, self.organization).await?;
        let intervention = super::insert(
            &mut transaction,
            self.organization,
            (entry.id, attempt),
            act,
            self.actor,
            &kernel_key,
        )
        .await?;
        transaction.commit().await?;
        let changed = match act.ask(&self.client, attempt, &kernel_key).await {
            Ok(changed) => changed,
            Err(error) => {
                if error.is_refusal() {
                    let mut transaction = organization_transaction(pool, self.organization).await?;
                    super::delete(&mut transaction, intervention).await?;
                    transaction.commit().await?;
                }
                return Err(refusal(act, entry.id, &error));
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
                if !super::update_recorded_at(transaction, intervention).await? {
                    return Ok(Changed::unchanged(()));
                }
                let (record, events) = act.records(self.examination.id, entry.id, attempt);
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
        intervening.act(&entry, &act, &intervening.once).await?;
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
    let repeated = Intervened {
        changed: 0,
        not_changed: Vec::new(),
    };
    let once = key.of(requested.fingerprint(&[
        examination.uuid().as_bytes(),
        room.as_ref().map_or("", Room::as_str).as_bytes(),
    ]));
    if once.earlier(pool, organization).await?.is_some() {
        return Ok(Json(repeated));
    }
    let mut transaction = organization_transaction(pool, organization).await?;
    let held_in = published(&mut transaction, examination).await?;
    // A staff member bound to rooms acts on the attempts open in them alone.
    let rooms = assignments::coverage(&mut transaction, actor, examination)
        .await?
        .limited_to(room.map(|room| room.as_str().to_owned()));
    // Recorded before the attempts are listed, so that an attempt started
    // after the list is suspended by its start (`admission::candidate`);
    // the suspension of some rooms holds no start.
    if let (Requested::Act(act @ (Act::Suspend | Act::Resume)), None) = (&requested, &rooms) {
        examinations::update_suspended(&mut transaction, examination, *act == Act::Suspend).await?;
    }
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
    let act = requested
        .act(state, &client, organization, &held_in)
        .await?;
    if let (Act::Resume, Some(delivery)) = (&act, &held_in.delivery) {
        // Those in progress are not asked for: a break that starts
        // meanwhile would end.
        let suspended = open_attempts::list_to_resume(&client, delivery)
            .await
            .map_err(|error| kernel::failure(&error))?;
        entered.retain(|entry| {
            let attempt = entry.attempt.as_ref();
            attempt.is_some_and(|attempt| suspended.contains(attempt))
        });
    }
    let intervening = Intervening {
        state,
        client,
        organization,
        actor,
        examination: held_in,
        once,
    };
    let report = act_on_each(&intervening, &act, entered).await?;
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
        async |_| Ok(Json(repeated)),
    )
    .await
}

/// Carries out `act` on the open attempt of each of `entered`. One that is
/// as the act leaves it already, or was completed meanwhile, is neither
/// changed nor refused.
async fn act_on_each(
    intervening: &Intervening<'_>,
    act: &Act,
    entered: Vec<Entry>,
) -> Result<Intervened, ApiError> {
    let each = Once::without_key();
    // Why no other attempt is asked for: the kernel answers none of them, or
    // the test they share has no such unit.
    let stopped: OnceLock<(Code, String)> = OnceLock::new();
    let outcomes: Vec<(EntryId, Result<Attempt, ApiError>)> = stream::iter(entered)
        .map(async |entry| {
            if let Some((code, detail)) = stopped.get() {
                return (entry.id, Err(ApiError::new(*code, detail.clone())));
            }
            (entry.id, intervening.act(&entry, act, &each).await)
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
    let mut report = Intervened {
        changed: 0,
        not_changed: Vec::new(),
    };
    for (entry, outcome) in outcomes {
        match outcome {
            Ok(_) => report.changed += 1,
            Err(error)
                if matches!(
                    error.code(),
                    Code::NoOpenAttempt | Code::AttemptSuspended | Code::AttemptNotSuspended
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
                   requests are refused until it is resumed.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        ("entry" = EntryId, Path, description = "The entry"),
        IdempotencyKey,
    ),
    responses(
        (status = 200, description = "The entry, whose attempt is suspended", body = EntryView),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        InvigilationWriteAssignedChangeProblems,
        (status = 404, description = "No entry of an examination of the organisation has the identifiers: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The entry has no open attempt: `no_open_attempt`; or it is suspended already: `attempt_suspended`; or the examination is a draft: `examination_not_published`; or closed: `examination_closed`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The `Idempotency-Key` header is invalid: `invalid_request`, or names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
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
        Requested::Act(Act::Suspend),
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
                   one whose candidate is on a break, which ends.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        ("entry" = EntryId, Path, description = "The entry"),
        IdempotencyKey,
    ),
    responses(
        (status = 200, description = "The entry, whose attempt is in progress", body = EntryView),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        InvigilationWriteAssignedChangeProblems,
        (status = 404, description = "No entry of an examination of the organisation has the identifiers: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The entry has no open attempt: `no_open_attempt`; or it is not suspended: `attempt_not_suspended`; or the examination is a draft: `examination_not_published`; or closed: `examination_closed`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The `Idempotency-Key` header is invalid: `invalid_request`, or names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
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
        (status = 400, description = "The path cannot be decoded, or the body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        InvigilationWriteAssignedChangeProblems,
        (status = 404, description = "No entry of an examination of the organisation has the identifiers: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The entry has no open attempt: `no_open_attempt`; or the request names no timed unit of the test with a time limit: `no_time_limit`; or one whose time is over for the attempt: `timed_unit_ended`; or the examination is a draft: `examination_not_published`; or closed: `examination_closed`", body = Problem, content_type = "application/problem+json"),
        JsonProblems,
        (status = 422, description = "The body is invalid, or the `Idempotency-Key` header is: `invalid_request`, or names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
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
                   `completed` once the assessment platform has followed the kernel's event of it.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        ("entry" = EntryId, Path, description = "The entry"),
        IdempotencyKey,
    ),
    responses(
        (status = 200, description = "The entry, whose attempt stays `attempt_open` until the assessment platform follows the kernel's event of its completion", body = EntryView),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        InvigilationWriteAssignedChangeProblems,
        (status = 404, description = "No entry of an examination of the organisation has the identifiers: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The entry has no open attempt: `no_open_attempt`; or the examination is a draft: `examination_not_published`; or closed: `examination_closed`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The `Idempotency-Key` header is invalid: `invalid_request`, or names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        KernelProblems,
    ),
    security(("staff_session" = ["invigilation:write"]), ("platform_credential" = ["invigilation:write"])),
)]
pub(crate) async fn terminate(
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
        Requested::Act(Act::Terminate),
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
                   cover alone. A suspension of every room holds each start until the resumption of every room. A \
                   repeat with the idempotency key of a request that completed changes none, and answers so. A \
                   request may send no body.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        IdempotencyKey,
    ),
    request_body(content = Option<InterveneInEvery>, content_type = "application/json"),
    responses(
        (status = 200, description = "What the suspension did", body = Intervened),
        (status = 400, description = "The path or the body cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        InvigilationWriteChangeProblems,
        (status = 404, description = "No examination of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The examination is a draft: `examination_not_published`; or closed: `examination_closed`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "A body is sent and is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The body is invalid: `invalid_request`; or the `Idempotency-Key` header is invalid: `invalid_request`, or names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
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
    let InterveneInEvery { room } = InterveneInEvery::read(members?)?;
    intervene_in_each(
        &state,
        &authenticated,
        key,
        (examination, room),
        Requested::Act(Act::Suspend),
    )
    .await
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/resumption",
    operation_id = "resume_examination",
    tag = "invigilation",
    summary = "Resume an examination",
    description = "Resumes every suspended attempt of the examination, one suspended before the \
                   examination was included, but leaves one whose candidate is on a break, and answers with the number resumed and each entry whose attempt could not be. \
                   A request that names a room acts on the attempts of that room alone. In an examination with rooms, \
                   an invigilator or a coordinator who is not an administrator acts on the attempts their assignments \
                   cover alone. A repeat with the idempotency key of a request that completed changes none, and \
                   answers so. A request may send no body.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        IdempotencyKey,
    ),
    request_body(content = Option<InterveneInEvery>, content_type = "application/json"),
    responses(
        (status = 200, description = "What the resumption did", body = Intervened),
        (status = 400, description = "The path or the body cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        InvigilationWriteChangeProblems,
        (status = 404, description = "No examination of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The examination is a draft: `examination_not_published`; or closed: `examination_closed`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "A body is sent and is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The body is invalid: `invalid_request`; or the `Idempotency-Key` header is invalid: `invalid_request`, or names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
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
    let InterveneInEvery { room } = InterveneInEvery::read(members?)?;
    intervene_in_each(
        &state,
        &authenticated,
        key,
        (examination, room),
        Requested::Act(Act::Resume),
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
        (status = 400, description = "The path cannot be decoded, or the body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        InvigilationWriteChangeProblems,
        (status = 404, description = "No examination of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The request names no timed unit of the test with a time limit: `no_time_limit`; or the examination is a draft: `examination_not_published`; or closed: `examination_closed`", body = Problem, content_type = "application/problem+json"),
        JsonProblems,
        (status = 422, description = "The body is invalid, or the `Idempotency-Key` header is: `invalid_request`, or names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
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
