//! Logins and launches: the third-party-initiated login, the launch it ends
//! in, and the attempt a learner's launch shows. `pending_logins` keeps a
//! login until its launch, `admission` chooses the attempt, or that the
//! learner is asked, `choices` keeps what they are asked until they choose,
//! and `recording` records the attempt launched.

pub(crate) mod admission;
pub(crate) mod choices;
pub(crate) mod pending_logins;
mod recording;

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::extract::{Form, Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Redirect, Response};
use provatia_kernel_client::{
    AttemptId, CandidateId, Client, Delivery, EarlierTokens, ProblemCode, RequestError,
    ResultStatus,
};
use provatia_lti::{
    AuthenticationResponse, GradeServices, Launch, LaunchError, LoginInitiation, Message,
    PendingLogin, ResourceLink, SCORE_SCOPE, VerificationError, random_hex,
};
use provatia_service::log;
use provatia_service::transactions::uninterrupted;
use reqwest::Url;
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use thiserror::Error;

use self::admission::{Admitted, Shown};
use self::recording::Recording;
use crate::attempts::LaunchedAttempt;
use crate::binding::Binding;
use crate::configuration::PublicUrls;
use crate::database::registration_transaction;
use crate::deep_linking::{self, DEEP_LINK_PARAMETER};
use crate::id::{DeepLinkId, RegistrationId};
use crate::links::{self, BindingError, Link};
use crate::metrics;
use crate::pages::strings::Text;
use crate::pages::{Pages, PlatformStorage, Step};
use crate::published_score;
use crate::registrations::{self, IssuerRegistration, Registration};
use crate::score_publication::results::ResultRevision;
use crate::starts;
use crate::state::ToolState;

/// What the name of the cookie that binds a login's state to the browser that
/// began it has before the state, and over HTTPS after `__Host-`.
const STATE_COOKIE: &str = "provatia_lti_state_";

/// What a launch posts: the learning platform's authentication response,
/// and, when the tool's page posts it again, the state that page read from
/// the learning platform's postMessage storage.
#[derive(Debug, Deserialize)]
#[serde(from = "LaunchForm")]
pub(crate) struct LaunchPost {
    response: AuthenticationResponse,
    stored_state: Option<String>,
}

/// The fields of a [`LaunchPost`], read one by one. Read as a flattened
/// response, each pair of the form was held first, unknown ones included:
/// 3 MB for the 32,000 pairs of 64 KiB, which anybody may post.
#[derive(Deserialize)]
struct LaunchForm {
    state: String,
    id_token: Option<String>,
    error: Option<String>,
    error_description: Option<String>,
    stored_state: Option<String>,
}

impl From<LaunchForm> for LaunchPost {
    fn from(form: LaunchForm) -> Self {
        Self {
            response: AuthenticationResponse {
                state: form.state,
                id_token: form.id_token,
                error: form.error,
                error_description: form.error_description,
            },
            stored_state: form.stored_state,
        }
    }
}

/// A login initiation request sent by `GET`.
pub(crate) async fn login_by_get(
    State(state): State<ToolState>,
    headers: HeaderMap,
    Query(initiation): Query<LoginInitiation>,
) -> Response {
    login(&state, &headers, &initiation).await
}

/// A login initiation request sent by `POST`.
pub(crate) async fn login_by_post(
    State(state): State<ToolState>,
    headers: HeaderMap,
    Form(initiation): Form<LoginInitiation>,
) -> Response {
    login(&state, &headers, &initiation).await
}

