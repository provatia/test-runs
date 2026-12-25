//! The candidate endpoints of an entry: an access code, accepted, makes the
//! entry wait and gives an entry token, with which the candidate's browser
//! follows the entry's state, waiting for its admission, and then starts the
//! attempt or takes the one open.

use std::fmt;
use std::time::{Duration, Instant};

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use provatia_api::{BearerError, InvalidField, Members, RequestError, member, parameter};
use provatia_kernel_client::{
    AttemptId, AttemptState, Client, EarlierTokens, ProblemCode,
    RequestError as KernelRequestError, StartAttempt,
};
use provatia_qti::pnp::PnpDocument;
use provatia_service::log;
use provatia_service::transactions::Transaction;
use serde::{Deserialize, Serialize};
use serde_json::json;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::bearer::{
    Bearer, Presented, outside_safe_exam_browser, refuse_outside_safe_exam_browser, unauthenticated,
};
use super::endpoints::admission_closed;
use super::entry_tokens::{self, EntryToken, Standing};
use super::{Candidacy, EntryError, Followed, FollowedEntry, Taking, start_codes};
use crate::api::change::{Access, Changed, change};
use crate::api::kernel;
use crate::api::problem::{
    ApiError, Code, EntryTokenProblems, JsonProblems, KernelProblems, Problem, ServiceProblems,
};
use crate::database::organization_transaction;
use crate::examinations::entries::{self, EntryState, StartedAttempt};
use crate::examinations::{self, ExaminationState};
use crate::id::{self, EntryId, OrganizationId};
use crate::invigilation::interventions::PersistentIntervention;
use crate::notifications::Subject;
use crate::records::event_type::EventType;
use crate::records::{Actor, Event};
use crate::safe_exam_browser::{self, Hashes};
use crate::state::ApiState;

/// A request to enter an examination with an access code.
#[derive(ToSchema)]
pub(crate) struct EnterWithCode {
    /// The access code the invigilator gave the candidate, read without
    /// regard to case, spaces, or hyphens, with `I` and `L` as `1` and `O`
    /// as `0`.
    access_code: String,
}

impl EnterWithCode {
    /// The request `members` hold.
    fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let access_code = members.required("access_code", member::short_string);
        members.finish(access_code.map(|access_code| Self { access_code }))
    }
}

impl fmt::Debug for EnterWithCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EnterWithCode").finish_non_exhaustive()
    }
}

/// A request to start the attempt.
#[derive(ToSchema)]
pub(crate) struct StartWithCode {
    /// The start code the invigilator announces, in an examination that
    /// asks for one, read as an access code is.
    #[schema(min_length = 1, max_length = 100)]
    start_code: Option<String>,
}

impl StartWithCode {
    /// The request `members` hold, or none.
    fn read(members: Option<Members<ApiError>>) -> Result<Self, ApiError> {
        let Some(mut members) = members else {
            return Ok(Self { start_code: None });
        };
        let start_code = members.optional("start_code", member::short_string);
        members.finish(Some(Self { start_code }))
    }
}

/// An entry whose access code was accepted, and the token with which the
/// candidate follows it.
#[derive(Serialize, ToSchema)]
pub(crate) struct Entered {
    /// The entry token, which the candidate's browser sends as a bearer
    /// token; it expires 12 hours after it is issued.
    entry_token: String,
    /// The entry: waiting in a published examination, and as it was in a
    /// closed one or, with no open attempt, after its `closes_at`.
    candidate_entry: Followed,
}

impl fmt::Debug for Entered {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Entered")
            .field("candidate_entry", &self.candidate_entry)
            .finish_non_exhaustive()
    }
}

