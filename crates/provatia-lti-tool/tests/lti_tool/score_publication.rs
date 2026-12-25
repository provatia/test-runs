//! The followers that publish scores, against a stand-in kernel, and what
//! becomes of a score whose publication fails.

use std::collections::HashMap;
use std::future;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use axum::body::Bytes;
use axum::extract::{Path, Query};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect};
use axum::routing::{get, post};
use axum::{Json, Router};
use provatia_kernel_client::{AttemptId, EventPosition};
use provatia_lti_tool::id::RegistrationId;
use provatia_lti_tool::score_publication;
use provatia_lti_tool::score_publication::Unrecorded;
use provatia_lti_tool::score_publication::queue::{self, RETRIES, ResultRevision};
use provatia_lti_tool::state::ToolState;
use provatia_lti_tool_testing::{DEPLOYMENT_ID, Installation};
use provatia_service_testing::{LocalServer, LogCapture, StandIn, free_address};
use reqwest::Url;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::OffsetDateTime;
use tokio::task::JoinHandle;

use crate::support::{
    KERNEL, REFUSED_CREDENTIAL, ResultStatus, UNUSED_CREDENTIAL, command, kernel, kernel_answering,
    kernel_with_status, problem, record_attempt, served_delivery, served_description,
    served_result, stop, update_registration,
};

/// The attempt whose score the tests publish.
const ATTEMPT: &str = "att_01m92qk88xekcvsskd1yrmwf1d";

/// When the kernel recorded the result's change the tests publish:
/// 2026-12-07T10:00:00Z, in seconds since the Unix epoch.
const EVENT_SECONDS: i64 = 1_796_637_600;

/// The time `seconds` after [`EVENT_SECONDS`].
fn event_time(seconds: i64) -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp(EVENT_SECONDS + seconds).expect("a time")
}

/// A tool on the kernel at `kernel` whose learning platform is registered,
/// with [`ATTEMPT`] launched through it with a line item that `line_item`
/// names, or the test learning platform's for `link-1` when `None`, and its
/// score pending.
async fn pending(kernel: &str, line_item: Option<&str>) -> (Installation, RegistrationId) {
    let (tool, registration) = launched(kernel, line_item).await;
    let score = ResultRevision {
        attempt: AttemptId::from(ATTEMPT.to_owned()),
        revision: 1,
        made_at: event_time(0),
    };
    let position = EventPosition::from("1".to_owned());
    queue::update_position(
        &tool.database.pool,
        registration,
        None,
        &position,
        &[score],
        &[],
        &Unrecorded::default(),
    )
    .await
    .expect("the pending score");
    (tool, registration)
}

/// The event of the type `kind` at `position`, with the resource state
/// `state`, as the kernel's log serves it.
fn event(position: &str, kind: &str, state: &Value) -> Value {
    json!({
        "position": position,
        "type": kind,
        "occurred_at": "2026-12-07T10:00:00Z",
        "resource": { "type": "result" },
        "state": state,
    })
}

/// The state of a `candidate.erased` event that names `attempts`.
fn erasure_of(attempts: &[&str]) -> Value {
    json!({ "erasure": "ers_01m92r3fq8e1ab6n6ekr2wq0vd", "attempts": attempts })
}

/// A follower of `registration` in `tool`, until it is aborted.
async fn follow(tool: &Installation, registration: RegistrationId) -> JoinHandle<()> {
    let state = ToolState::load(tool.database.pool.clone(), tool.configuration.clone())
        .await
        .expect("the signing key");
    tokio::spawn(score_publication::follow(state, registration))
}