/// Completes a launch. Only a state taken from a waiting login was issued
/// by the tool, so only then is the state echoed into the cookie that
/// forgets it; before then the state is attacker-supplied text. The page is
/// in the language the launch names, once its ID token is valid, and before
/// in the one the browser prefers.
pub(crate) async fn launch(
    State(state): State<ToolState>,
    headers: HeaderMap,
    Form(post): Form<LaunchPost>,
) -> Response {
    let pages = Pages::new(&state.configuration.public_urls, &headers);
    let by_cookie = has_state_cookie(pages.urls, &headers, &post.response.state);
    let (registration_id, login) = match take_login(&state, pages, &headers, &post, by_cookie).await
    {
        Ok(taken) => taken,
        Err(page) => return page,
    };
    let forget = by_cookie.then(|| state_cookie(pages.urls, &login.state, 0));
    let response = &post.response;
    let mut page = match accept(&state, pages, registration_id, login, response).await {
        Ok((registration, launch)) => {
            let pages = pages.in_language(launch.locale.as_deref());
            match &launch.message {
                Message::ResourceLink {
                    resource_link,
                    grade_services,
                    custom,
                } => show_link(
                    &state,
                    pages,
                    (registration_id, registration),
                    &launch,
                    resource_link,
                    grade_services.as_ref(),
                    custom,
                )
                .await
                .unwrap_or_else(|refusal| refusal),
                Message::DeepLinking(settings) => {
                    deep_linking::begin(&state, pages, registration_id, &launch, settings).await
                }
            }
        }
        Err(refusal) => refusal,
    };
    if let Some(forget) = forget {
        page.headers_mut().insert(header::SET_COOKIE, forget);
    }
    page
}

/// The registration of the learning platform that `initiation` names, or
/// the refusal.
async fn registered(
    state: &ToolState,
    pages: Pages<'_>,
    initiation: &LoginInitiation,
) -> Result<(RegistrationId, Registration), Response> {
    let fail = |error: &sqlx::Error| {
        pages.failure(Step::Launch, "a learning platform cannot be read", error)
    };
    let client_id = initiation.client_id.as_deref();
    let found = registrations::find_by_issuer(&state.pool, &initiation.issuer, client_id)
        .await
        .map_err(|error| fail(&error))?;
    let registration = match found {
        IssuerRegistration::Registered(id) => state
            .registration(id)
            .await
            .map_err(|error| fail(&error))?
            .map(|registration| (id, registration)),
        IssuerRegistration::Unregistered => None,
        IssuerRegistration::Ambiguous => {
            return Err(pages.refusal(
                Step::Launch,
                StatusCode::BAD_REQUEST,
                Text::PlatformAmbiguous,
            ));
        }
    };
    registration.ok_or_else(|| {
        pages.refusal(
            Step::Launch,
            StatusCode::FORBIDDEN,
            Text::PlatformNotRegistered,
        )
    })
}

/// Begins a login for `initiation`: keeps the login, binds its state to the
/// browser, and sends the browser to the learning platform's authentication
/// request. A cookie keeps the state, and so does a learning platform that
/// offers postMessage storage, where the tool's page stores it before it goes
/// on, since a browser may refuse the cookie of a frame. A learning platform
/// that is not registered is refused, and so is a login that names no client
/// identifier of an issuer registered several times.
async fn login(state: &ToolState, headers: &HeaderMap, initiation: &LoginInitiation) -> Response {
    let pages = Pages::new(&state.configuration.public_urls, headers);
    let (registration_id, registration) = match registered(state, pages, initiation).await {
        Ok(registered) => registered,
        Err(refusal) => return refusal,
    };
    let (request, login) =
        PendingLogin::begin(&registration.platform, initiation, &pages.urls.launch);
    let storage_target = initiation.lti_storage_target.as_deref();
    match pending_logins::insert(&state.pool, registration_id, &login, storage_target).await {
        Ok(true) => {}
        Ok(false) => return too_many_logins(pages, registration_id),
        Err(error) => {
            return pages.failure(Step::Launch, "a login cannot be kept", &error);
        }
    }
    let mut response = if let Some(target) = storage_target {
        let storage = PlatformStorage {
            target,
            origin: &platform_origin(&registration),
            state: &login.state,
        };
        pages.storing_state(&storage, &request)
    } else {
        Redirect::to(request.as_str()).into_response()
    };
    response.headers_mut().insert(
        header::SET_COOKIE,
        state_cookie(pages.urls, &login.state, pending_logins::LIFETIME.as_secs()),
    );
    response
}