#[utoipa::path(
    post,
    path = "/entry",
    operation_id = "enter_with_access_code",
    tag = "candidate",
    summary = "Enter with an access code",
    description = "In a published examination, makes the entry of the access code wait for admission, when its \
                   attempt is open or, from `opens_at` to `closes_at`, it has attempts left; the entry token it \
                   waited with before ends. In an examination that admits automatically, the entry is admitted at \
                   once instead, and the entry token it was admitted with before ends. In a closed examination, or \
                   with no open attempt after its `closes_at`, leaves the entry as it is. Returns an entry token \
                   with which the candidate's browser follows the entry, starts or takes its attempt once \
                   admitted, and reads its results once they are released.",
    request_body(content = EnterWithCode, content_type = "application/json"),
    responses(
        (status = 201, description = "The entry, waiting or as it was, and its entry token", body = Entered),
        (status = 400, description = "The body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "The examination is taken in Safe Exam Browser, whose configuration is at the `configuration` of the problem, and the code was entered in another browser: `safe_exam_browser_required`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The examination opens later, at the `opens_at` of the problem: `examination_not_open`; or the entry has made as many attempts as the examination allows: `attempt_limit_reached`; or the entry is withdrawn: `entry_withdrawn`; or it was moved to another examination, whose `examination_title` and `opens_at` the problem gives: `entry_moved`", body = Problem, content_type = "application/problem+json"),
        JsonProblems,
        (status = 422, description = "The access code is missing or not a string: `invalid_request`; or no entry of a published or closed examination has it: `unknown_access_code`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
)]
pub(crate) async fn enter(
    State(state): State<ApiState>,
    hashes: Hashes,
    members: Members<ApiError>,
) -> Result<(StatusCode, Json<Entered>), ApiError> {
    let request = EnterWithCode::read(members)?;
    let unknown = || ApiError::from(EntryError::Unknown);
    let (organization, entry) =
        super::entry_of_code(state.pool(), &state.secret_keys, &request.access_code)
            .await?
            .ok_or_else(unknown)?;
    change(
        &state.database,
        organization,
        Actor::Candidate,
        Access::Own,
        async |transaction| {
            let now = OffsetDateTime::now_utc();
            let accepted = super::enter(transaction, (organization, entry), now).await?;
            // An access code that makes its entry wait, or admits it, comes
            // from Safe Exam Browser where the examination asks for it, and
            // one that does not changes nothing and suspends nothing
            // (`specs/platform/safe-exam-browser` "Requests of an entry
            // checked" and "Attempt suspended outside Safe Exam Browser").
            let examination = accepted.examination;
            if accepted.moved_to.is_some()
                && examination.safe_exam_browser
                && !hashes.verified(&examination)
            {
                return Err(ApiError::safe_exam_browser_required(
                    "the examination is taken in Safe Exam Browser, and the access code was \
                     entered in another browser",
                    Some(safe_exam_browser::endpoints::address(
                        &state,
                        (organization, &examination),
                        now,
                    )),
                ));
            }
            let examination_id = examination.id;
            let entered = entries::load(transaction, entry)
                .await?
                .ok_or_else(unknown)?;
            let followed =
                super::followed_of(transaction, accepted.token, &entered, examination, now)
                    .await?
                    .ok_or_else(unknown)?;
            let events = accepted.moved_to.map(|to| {
                let mut moved = json!({ "examination": examination_id, "state": to });
                if let Some(attempt) = &accepted.open_attempt {
                    moved["attempt"] = json!(attempt);
                }
                Event {
                    kind: if to == EntryState::Admitted {
                        EventType::EntryAdmitted
                    } else {
                        EventType::EntryWaiting
                    },
                    resource: entry.to_string(),
                    state: moved,
                }
            });
            let entered = Entered {
                entry_token: accepted.entry_token,
                candidate_entry: followed,
            };
            Ok(Changed::unrecorded(
                (StatusCode::CREATED, Json(entered)),
                events.into_iter().collect(),
            )
            .notifying([Subject::Entry(entry)]))
        },
    )
    .await
}

impl From<EntryError> for ApiError {
    fn from(error: EntryError) -> Self {
        let detail = error.to_string();
        match error {
            EntryError::Unknown => Self::new(Code::UnknownAccessCode, detail),
            EntryError::Withdrawn => Self::new(Code::EntryWithdrawn, detail),
            EntryError::NotOpen(opens_at) => Self::examination_not_open(detail, opens_at),
            EntryError::AttemptLimitReached => Self::new(Code::AttemptLimitReached, detail),
            EntryError::Moved(title, opens_at) => Self::entry_moved(&title, opens_at),
            EntryError::Database(error) => error.into(),
        }
    }
}

/// The state a request last saw, and how long to wait for a change from it.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct FollowQuery {
    /// The `state` of the entry the request last saw.
    #[param(value_type = Option<EntryState>, nullable = false)]
    seen: Option<String>,
    /// How many seconds to wait for the state to change from `seen`, or the
    /// examination to close with no attempt of the entry open, up to 55; the
    /// request returns at once when omitted or 0.
    #[param(value_type = Option<u32>, nullable = false, minimum = 0, maximum = 55)]
    wait: Option<String>,
}

