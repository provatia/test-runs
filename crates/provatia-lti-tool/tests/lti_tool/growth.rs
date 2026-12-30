//! What the publication of scores and a launch send, for one score and for
//! many, and for a link's first launch and its later ones.

use std::future;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use axum::extract::Path;
use axum::http::StatusCode;
use axum::routing::post;
use axum::{Json, Router};
use provatia_kernel_client::DeliveryId;
use provatia_lti_tool::binding::Binding;
use provatia_lti_tool::database::DATABASE;
use provatia_lti_tool::deep_links;
use provatia_lti_tool::links::{self, Link};
use provatia_lti_tool::score_publication;
use provatia_lti_tool::state::ToolState;
use provatia_lti_tool_testing::{DEPLOYMENT_ID, Installation};
use provatia_service_testing::{LocalServer, StatementLog};
use reqwest::Url;
use serde_json::json;
use sqlx::PgPool;
use tokio::sync::Barrier;

use crate::support::{KERNEL, UNUSED_CREDENTIAL, kernel, stop, until};

/// The scores of a learning platform published at once
/// (`specs/lti/score-publication` "Several scores at once").
const AT_ONCE: usize = 8;

/// How long a full round waits for one score more, which must not come:
/// nothing tells that the tool sends none.
const ONE_MORE: Duration = Duration::from_millis(200);

/// A score service that answers its first score at once, and each later one
/// only once [`AT_ONCE`] are waiting for their answers together, and
/// [`ONE_MORE`] has passed.
struct ScoreService {
    server: LocalServer,
    /// The largest number of scores that waited at once.
    most: Arc<AtomicUsize>,
    /// The users whose scores it took.
    users: Arc<Mutex<Vec<String>>>,
}

impl ScoreService {
    async fn start() -> Self {
        let most = Arc::new(AtomicUsize::new(0));
        let users = Arc::new(Mutex::new(Vec::new()));
        let waiting = Arc::new(AtomicUsize::new(0));
        let barrier = Arc::new(Barrier::new(AT_ONCE));
        let (highest, taken) = (Arc::clone(&most), Arc::clone(&users));
        let scores = move |Path(user): Path<String>| async move {
            let first = {
                let mut users = taken.lock().unwrap_or_else(PoisonError::into_inner);
                users.push(user);
                users.len() == 1
            };
            let now = waiting.fetch_add(1, Ordering::SeqCst) + 1;
            highest.fetch_max(now, Ordering::SeqCst);
            if !first {
                barrier.wait().await;
                tokio::time::sleep(ONE_MORE).await;
            }
            waiting.fetch_sub(1, Ordering::SeqCst);
            StatusCode::OK
        };
        let app = Router::new().route("/lineitems/{user}/scores", post(scores));
        Self {
            server: LocalServer::start(future::ready(app)).await,
            most,
            users,
        }
    }
}

/// Leaves in `tool` a score of each of `count` learners waiting for the
/// learning platform registered, each for a line item of its own at
/// `service`. A launch needs a kernel and the player's bundle, which this
/// suite runs without.
async fn wait_for(tool: &Installation, service: &Url, count: usize) {
    for statement in [
        "WITH launched AS (
             INSERT INTO attempts (attempt_id, registration_id, delivery_id, subject, created_at)
             SELECT 'att_' || number, registration_id, 'dlv_1', 'learner-' || number, now()
             FROM registrations, generate_series(1, $2) AS number
             ON CONFLICT (attempt_id) DO NOTHING
         )
         INSERT INTO attempt_line_items (attempt_id, line_item, registration_id, deployment_id)
         SELECT 'att_' || number, $1 || 'lineitems/' || number, registration_id, 'deployment-1'
         FROM registrations, generate_series(1, $2) AS number",
        "INSERT INTO pending_scores (registration_id, deployment_id, line_item, subject, attempt_id, occurred_at)
         SELECT registration_id, 'deployment-1', $1 || 'lineitems/' || number, 'learner-' || number, 'att_' || number, now()
         FROM registrations, generate_series(1, $2) AS number",
    ] {
        sqlx::query(statement)
            .bind(service.as_str())
            .bind(i32::try_from(count).expect("a few scores"))
            .execute(&tool.database.pool)
            .await
            .expect("the scores wait");
    }
}

/// Waits until every score that waited has been published.
async fn until_none_waits(pool: &PgPool) {
    until(async || {
        let left: i64 = sqlx::query_scalar("SELECT count(*) FROM pending_scores")
            .fetch_one(pool)
            .await
            .expect("the scores are counted");
        left == 0
    })
    .await;
}