/// Waits until `holds` does, for at most 10 seconds. What a follower stores or
/// logs announces itself to no one, so it is asked every 10 ms.
async fn until(mut holds: impl AsyncFnMut() -> bool) {
    tokio::time::timeout(Duration::from_secs(10), async {
        while !holds().await {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the follower does so within 10 seconds");
}

/// The position stored for `registration`, if any.
async fn position(tool: &Installation, registration: RegistrationId) -> Option<String> {
    queue::load_position(&tool.database.pool, registration)
        .await
        .expect("the stored position")
        .map(|position| position.as_str().to_owned())
}

/// A tool as [`pending`] gives, with no score pending.
async fn launched(kernel: &str, line_item: Option<&str>) -> (Installation, RegistrationId) {
    let tool = Installation::start(kernel).await;
    let registration = tool.register_platform(UNUSED_CREDENTIAL).await;
    let line_item = line_item.map_or_else(
        || tool.platform.declare_line_item("link-1").to_string(),
        str::to_owned,
    );
    record_attempt(&tool.database.pool, ATTEMPT, "learner-1", Some(&line_item)).await;
    (tool, registration)
}

/// The failures of each pending score: its own, and those of its learning
/// platform that held every score.
const FAILURES: &str = "SELECT failures + coalesce(
        (SELECT failures FROM publication_holds
         WHERE publication_holds.registration_id = pending_scores.registration_id), 0)
    FROM pending_scores";

/// The failures recorded for each pending score of `tool`, once its follower
/// has tried to publish them: once no score is left, or each has failed
/// more than `tried` times. The database notifies no one of a change, so it
/// is read every 10 ms, until a deadline of 10 seconds.
async fn after_publication(
    tool: &Installation,
    registration: RegistrationId,
    tried: i32,
) -> Vec<i32> {
    after_publication_within(tool, registration, tried, Duration::from_secs(10)).await
}

/// [`after_publication`], with the deadline `deadline`.
async fn after_publication_within(
    tool: &Installation,
    registration: RegistrationId,
    tried: i32,
    deadline: Duration,
) -> Vec<i32> {
    let follower = follow(tool, registration).await;
    let failures = failures_after(tool, tried, deadline).await;
    stop(follower).await;
    failures
}

/// [`after_publication`], with the message of the first record of the level
/// `level` about the learning platform of `tool`. The follower goes on until
/// it is written, since it stores a failure before it logs it.
async fn logged_publication(
    logs: &LogCapture,
    tool: &Installation,
    registration: RegistrationId,
    tried: i32,
    level: &str,
) -> (Vec<i32>, String) {
    let follower = follow(tool, registration).await;
    let failures = failures_after(tool, tried, Duration::from_secs(10)).await;
    let record = logs
        .record(|record| record["issuer"] == tool.platform.issuer() && record["level"] == level)
        .await;
    stop(follower).await;
    let message = record["message"].as_str().expect("a message").to_owned();
    (failures, message)
}

/// What [`after_publication`] reads, once the running follower of `tool` has
/// tried, until the deadline `deadline`.
async fn failures_after(tool: &Installation, tried: i32, deadline: Duration) -> Vec<i32> {
    let published = async {
        loop {
            let failures: Vec<i32> = sqlx::query_scalar(FAILURES)
                .fetch_all(&tool.database.pool)
                .await
                .expect("the pending scores");
            if failures.iter().all(|failures| *failures > tried) {
                return failures;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(deadline, published)
        .await
        .unwrap_or_else(|_| panic!("the follower tries to publish within {deadline:?}"))
}

/// Ends the hold on each pending score of `tool`, and on those of its
/// learning platform together, as the wait for the retry passing does: a
/// minute at least, longer than a test may.
async fn end_hold(tool: &Installation) {
    for ended in [
        "UPDATE pending_scores SET retry_at = '-infinity'",
        "UPDATE publication_holds SET held_until = '-infinity'",
    ] {
        sqlx::query(ended)
            .execute(&tool.database.pool)
            .await
            .expect("the hold ends");
    }
}

/// A stand-in score service that answers 503 to its first scores and
/// accepts the later ones.
struct RecoveringScoreService {
    server: LocalServer,
    /// The number of scores received.
    received: Arc<Mutex<usize>>,
    /// The scores accepted, in the order they came.
    accepted: Arc<Mutex<Vec<Value>>>,
}

impl RecoveringScoreService {
    /// A score service at `lineitems/link-1` answering 503 to its first
    /// `failures` scores.
    async fn start(failures: usize) -> Self {
        let received = Arc::new(Mutex::new(0));
        let accepted = Arc::new(Mutex::new(Vec::new()));
        let (count, keep) = (Arc::clone(&received), Arc::clone(&accepted));
        let scores = move |body: Bytes| async move {
            let mut received = count.lock().unwrap_or_else(PoisonError::into_inner);
            *received += 1;
            if *received <= failures {
                return StatusCode::SERVICE_UNAVAILABLE;
            }
            keep.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(serde_json::from_slice(&body).expect("a score"));
            StatusCode::OK
        };
        let server = LocalServer::start(future::ready(
            Router::new().route("/lineitems/link-1/scores", post(scores)),
        ))
        .await;
        Self {
            server,
            received,
            accepted,
        }
    }

    fn url(&self) -> &Url {
        self.server.url()
    }

    fn received(&self) -> usize {
        *self.received.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn accepted(&self) -> Vec<Value> {
        self.accepted
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

#[tokio::test]
async fn a_follower_ends_once_its_learning_platform_is_no_longer_registered() {
    let tool = Installation::start(KERNEL).await;
    let registration = tool.register_platform(UNUSED_CREDENTIAL).await;
    let issuer = tool.platform.issuer();
    command(&tool, &["platform", "remove", "--issuer", &issuer]);
    let state = ToolState::load(tool.database.pool.clone(), tool.configuration.clone())
        .await
        .expect("the signing key");
    // A follower that went on would read the registration again without
    // end.
    tokio::time::timeout(
        Duration::from_secs(10),
        score_publication::follow(state, registration),
    )
    .await
    .expect("a follower that ends");
}

/// The stand-in kernel answers the first read with no event and the
/// position `4`, and keeps the next waiting, as no event comes.
///
/// lti/score-publication#Read past events of other types
#[tokio::test]
async fn a_read_with_no_event_stores_the_position_it_returns_and_reads_after_it() {
    let (sender, mut nexts) = tokio::sync::mpsc::unbounded_channel();
    let events = move |Query(query): Query<Vec<(String, String)>>| {
        let sender = sender.clone();
        async move {
            if let Some((_, after)) = query.iter().find(|(parameter, _)| parameter == "after") {
                sender.send(after.clone()).expect("the test goes on");
                tokio::time::sleep(Duration::from_secs(55)).await;
            }
            Json(json!({ "data": [], "position": "4" }))
        }
    };
    let kernel = LocalServer::start(future::ready(
        Router::new().route("/v1/events", get(events)),
    ))
    .await;
    let tool = Installation::start(kernel.url().as_str()).await;
    let registration = tool.register_platform(UNUSED_CREDENTIAL).await;
    let follower = follow(&tool, registration).await;
    let next = tokio::time::timeout(Duration::from_secs(10), nexts.recv()).await;
    stop(follower).await;
    assert_eq!(
        next.expect("a next read within 10 seconds").as_deref(),
        Some("4")
    );
    assert_eq!(position(&tool, registration).await.as_deref(), Some("4"));
}

#[tokio::test]
async fn a_published_score_is_recorded_and_no_longer_pending() {
    let kernel = kernel(StatusCode::OK, 2.0, 3.0).await;
    let (tool, registration) = pending(kernel.url().as_str(), None).await;
    assert_eq!(
        after_publication(&tool, registration, 0).await,
        Vec::<i32>::new()
    );
    let scores = tool.platform.scores("link-1");
    assert_eq!(
        scores
            .iter()
            .map(|score| (&score["scoreGiven"], &score["scoreMaximum"]))
            .collect::<Vec<_>>(),
        [(&json!(2.0), &json!(3.0))]
    );
}

/// lti/score-publication#Result awaiting external scoring
#[tokio::test]
async fn a_result_created_awaiting_external_scoring_is_published_pending_manual_grading() {
    let created = event(
        "1",
        "result.created",
        &json!({ "attempt": ATTEMPT, "status": "pending_external_scoring", "revision": 1 }),
    );
    let kernel = kernel_with_status(
        StatusCode::OK,
        "pending_external_scoring",
        2.0,
        3.0,
        vec![created],
    )
    .await;
    let (tool, registration) = launched(kernel.url().as_str(), None).await;
    let follower = follow(&tool, registration).await;
    let scores = tokio::time::timeout(
        Duration::from_secs(10),
        tool.platform.wait_for_scores("link-1", 1),
    )
    .await
    .expect("the score is published within 10 seconds");
    stop(follower).await;
    assert_eq!(
        scores
            .iter()
            .map(|score| (&score["scoreGiven"], &score["gradingProgress"]))
            .collect::<Vec<_>>(),
        [(&json!(2.0), &json!("PendingManual"))]
    );
    let first_read = kernel
        .event_reads
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .first()
        .map(|read| read.types.clone())
        .expect("a read of the event log");
    assert!(
        first_read.split(',').any(|types| types == "result.created"),
        "{first_read}"
    );
}

/// lti/score-publication#Kernel temporarily unavailable
#[tokio::test]
async fn a_score_whose_result_the_kernel_cannot_serve_now_is_published_after_the_retry() {
    let result_status = ResultStatus::new(Mutex::new(StatusCode::SERVICE_UNAVAILABLE));
    let kernel = kernel_answering(Arc::clone(&result_status), "final", 2.0, 3.0, Vec::new()).await;
    let (tool, registration) = pending(kernel.url().as_str(), None).await;
    assert_eq!(after_publication(&tool, registration, 0).await, [1]);
    assert_eq!(tool.platform.scores("link-1"), Vec::<Value>::new());
    *result_status.lock().unwrap_or_else(PoisonError::into_inner) = StatusCode::OK;
    end_hold(&tool).await;
    assert_eq!(
        after_publication(&tool, registration, 1).await,
        Vec::<i32>::new()
    );
    assert_eq!(
        tool.platform
            .scores("link-1")
            .iter()
            .map(|score| (&score["scoreGiven"], &score["scoreMaximum"]))
            .collect::<Vec<_>>(),
        [(&json!(2.0), &json!(3.0))]
    );
}

/// lti/score-publication#Attempt erased before publication
#[tokio::test]
async fn a_score_of_an_attempt_the_kernel_has_no_result_of_is_deleted_with_a_warning() {
    let logs = LogCapture::start();
    let kernel = kernel(StatusCode::NOT_FOUND, 2.0, 3.0).await;
    let (tool, registration) = pending(kernel.url().as_str(), None).await;
    let (failures, message) = logged_publication(&logs, &tool, registration, 0, "warning").await;
    assert_eq!(failures, Vec::<i32>::new());
    assert_eq!(tool.platform.scores("link-1"), Vec::<Value>::new());
    assert_eq!(message, "a score is refused and not published");
}

/// lti/score-publication#Score refused by the learning platform
#[tokio::test]
async fn a_score_the_score_service_refuses_is_deleted_with_a_warning() {
    let logs = LogCapture::start();
    let kernel = kernel(StatusCode::OK, 2.0, 3.0).await;
    let score_service = StandIn::start(StatusCode::BAD_REQUEST, "text/plain", "").await;
    let line_item = score_service.url().join("lineitems/link-1").expect("a URL");
    let (tool, registration) = pending(kernel.url().as_str(), Some(line_item.as_str())).await;
    let (failures, message) = logged_publication(&logs, &tool, registration, 0, "warning").await;
    assert_eq!(failures, Vec::<i32>::new());
    assert_eq!(score_service.bodies("/lineitems/link-1/scores").len(), 1);
    assert_eq!(message, "a score is refused and not published");
}

/// lti/score-publication#Score service that takes no access token
#[tokio::test]
async fn a_score_whose_access_token_the_score_service_refuses_stays_pending_with_an_error() {
    let logs = LogCapture::start();
    let kernel = kernel(StatusCode::OK, 2.0, 3.0).await;
    for refusal in [StatusCode::UNAUTHORIZED, StatusCode::FORBIDDEN] {
        let score_service = StandIn::start(refusal, "text/plain", "").await;
        let line_item = score_service.url().join("lineitems/link-1").expect("a URL");
        let (tool, registration) = pending(kernel.url().as_str(), Some(line_item.as_str())).await;
        let (failures, message) = logged_publication(&logs, &tool, registration, 0, "error").await;
        assert_eq!(failures, [1], "{refusal}");
        assert_eq!(message, "a score cannot be published now; it is retried");
    }
}

/// services/operations#Score service that redirects
#[tokio::test]
async fn a_score_the_score_service_redirects_stays_pending_with_an_error() {
    let logs = LogCapture::start();
    let kernel = kernel(StatusCode::OK, 2.0, 3.0).await;
    // As a learning platform that sends whoever has no session to its
    // sign-in page, which answers any request with 200.
    let score_service = LocalServer::start(future::ready(
        Router::new()
            .route("/sign-in", get(|| async { "Sign in" }))
            .fallback(|| async { Redirect::to("/sign-in") }),
    ))
    .await;
    let line_item = score_service.url().join("lineitems/link-1").expect("a URL");
    let (tool, registration) = pending(kernel.url().as_str(), Some(line_item.as_str())).await;
    let (failures, message) = logged_publication(&logs, &tool, registration, 0, "error").await;
    assert_eq!(failures, [1]);
    assert_eq!(message, "a score cannot be published now; it is retried");
}

/// lti/score-publication#Score service unavailable
#[tokio::test]
async fn a_score_the_score_service_cannot_take_now_stays_pending_with_a_warning() {
    let logs = LogCapture::start();
    let kernel = kernel(StatusCode::OK, 2.0, 3.0).await;
    let score_service = StandIn::start(StatusCode::SERVICE_UNAVAILABLE, "text/plain", "").await;
    let line_item = score_service.url().join("lineitems/link-1").expect("a URL");
    let (tool, registration) = pending(kernel.url().as_str(), Some(line_item.as_str())).await;
    let (failures, message) = logged_publication(&logs, &tool, registration, 0, "warning").await;
    assert_eq!(failures, [1]);
    assert_eq!(score_service.bodies("/lineitems/link-1/scores").len(), 1);
    assert_eq!(message, "a score cannot be published now; it is retried");
}

/// lti/score-publication#Learning platform temporarily unavailable
#[tokio::test]
async fn a_score_the_score_service_takes_after_four_failures_is_sent_again_on_the_schedule() {
    let kernel = kernel(StatusCode::OK, 2.0, 3.0).await;
    let score_service = RecoveringScoreService::start(4).await;
    let line_item = score_service.url().join("lineitems/link-1").expect("a URL");
    let (tool, registration) = pending(kernel.url().as_str(), Some(line_item.as_str())).await;
    let mut holds = Vec::new();
    for tried in 0..4 {
        assert_eq!(
            after_publication(&tool, registration, tried).await,
            [tried + 1]
        );
        let held: f64 = sqlx::query_scalar(
            "SELECT round(extract(epoch FROM retry_at - now()) / 60)::float8 FROM pending_scores",
        )
        .fetch_one(&tool.database.pool)
        .await
        .expect("the hold is read");
        holds.push(held);
        end_hold(&tool).await;
    }
    assert_eq!(holds, [1.0, 2.0, 4.0, 8.0]);
    assert_eq!(
        after_publication(&tool, registration, 4).await,
        Vec::<i32>::new()
    );
    assert_eq!(score_service.received(), 5);
    assert_eq!(
        score_service
            .accepted()
            .iter()
            .map(|score| (&score["scoreGiven"], &score["scoreMaximum"]))
            .collect::<Vec<_>>(),
        [(&json!(2.0), &json!(3.0))]
    );
}

/// A follower whose read of the event log waits for its whole 55 seconds
/// sends, meanwhile, the score whose retry and the hold on whose learning
/// platform end. The waits are of 2 seconds in place of the minutes of the
/// schedule, which are longer than a test may wait.
///
/// lti/score-publication#Learning platform temporarily unavailable
/// lti/score-publication#Learning platform that does not answer
#[tokio::test]
async fn a_score_is_sent_again_when_its_wait_ends_though_no_event_comes() {
    let kernel = kernel(StatusCode::OK, 2.0, 3.0).await;
    let (tool, registration) = pending(kernel.url().as_str(), None).await;
    let pool = &tool.database.pool;
    for held in [
        "UPDATE pending_scores SET failures = 1, first_failed_at = now(),
             retry_at = now() + interval '2 seconds'",
        "INSERT INTO publication_holds
             SELECT registration_id, now() + interval '4 seconds', 1 FROM registrations",
    ] {
        sqlx::query(held)
            .execute(pool)
            .await
            .expect("the score held back");
    }
    let follower = follow(&tool, registration).await;
    let began = Instant::now();
    until(async || !tool.platform.scores("link-1").is_empty()).await;
    stop(follower).await;
    let elapsed = began.elapsed();
    assert!(elapsed >= Duration::from_secs(3), "sent after {elapsed:?}");
}

/// lti/score-publication#Learning platform down for a week
#[tokio::test]
async fn a_score_whose_score_service_fails_for_a_week_is_deleted_with_an_error() {
    let logs = LogCapture::start();
    let kernel = kernel(StatusCode::OK, 2.0, 3.0).await;
    let score_service = StandIn::start(StatusCode::SERVICE_UNAVAILABLE, "text/plain", "").await;
    let line_item = score_service.url().join("lineitems/link-1").expect("a URL");
    let (tool, registration) = pending(kernel.url().as_str(), Some(line_item.as_str())).await;
    assert_eq!(after_publication(&tool, registration, 0).await, [1]);
    // A week of failures is longer than a test may wait.
    sqlx::query(
        "UPDATE pending_scores
         SET first_failed_at = now() - interval '7 days', retry_at = '-infinity'",
    )
    .execute(&tool.database.pool)
    .await
    .expect("a week of failures passes");
    let (failures, message) = logged_publication(&logs, &tool, registration, 1, "error").await;
    assert_eq!(failures, Vec::<i32>::new());
    assert_eq!(score_service.bodies("/lineitems/link-1/scores").len(), 2);
    assert_eq!(
        message,
        "a score is not published: its publication failed for 7 days"
    );
}

/// services/operations#Score service that accepts no connection
#[tokio::test]
async fn a_score_service_that_accepts_no_connection_fails_after_10_seconds_and_the_score_waits() {
    let kernel = kernel(StatusCode::OK, 2.0, 3.0).await;
    // The system accepts TCP connections into the listener's backlog, and
    // nothing answers the TLS handshake, so an HTTPS connection to it is never
    // made.
    let silent = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let address = silent.local_addr().expect("the listener's address");
    let line_item = format!("https://{address}/lineitems/link-1");
    let (tool, registration) = pending(kernel.url().as_str(), Some(&line_item)).await;
    let started = Instant::now();
    let failures = after_publication_within(&tool, registration, 0, Duration::from_secs(20)).await;
    let elapsed = started.elapsed();
    assert_eq!(failures, [1]);
    assert!(
        (Duration::from_secs(10)..Duration::from_secs(20)).contains(&elapsed),
        "the connection was given up after {elapsed:?}"
    );
}

/// The attempts of 20 learners, each with a score waiting in `tool` for the
/// learning platform registered, for a line item at `address`, where nothing
/// is served.
async fn wait_for(tool: &Installation, address: SocketAddr) {
    // A launch needs a kernel and the player's bundle, which this suite runs without.
    for statement in [
        "WITH launched AS (
             INSERT INTO attempts (attempt_id, registration_id, subject, created_at)
             SELECT 'att_' || number, registration_id, 'learner-' || number, now()
             FROM registrations, generate_series(2, 21) AS number
             RETURNING attempt_id, registration_id
         )
         INSERT INTO attempt_line_items (attempt_id, line_item, registration_id, deployment_id)
         SELECT attempt_id, $1, registration_id, 'deployment-1' FROM launched",
        "INSERT INTO pending_scores (registration_id, deployment_id, line_item, subject, attempt_id, occurred_at)
         SELECT registration_id, 'deployment-1', $1, 'learner-' || number, 'att_' || number, now()
         FROM registrations, generate_series(2, 21) AS number",
    ] {
        sqlx::query(statement)
            .bind(format!("http://{address}/lineitems/link-1"))
            .execute(&tool.database.pool)
            .await
            .expect("the scores wait");
    }
}

/// Runs a follower of `registration` in `tool` until `logged` holds: what a
/// follower logs of a failure follows what it stores of it.
async fn follow_until(
    tool: &Installation,
    registration: RegistrationId,
    logged: impl Fn() -> bool,
) {
    let follower = follow(tool, registration).await;
    until(async || logged()).await;
    stop(follower).await;
}

/// lti/score-publication#Learning platform that does not answer
#[tokio::test]
async fn a_learning_platform_that_does_not_answer_is_asked_for_one_of_its_scores_a_wait() {
    let logs = LogCapture::start();
    let kernel = kernel(StatusCode::OK, 2.0, 3.0).await;
    let (tool, registration) = launched(kernel.url().as_str(), None).await;
    wait_for(&tool, free_address()).await;
    let pool = &tool.database.pool;
    let issuer = tool.platform.issuer();
    let records = || logs.records(|record| record["issuer"] == issuer.as_str());
    let mut holds = Vec::new();
    for tried in 1..=4 {
        follow_until(&tool, registration, || records().len() == tried).await;
        let (minutes, waiting): (f64, i64) = sqlx::query_as(
            "SELECT round(extract(epoch FROM held_until - now()) / 60)::float8,
                    (SELECT count(*) FROM pending_scores WHERE first_failed_at IS NOT NULL)
             FROM publication_holds",
        )
        .fetch_one(pool)
        .await
        .expect("the hold is read");
        holds.push(minutes);
        assert_eq!(waiting, 20, "every score waits");
        end_hold(&tool).await;
    }
    assert_eq!(holds, [1.0, 2.0, 4.0, 8.0]);
    assert_eq!(kernel.count("result"), 4, "one score is tried each time");
    let records = records();
    assert_eq!(records.len(), 4, "{records:?}");
    assert!(records.iter().all(|record| {
        record["level"] == "warning"
            && record["message"]
                == "the scores of a learning platform cannot be published now; they are retried"
    }));
}

/// A learning platform that answered no publication for a week loses every
/// score that waited so long, tried or not, and no other.
///
/// lti/score-publication#Learning platform down for a week
#[tokio::test]
async fn the_scores_of_a_learning_platform_that_does_not_answer_for_a_week_are_deleted() {
    let logs = LogCapture::start();
    let kernel = kernel(StatusCode::OK, 2.0, 3.0).await;
    let (tool, registration) = launched(kernel.url().as_str(), None).await;
    wait_for(&tool, free_address()).await;
    let pool = &tool.database.pool;
    after_publication(&tool, registration, 0).await;
    let failed: i64 =
        sqlx::query_scalar("SELECT count(*) FROM pending_scores WHERE first_failed_at IS NOT NULL")
            .fetch_one(pool)
            .await
            .expect("the scores are counted");
    assert_eq!(failed, 20, "the failure is the first of every score");
    // A week of failures is longer than a test may wait.
    sqlx::query(
        "UPDATE pending_scores SET first_failed_at = now() - interval '7 days'
         WHERE attempt_id <> 'att_21'",
    )
    .execute(pool)
    .await
    .expect("a week of failures passes");
    end_hold(&tool).await;
    let issuer = tool.platform.issuer();
    follow_until(&tool, registration, || {
        let given_up = logs.records(|record| {
            record["issuer"] == issuer.as_str()
                && record["message"]
                    == "a score is not published: its publication failed for 7 days"
        });
        given_up.len() == 19
    })
    .await;
    let left: Vec<String> = sqlx::query_scalar("SELECT attempt_id FROM pending_scores")
        .fetch_all(pool)
        .await
        .expect("the scores left");
    assert_eq!(left, ["att_21"]);
}

/// A learning platform that is down for months, as learners' attempts go on
/// ending, is held an hour each time, however often it was.
#[tokio::test]
async fn a_learning_platform_held_two_thousand_times_is_held_for_an_hour_again() {
    let kernel = kernel(StatusCode::OK, 2.0, 3.0).await;
    let (tool, registration) = launched(kernel.url().as_str(), None).await;
    wait_for(&tool, free_address()).await;
    let pool = &tool.database.pool;
    // Two thousand holds of an hour are longer than a test may wait.
    sqlx::query(
        "INSERT INTO publication_holds SELECT registration_id, '-infinity', 2000 FROM registrations",
    )
    .execute(pool)
    .await
    .expect("earlier holds ended");
    after_publication(&tool, registration, 2000).await;
    let minutes: f64 = sqlx::query_scalar(
        "SELECT round(extract(epoch FROM held_until - now()) / 60)::float8 FROM publication_holds",
    )
    .fetch_one(pool)
    .await
    .expect("the hold is read");
    assert_eq!(minutes, 60.0);
}

/// A line item at an address where nothing answers holds the scores of its
/// learning platform once, and the score tried next is another one, which the
/// learning platform takes.
#[tokio::test]
async fn one_line_item_that_does_not_answer_keeps_back_no_other_after_the_first_wait() {
    let kernel = kernel(StatusCode::OK, 2.0, 3.0).await;
    let line_item = format!("http://{}/lineitems/link-1", free_address());
    let (tool, registration) = pending(kernel.url().as_str(), Some(&line_item)).await;
    let pool = &tool.database.pool;
    let answering = tool.platform.declare_line_item("link-2").to_string();
    record_attempt(pool, "att_2", "learner-2", Some(&answering)).await;
    sqlx::query(
        "INSERT INTO pending_scores
             (registration_id, deployment_id, line_item, subject, attempt_id, occurred_at)
         SELECT given.registration_id, deployment_id, line_item, subject, attempt_id, now()
         FROM attempt_line_items AS given JOIN attempts USING (attempt_id)
         WHERE attempt_id = 'att_2'",
    )
    .execute(pool)
    .await
    .expect("another score waits");
    assert_eq!(after_publication(&tool, registration, 0).await, [1, 1]);
    assert_eq!(tool.platform.scores("link-2").len(), 0);
    // The wait of the learning platform's scores alone passes: a minute,
    // longer than a test may.
    sqlx::query("UPDATE publication_holds SET held_until = '-infinity'")
        .execute(pool)
        .await
        .expect("the hold ends");
    let follower = follow(&tool, registration).await;
    let scores = tokio::time::timeout(
        Duration::from_secs(10),
        tool.platform.wait_for_scores("link-2", 1),
    )
    .await;
    stop(follower).await;
    assert_eq!(scores.expect("the other score is published").len(), 1);
}

/// A publication answered ends the hold, and the next failure waits for the
/// first wait again.
#[tokio::test]
async fn an_answer_of_the_learning_platform_ends_the_hold_on_its_scores() {
    let kernel = kernel(StatusCode::OK, 2.0, 3.0).await;
    let (tool, registration) = pending(kernel.url().as_str(), None).await;
    let pool = &tool.database.pool;
    // Five failures, each with a longer wait, take longer than a test may.
    sqlx::query(
        "INSERT INTO publication_holds SELECT registration_id, '-infinity', 5 FROM registrations",
    )
    .execute(pool)
    .await
    .expect("an earlier hold ended");
    assert_eq!(
        after_publication(&tool, registration, 5).await,
        Vec::<i32>::new()
    );
    assert_eq!(tool.platform.scores("link-1").len(), 1);
    let holds: i64 = sqlx::query_scalar("SELECT count(*) FROM publication_holds")
        .fetch_one(pool)
        .await
        .expect("the holds are counted");
    assert_eq!(holds, 0);
}

/// lti/score-publication#Access token refused
#[tokio::test]
async fn a_score_whose_access_token_is_refused_stays_pending_with_an_error() {
    let logs = LogCapture::start();
    let kernel = kernel(StatusCode::OK, 2.0, 3.0).await;
    let token_endpoint = StandIn::start(StatusCode::UNAUTHORIZED, "text/plain", "").await;
    let (tool, registration) = pending(kernel.url().as_str(), None).await;
    let token_url = token_endpoint.url().join("token").expect("a URL");
    update_registration(&tool, "--token-url", token_url.as_str());
    let (failures, message) = logged_publication(&logs, &tool, registration, 0, "error").await;
    assert_eq!(failures, [1]);
    assert_eq!(token_endpoint.requests(), ["/token"]);
    assert_eq!(tool.platform.scores("link-1"), Vec::<Value>::new());
    let held: bool = sqlx::query_scalar("SELECT held_until > now() FROM publication_holds")
        .fetch_one(&tool.database.pool)
        .await
        .expect("the hold is read");
    assert!(held, "the score is retried on the schedule");
    assert_eq!(
        message,
        "the scores of a learning platform cannot be published now; they are retried"
    );
}

/// lti/score-publication#Token endpoint unavailable
#[tokio::test]
async fn a_score_whose_token_endpoint_is_unavailable_stays_pending_with_a_warning() {
    let logs = LogCapture::start();
    let kernel = kernel(StatusCode::OK, 2.0, 3.0).await;
    let token_endpoint = StandIn::start(StatusCode::SERVICE_UNAVAILABLE, "text/plain", "").await;
    let (tool, registration) = pending(kernel.url().as_str(), None).await;
    let token_url = token_endpoint.url().join("token").expect("a URL");
    update_registration(&tool, "--token-url", token_url.as_str());
    let (failures, message) = logged_publication(&logs, &tool, registration, 0, "warning").await;
    assert_eq!(failures, [1]);
    assert_eq!(token_endpoint.requests(), ["/token"]);
    assert_eq!(tool.platform.scores("link-1"), Vec::<Value>::new());
    assert_eq!(
        message,
        "the scores of a learning platform cannot be published now; they are retried"
    );
}

/// lti/score-publication#API credential revoked
#[tokio::test]
async fn a_score_whose_result_the_kernel_refuses_the_credential_for_stays_pending_with_an_error() {
    let logs = LogCapture::start();
    let kernel = kernel(StatusCode::UNAUTHORIZED, 2.0, 3.0).await;
    let (tool, registration) = pending(kernel.url().as_str(), None).await;
    let (failures, message) = logged_publication(&logs, &tool, registration, 0, "error").await;
    assert_eq!(failures, [1]);
    assert_eq!(tool.platform.scores("link-1"), Vec::<Value>::new());
    let held: bool = sqlx::query_scalar("SELECT held_until > now() FROM publication_holds")
        .fetch_one(&tool.database.pool)
        .await
        .expect("the hold is read");
    assert!(held, "the score is retried on the schedule");
    assert_eq!(
        message,
        "the scores of a learning platform cannot be published now; they are retried"
    );
}

/// lti/score-publication#Score that waits through a suspension
#[tokio::test]
async fn a_score_that_failed_a_week_ago_waits_for_the_end_of_its_tenant_s_suspension() {
    let logs = LogCapture::start();
    let status = ResultStatus::new(Mutex::new(StatusCode::FORBIDDEN));
    let kernel = kernel_answering(Arc::clone(&status), "final", 2.0, 3.0, Vec::new()).await;
    let (tool, registration) = pending(kernel.url().as_str(), None).await;
    let pool = &tool.database.pool;
    // A suspension of a week is longer than a test may wait.
    sqlx::query(
        "UPDATE pending_scores SET failures = 1, first_failed_at = now() - interval '8 days'",
    )
    .execute(pool)
    .await
    .expect("a failure before the suspension");

    let follower = follow(&tool, registration).await;
    until(async || {
        let as_new = "SELECT count(*) FROM pending_scores WHERE failures = 0
                          AND first_failed_at IS NULL AND claimed_until < now()";
        let kept: i64 = sqlx::query_scalar(as_new)
            .fetch_one(pool)
            .await
            .expect("the scores are counted");
        kept == 1
    })
    .await;
    // Once the event log is refused too, which is then read again soon.
    let issuer = tool.platform.issuer();
    logs.record(|record| record["issuer"] == issuer.as_str())
        .await;
    *status.lock().unwrap_or_else(PoisonError::into_inner) = StatusCode::OK;

    let published = tool.platform.wait_for_scores("link-1", 1);
    let scores = tokio::time::timeout(Duration::from_secs(30), published).await;
    stop(follower).await;
    assert_eq!(scores.expect("the score is published").len(), 1);
}

/// lti/score-publication#No alarm for a suspended tenant
#[tokio::test]
async fn a_suspension_is_logged_once_and_without_an_alarm() {
    let logs = LogCapture::start();
    let kernel = kernel(StatusCode::FORBIDDEN, 2.0, 3.0).await;
    let (tool, registration) = pending(kernel.url().as_str(), None).await;

    let follower = follow(&tool, registration).await;
    until(async || {
        let reads = kernel.event_reads.lock();
        reads.unwrap_or_else(PoisonError::into_inner).len() == 2 && kernel.count("result") == 2
    })
    .await;
    stop(follower).await;

    let issuer = tool.platform.issuer();
    let records = logs.records(|record| record["issuer"] == issuer.as_str());
    let messages: Vec<_> = records
        .iter()
        .map(|record| (&record["level"], &record["message"]))
        .collect();
    assert_eq!(
        messages,
        [(
            &json!("info"),
            &json!(
                "the tenant is suspended in the kernel; its scores are published once it is reinstated"
            )
        )]
    );
}

/// lti/score-publication#Negative test score
#[tokio::test]
async fn a_negative_score_is_published_as_0() {
    let kernel = kernel(StatusCode::OK, -2.0, 10.0).await;
    let (tool, registration) = pending(kernel.url().as_str(), None).await;
    assert_eq!(
        after_publication(&tool, registration, 0).await,
        Vec::<i32>::new()
    );
    let scores = tool.platform.scores("link-1");
    assert_eq!(
        scores
            .iter()
            .map(|score| (&score["scoreGiven"], &score["scoreMaximum"]))
            .collect::<Vec<_>>(),
        [(&json!(0.0), &json!(10.0))]
    );
}

#[tokio::test]
async fn no_score_is_published_for_a_test_whose_maximum_is_0() {
    let kernel = kernel(StatusCode::OK, 0.0, 0.0).await;
    let (tool, registration) = pending(kernel.url().as_str(), None).await;
    assert_eq!(
        after_publication(&tool, registration, 0).await,
        Vec::<i32>::new()
    );
    assert_eq!(tool.platform.scores("link-1"), Vec::<Value>::new());
}

/// lti/score-publication#Later score while one waits
#[tokio::test]
async fn a_later_score_replaces_one_waiting_for_its_retry() {
    // The kernel's result is the rescored one.
    let kernel = kernel(StatusCode::OK, 9.0, 10.0).await;
    let (tool, registration) = pending(kernel.url().as_str(), None).await;
    let pool = &tool.database.pool;
    // What a publication answered 503 leaves: the score held back for its
    // retry.
    let waiting = queue::update_claim(pool, registration, Duration::from_mins(5))
        .await
        .expect("the database answers")
        .expect("the score of 8");
    queue::update_failure(pool, &waiting, &RETRIES)
        .await
        .expect("the database answers");
    let rescored = ResultRevision {
        attempt: AttemptId::from(ATTEMPT.to_owned()),
        revision: 2,
        made_at: event_time(60),
    };
    queue::update_position(
        pool,
        registration,
        Some(&EventPosition::from("1".to_owned())),
        &EventPosition::from("2".to_owned()),
        &[rescored],
        &[],
        &Unrecorded::default(),
    )
    .await
    .expect("the database answers");
    assert_eq!(
        after_publication(&tool, registration, 0).await,
        Vec::<i32>::new()
    );
    assert_eq!(
        tool.platform
            .scores("link-1")
            .iter()
            .map(|score| (&score["scoreGiven"], &score["timestamp"]))
            .collect::<Vec<_>>(),
        [(&json!(9.0), &json!("2026-12-07T10:01:00.000Z"))]
    );
}

/// The attempt was launched through a second link as well, before its result
/// was revised.
///
/// lti/score-publication#Result revised after launches through two links
/// lti/score-publication#One of two line items deleted
#[tokio::test]
async fn a_result_goes_to_each_line_item_of_its_attempt_that_the_learning_platform_holds() {
    for is_held in [true, false] {
        let kernel = kernel(StatusCode::OK, 2.0, 3.0).await;
        let tool = Installation::start(kernel.url().as_str()).await;
        let registration = tool.register_platform(UNUSED_CREDENTIAL).await;
        let pool = &tool.database.pool;
        let line_item = if is_held {
            tool.platform.declare_line_item("link-1")
        } else {
            tool.platform.line_item_url("link-1")
        };
        record_attempt(pool, ATTEMPT, "learner-1", Some(line_item.as_str())).await;
        // A launch needs a kernel and the player's bundle, which this suite runs without.
        sqlx::query(
            "INSERT INTO attempt_line_items (attempt_id, line_item, registration_id, deployment_id)
             SELECT attempt_id, $1, registration_id, deployment_id FROM attempt_line_items",
        )
        .bind(tool.platform.declare_line_item("link-2").as_str())
        .execute(pool)
        .await
        .expect("the second link's line item");
        let revised = ResultRevision {
            attempt: AttemptId::from(ATTEMPT.to_owned()),
            revision: 2,
            made_at: event_time(0),
        };
        let position = EventPosition::from("1".to_owned());
        let unrecorded = Unrecorded::default();
        queue::update_position(
            pool,
            registration,
            None,
            &position,
            &[revised],
            &[],
            &unrecorded,
        )
        .await
        .expect("the pending scores");
        assert_eq!(
            after_publication(&tool, registration, 0).await,
            Vec::<i32>::new()
        );
        let scores = ["link-1", "link-2"].map(|link| tool.platform.scores(link).len());
        assert_eq!(scores, [usize::from(is_held), 1]);
    }
}

/// lti/score-publication#Score sent again after a failure
#[tokio::test]
async fn a_score_sent_again_after_a_failure_carries_a_later_timestamp() {
    let kernel = kernel(StatusCode::OK, 2.0, 3.0).await;
    let score_service = StandIn::start(StatusCode::SERVICE_UNAVAILABLE, "text/plain", "").await;
    let line_item = score_service.url().join("lineitems/link-1").expect("a URL");
    let (tool, registration) = pending(kernel.url().as_str(), Some(line_item.as_str())).await;
    assert_eq!(after_publication(&tool, registration, 0).await, [1]);
    end_hold(&tool).await;
    assert_eq!(after_publication(&tool, registration, 1).await, [2]);
    let timestamps: Vec<Value> = score_service
        .bodies("/lineitems/link-1/scores")
        .iter()
        .map(|body| serde_json::from_slice::<Value>(body).expect("a score")["timestamp"].clone())
        .collect();
    assert_eq!(
        timestamps,
        [
            json!("2026-12-07T10:00:00.000Z"),
            json!("2026-12-07T10:00:01.000Z")
        ]
    );
}

/// lti/score-publication#Score sent again after a stop
#[tokio::test]
async fn a_score_sent_again_after_a_stop_carries_a_later_timestamp() {
    let kernel = kernel(StatusCode::OK, 2.0, 3.0).await;
    let (tool, registration) = pending(kernel.url().as_str(), None).await;
    // What an instance that sent the score and stopped before deleting it
    // leaves, which no request can make it do: the timestamp it sent, and
    // the score pending.
    sqlx::query("UPDATE attempt_line_items SET sent_at = scored_at")
        .execute(&tool.database.pool)
        .await
        .expect("the timestamp sent");
    assert_eq!(
        after_publication(&tool, registration, 0).await,
        Vec::<i32>::new()
    );
    assert_eq!(
        tool.platform
            .scores("link-1")
            .iter()
            .map(|score| &score["timestamp"])
            .collect::<Vec<_>>(),
        [&json!("2026-12-07T10:00:01.000Z")]
    );
}

/// lti/score-publication#Result revised within a second
#[tokio::test]
async fn a_score_of_a_revision_within_a_second_carries_a_timestamp_of_the_next() {
    let kernel = kernel(StatusCode::OK, 2.0, 3.0).await;
    let (tool, registration) = pending(kernel.url().as_str(), None).await;
    // The timestamp of the score sent before the revision, whose events the
    // stand-in kernel records at whole seconds alone.
    sqlx::query(
        "WITH revised AS (UPDATE pending_scores
                          SET occurred_at = occurred_at + interval '400 milliseconds')
         UPDATE attempt_line_items SET sent_at = scored_at",
    )
    .execute(&tool.database.pool)
    .await
    .expect("the timestamp sent");
    after_publication(&tool, registration, 0).await;
    assert_eq!(
        tool.platform.scores("link-1")[0]["timestamp"],
        "2026-12-07T10:00:01.000Z"
    );
}

#[tokio::test]
async fn a_score_carries_a_later_timestamp_than_that_of_the_learners_other_attempt() {
    let kernel = kernel(StatusCode::OK, 2.0, 3.0).await;
    let (tool, registration) = pending(kernel.url().as_str(), None).await;
    // A launch needs a kernel and the player's bundle, which this suite runs without.
    for statement in [
        "INSERT INTO attempts (attempt_id, registration_id, subject, created_at)
         SELECT 'att_other', registration_id, subject, now() FROM attempts",
        "INSERT INTO attempt_line_items
             (attempt_id, line_item, registration_id, deployment_id, sent_at)
         SELECT 'att_other', line_item, registration_id, deployment_id, scored_at
         FROM attempt_line_items",
    ] {
        sqlx::query(statement)
            .execute(&tool.database.pool)
            .await
            .expect("the other attempt, whose score was sent");
    }
    after_publication(&tool, registration, 0).await;
    assert_eq!(
        tool.platform.scores("link-1")[0]["timestamp"],
        "2026-12-07T10:00:01.000Z"
    );
}

/// lti/personal-data#Candidate erased
#[tokio::test]
async fn an_erasure_read_from_the_log_deletes_its_attempt_with_its_score_and_timestamp() {
    let erased = event("1", "candidate.erased", &erasure_of(&[ATTEMPT]));
    let kernel = kernel_with_status(StatusCode::NOT_FOUND, "final", 2.0, 3.0, vec![erased]).await;
    let (tool, registration) = launched(kernel.url().as_str(), None).await;
    let pool = &tool.database.pool;
    // What an earlier read and a failed publication leave: the score
    // waiting for its retry, and the timestamp it was sent with. Both need
    // a launch, which needs a kernel and the player's bundle that this suite
    // runs without.
    sqlx::query(
        "INSERT INTO pending_scores
             (registration_id, deployment_id, line_item, subject, attempt_id, occurred_at, retry_at)
         SELECT given.registration_id, deployment_id, line_item, subject, attempt_id, now(), 'infinity'
         FROM attempt_line_items AS given JOIN attempts USING (attempt_id)",
    )
    .execute(pool)
    .await
    .expect("the waiting score");
    sqlx::query("UPDATE attempt_line_items SET sent_at = now()")
        .execute(pool)
        .await
        .expect("the timestamp sent");
    let follower = follow(&tool, registration).await;
    until(async || {
        let left: i64 = sqlx::query_scalar(
            "SELECT (SELECT count(*) FROM attempts) + (SELECT count(*) FROM pending_scores)
                 + (SELECT count(*) FROM attempt_line_items)",
        )
        .fetch_one(pool)
        .await
        .expect("the stored rows");
        left == 0
    })
    .await;
    stop(follower).await;
    assert_eq!(position(&tool, registration).await.as_deref(), Some("1"));
}

/// The score service of the learning platform takes the connection and
/// never answers, so a publication waits for its timeout, longer than the
/// test.
///
/// lti/score-publication#Candidate erased while the learning platform does not answer
#[tokio::test]
async fn an_erasure_is_applied_while_the_learning_platform_does_not_answer() {
    const ERASED: &str = "att_01m92qk88xekcvsskd1yrmwf2e";
    let silent = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let address = silent.local_addr().expect("the listener's address");
    let erased = event("2", "candidate.erased", &erasure_of(&[ERASED]));
    let kernel = kernel_with_status(StatusCode::OK, "final", 2.0, 3.0, vec![erased]).await;
    let line_item = format!("http://{address}/lineitems/link-1");
    let (tool, registration) = launched(kernel.url().as_str(), Some(&line_item)).await;
    let pool = &tool.database.pool;
    record_attempt(pool, ERASED, "learner-2", None).await;
    // The score of the attempt not erased waits, and is claimed once the
    // follower starts.
    sqlx::query(
        "INSERT INTO pending_scores
             (registration_id, deployment_id, line_item, subject, attempt_id, occurred_at)
         SELECT given.registration_id, deployment_id, line_item, subject, attempt_id, now()
         FROM attempt_line_items AS given JOIN attempts USING (attempt_id)
         WHERE attempt_id <> $1",
    )
    .bind(ERASED)
    .execute(pool)
    .await
    .expect("the other attempt's score waits");
    let follower = follow(&tool, registration).await;
    until(async || {
        let (attempts, claimed): (i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM attempts WHERE attempt_id = $1),
                    (SELECT count(*) FROM pending_scores WHERE claimed_until > now())",
        )
        .bind(ERASED)
        .fetch_one(pool)
        .await
        .expect("the stored rows");
        (attempts, claimed) == (0, 1)
    })
    .await;
    stop(follower).await;
}

/// lti/personal-data#Candidate without attempts erased
#[tokio::test]
async fn an_erasure_of_no_attempt_read_from_the_log_deletes_nothing_and_logs_no_error() {
    let logs = LogCapture::start();
    let erased = event("1", "candidate.erased", &erasure_of(&[]));
    let kernel = kernel_with_status(StatusCode::NOT_FOUND, "final", 2.0, 3.0, vec![erased]).await;
    let (tool, registration) = launched(kernel.url().as_str(), None).await;
    let pool = &tool.database.pool;
    // A launch needs a kernel and the player's bundle, which this suite runs without.
    sqlx::query("UPDATE attempt_line_items SET sent_at = now()")
        .execute(pool)
        .await
        .expect("the timestamp sent");
    let follower = follow(&tool, registration).await;
    until(async || position(&tool, registration).await.as_deref() == Some("1")).await;
    stop(follower).await;
    let left: (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM attempts), (SELECT count(*) FROM attempt_line_items)",
    )
    .fetch_one(pool)
    .await
    .expect("the stored rows");
    assert_eq!(left, (1, 1));
    let issuer = tool.platform.issuer();
    let errors =
        logs.records(|record| record["issuer"] == issuer.as_str() && record["level"] == "error");
    assert_eq!(errors, Vec::<Value>::new());
}

/// lti/personal-data#Candidate erased while a score is published
#[tokio::test]
async fn a_score_whose_candidate_is_erased_while_it_is_published_is_neither_recorded_nor_sent() {
    // The tool and its registration, which the stand-in kernel's answer
    // for the delivery erases the attempt in, as a second instance's
    // follower would after the result was fetched.
    let erasing: Arc<OnceLock<(PgPool, RegistrationId)>> = Arc::default();
    let erase = Arc::clone(&erasing);
    let result =
        |Path(attempt): Path<String>| async move { Json(served_result(&attempt, "final", 2.0)) };
    let delivery = move |Path(delivery): Path<String>| async move {
        let (pool, registration) = erase.get().expect("the tool");
        let erased = queue::update_position(
            pool,
            *registration,
            Some(&EventPosition::from("1".to_owned())),
            &EventPosition::from("2".to_owned()),
            &[],
            &[AttemptId::from(ATTEMPT.to_owned())],
            &Unrecorded::default(),
        )
        .await
        .expect("the database answers");
        assert!(erased);
        Json(served_delivery(&delivery))
    };
    let description = || async { Json(served_description(3.0)) };
    let kernel = LocalServer::start(future::ready(
        Router::new()
            .route("/v1/attempts/{attempt}/result", get(result))
            .route("/v1/deliveries/{delivery}", get(delivery))
            .route(
                "/v1/content/{test}/versions/{version}/description",
                get(description),
            ),
    ))
    .await;
    let (tool, registration) = pending(kernel.url().as_str(), None).await;
    let pool = &tool.database.pool;
    erasing
        .set((pool.clone(), registration))
        .expect("the tool, set once");
    assert_eq!(
        after_publication(&tool, registration, 0).await,
        Vec::<i32>::new()
    );
    let left: (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM attempts), (SELECT count(*) FROM attempt_line_items)",
    )
    .fetch_one(pool)
    .await
    .expect("the stored rows");
    assert_eq!(left, (0, 0));
    assert_eq!(tool.platform.scores("link-1"), Vec::<Value>::new());
}

/// The answers of a kernel that has deleted every event of its log, up to the
/// position `5`. It holds a result of each attempt of `results`, made at the
/// time beside it, the attempt `open` without one, and no other attempt.
fn kernel_past(results: &'static [(&str, &str)], open: &'static str) -> Router {
    let events = |Query(query): Query<HashMap<String, String>>| async move {
        if query.get("after").map(String::as_str) == Some("1") {
            let expired = json!({
                "type": "about:blank", "title": "Gone", "status": 410, "code": "position_expired",
                "detail": "a stand-in", "position": "5",
            });
            let media_type = [("content-type", "application/problem+json")];
            return (StatusCode::GONE, media_type, expired.to_string()).into_response();
        }
        tokio::time::sleep(Duration::from_mins(1)).await;
        Json(json!({ "data": [], "position": query.get("after") })).into_response()
    };
    let result = move |Path(attempt): Path<String>| async move {
        let Some((_, revised_at)) = results.iter().find(|(held, _)| **held == attempt) else {
            return problem(StatusCode::NOT_FOUND);
        };
        let mut result = served_result(&attempt, "final", 2.0);
        result["revised_at"] = json!(revised_at);
        Json(result).into_response()
    };
    let attempt = move |Path(attempt): Path<String>| async move {
        if attempt != open {
            return problem(StatusCode::NOT_FOUND);
        }
        Json(json!({
            "id": attempt, "candidate": "candidate-7f3a", "state": "in_progress",
            "created_at": "2026-12-07T10:00:00Z", "items_presented": 1, "items_responded": 0,
            "remaining_times": [],
        }))
        .into_response()
    };
    Router::new()
        .route("/v1/events", get(events))
        .route("/v1/attempts/{attempt}/result", get(result))
        .route("/v1/attempts/{attempt}", get(attempt))
        .route(
            "/v1/deliveries/{delivery}",
            get(|Path(delivery): Path<String>| async move { Json(served_delivery(&delivery)) }),
        )
        .route(
            "/v1/content/{test}/versions/{version}/description",
            get(|| async { Json(served_description(3.0)) }),
        )
}

/// lti/score-publication#Events deleted before they are read
#[tokio::test]
async fn the_attempts_are_read_again_when_the_events_after_the_position_are_deleted() {
    const UNSENT: &str = "att_01m92qk88xekcvsskd1yrmwf2a";
    const SENT: &str = "att_01m92qk88xekcvsskd1yrmwf2b";
    const REVISED: &str = "att_01m92qk88xekcvsskd1yrmwf2c";
    const ERASED: &str = "att_01m92qk88xekcvsskd1yrmwf2d";
    const OPEN: &str = "att_01m92qk88xekcvsskd1yrmwf2e";
    let kernel = kernel_past(
        &[
            (UNSENT, "2026-12-07T11:00:00Z"),
            (SENT, "2026-12-07T11:00:00.0005Z"),
            (REVISED, "2026-12-07T12:00:00Z"),
        ],
        OPEN,
    );
    let kernel = LocalServer::start(future::ready(kernel)).await;
    let tool = Installation::start(kernel.url().as_str()).await;
    let registration = tool.register_platform(UNUSED_CREDENTIAL).await;
    let pool = &tool.database.pool;
    for attempt in [UNSENT, SENT, REVISED, ERASED, OPEN] {
        let line_item = tool.platform.declare_line_item(attempt).to_string();
        record_attempt(pool, attempt, "learner-1", Some(&line_item)).await;
    }
    // Each score was sent before the events that the kernel has deleted.
    sqlx::query(
        "UPDATE attempt_line_items
         SET scored_revision = 1, scored_at = '2026-12-07T11:00:00.0005Z',
             sent_at = '2026-12-07T11:00:00Z'
         WHERE attempt_id = ANY($1)",
    )
    .bind([SENT, REVISED, ERASED].as_slice())
    .execute(pool)
    .await
    .expect("the scores sent");
    let read_to = EventPosition::from("1".to_owned());
    queue::update_position(
        pool,
        registration,
        None,
        &read_to,
        &[],
        &[],
        &Unrecorded::default(),
    )
    .await
    .expect("the position read to");

    let follower = follow(&tool, registration).await;
    until(async || position(&tool, registration).await.as_deref() == Some("5")).await;
    until(async || {
        let waiting: i64 = sqlx::query_scalar("SELECT count(*) FROM pending_scores")
            .fetch_one(pool)
            .await
            .expect("the pending scores");
        waiting == 0
    })
    .await;
    stop(follower).await;

    let published: Vec<(&str, usize)> = [UNSENT, SENT, REVISED, OPEN]
        .map(|attempt| (attempt, tool.platform.scores(attempt).len()))
        .to_vec();
    assert_eq!(published, [(UNSENT, 1), (SENT, 0), (REVISED, 1), (OPEN, 0)]);
    let left: Vec<String> =
        sqlx::query_scalar("SELECT attempt_id FROM attempts ORDER BY attempt_id")
            .fetch_all(pool)
            .await
            .expect("the attempts left");
    assert_eq!(left, [UNSENT, SENT, REVISED, OPEN]);
}

/// Whose attempt a result not recorded is of is asked only while a launch
/// may have started it.
///
/// lti/score-publication#No launch under way
#[tokio::test]
async fn a_result_of_another_client_s_attempt_is_asked_about_only_while_a_launch_is_under_way() {
    const FOREIGN: &str = "att_01m92qk88xekcvsskd1yrmwf3a";
    for (launches, asked) in [(0, 0), (1, 1)] {
        let finalized = event(
            "1",
            "result.finalized",
            &json!({ "attempt": FOREIGN, "status": "final", "revision": 1 }),
        );
        let kernel = kernel_with_status(StatusCode::OK, "final", 2.0, 3.0, vec![finalized]).await;
        let tool = Installation::start(kernel.url().as_str()).await;
        let registration = tool.register_platform(UNUSED_CREDENTIAL).await;
        // A launch needs a kernel and the player's bundle, which this suite runs without.
        sqlx::query(
            "INSERT INTO launch_starts
                 (registration_id, candidate, delivery_id, deployment_id, subject, launches)
             SELECT registration_id, 'candidate-' || number, 'delivery-1', $1, 'learner-1', 1
             FROM registrations, generate_series(1, $2) AS number",
        )
        .bind(DEPLOYMENT_ID)
        .bind(launches)
        .execute(&tool.database.pool)
        .await
        .expect("the launches under way");
        let follower = follow(&tool, registration).await;
        until(async || position(&tool, registration).await.as_deref() == Some("1")).await;
        stop(follower).await;
        // The kernel stops once the follower's waiting read has ended.
        assert_eq!(kernel.count("attempt"), asked, "{launches} launches");
    }
}

/// The kernel holds an attempt of the learner in another delivery, whose
/// result is read, and none yet in that of the launch under way, which may
/// not have asked for it.
#[tokio::test]
async fn a_result_of_a_learner_elsewhere_leaves_their_launch_under_way() {
    const ELSEWHERE: &str = "att_01m92qk88xekcvsskd1yrmwf3b";
    let finalized = event(
        "1",
        "result.finalized",
        &json!({ "attempt": ELSEWHERE, "status": "final", "revision": 1 }),
    );
    let events = |Query(query): Query<HashMap<String, String>>| async move {
        if query.contains_key("after") {
            tokio::time::sleep(Duration::from_mins(1)).await;
        }
        Json(json!({ "data": [finalized], "position": "1" }))
    };
    let attempt = || async {
        Json(json!({
            "id": ELSEWHERE, "candidate": "candidate-1", "state": "completed",
            "created_at": "2026-12-07T10:00:00Z", "items_presented": 1, "items_responded": 0,
            "remaining_times": [],
        }))
    };
    let kernel = Router::new()
        .route("/v1/events", get(events))
        .route("/v1/attempts/{attempt}", get(attempt))
        .route(
            "/v1/deliveries/{delivery}/attempts",
            get(|| async { Json(json!({ "data": [] })) }),
        );
    let kernel = LocalServer::start(future::ready(kernel)).await;
    let tool = Installation::start(kernel.url().as_str()).await;
    let registration = tool.register_platform(UNUSED_CREDENTIAL).await;
    // A launch needs a kernel and the player's bundle, which this suite runs without.
    sqlx::query(
        "INSERT INTO launch_starts
             (registration_id, candidate, delivery_id, deployment_id, subject, launches)
         SELECT registration_id, 'candidate-1', 'delivery-1', $1, 'learner-1', 1
         FROM registrations",
    )
    .bind(DEPLOYMENT_ID)
    .execute(&tool.database.pool)
    .await
    .expect("the launch under way");
    let follower = follow(&tool, registration).await;
    until(async || position(&tool, registration).await.as_deref() == Some("1")).await;
    stop(follower).await;
    let under_way: i64 = sqlx::query_scalar("SELECT count(*) FROM launch_starts")
        .fetch_one(&tool.database.pool)
        .await
        .expect("the launches under way");
    assert_eq!(under_way, 1);
}

/// lti/score-publication#Claim without the score scope
#[tokio::test]
async fn a_result_of_an_attempt_launched_without_a_line_item_is_read_and_logs_nothing() {
    // An attempt of its own, which no record of another test names.
    const UNSCORED: &str = "att_01m92qk88xekcvsskd1yrmwf1e";
    let logs = LogCapture::start();
    let finalized = event(
        "1",
        "result.finalized",
        &json!({ "attempt": UNSCORED, "status": "final", "revision": 1 }),
    );
    let kernel = kernel_with_status(StatusCode::OK, "final", 2.0, 3.0, vec![finalized]).await;
    let tool = Installation::start(kernel.url().as_str()).await;
    let registration = tool.register_platform(UNUSED_CREDENTIAL).await;
    let pool = &tool.database.pool;
    // What a launch whose claim offers no score scope stores: the attempt,
    // with no line item.
    record_attempt(pool, UNSCORED, "learner-1", None).await;
    let follower = follow(&tool, registration).await;
    until(async || position(&tool, registration).await.as_deref() == Some("1")).await;
    stop(follower).await;
    let waiting: i64 = sqlx::query_scalar("SELECT count(*) FROM pending_scores")
        .fetch_one(pool)
        .await
        .expect("the pending scores");
    assert_eq!(waiting, 0);
    assert_eq!(tool.platform.scores("link-1"), Vec::<Value>::new());
    let issuer = tool.platform.issuer();
    let about = logs.records(|record| {
        let text = record.to_string();
        text.contains(UNSCORED) || text.contains(&issuer)
    });
    assert_eq!(about, Vec::<Value>::new());
}

#[tokio::test]
async fn a_learning_platform_whose_credential_the_kernel_refuses_holds_back_no_other() {
    let finalized = event(
        "1",
        "result.finalized",
        &json!({ "attempt": ATTEMPT, "status": "final", "revision": 1 }),
    );
    let kernel = kernel_with_status(StatusCode::OK, "final", 2.0, 3.0, vec![finalized]).await;
    let (tool, _) = launched(kernel.url().as_str(), None).await;
    let pool = &tool.database.pool;
    tool.register_platform_again(REFUSED_CREDENTIAL).await;
    let state = ToolState::load(pool.clone(), tool.configuration.clone())
        .await
        .expect("the signing key");
    let publication = score_publication::spawn(state);
    let scores = tokio::time::timeout(
        Duration::from_secs(10),
        tool.platform.wait_for_scores("link-1", 1),
    )
    .await
    .expect("the score is published within 10 seconds");
    // The followers run side by side, so the refused one may read the log
    // after the other published.
    until(async || {
        kernel
            .event_reads
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .any(|read| read.refused)
    })
    .await;
    stop(publication).await;
    assert_eq!(
        scores
            .iter()
            .map(|score| &score["scoreGiven"])
            .collect::<Vec<_>>(),
        [&json!(2.0)]
    );
}