impl FollowQuery {
    /// The state seen and the wait, or a problem naming each invalid
    /// parameter.
    fn validate(self) -> Result<(Option<EntryState>, Duration), ApiError> {
        let seen = self
            .seen
            .map(|seen| {
                seen.parse::<EntryState>()
                    .map_err(|error| InvalidField::new("seen", error.to_string()))
            })
            .transpose();
        let wait = parameter::wait(self.wait.as_deref());
        match (seen, wait) {
            (Ok(seen), Ok(wait)) => Ok((seen, wait)),
            (seen, wait) => Err(RequestError::Invalid(
                [seen.err(), wait.err()].into_iter().flatten().collect(),
            )
            .into()),
        }
    }
}

#[utoipa::path(
    get,
    path = "/entry",
    operation_id = "follow_entry",
    tag = "candidate",
    summary = "Follow the entry",
    description = "The state of the entry of the entry token, with the candidate's name and reference, the \
                   organisation's name, and the examination's title. An entry token that has ended, as by a refusal \
                   of its entry, the completion of its attempt, or a later access code, reads how until it \
                   expires, whether a request waited at that moment or comes later, and nothing that names the \
                   candidate. With `seen` and `wait`, the request returns at once if the state differs from the \
                   one seen, the examination is closed and no attempt of the entry is open, or the entry token \
                   has ended, and otherwise stays open until one of these holds or the wait elapses. An open \
                   request holds no database connection.",
    params(FollowQuery),
    responses(
        (status = 200, description = "The entry, or how the entry token ended", body = FollowedEntry),
        (status = 400, description = "The query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`seen` or `wait` is invalid: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        EntryTokenProblems,
        ServiceProblems,
    ),
    security(("entry_token" = [])),
)]
pub(crate) async fn follow(
    State(state): State<ApiState>,
    presented: Presented,
    hashes: Hashes,
    query: Result<Query<FollowQuery>, QueryRejection>,
) -> Result<Json<FollowedEntry>, ApiError> {
    let invalid = || unauthenticated(Some(BearerError::InvalidToken));
    // The first read authenticates the request too, in one transaction.
    let mut transaction = organization_transaction(state.pool(), presented.organization).await?;
    let token = presented.token_or_end(&mut transaction).await?;
    let (seen, wait) = query?.0.validate()?;
    let deadline = Instant::now() + wait;
    let waiter = state.waiting.wait_for(Subject::Entry(token.entry));
    let mut change = waiter.next_change();
    let entry = entries::load(&mut transaction, token.entry)
        .await?
        .ok_or_else(invalid)?;
    let examination = examinations::load(&mut transaction, entry.examination)
        .await?
        .ok_or_else(invalid)?;
    if outside_safe_exam_browser(token, (&entry, &examination), &hashes) {
        transaction.commit().await?;
        let organization = presented.organization;
        let refused = (&entry, &examination);
        return Err(refuse_outside_safe_exam_browser(&state, organization, refused).await);
    }
    let now = OffsetDateTime::now_utc();
    let mut read = super::read_of(&mut transaction, token, &entry, examination, now)
        .await?
        .ok_or_else(invalid)?;
    transaction.commit().await?;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        let unchanged = matches!(
            &read,
            FollowedEntry::Entry(entry)
                if seen == Some(entry.state)
                    && (entry.attempt_open || entry.examination_state != ExaminationState::Closed)
        );
        if !unchanged || remaining.is_zero() || waiter.stopped() {
            return Ok(Json(read));
        }
        // A wait that elapses leads to the last read, which returns the
        // state unchanged; a wake that finds it unchanged waits again.
        let _changed = tokio::time::timeout(remaining, change).await;
        change = waiter.next_change();
        let mut transaction =
            organization_transaction(state.pool(), presented.organization).await?;
        let token = presented.token_or_end(&mut transaction).await?;
        read = super::read(&mut transaction, token, OffsetDateTime::now_utc())
            .await?
            .ok_or_else(invalid)?;
        transaction.commit().await?;
    }
}

