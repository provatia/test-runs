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
use utoipa::ToSchema;

use super::bearer::{
    Bearer, Presented, outside_safe_exam_browser, refuse_outside_safe_exam_browser, unauthenticated,
};
use super::endpoints::admission_closed;
use super::entry_tokens::{self, EntryToken, Standing};
use super::{Candidacy, EntryError, Followed, FollowedEntry, Offer, Taking, start_codes};
use crate::api::change::{Access, Changed, change};
use crate::api::kernel;
use crate::api::problem::{ApiError, Code, KernelProblems};
use crate::database::organization_transaction;
use crate::examinations::entries::{self, EntryState, StartedAttempt};
use crate::examinations::{self, ExaminationState};
use crate::id::{self, EntryId, OrganizationId};
use crate::invigilation::interventions::{self, Cause, Intervention};
use crate::kernel::{Tenant, unless_empty};
use crate::notifications::Subject;
use crate::records::event_type::EventType;
use crate::records::{Actor, Event};
use crate::safe_exam_browser::{self, Hashes};
use crate::state::ApiState;

/// A request to enter an examination with an access code.
#[derive(ToSchema)]
struct EnterWithCode {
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
struct StartWithCode {
    /// The start code the invigilator announces, in an examination that
    /// asks for one, read as an access code is.
    #[schema(required = false, nullable = false, min_length = 1, max_length = 100)]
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
    /// The entry as the access code leaves it: waiting or admitted, or as it
    /// was.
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
                   once instead, and the entry token it was admitted with before ends. In a closed examination, \
                   leaves the entry as it is, and in a published one too where no attempt of it is open: after \
                   its `closes_at`; while the result of its last attempt is its candidate's to keep or cancel; \
                   and, where results are released at completion, once it has no attempt left, or staff \
                   terminated the last, and its candidate has a result to read. Returns an entry token with \
                   which the candidate's browser follows the entry, starts or takes its attempt once admitted, \
                   and reads its results once they are released.",
    request_body(content = EnterWithCode, content_type = "application/json"),
    responses(
        (status = 201, description = "The entry as the access code leaves it, and its entry token", body = Entered),
        (status = 403, description = "the examination is taken in Safe Exam Browser, whose configuration is at the `configuration` of the problem, and the code, which would admit the entry or make it wait, was entered in another browser, or, where the problem has no `configuration`, in Safe Exam Browser open with it, of a version whose Browser Exam Key the examination does not list; no attempt is suspended: `safe_exam_browser_required`"),
        (status = 409, description = "The examination opens later, at the `opens_at` of the problem: `examination_not_open`; or the entry has made as many attempts as the examination allows, and has no result to read or to choose: `attempt_limit_reached`; or staff terminated its last attempt, and it has no such result: `attempt_terminated`; or the entry is withdrawn: `entry_withdrawn`; or it was moved to another examination, whose `examination_title` and `opens_at` the problem gives: `entry_moved`"),
        (status = 422, description = "The access code is missing or not a string: `invalid_request`; or no entry of a published or closed examination has it: `unknown_access_code`"),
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
    let (status, Json(mut entered)): (_, Json<Entered>) = change(
        &state.database,
        organization,
        Actor::Candidate,
        Access::Own,
        async |transaction| {
            let accepted = super::enter(transaction, (organization, entry)).await?;
            // An access code that makes its entry wait, or admits it, comes
            // from Safe Exam Browser where the examination asks for it, and
            // one that does not changes nothing and suspends nothing
            // (`specs/platform/safe-exam-browser` "Requests of an entry
            // checked" and "Attempt suspended outside Safe Exam Browser").
            let examination = accepted.examination;
            if accepted.moved_to.is_some()
                && examination.settings.safe_exam_browser
                && !hashes.verified(&examination)
            {
                return Err(if hashes.is_configured(&examination) {
                    ApiError::safe_exam_browser_required(
                        "the access code was entered in a version of Safe Exam Browser whose \
                         Browser Exam Key the examination does not list",
                        None,
                    )
                } else {
                    ApiError::safe_exam_browser_required(
                        "the examination is taken in Safe Exam Browser, and the access code was \
                         entered in a browser that is not open with its configuration",
                        Some(safe_exam_browser::endpoints::address(
                            &state,
                            (organization, &examination),
                        )),
                    )
                });
            }
            let examination_id = examination.id;
            let entered = entries::load(transaction, entry)
                .await?
                .ok_or_else(unknown)?;
            let followed = super::followed_of(transaction, accepted.token, &entered, examination)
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
    .await?;
    entered.candidate_entry = entered
        .candidate_entry
        .with_test(&state, organization)
        .await;
    Ok((status, Json(entered)))
}

impl From<EntryError> for ApiError {
    fn from(error: EntryError) -> Self {
        let detail = error.to_string();
        match error {
            EntryError::Unknown => Self::new(Code::UnknownAccessCode, detail),
            EntryError::Withdrawn => Self::new(Code::EntryWithdrawn, detail),
            EntryError::NotOpen(opens_at, room) => {
                Self::examination_not_open(detail, opens_at, room)
            }
            EntryError::AttemptLimitReached => Self::new(Code::AttemptLimitReached, detail),
            EntryError::Terminated => Self::new(Code::AttemptTerminated, detail),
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
    /// The `test_described` of the entry the request last saw; where it is
    /// false, the wait also ends once the kernel has described the test.
    #[param(value_type = Option<bool>, nullable = false)]
    described: Option<String>,
    /// How many seconds to wait for the state to change from `seen`, or the
    /// examination to close with no attempt of the entry open, up to 55; the
    /// request returns at once when omitted or 0.
    #[param(value_type = Option<u32>, nullable = false, minimum = 0, maximum = 55)]
    wait: Option<String>,
}

impl FollowQuery {
    /// The state seen, whether the test was described in what was seen, and
    /// the wait, or a problem naming each invalid parameter.
    fn validate(self) -> Result<(Option<EntryState>, bool, Duration), ApiError> {
        let seen = self
            .seen
            .map(|seen| {
                seen.parse::<EntryState>()
                    .map_err(|error| InvalidField::new("seen", error.to_string()))
            })
            .transpose();
        let described = (self.described).map_or(Ok(true), |described| {
            parameter::boolean("described", &described)
        });
        let wait = parameter::wait(self.wait.as_deref());
        match (seen, described, wait) {
            (Ok(seen), Ok(described), Ok(wait)) => Ok((seen, described, wait)),
            (seen, described, wait) => Err(RequestError::Invalid(
                [seen.err(), described.err(), wait.err()]
                    .into_iter()
                    .flatten()
                    .collect(),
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
                   organisation's name, the examination's title, and what an attempt allows: until when it may \
                   start, its time, and its questions. An entry token that has ended, as by a refusal \
                   of its entry, the completion of its attempt, or a later access code, reads how until it \
                   expires, whether a request waited at that moment or comes later, and nothing that names the \
                   candidate. With `seen` and `wait`, the request returns at once if the state differs from the \
                   one seen, the examination is closed and no attempt of the entry is open, or the entry token \
                   has ended, and otherwise stays open until one of these holds or the wait elapses; with \
                   `described=false` also until the kernel has described the test. An open request holds no \
                   database connection.",
    params(FollowQuery),
    responses(
        (status = 200, description = "The entry, or how the entry token ended", body = FollowedEntry),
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
    let (seen, was_described, wait) = query?.0.validate()?;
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
    // Another access code may have ended the token before its entry was
    // listened to, which a request that waits would hear of no more.
    let token = if seen == Some(entry.state) {
        presented.token_or_end(&mut transaction).await?
    } else {
        token
    };
    let mut read = super::read_of(&mut transaction, token, &entry, examination)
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
            return Ok(Json(read.with_test(&state, presented.organization).await));
        }
        // A wait that elapses leads to the last read, which returns the
        // state unchanged; a wake that finds it unchanged waits again.
        tokio::select! {
            _changed = tokio::time::timeout(remaining, change) => {}
            () = read.until_described(&state, presented.organization), if !was_described => {
                return Ok(Json(read.with_test(&state, presented.organization).await));
            }
        }
        change = waiter.next_change();
        let mut transaction =
            organization_transaction(state.pool(), presented.organization).await?;
        let token = presented.token_or_end(&mut transaction).await?;
        read = super::read(&mut transaction, token)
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
        (status = 409, description = "The entry is not admitted with the entry token, or its attempt is completed: `entry_not_admitted`; the entry may start later, at the `opens_at` of the problem: `examination_not_open`; its `closes_at` has passed, or the examination is closed or being closed: `admission_closed`; its attempts are suspended until an invigilator resumes them: `examination_suspended`; no coordinator has released its start code: `start_code_not_released`; the kernel refuses a setting the start gives it, the examination's environment identifier or context values, the entry's context values or additional seconds, or the candidate's PNP document, which leaves the entry admitted with no attempt until staff correct them: `examination_settings_refused`, `errors` naming each as the examination or the entry names it, such as `/context_values/COHRT` or `/additional_seconds/P3`; or the test has no part for the entry, whose candidate has chosen none or whose chosen parts have closed, which leaves it admitted as well until staff give it one: `nothing_presented`"),
        (status = 422, description = "The body is invalid: `invalid_request`; or the start code is neither the current one nor the one before: `start_code_wrong`"),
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
    let (starting, tenant) = hold(&state, transaction, (organization, token), code).await?;
    let (offer, asked) = match starting {
        Starting::Open(open) => return take(&state, &tenant, &secret, *open).await,
        Starting::Held(candidacy) => asked_of_kernel(*candidacy),
    };
    let client = tenant.client().await?;
    let started = match client.start_attempt(&offer.delivery, &asked).await {
        Ok(started) => started,
        Err(error) => {
            let_go(&state, organization, entry, &error).await;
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
            let examination = super::lock_starting(transaction, offer.examination)
                .await?
                .ok_or_else(|| admission_closed(entry))?;
            let recorded = super::start(
                transaction,
                organization,
                &secret,
                StartedAttempt {
                    id: &attempt,
                    started_at: started.attempt.created_at,
                    grants_breaks: asked.pnp_document.as_deref().is_some_and(grants_breaks),
                },
            )
            .await?
            .ok_or_else(|| not_admitted(entry))?;
            entries::update_starting_until(transaction, entry, None).await?;
            let suspension = if recorded.new && examination.suspended_at.is_some() {
                let of = (entry, &attempt);
                let (cause, actor) = (Cause::ExaminationSuspended, Actor::AssessmentPlatform);
                let stored = interventions::insert_for(transaction, organization, of, cause, actor);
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
        suspension.carry_out(&tenant).await?;
    }
    Ok(Json(AttemptAccess {
        kernel_url: state.kernel.url().as_url().to_string(),
        attempt,
        candidate_session_token: started.candidate_session_token.token.0,
    }))
}

/// What the attempt of `candidacy` is started with, beside what the
/// examination offers it.
fn asked_of_kernel(candidacy: Candidacy) -> (Offer, StartAttempt) {
    let Candidacy {
        offer,
        candidate,
        pnp_document,
        additional_seconds,
        room,
    } = candidacy;
    let context_values = offer.context_values.by_variable().into_iter();
    let asked = StartAttempt {
        environment_identifier: room,
        context_values: unless_empty(
            context_values.map(|(variable, value)| (variable.to_owned().into(), value.clone())),
        ),
        pnp_document: match &offer.offered_supports {
            Some(offered) => Some(offered.added_to(pnp_document.as_deref())),
            None => pnp_document,
        },
        // `specs/platform/entries` "Additional time of an entry".
        additional_seconds: unless_empty(
            (additional_seconds.into_iter()).map(|(unit, seconds)| (unit.into(), seconds)),
        ),
        ..StartAttempt::of(&candidate)
    };
    (offer, asked)
}

/// What a start goes on with.
enum Starting {
    /// The entry's open attempt, which it takes.
    Open(Box<OpenAttempt>),
    /// What the kernel starts the entry's attempt with, whose settings the
    /// start holds.
    Held(Box<Candidacy>),
}

/// An open attempt a candidate takes.
struct OpenAttempt {
    attempt: AttemptId,
    /// What the assessment platform asked the kernel for in it, which has not
    /// answered: it is asked again before the candidate takes the attempt.
    awaited: Option<Intervention>,
}

impl OpenAttempt {
    /// `attempt`, of the organisation `transaction` acts for.
    async fn load(transaction: &mut Transaction, attempt: AttemptId) -> Result<Self, sqlx::Error> {
        let awaited = interventions::load_awaited(transaction, &attempt).await?;
        Ok(Self { attempt, awaited })
    }
}

/// What the start of the entry of `token`, of `organization`, goes on with in
/// `transaction`, and the organisation with a client to go on: its open
/// attempt; or, for an admitted entry with none, what its attempt starts with,
/// whose settings it holds for [`MAX_START`].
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
) -> Result<(Starting, Tenant), ApiError> {
    let tenant = state.tenant(organization);
    let entry = token.entry;
    // The entry is locked from before its settings are read until the start
    // holds them, so that a change of them either comes before the read or is
    // refused (`specs/platform/entries` "Settings changed before the start").
    let locked = entries::lock(&mut transaction, entry).await?;
    let locked = match super::taking_of(token, locked.as_ref()) {
        Taking::Open(attempt) => {
            tenant.client_in(&mut transaction).await?;
            let open = OpenAttempt::load(&mut transaction, attempt).await?;
            transaction.commit().await?;
            return Ok((Starting::Open(Box::new(open)), tenant));
        }
        Taking::Nothing => return Err(not_admitted(entry)),
        Taking::Unstarted => locked.ok_or_else(|| not_admitted(entry))?,
    };
    let candidacy = super::candidacy(&mut transaction, locked)
        .await?
        .ok_or_else(|| admission_closed(entry))?;
    let now = candidacy.offer.read_at;
    let window = candidacy.offer.window;
    if window.closes_at() <= now {
        return Err(admission_closed(entry));
    }
    // Admitted before the hours were moved, or before the entry was given
    // another room.
    if now < window.opens_at() {
        return Err(EntryError::NotOpen(window.opens_at(), candidacy.room).into());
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
    tenant.client_in(&mut transaction).await?;
    entries::update_starting_until(&mut transaction, entry, Some(MAX_START)).await?;
    transaction.commit().await?;
    Ok((Starting::Held(Box::new(candidacy)), tenant))
}

/// How long a start asks the kernel, after which it is an unanswered one: as
/// long as its request takes at most with its repeats, the last of which
/// begins within 30 seconds of the first and is answered within 30. One given
/// up, as when its candidate's browser leaves, is so once it passes. Chosen,
/// not measured.
const MAX_START: Duration = Duration::from_mins(1);

/// Lets the settings of `entry`, of `organization`, go once the kernel has
/// refused its start, or, where it failed otherwise with `error`, makes the
/// start an unanswered one.
async fn let_go(
    state: &ApiState,
    organization: OrganizationId,
    entry: EntryId,
    error: &KernelRequestError,
) {
    let holding = (!error.is_refusal()).then_some(Duration::ZERO);
    let released = async {
        let mut transaction = organization_transaction(state.pool(), organization).await?;
        entries::update_starting_until(&mut transaction, entry, holding).await?;
        transaction.commit().await?;
        Ok::<_, sqlx::Error>(())
    };
    if let Err(error) = released.await {
        // The start answers with the kernel's failure, and is an unanswered
        // one when `MAX_START` has passed.
        log::warning(
            "the settings of an entry whose start failed are held until their time passes",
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
        KernelRequestError::Problem(problem) if problem.code == ProblemCode::NothingPresented => {
            ApiError::new(
                Code::NothingPresented,
                format!(
                    "the test has no part for the entry {entry}, whose candidate has chosen none, \
                     or whose chosen parts have closed"
                ),
            )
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
        (status = 409, description = "The entry is not admitted, or its attempt is completed: `entry_not_admitted`; or it is admitted and its candidate has not started the attempt: `attempt_not_started`"),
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
            let tenant = state.tenant(organization);
            tenant.client_in(&mut transaction).await?;
            let open = OpenAttempt::load(&mut transaction, attempt).await?;
            transaction.commit().await?;
            take(&state, &tenant, &secret, open).await
        }
        Taking::Unstarted => Err(ApiError::new(
            Code::AttemptNotStarted,
            format!("the candidate of the entry {entry} has not started an attempt"),
        )),
        Taking::Nothing => Err(not_admitted(entry)),
    }
}

/// Has the kernel issue a new candidate session token of the open attempt the
/// entry token `secret` of `tenant` takes, which revokes the earlier ones,
/// once the kernel has answered for what the assessment platform asked it for
/// in the attempt.
async fn take(
    state: &ApiState,
    tenant: &Tenant,
    secret: &str,
    OpenAttempt { attempt, awaited }: OpenAttempt,
) -> Result<Json<AttemptAccess>, ApiError> {
    if let Some(awaited) = awaited {
        awaited.carry_out(tenant).await?;
    }
    let client = tenant.client().await?;
    let issued = issue_token(client, &attempt).await;
    let mut transaction = tenant.begin().await?;
    let token = entry_tokens::load_holding(&mut transaction, secret).await?;
    transaction.commit().await?;
    let issued = match issued {
        // The candidate was erased meanwhile, with the entry and the attempt.
        Err(error) if token.is_none() && error.is_refused_with(&ProblemCode::NotFound) => {
            return Err(unauthenticated(Some(BearerError::InvalidToken)));
        }
        issued => issued.map_err(|error| kernel::failure(&error))?,
    };
    let Some(candidate_session_token) = issued else {
        return Err(ApiError::new(
            Code::EntryNotAdmitted,
            format!("the attempt {attempt} is completed"),
        ));
    };
    // Another browser readmitted while the kernel issued the token ended this
    // one's entry token, and the attempt would go on here as well. The kernel
    // revokes an attempt's tokens together, so the other asks for a new one.
    if token.is_none_or(|token| token.standing != Standing::Admitted) {
        return Err(
            match client.revoke_candidate_session_tokens(&attempt).await {
                Err(error) if !error.is_refused_with(&ProblemCode::NotFound) => {
                    kernel::failure(&error)
                }
                _ => unauthenticated(Some(BearerError::InvalidToken)),
            },
        );
    }
    Ok(Json(AttemptAccess {
        kernel_url: state.kernel.url().as_url().to_string(),
        attempt,
        candidate_session_token,
    }))
}

/// A new candidate session token of `attempt`, which revokes the earlier
/// ones, or `None` once it is completed.
async fn issue_token(
    client: &Client,
    attempt: &AttemptId,
) -> Result<Option<String>, KernelRequestError> {
    let issued = client
        .issue_candidate_session_token(attempt, EarlierTokens::Revoked)
        .await?;
    if client.get_attempt(attempt).await?.state != AttemptState::Completed {
        return Ok(Some(issued.token.0));
    }
    // An attempt completed before the token was issued has had its tokens
    // revoked already, by the follower of the kernel's events; this one is
    // revoked here, so that a completed attempt keeps no token its candidate
    // could review it with before the release.
    client.revoke_candidate_session_tokens(attempt).await?;
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_document_that_refuses_breaks_grants_none() {
        let granting = r#"<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"><environment><breaks>true</breaks></environment></access-for-all-pnp>"#;
        let refusing = granting.replace("true", "false");
        assert_eq!([granting, &refusing].map(grants_breaks), [true, false]);
    }
}