/// The waiting login `post` answers, taken out so that it is completed at
/// most once, when the browser holds its state: the request carries the
/// state's cookie, `by_cookie`, or is the tool's own page posting the state
/// it read from the learning platform's postMessage storage. Otherwise the
/// login stays waiting, and the answer is the page that reads the state
/// from that storage, for a login that named one, or the refusal.
async fn take_login(
    state: &ToolState,
    pages: Pages<'_>,
    headers: &HeaderMap,
    post: &LaunchPost,
    by_cookie: bool,
) -> Result<(RegistrationId, PendingLogin), Response> {
    let login_state = &post.response.state;
    let refuse = |issuer: Option<String>, outcome, reason: &str, text: Text| {
        let fields = [("issuer", json!(issuer)), ("error", json!(reason))];
        log::info("a launch was rejected", fields);
        metrics::record_launch(outcome);
        pages.refusal(Step::Launch, StatusCode::UNAUTHORIZED, text)
    };
    let refuse_without_login = || {
        let reason = "no login waits for the state";
        refuse(None, "no_login", reason, Text::NoLoginWaiting)
    };
    let read_from_storage =
        post.stored_state.as_ref() == Some(login_state) && is_from_tool(pages.urls, headers);
    if !by_cookie && !read_from_storage {
        let (registration, storage_target) = waiting_login(state, pages, login_state)
            .await?
            .ok_or_else(refuse_without_login)?;
        if post.stored_state.is_none()
            && let Some(target) = &storage_target
        {
            let storage = PlatformStorage {
                target,
                origin: &platform_origin(&registration),
                state: login_state,
            };
            return Err(pages.reading_state(&storage, &post.response));
        }
        let issuer = Some(registration.platform.issuer);
        let reason = "the browser does not hold the state of the login";
        return Err(refuse(issuer, "state_mismatch", reason, Text::NotKeptHere));
    }
    pending_logins::delete(&state.pool, login_state)
        .await
        .map_err(|error| pages.failure(Step::Launch, "a login cannot be taken out", &error))?
        .ok_or_else(refuse_without_login)
}

/// The registration of the login that waits for `login_state`, if one does,
/// and the frame in whose postMessage storage its state is kept, if any.
async fn waiting_login(
    state: &ToolState,
    pages: Pages<'_>,
    login_state: &str,
) -> Result<Option<(Registration, Option<String>)>, Response> {
    let fail = |error: &sqlx::Error| pages.failure(Step::Launch, "a login cannot be read", error);
    let Some(login) = pending_logins::load(&state.pool, login_state)
        .await
        .map_err(|error| fail(&error))?
    else {
        return Ok(None);
    };
    let registration = state
        .registration(login.registration_id)
        .await
        .map_err(|error| fail(&error))?;
    Ok(registration.map(|registration| (registration, login.storage_target)))
}

/// The launch `response` carries, completing `login`, with the
/// registration `registration_id`; or the refusal.
async fn accept(
    state: &ToolState,
    pages: Pages<'_>,
    registration_id: RegistrationId,
    login: PendingLogin,
    response: &AuthenticationResponse,
) -> Result<(Registration, Launch), Response> {
    let registration = state
        .registration(registration_id)
        .await
        .map_err(|error| pages.failure(Step::Launch, "a learning platform cannot be read", &error))?
        .ok_or_else(|| {
            pages.refusal(
                Step::Launch,
                StatusCode::FORBIDDEN,
                Text::PlatformNoLongerRegistered,
            )
        })?;
    let validated = match login
        .complete(&registration.platform, response, &state.key_sets)
        .await
    {
        Ok(pending) => {
            let deployment_id = pending.deployment_id();
            registrations::has_deployment(&state.pool, registration_id, deployment_id)
                .await
                .map(|is_registered| pending.complete(is_registered))
                .map_err(|error| {
                    pages.failure(Step::Launch, "a deployment cannot be read", &error)
                })?
        }
        Err(error) => Err(error),
    };
    let launch = validated.map_err(|error| {
        metrics::record_launch(metrics::launch_failure(&error));
        reject(pages, registration_id, &registration, &error)
    })?;
    metrics::record_launch("accepted");
    Ok((registration, launch))
}

/// The 503 refusal of a login initiation of `registration_id` while the
/// maximum number of its logins wait, with `Retry-After` set to the login
/// lifetime, after which every login waiting now has expired.
fn too_many_logins(pages: Pages<'_>, registration_id: RegistrationId) -> Response {
    log::warning(
        "a login is refused: too many logins of the learning platform wait",
        [("registration", json!(registration_id.0))],
    );
    let mut page = pages.refusal(
        Step::Launch,
        StatusCode::SERVICE_UNAVAILABLE,
        Text::TooManyLaunches,
    );
    page.headers_mut().insert(
        header::RETRY_AFTER,
        HeaderValue::from(pending_logins::LIFETIME.as_secs()),
    );
    page
}