/// What the player of an entry takes its attempt with, or reviews it.
#[derive(Serialize, ToSchema)]
pub(crate) struct AttemptAccess {
    /// The kernel's base URL, to which the player sends the candidate's
    /// requests.
    pub(crate) kernel_url: String,
    /// The attempt, in the kernel.
    #[schema(value_type = id::AttemptId)]
    pub(crate) attempt: AttemptId,
    /// A new candidate session token of the attempt; the kernel refuses
    /// every earlier one.
    pub(crate) candidate_session_token: String,
}

impl fmt::Debug for AttemptAccess {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AttemptAccess")
            .field("kernel_url", &self.kernel_url)
            .field("attempt", &self.attempt)
            .finish_non_exhaustive()
    }
}

/// Whether `document`, the PNP document of a candidate record, grants breaks.
fn grants_breaks(document: &str) -> bool {
    PnpDocument::read(document)
        .expect("a candidate record holds a PNP document")
        .grants_breaks()
}

#[utoipa::path(
    post,
    path = "/entry/attempts",
    operation_id = "start_attempt",
    tag = "candidate",
    summary = "Start the attempt",
    description = "For an admitted entry with no open attempt, has the kernel start an attempt for the entry's \
                   candidate in the examination's delivery, whose time begins then, and returns it with the \
                   kernel's base URL and a candidate session token. A start repeated, or made while another is, \
                   starts no other attempt: it returns the attempt open, with a new candidate session token that \
                   revokes the earlier ones, as `POST /v1/entry/candidate-session-tokens` does. In an \
                   examination that states `start_code_minutes`, a start that starts an attempt carries the \
                   start code of the current period or of the one before. A request may send no body.",
    request_body(content = Option<StartWithCode>, content_type = "application/json"),
    responses(
        (status = 200, description = "The kernel, the attempt, and a candidate session token", body = AttemptAccess),
        (status = 400, description = "The body cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The entry is not admitted with the entry token, or its attempt is completed: `entry_not_admitted`; the examination's `closes_at` has passed, or it is closed: `admission_closed`; its attempts are suspended until an invigilator resumes them: `examination_suspended`; no coordinator has released its start code: `start_code_not_released`; or the kernel refuses a setting the start gives it, the examination's environment identifier or context values, the entry's context values or additional seconds, or the candidate's PNP document, which leaves the entry admitted with no attempt until staff correct them: `examination_settings_refused`, `errors` naming each as the examination or the entry names it, such as `/context_values/COHRT` or `/additional_seconds/P3`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "A body is sent and is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The body is invalid: `invalid_request`; or the start code is neither the current one nor the one before: `start_code_wrong`", body = Problem, content_type = "application/problem+json"),
        EntryTokenProblems,
        KernelProblems,
    ),
    security(("entry_token" = [])),
)]
pub(crate) async fn start(
    State(state): State<ApiState>,
    presented: Presented,
    hashes: Hashes,
    members: Result<Option<Members<ApiError>>, ApiError>,
) -> Result<Json<AttemptAccess>, ApiError> {
    let (bearer, transaction) = Bearer::begin(&state, presented, &hashes).await?;
    let request = StartWithCode::read(members?)?;
    let Bearer {
        secret,
        organization,
        token,
        ..
    } = bearer;
    let entry = token.entry;
    let code = request.start_code.as_deref();
    let (starting, client) = hold(&state, transaction, (organization, token), code).await?;
    let Candidacy {
        offer,
        candidate,
        pnp_document,
        additional_seconds,
        room,
    } = match starting {
        Starting::Open(open) => {
            return take(&state, &client, (organization, &secret), open).await;
        }
        Starting::Held(candidacy) => *candidacy,
    };
    let pnp_document = match &offer.offered_supports {
        Some(offered) => Some(offered.added_to(pnp_document.as_deref())),
        None => pnp_document,
    };
    let started = client
        .start_attempt(
            &offer.delivery,
            &StartAttempt {
                environment_identifier: room.as_deref(),
                context_values: offer.context_values.by_variable(),
                pnp_document: pnp_document.as_deref(),
                // `specs/platform/examinations` "Additional time of an entry".
                additional_seconds: additional_seconds
                    .iter()
                    .map(|(unit, seconds)| (unit.as_str(), *seconds))
                    .collect(),
                ..StartAttempt::of(&candidate)
            },
        )
        .await;
    let started = match started {
        Ok(started) => started,
        Err(error) => {
            let_go(&state, organization, entry).await;
            return Err(start_refused(entry, &error));
        }
    };
    let attempt = started.attempt.id;
    // An entry no longer admitted with this token, as when admission ended
    // or the access code was entered again while the kernel was asked,
    // records no attempt: the next start of the entry's candidate is given
    // the same open one, and a close terminates it with the others.
    let suspension = change(
        &state.database,
        organization,
        Actor::Candidate,
        Access::Own,
        async |transaction| {
            // Locked, so that a suspension of every attempt either lists this
            // one or is seen here.
            let suspended = examinations::lock_shared(transaction, offer.examination)
                .await?
                .is_some_and(|examination| examination.suspended);
            let recorded = super::start(
                transaction,
                organization,
                &secret,
                StartedAttempt {
                    id: &attempt,
                    started_at: started.attempt.created_at,
                    grants_breaks: pnp_document.as_deref().is_some_and(grants_breaks),
                },
            )
            .await?
            .ok_or_else(|| not_admitted(entry))?;
            entries::update_starting_until(transaction, entry, None).await?;
            let suspension = if recorded.new && suspended {
                let of = (offer.examination, entry, &attempt);
                let stored =
                    PersistentIntervention::suspension_of_started(transaction, organization, of);
                Some(stored.await?)
            } else {
                None
            };
            let events = if recorded.new {
                vec![super::started_event(offer.examination, entry, &attempt)]
            } else {
                Vec::new()
            };
            Ok(Changed::unrecorded(suspension, events).notifying([Subject::Entry(entry)]))
        },
    )
    .await?;
    // The invigilation screen shows the attempt at once.
    state.readings.forget(&offer.delivery);
    if let Some(suspension) = suspension {
        carry_out(&state, &client, organization, &suspension).await?;
    }
    Ok(Json(AttemptAccess {
        kernel_url: state.kernel.url().as_url().to_string(),
        attempt,
        candidate_session_token: started.candidate_session_token.token,
    }))
}