/// lti/score-publication#Several scores at once
#[tokio::test]
async fn the_scores_of_an_examination_are_published_eight_at_once_and_read_its_test_once() {
    let kernel = kernel(StatusCode::OK, 2.0, 3.0).await;
    let tool = Installation::start(kernel.url().as_str()).await;
    let registration = tool.register_platform(UNUSED_CREDENTIAL).await;
    let pool = &tool.database.pool;
    let state = ToolState::load(pool.clone(), tool.configuration.clone())
        .await
        .expect("the signing key");
    let read = || ["result", "delivery", "description"].map(|what| kernel.count(what));
    // One score, then one alone and two rounds of eight.
    for count in [1, 1 + 2 * AT_ONCE] {
        let service = ScoreService::start().await;
        wait_for(&tool, service.server.url(), count).await;
        let before = read();
        let follower = tokio::spawn(score_publication::follow(state.clone(), registration));
        until_none_waits(pool).await;
        stop(follower).await;

        let after = read();
        let sent = [0, 1, 2].map(|place| after[place] - before[place]);
        assert_eq!(
            sent,
            [count, 1, 1],
            "the delivery and its test are read once"
        );
        assert_eq!(service.most.load(Ordering::SeqCst), count.min(AT_ONCE));
        let users = service.users.lock().unwrap_or_else(PoisonError::into_inner);
        assert_eq!(users.len(), count, "each score is sent once: {users:?}");
    }
    // One access token, and the client assertion it was granted for.
    assert_eq!(tool.platform.granted().len(), 2);
}

/// The token endpoint takes [`ONE_MORE`] to answer, in which every score that
/// is sent at the same time has come to need the token.
///
/// lti/score-publication#Scores of several deployments at once
#[tokio::test]
async fn an_access_token_is_asked_for_once_by_the_scores_of_a_deployment_sent_at_once() {
    let kernel = kernel(StatusCode::OK, 2.0, 3.0).await;
    let tool = Installation::start(kernel.url().as_str()).await;
    let registration = tool.register_platform(UNUSED_CREDENTIAL).await;
    let pool = &tool.database.pool;
    let tokens = Arc::new(AtomicUsize::new(0));
    let asked = Arc::clone(&tokens);
    let grant = move || async move {
        asked.fetch_add(1, Ordering::SeqCst);
        tokio::time::sleep(ONE_MORE).await;
        Json(json!({ "access_token": "a".repeat(32), "token_type": "bearer", "expires_in": 3600 }))
    };
    let scores = Arc::new(AtomicUsize::new(0));
    let received = Arc::clone(&scores);
    let take = move || async move {
        received.fetch_add(1, Ordering::SeqCst);
        StatusCode::OK
    };
    let app = Router::new()
        .route("/token", post(grant))
        .route("/lineitems/{user}/scores", post(take));
    let platform = LocalServer::start(future::ready(app)).await;
    wait_for(&tool, platform.url(), 24).await;
    sqlx::query("UPDATE registrations SET token_url = $1")
        .bind(format!("{}token", platform.url()))
        .execute(pool)
        .await
        .expect("the token endpoint");
    sqlx::query(
        "UPDATE pending_scores SET deployment_id = 'deployment-' || (pending_score_id % 3)",
    )
    .execute(pool)
    .await
    .expect("scores of three deployments");
    let state = ToolState::load(pool.clone(), tool.configuration.clone())
        .await
        .expect("the signing key");
    let follower = tokio::spawn(score_publication::follow(state, registration));
    until_none_waits(pool).await;
    stop(follower).await;
    assert_eq!(tokens.load(Ordering::SeqCst), 3);
    assert_eq!(scores.load(Ordering::SeqCst), 24);
}

/// A launch of a link bound already sends one statement for it, which
/// writes and locks nothing, where its first launch binds the link.
#[tokio::test]
async fn a_launch_of_a_bound_link_reads_it_in_one_statement() {
    let tool = Installation::start(KERNEL).await;
    let registration_id = tool.register_platform(UNUSED_CREDENTIAL).await;
    let link = Link {
        registration_id,
        deployment_id: DEPLOYMENT_ID,
        resource_link_id: "link-1",
    };
    let chosen = Binding {
        delivery: DeliveryId::from("dlv_01m92q79rwft48nwwxbdjt2j29".to_owned()),
        attempt_limit: None,
    };
    // As the picker stores a choice, which needs a kernel this test runs without.
    let deep_link = deep_links::insert(&tool.database.pool, registration_id, &chosen)
        .await
        .expect("a deep link");
    let log = StatementLog::start(tool.database.test_database()).await;
    // The sessions opened from now on log their statements.
    let pool = DATABASE
        .open(tool.database.url())
        .await
        .expect("the database is reachable");
    let mut sent = Vec::new();
    for _ in 0..3 {
        let launch = links::binding_at_launch(&pool, &link, Some(deep_link));
        let (bound, statements) = log
            .statements_of(tool.database.test_database(), launch)
            .await;
        assert_eq!(bound.expect("a binding").as_ref(), Some(&chosen));
        sent.push(
            statements
                .into_iter()
                .map(|statement| statement.message)
                .filter(|message| message.contains("links"))
                .collect::<Vec<_>>(),
        );
    }
    assert_eq!(sent[0].len(), 3, "read, bound, and read again: {sent:?}");
    for later in &sent[1..] {
        let [read] = later.as_slice() else {
            panic!("a later launch sends one statement: {later:?}");
        };
        assert!(
            read.contains(": SELECT") && !read.contains("FOR "),
            "it locks nothing: {read}"
        );
    }
}