/// Logs why the launch of `registration_id`, `registration`, was rejected.
/// The page says only whether launching again may help, since the reason can
/// name the learning platform's key set URL and how its fetch failed.
fn reject(
    pages: Pages<'_>,
    registration_id: RegistrationId,
    registration: &Registration,
    error: &LaunchError,
) -> Response {
    let fields = [
        ("registration", json!(registration_id.0)),
        ("issuer", json!(registration.platform.issuer)),
        ("error", json!(log::chain(&error))),
    ];
    if let LaunchError::Token(VerificationError::KeySet(_)) = &error {
        log::warning("a learning platform's key set cannot be obtained", fields);
        pages.refusal(
            Step::Launch,
            StatusCode::BAD_GATEWAY,
            Text::PlatformUnreachable,
        )
    } else {
        log::info("a launch was rejected", fields);
        pages.refusal(Step::Launch, StatusCode::UNAUTHORIZED, Text::LaunchInvalid)
    }
}

/// The page of a launch of `resource_link`: for a learner, what `admission`
/// chooses in the delivery the link is bound to, its attempt recorded with
/// the line item of the launch's `grade_services`; for any other user, the
/// link's delivery and attempt limit; or the page that refuses the launch. A
/// link whose `custom` parameters name a deep link is first bound to what it
/// chose, unless it was bound later, and refused when the tool does not hold
/// that deep link.
async fn show_link(
    state: &ToolState,
    pages: Pages<'_>,
    (registration_id, registration): (RegistrationId, Registration),
    launch: &Launch,
    resource_link: &ResourceLink,
    grade_services: Option<&GradeServices>,
    custom: &BTreeMap<String, String>,
) -> Result<Response, Response> {
    let refuse = |status: StatusCode, reason: Text| pages.refusal(Step::Launch, status, reason);
    let fail = |context: &str, error: &(dyn std::error::Error + 'static)| {
        pages.failure(Step::Launch, context, error)
    };
    let link = Link {
        registration_id,
        deployment_id: &launch.deployment_id,
        resource_link_id: &resource_link.id,
    };
    let binding = links::binding_at_launch(&state.pool, &link, deep_link(custom))
        .await
        .map_err(|error| match error {
            BindingError::UnknownDeepLink => refuse(StatusCode::NOT_FOUND, Text::ChoiceNotHeld),
            error => fail("a link cannot be read or bound", &error),
        })?
        .ok_or_else(|| refuse(StatusCode::NOT_FOUND, Text::LinkNotBound))?;
    let kernel = state.kernel(registration.api_credential);
    if !launch.is_learner() {
        return show_details(pages, &kernel, &binding).await;
    }
    let subject = launch
        .subject
        .as_ref()
        .ok_or_else(|| refuse(StatusCode::FORBIDDEN, Text::AnonymousLaunch))?;
    let candidate = candidate_identifier(&launch.issuer, subject);
    let launch = LearnerLaunch {
        registration_id,
        binding,
        launched: LaunchedAttempt {
            deployment_id: launch.deployment_id.clone(),
            subject: subject.clone(),
            line_item: score_line_item(grade_services),
        },
    };
    show_learner(state, pages, kernel, (launch, candidate), None).await
}

/// The button that a learner who has completed an attempt pressed.
#[derive(Debug, Deserialize)]
pub(crate) struct ChoiceForm {
    /// Given by the one that asks for a further attempt, and not by the one
    /// that asks for the answers of the latest.
    again: Option<String>,
}

/// Shows the learner of the choice `id` the attempt they chose.
pub(crate) async fn choose(
    State(state): State<ToolState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Form(form): Form<ChoiceForm>,
) -> Response {
    let pages = Pages::new(&state.configuration.public_urls, &headers);
    show_choice(&state, pages, id, form.again.is_some())
        .await
        .unwrap_or_else(|refusal| refusal)
}