/// What a start goes on with.
enum Starting {
    /// The entry's open attempt, which it takes.
    Open(OpenAttempt),
    /// What the kernel starts the entry's attempt with, whose additional
    /// seconds the start holds.
    Held(Box<Candidacy>),
}

/// An open attempt a candidate takes.
struct OpenAttempt {
    /// The attempt.
    attempt: AttemptId,
    /// A suspension of it the kernel has not answered for, made before the
    /// candidate takes it.
    suspension: Option<PersistentIntervention>,
}

impl OpenAttempt {
    /// `attempt`, of the organisation `transaction` acts for.
    async fn load(transaction: &mut Transaction, attempt: AttemptId) -> Result<Self, sqlx::Error> {
        let suspension = PersistentIntervention::load_suspension(transaction, &attempt).await?;
        Ok(Self {
            attempt,
            suspension,
        })
    }
}

/// Has the kernel, through `client`, make `suspension`, of `organization`.
async fn carry_out(
    state: &ApiState,
    client: &Client,
    organization: OrganizationId,
    suspension: &PersistentIntervention,
) -> Result<(), ApiError> {
    suspension
        .carry_out(state.pool(), client, organization)
        .await
        .map_err(kernel::tenant_failure)
}

/// What the start of the entry of `token`, of `organization`, goes on with
/// in `transaction`, and a client of the kernel to go on: its open attempt;
/// or, for an admitted entry with none, what its attempt starts with, whose
/// additional seconds it holds for [`MAX_START`].
///
/// # Errors
///
/// Refuses an entry that is not admitted, an examination that admits no
/// candidate any more, whose attempts are suspended, or whose start code
/// `start_code` is not.
async fn hold(
    state: &ApiState,
    mut transaction: Transaction,
    (organization, token): (OrganizationId, EntryToken),
    start_code: Option<&str>,
) -> Result<(Starting, Client), ApiError> {
    let entry = token.entry;
    // The entry is locked from before its additional seconds are read until
    // the start holds them, so that a change of them either comes before the
    // read or is refused (`specs/platform/examinations` "Additional time of
    // an entry").
    let locked = entries::lock(&mut transaction, entry).await?;
    let locked = match super::taking_of(token, locked.as_ref()) {
        Taking::Open(attempt) => {
            let client = kernel::client_in(state, &mut transaction, organization).await?;
            let open = OpenAttempt::load(&mut transaction, attempt).await?;
            transaction.commit().await?;
            return Ok((Starting::Open(open), client));
        }
        Taking::Nothing => return Err(not_admitted(entry)),
        Taking::Unstarted => locked.ok_or_else(|| not_admitted(entry))?,
    };
    let candidacy = super::candidacy(&mut transaction, locked)
        .await?
        .ok_or_else(|| admission_closed(entry))?;
    let now = OffsetDateTime::now_utc();
    if candidacy.offer.closes_at <= now {
        return Err(admission_closed(entry));
    }
    if candidacy.offer.suspended {
        return Err(suspended());
    }
    let examination = candidacy.offer.examination;
    let minutes = candidacy.offer.start_code_minutes;
    start_codes::require(
        &mut transaction,
        &state.secret_keys,
        (organization, examination, minutes),
        start_code,
        now,
    )
    .await?;
    let client = kernel::client_in(state, &mut transaction, organization).await?;
    entries::update_starting_until(&mut transaction, entry, Some(MAX_START)).await?;
    transaction.commit().await?;
    Ok((Starting::Held(Box::new(candidacy)), client))
}

/// The time a start holds its entry's additional seconds at most: as long as
/// its request to the kernel takes at most with its repeats, the last of
/// which begins within 30 seconds of the first and is answered within 30. A
/// change of the seconds after it can miss a start that took all of it and
/// still records its attempt. A start given up, as when its candidate's
/// browser leaves, lets them go when it passes. Chosen, not measured.
const MAX_START: Duration = Duration::from_mins(1);

/// Lets the additional seconds of `entry`, of `organization`, go once its
/// start has failed before the kernel started its attempt.
async fn let_go(state: &ApiState, organization: OrganizationId, entry: EntryId) {
    let released = async {
        let mut transaction = organization_transaction(state.pool(), organization).await?;
        entries::update_starting_until(&mut transaction, entry, None).await?;
        transaction.commit().await?;
        Ok::<_, sqlx::Error>(())
    };
    if let Err(error) = released.await {
        // The start answers with the kernel's failure; its hold ends when
        // `MAX_START` has passed.
        log::warning(
            "the additional seconds of an entry whose start failed are held until their time passes",
            [("error", json!(log::chain(&error)))],
        );
    }
}

/// The answer to a start of an attempt of `entry` the kernel did not serve,
/// for `error`.
fn start_refused(entry: EntryId, error: &KernelRequestError) -> ApiError {
    match error {
        KernelRequestError::Problem(problem) if problem.code == ProblemCode::DeliveryClosed => {
            admission_closed(entry)
        }
        // The settings were checked as staff saved them; one the kernel
        // still refuses is the examination's to correct, and not a fault of
        // the candidate's request, which sends none.
        KernelRequestError::Problem(problem) if problem.code == ProblemCode::InvalidRequest => {
            ApiError::new(
                Code::ExaminationSettingsRefused,
                format!(
                    "the kernel refuses to start an attempt of the entry {entry} with the \
                     settings of its examination or its own"
                ),
            )
            .with_errors(kernel::invalid_fields(problem).into_iter().map(Into::into))
        }
        _ => kernel::refusal(error),
    }
}

/// The refusal of an entry token whose entry is not admitted with it.
fn not_admitted(entry: EntryId) -> ApiError {
    ApiError::new(
        Code::EntryNotAdmitted,
        format!("the entry {entry} is not admitted to an attempt"),
    )
}