/// The page of the choice `id`: the latest attempt for review, or, when
/// `is_again`, the one that the choice started before, or starts now; or the
/// page of `pages` that refuses the choice.
async fn show_choice(
    state: &ToolState,
    pages: Pages<'_>,
    id: String,
    is_again: bool,
) -> Result<Response, Response> {
    let fail = |context: &str, error: &(dyn std::error::Error + 'static)| {
        pages.failure(Step::Launch, context, error)
    };
    let expired =
        |pages: Pages<'_>| pages.refusal(Step::Launch, StatusCode::NOT_FOUND, Text::ChoiceExpired);
    let choice = choices::load(&state.pool, &id)
        .await
        .map_err(|error| fail("a learner's choice cannot be read", &error))?
        .ok_or_else(|| expired(pages))?;
    let registration = state
        .registration(choice.launch.registration_id)
        .await
        .map_err(|error| fail("a learning platform cannot be read", &error))?
        .ok_or_else(|| expired(pages))?;
    let pages = Pages {
        locale: choice.locale,
        ..pages
    };
    let refuse = |error: RequestError| {
        let unanswered = Text::AssessmentNotStarted;
        pages.kernel_failure(Step::Launch, &error, Text::ChoiceExpired, unanswered)
    };
    let candidate = candidate_identifier(
        &registration.platform.issuer,
        &choice.launch.launched.subject,
    );
    let kernel = state.kernel(registration.api_credential);
    let chosen = if is_again {
        choice.started.as_ref()
    } else {
        Some(&choice.attempt)
    };
    let Some(attempt) = chosen else {
        // An erased learner has no attempt left, and a start would give them
        // one.
        if !is_held(&kernel, &choice.attempt).await.map_err(refuse)? {
            return Err(expired(pages));
        }
        return show_learner(state, pages, kernel, (choice.launch, candidate), Some(id)).await;
    };
    let token = kernel
        .issue_candidate_session_token(attempt, EarlierTokens::Kept)
        .await
        .map_err(refuse)?;
    let kernel_url = state.configuration.kernel_url.as_url();
    Ok(pages.player(kernel_url, &token.token, &state.frame_scripts))
}

/// A learner's launch, as the start of an attempt needs it, and the choice of
/// a further one keeps it.
#[derive(Debug, Clone)]
struct LearnerLaunch {
    registration_id: RegistrationId,
    /// What its link is bound to.
    binding: Binding,
    launched: LaunchedAttempt,
}

/// The page of what `admission` admits `candidate`, the learner of `launch`,
/// to, who has chosen a further attempt by `choice`, if they were asked: the
/// player, or how they stand, with the choice of a further attempt where one
/// is left; or the page that refuses the launch.
async fn show_learner(
    state: &ToolState,
    pages: Pages<'_>,
    kernel: Client,
    (launch, candidate): (LearnerLaunch, CandidateId),
    choice: Option<String>,
) -> Result<Response, Response> {
    let fail = |context: &str, error: &(dyn std::error::Error + 'static)| {
        pages.failure(Step::Launch, context, error)
    };
    let kernel = Arc::new(kernel);
    // The browser closes its connection as the learner reloads the page.
    let starting = start(
        state.pool.clone(),
        Arc::clone(&kernel),
        launch.clone(),
        candidate,
        choice,
    );
    let admitted = uninterrupted(starting).await.map_err(|error| match error {
        StartError::Database(error) => fail("an attempt cannot be recorded", &error),
        StartError::Kernel(error) => kernel_failure(pages, &error, Text::AssessmentNotStarted),
    })?;
    let standing = match admitted.shown {
        Shown::Player(token) => {
            let kernel_url = state.configuration.kernel_url.as_url();
            return Ok(pages.player(kernel_url, &token.token, &state.frame_scripts));
        }
        Shown::Standing(standing) if !standing.may_take_again() => {
            return Ok(pages.standing(&standing, None));
        }
        Shown::Standing(standing) => standing,
    };
    let score = match launch.launched.line_item {
        Some(_) => what_another_does(&kernel, &admitted.attempt.id, &standing.delivery)
            .await
            .map_err(|error| kernel_failure(pages, &error, Text::AssessmentNotStarted))?,
        None => None,
    };
    let id = random_hex();
    choices::insert(
        &state.pool,
        &id,
        &launch,
        &admitted.attempt.id,
        pages.locale,
    )
    .await
    .map_err(|error| fail("a learner's choice cannot be kept", &error))?;
    Ok(pages.standing(&standing, Some((&id, score))))
}