/// The refusal of a start while every attempt of the examination is
/// suspended.
fn suspended() -> ApiError {
    ApiError::new(
        Code::ExaminationSuspended,
        "every attempt of the examination is suspended, so none starts until an invigilator \
         resumes them",
    )
}

#[utoipa::path(
    post,
    path = "/entry/candidate-session-tokens",
    operation_id = "issue_candidate_session_token",
    tag = "candidate",
    summary = "Take the attempt",
    description = "For an admitted entry whose attempt is open, has the kernel issue a new candidate session \
                   token of it, which revokes the earlier ones, and returns it with the kernel's base URL and the \
                   attempt, so that a reloaded page continues the attempt and an earlier token is of no use.",
    responses(
        (status = 200, description = "The kernel, the attempt, and its new candidate session token", body = AttemptAccess),
        (status = 409, description = "The entry is not admitted, or its attempt is completed: `entry_not_admitted`; or it is admitted and its candidate has not started the attempt: `attempt_not_started`", body = Problem, content_type = "application/problem+json"),
        EntryTokenProblems,
        KernelProblems,
    ),
    security(("entry_token" = [])),
)]
pub(crate) async fn candidate_session_token(
    State(state): State<ApiState>,
    presented: Presented,
    hashes: Hashes,
) -> Result<Json<AttemptAccess>, ApiError> {
    let (bearer, mut transaction) = Bearer::begin(&state, presented, &hashes).await?;
    let Bearer {
        secret,
        organization,
        token,
        entry: read,
    } = bearer;
    let entry = token.entry;
    match super::taking_of(token, read.as_ref()) {
        Taking::Open(attempt) => {
            let client = kernel::client_in(&state, &mut transaction, organization).await?;
            let open = OpenAttempt::load(&mut transaction, attempt).await?;
            transaction.commit().await?;
            take(&state, &client, (organization, &secret), open).await
        }
        Taking::Unstarted => Err(ApiError::new(
            Code::AttemptNotStarted,
            format!("the candidate of the entry {entry} has not started an attempt"),
        )),
        Taking::Nothing => Err(not_admitted(entry)),
    }
}

/// Has the kernel, through `client`, issue a new candidate session token of
/// the open attempt the entry token `secret` of `organization` takes, which
/// revokes the earlier ones, once a suspension of it that waits is made.
async fn take(
    state: &ApiState,
    client: &Client,
    (organization, secret): (OrganizationId, &str),
    OpenAttempt {
        attempt,
        suspension,
    }: OpenAttempt,
) -> Result<Json<AttemptAccess>, ApiError> {
    if let Some(suspension) = suspension {
        carry_out(state, client, organization, &suspension).await?;
    }
    let issued = client
        .issue_candidate_session_token(&attempt, EarlierTokens::Revoked)
        .await
        .map_err(|error| kernel::failure(&error))?;
    // An attempt completed before the token was issued has had its tokens
    // revoked already, by the follower of the kernel's events; this one is
    // revoked here, so that a completed attempt keeps no token its
    // candidate could review it with before the release.
    let completed = client
        .get_attempt(&attempt)
        .await
        .map_err(|error| kernel::failure(&error))?
        .state
        == AttemptState::Completed;
    if completed {
        client
            .revoke_candidate_session_tokens(&attempt)
            .await
            .map_err(|error| kernel::failure(&error))?;
        return Err(ApiError::new(
            Code::EntryNotAdmitted,
            format!("the attempt {attempt} is completed"),
        ));
    }
    // Another browser readmitted while the kernel issued the token ended this
    // one's entry token, and the attempt would go on here as well. The kernel
    // revokes an attempt's tokens together, so the other asks for a new one.
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let token = entry_tokens::load(&mut transaction, secret).await?;
    transaction.commit().await?;
    if token.is_none_or(|token| token.standing != Standing::Admitted) {
        client
            .revoke_candidate_session_tokens(&attempt)
            .await
            .map_err(|error| kernel::failure(&error))?;
        return Err(unauthenticated(Some(BearerError::InvalidToken)));
    }
    Ok(Json(AttemptAccess {
        kernel_url: state.kernel.url().as_url().to_string(),
        attempt,
        candidate_session_token: issued.token,
    }))
}