/// What another attempt after `attempt` does to the score in the gradebook;
/// `None` where the test of `delivery` gives a gradebook no score.
async fn what_another_does(
    kernel: &Client,
    attempt: &AttemptId,
    delivery: &Delivery,
) -> Result<Option<Text>, RequestError> {
    let (result, maximum) = tokio::try_join!(
        kernel.get_result_scores(attempt),
        published_score::load_maximum_of(kernel, delivery),
    )?;
    let text = if result.status == ResultStatus::Final {
        Text::ScoreReplaced
    } else {
        Text::ScoreAwaited
    };
    Ok(maximum.map(|_| text))
}

/// Why a learner's launch has no attempt to show.
#[derive(Debug, Error)]
enum StartError {
    /// The tool's database failed.
    #[error("the database failed")]
    Database(#[from] sqlx::Error),
    /// The kernel refused a request, or it failed.
    #[error("the kernel gives no attempt")]
    Kernel(#[from] RequestError),
}

/// What `admission` admits `candidate`, the learner of `launch`, to, its
/// attempt recorded, and kept with the choice `choice`, if they chose a
/// further attempt by one. The launch is kept in `starts` from before the
/// first request to the kernel until the attempt is recorded, and the score
/// of its result added where the followers may have passed it over; or until
/// the kernel is known to have started none.
async fn start(
    pool: PgPool,
    kernel: Arc<Client>,
    launch: LearnerLaunch,
    candidate: CandidateId,
    choice: Option<String>,
) -> Result<Admitted, StartError> {
    let LearnerLaunch {
        registration_id,
        binding,
        launched,
    } = launch;
    let learner = (&binding.delivery, &candidate);
    let admit = || admission::admit(&kernel, &binding, &candidate, choice.is_some());
    let mut launching = starts::insert(&pool, registration_id, learner, &launched).await?;
    let mut held = None;
    loop {
        let admitted = match held.take() {
            Some(admitted) => admitted,
            None => match admit().await {
                // After any other failure the kernel may have started an attempt.
                Err(error) if error.is_not_carried_out() => {
                    let mut transaction = registration_transaction(&pool, registration_id).await?;
                    starts::end(&mut transaction, launching.start).await?;
                    transaction.commit().await?;
                    return Err(error.into());
                }
                admitted => admitted?,
            },
        };
        let attempt = &admitted.attempt;
        let choice = choice
            .as_deref()
            .filter(|_| matches!(admitted.shown, Shown::Player(_)));
        let recording = recording::record(
            &pool,
            registration_id,
            (&binding.delivery, attempt),
            &launched,
            launching,
            choice,
        )
        .await?;
        match recording {
            Recording::Recorded => return Ok(admitted),
            Recording::LineItemAdded => {
                let result = ResultRevision::load(&kernel, &attempt.id).await?;
                recording::end_with_result(&pool, registration_id, launching, result).await?;
                return Ok(admitted);
            }
            Recording::DeletionRead(deletions) => launching.deletions = deletions,
            Recording::Settled => {
                launching = starts::insert(&pool, registration_id, learner, &launched).await?;
            }
        }
        if is_held(&kernel, &attempt.id).await? {
            held = Some(admitted);
        }
    }
}

/// Whether `kernel` holds `attempt`, which it may have erased or deleted.
async fn is_held(kernel: &Client, attempt: &AttemptId) -> Result<bool, RequestError> {
    match kernel.get_attempt(attempt).await {
        Ok(_) => Ok(true),
        Err(error) if error.is_refused_with(&ProblemCode::NotFound) => Ok(false),
        Err(error) => Err(error),
    }
}

/// The page that shows a user who is not a learner, such as an instructor,
/// the delivery `binding` names, with its review policy, and the link's
/// attempt limit; no attempt is started.
async fn show_details(
    pages: Pages<'_>,
    kernel: &Client,
    binding: &Binding,
) -> Result<Response, Response> {
    let delivery = kernel
        .get_delivery(&binding.delivery)
        .await
        .map_err(|error| kernel_failure(pages, &error, Text::AssessmentNotRead))?;
    Ok(pages.link_details(&delivery, binding.attempt_limit))
}

/// The page for the kernel's refusal of a launch, or its failure, which
/// `unanswered` tells.
fn kernel_failure(pages: Pages<'_>, error: &RequestError, unanswered: Text) -> Response {
    pages.kernel_failure(Step::Launch, error, Text::ChoiceNotHeld, unanswered)
}

/// The deep link the `custom` parameters of a launch name, when they name
/// one. A value that is not a deep link's identifier names none, and the
/// link stays as it is bound.
fn deep_link(custom: &BTreeMap<String, String>) -> Option<DeepLinkId> {
    custom.get(DEEP_LINK_PARAMETER)?.parse().ok()
}

/// The line item a launch lets the tool publish scores to: the `lineitem`
/// of its Assignment and Grade Services claim, `grade_services`, when the
/// claim offers the score scope (Assignment and Grade Services, section
/// 3.1).
fn score_line_item(grade_services: Option<&GradeServices>) -> Option<Url> {
    grade_services
        .filter(|services| services.scope.iter().any(|scope| scope == SCORE_SCOPE))
        .and_then(|services| services.line_item.clone())
}

/// The candidate identifier of the user `subject` of the learning platform
/// `issuer`: the SHA-256 digest, in hexadecimal, of issuer, NUL, subject.
/// NUL occurs in neither value, so the pair is unambiguous. The digest is
/// the same at every launch of the user, 64 characters long where the
/// kernel allows 255, and holds neither value.
pub(crate) fn candidate_identifier(issuer: &str, subject: &str) -> CandidateId {
    let digest = Sha256::new()
        .chain_update(issuer)
        .chain_update([0])
        .chain_update(subject)
        .finalize();
    CandidateId::from(base16ct::lower::encode_string(&digest))
}

/// The origin of `registration`'s authorisation endpoint, for which the
/// tool's page sends its messages to the learning platform's postMessage
/// storage, and from which it takes their answers (LTI postMessage
/// Storage, section 1.1.1.1).
fn platform_origin(registration: &Registration) -> String {
    registration
        .platform
        .authorization_url
        .origin()
        .ascii_serialization()
}

/// Whether a page of the tool sent the request: its `Origin` header, which
/// a browser sends with every `POST` (the Fetch Standard, "append a request
/// `Origin` header") and a page cannot set, is the tool's origin.
fn is_from_tool(urls: &PublicUrls, headers: &HeaderMap) -> bool {
    let tool = urls.launch.origin().ascii_serialization();
    headers
        .get(header::ORIGIN)
        .is_some_and(|origin| origin.as_bytes() == tool.as_bytes())
}

/// The cookie that binds the login `login_state` to the browser for
/// `max_age_seconds`, or forgets it with 0. Over HTTPS it is cross-site
/// (`SameSite=None`, which needs `Secure`) so the learning platform's post
/// carries it, and `Partitioned`, which sends it only where the top-level
/// page is of the site it was set under (Cookies Having Independent
/// Partitioned State, section 2.1). Over HTTP, which only development uses
/// with both on one site, it is `Lax`.
fn state_cookie(urls: &PublicUrls, login_state: &str, max_age_seconds: u64) -> HeaderValue {
    let site = if is_over_https(urls) {
        "SameSite=None; Secure; Partitioned"
    } else {
        "SameSite=Lax"
    };
    let name = state_cookie_name(urls, login_state);
    let cookie = format!("{name}=1; Path=/; Max-Age={max_age_seconds}; HttpOnly; {site}");
    HeaderValue::from_str(&cookie)
        .expect("the cookie is ASCII: the tool issues a state in hexadecimal")
}

/// The name of the cookie of the login `login_state`. Over HTTPS it begins
/// with `__Host-`, which a browser takes from the tool's own host alone, so
/// that no other host of its domain binds a login of its own to the browser.
fn state_cookie_name(urls: &PublicUrls, login_state: &str) -> String {
    let prefix = if is_over_https(urls) { "__Host-" } else { "" };
    format!("{prefix}{STATE_COOKIE}{login_state}")
}

/// Whether browsers reach the tool over HTTPS.
fn is_over_https(urls: &PublicUrls) -> bool {
    urls.launch.scheme() == "https"
}

/// Whether the request carries the cookie of the login `login_state`. A
/// `Cookie` header that is not visible ASCII holds no cookie the tool set.
fn has_state_cookie(urls: &PublicUrls, headers: &HeaderMap, login_state: &str) -> bool {
    let name = state_cookie_name(urls, login_state);
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|cookie| cookie.trim().split_once('='))
        .any(|(cookie, _)| cookie == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An Assignment and Grade Services claim offering `scope` and the line
    /// item `line_item`.
    fn with_grade_services(scope: &str, line_item: Option<&str>) -> GradeServices {
        GradeServices {
            scope: vec![scope.to_owned()],
            line_item: line_item.map(|url| Url::parse(url).expect("a URL")),
        }
    }

    #[test]
    fn scores_go_to_the_line_item_of_a_claim_offering_the_score_scope() {
        let line_item = "https://platform.example/lineitems/7/lineitem";
        assert_eq!(
            score_line_item(Some(&with_grade_services(SCORE_SCOPE, Some(line_item))))
                .map(String::from),
            Some(line_item.to_owned())
        );
    }

    /// lti/score-publication#Claim without the score scope
    /// lti/score-publication#Link without a line item
    #[test]
    fn a_claim_without_the_score_scope_or_a_line_item_names_no_line_item() {
        let line_item_scope = "https://purl.imsglobal.org/spec/lti-ags/scope/lineitem";
        let line_item = "https://platform.example/lineitems/7/lineitem";
        assert_eq!(
            score_line_item(Some(&with_grade_services(line_item_scope, Some(line_item)))),
            None
        );
        assert_eq!(
            score_line_item(Some(&with_grade_services(SCORE_SCOPE, None))),
            None
        );
    }

    /// lti/messages#Cookie of another host of the domain
    #[test]
    fn a_launch_over_https_is_bound_by_a_cookie_of_the_tools_host_alone() {
        let urls = PublicUrls::under(&Url::parse("https://lti.example/tool/").expect("a URL"));
        let holds = |cookie: &str| {
            let cookie = HeaderValue::from_str(cookie).expect("a header value");
            has_state_cookie(
                &urls,
                &HeaderMap::from_iter([(header::COOKIE, cookie)]),
                "0f",
            )
        };

        assert_eq!(
            state_cookie(&urls, "0f", 600),
            "__Host-provatia_lti_state_0f=1; Path=/; Max-Age=600; HttpOnly; SameSite=None; Secure; Partitioned"
        );
        assert!(holds("theme=dark; __Host-provatia_lti_state_0f=1"));
        assert!(!holds("provatia_lti_state_0f=1"));
    }

    /// Every other test of a launch serves the tool over HTTP, and reads the
    /// cookie's name alone.
    #[test]
    fn a_launch_over_http_is_bound_by_a_lax_cookie() {
        let urls = PublicUrls::under(&Url::parse("http://127.0.0.1:8081/").expect("a URL"));
        assert_eq!(
            state_cookie(&urls, "0f", 600),
            "provatia_lti_state_0f=1; Path=/; Max-Age=600; HttpOnly; SameSite=Lax"
        );
    }

    /// lti/launches#Two launches of one learner
    #[test]
    fn a_learners_launches_carry_one_identifier_holding_neither_issuer_nor_subject() {
        let identifier = candidate_identifier("https://platform.example", "a6d5c443");
        assert_eq!(identifier.as_str().len(), 64);
        assert_eq!(
            identifier,
            candidate_identifier("https://platform.example", "a6d5c443")
        );
        assert!(!identifier.as_str().contains("a6d5c443"));
        assert!(!identifier.as_str().contains("platform.example"));
    }

    /// lti/launches#Same subject claim at another issuer
    #[test]
    fn another_issuer_or_subject_gives_another_identifier() {
        let identifier = candidate_identifier("https://platform.example", "a6d5c443");
        assert_ne!(
            identifier,
            candidate_identifier("https://other.example", "a6d5c443")
        );
        assert_ne!(
            identifier,
            candidate_identifier("https://platform.example", "a6d5c444")
        );
        assert_ne!(
            candidate_identifier("https://platform.example/a", "b"),
            candidate_identifier("https://platform.example/", "ab")
        );
    }
}
