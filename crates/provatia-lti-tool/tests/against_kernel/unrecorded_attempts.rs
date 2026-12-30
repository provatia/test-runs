//! The score of an attempt whose result the tool reads around the moment
//! its launch records the attempt, or that its launch never records.

use std::time::Duration;

use provatia_kernel_client::{
    Attempt, AttemptId, AttemptQuery, AttemptState, CandidateId, DeliveryId, EventQuery,
    StartAttempt,
};
use provatia_kernel_testing::recording::{Held, RecordingProxy};
use provatia_lti_tool_testing::Installation;
use provatia_service_testing::wait_for_locks;
use provatia_test_learning_platform::{Browser, LaunchRequest};
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::support::{
    answer_and_end, bind_link, kernel, launch_learner_on, learner, recorded_scores,
};

/// The tool's executable, which follows the kernel's events.
const EXECUTABLE: &str = env!("CARGO_BIN_EXE_provatia-lti-tool");

/// The tool, served by its executable, reaching the kernel through a proxy.
struct Launching {
    proxy: RecordingProxy,
    tool: Installation,
}

/// A launch of the learner `user` with a line item.
fn launch_of(user: &str) -> LaunchRequest {
    LaunchRequest {
        user: user.to_owned(),
        line_item: true,
        ..learner()
    }
}

/// The delivery the link of `tool` is bound to.
async fn delivery(tool: &Installation) -> DeliveryId {
    let bound: String = sqlx::query_scalar("SELECT delivery_id FROM links")
        .fetch_one(&tool.database.pool)
        .await
        .expect("the bound link");
    DeliveryId::from(bound)
}

/// The attempts of the delivery the link of `tool` is bound to.
async fn attempts(tool: &Installation) -> Vec<Attempt> {
    kernel()
        .list_attempts(&delivery(tool).await, &AttemptQuery::default())
        .await
        .expect("the delivery's attempts")
        .data
}

/// The one attempt of the delivery the link of `tool` is bound to.
async fn only_attempt(tool: &Installation) -> Attempt {
    let mut listed = attempts(tool).await;
    assert_eq!(listed.len(), 1, "{listed:?}");
    listed.remove(0)
}

/// Has the kernel end the one attempt of the link of `tool`.
async fn terminate(tool: &Installation) {
    let attempt = only_attempt(tool).await;
    kernel()
        .terminate_attempt(&attempt.id, attempt.id.as_str())
        .await
        .expect("the attempt ends");
}

/// Holds back every change of the attempts recorded until the transaction
/// returned ends.
async fn lock_attempts(tool: &Installation) -> sqlx::Transaction<'static, sqlx::Postgres> {
    let mut locking = tool.database.pool.begin().await.expect("a transaction");
    sqlx::query("LOCK TABLE attempts IN SHARE ROW EXCLUSIVE MODE")
        .execute(&mut *locking)
        .await
        .expect("the attempts are locked");
    locking
}

/// Launches `user`, who answers the first item and ends the attempt.
async fn complete(tool: &Installation, user: &str) {
    let kernel_url = tool.configuration.kernel_url.as_url().as_str();
    let token = launch_learner_on(&tool.platform, &launch_of(user), kernel_url).await;
    answer_and_end(&token).await;
}

/// Asserts that the learning platform records one score of `learner-1`, and
/// none more before that of `learner-2`, whose attempt ends after.
async fn assert_scored_once(tool: &Installation) {
    recorded_scores(&tool.platform, 1).await;
    complete(tool, "learner-2").await;
    assert_eq!(
        users_of(&recorded_scores(&tool.platform, 2).await),
        ["learner-1", "learner-2"]
    );
}

impl Launching {
    async fn new() -> Self {
        let proxy = RecordingProxy::start().await;
        let credential = provatia_kernel_testing::credential();
        let (tool, registration) =
            Installation::serve_executable(proxy.url().as_str(), &credential, EXECUTABLE, &[])
                .await;
        bind_link(&tool, registration).await;
        Self { proxy, tool }
    }

    /// Launches `learner-1`, and does `meanwhile` with the kernel's answer
    /// to the start, which is held back.
    async fn launch(&self, meanwhile: impl AsyncFnOnce(Held)) {
        let held = self.proxy.hold_answer("/attempts");
        let kernel_url = self.proxy.url().as_str();
        let request = launch_of("learner-1");
        tokio::join!(
            launch_learner_on(&self.tool.platform, &request, kernel_url),
            async {
                held.arrived().await;
                meanwhile(held).await;
            }
        );
    }
}

/// lti/score-publication#Result read before its launch is recorded
#[tokio::test]
async fn a_result_read_before_its_attempt_is_recorded_is_published_once() {
    let launching = Launching::new().await;
    launching
        .launch(async |answer| {
            terminate(&launching.tool).await;
            recorded_scores(&launching.tool.platform, 1).await;
            answer.release();
        })
        .await;
    assert_scored_once(&launching.tool).await;
}

/// lti/score-publication#Result read before its launch is recorded
#[tokio::test]
async fn a_result_read_after_its_attempt_is_recorded_is_published_once() {
    let launching = Launching::new().await;
    launching.launch(async |answer| answer.release()).await;
    terminate(&launching.tool).await;
    assert_scored_once(&launching.tool).await;
}

/// The launch and the follower record the attempt at the same moment, the
/// launch first.
///
/// lti/score-publication#Result read before its launch is recorded
#[tokio::test]
async fn an_attempt_recorded_as_its_result_is_read_has_its_score_published_once() {
    let launching = Launching::new().await;
    let pool = &launching.tool.database.pool;
    launching
        .launch(async |answer| {
            let locking = lock_attempts(&launching.tool).await;
            answer.release();
            wait_for_locks(pool, 1).await;
            terminate(&launching.tool).await;
            wait_for_locks(pool, 2).await;
            locking.commit().await.expect("the attempts are unlocked");
        })
        .await;
    assert_scored_once(&launching.tool).await;
}

/// The follower and the launch record the attempt at the same moment, the
/// follower first.
///
/// lti/score-publication#Result read before its launch is recorded
#[tokio::test]
async fn a_result_read_as_its_attempt_is_recorded_is_published_once() {
    let launching = Launching::new().await;
    let pool = &launching.tool.database.pool;
    launching
        .launch(async |answer| {
            let locking = lock_attempts(&launching.tool).await;
            terminate(&launching.tool).await;
            wait_for_locks(pool, 1).await;
            answer.release();
            wait_for_locks(pool, 2).await;
            locking.commit().await.expect("the attempts are unlocked");
        })
        .await;
    assert_scored_once(&launching.tool).await;
}

/// lti/personal-data#Candidate erased while a launch is under way
#[tokio::test]
async fn an_attempt_erased_before_its_launch_is_recorded_is_not_kept() {
    let launching = Launching::new().await;
    let tool = &launching.tool;
    let mut erased = None;
    launching
        .launch(async |answer| {
            let attempt = only_attempt(tool).await;
            kernel()
                .erase_candidate(&attempt.candidate, attempt.id.as_str())
                .await
                .expect("the erasure");
            erased = Some(attempt.id);
            // The score of a later attempt shows that the erasure is read.
            complete(tool, "learner-2").await;
            recorded_scores(&tool.platform, 1).await;
            answer.release();
        })
        .await;
    let kept = recorded_of_learner_1(tool).await;
    assert_eq!(kept.len(), 1, "the attempt started anew: {kept:?}");
    assert_ne!(
        Some(kept[0].as_str()),
        erased.as_ref().map(AttemptId::as_str)
    );
}

/// The erasure of another learner is read while the launch has not yet asked
/// for its attempt, which then ends before the launch records it.
///
/// lti/personal-data#Another candidate erased while a launch is under way
#[tokio::test]
async fn an_erasure_of_another_candidate_loses_no_score_of_a_launch_under_way() {
    let launching = Launching::new().await;
    let (tool, proxy) = (&launching.tool, &launching.proxy);
    let asking = proxy.hold("/attempts");
    let url = tool.platform.launch_url(&launch_of("learner-1"));
    let (page, ()) = tokio::join!(
        async { Browser::new().open(url).await.expect("a page") },
        async {
            asking.arrived().await;
            erase_another_candidate(tool).await;
            // The score of a later attempt shows that the erasure is read.
            complete(tool, "learner-2").await;
            recorded_scores(&tool.platform, 1).await;
            let answer = proxy.hold_answer("/attempts");
            asking.release();
            answer.arrived().await;
            terminate_open(tool).await;
            recorded_scores(&tool.platform, 2).await;
            answer.release();
        }
    );
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    complete(tool, "learner-3").await;
    assert_eq!(
        users_of(&recorded_scores(&tool.platform, 3).await),
        ["learner-2", "learner-1", "learner-3"]
    );
}

/// The kernel has issued a relaunch a token of the open attempt when the
/// attempt ends and its delivery is deleted.
///
/// lti/personal-data#Delivery deleted while a launch is under way
#[tokio::test]
async fn an_attempt_whose_delivery_is_deleted_before_its_launch_is_recorded_is_not_kept() {
    let launching = Launching::new().await;
    let tool = &launching.tool;
    launching.launch(async |answer| answer.release()).await;
    let answer = launching.proxy.hold_answer("/candidate-session-tokens");
    let url = tool.platform.launch_url(&launch_of("learner-1"));
    let (page, ()) = tokio::join!(
        async { Browser::new().open(url).await.expect("a page") },
        async {
            answer.arrived().await;
            terminate(tool).await;
            kernel()
                .delete_delivery(&delivery(tool).await)
                .await
                .expect("the deletion");
            until("the deletion is read", async || {
                recorded_of_learner_1(tool).await.is_empty()
            })
            .await;
            answer.release();
        }
    );
    assert_eq!(page.status, StatusCode::NOT_FOUND, "{}", page.body);
    assert_eq!(recorded_of_learner_1(tool).await, Vec::<String>::new());
    assert_eq!(under_way(tool).await, 0);
}

/// Has the kernel start an attempt of a candidate the tool does not know, and
/// erase the candidate.
async fn erase_another_candidate(tool: &Installation) {
    let candidate = CandidateId::from(format!("candidate-of-{}", tool.platform.issuer()));
    let elsewhere = DeliveryId::from(provatia_kernel_testing::deliver_planets().await);
    kernel()
        .start_attempt(&elsewhere, &StartAttempt::of(&candidate))
        .await
        .expect("an attempt elsewhere");
    kernel()
        .erase_candidate(&candidate, candidate.as_str())
        .await
        .expect("the erasure");
}

/// Has the kernel end the open attempt of the link of `tool`.
async fn terminate_open(tool: &Installation) {
    let listed = attempts(tool).await;
    let open = listed
        .iter()
        .find(|attempt| attempt.state != AttemptState::Completed)
        .expect("an open attempt");
    kernel()
        .terminate_attempt(&open.id, open.id.as_str())
        .await
        .expect("the attempt ends");
}

/// Another registration of the issuer on the tenant has the attempt, and its
/// follower lags behind, when the follower of the learning platform's reads
/// the result and passes it over. A relaunch then takes the attempt over.
///
/// lti/score-publication#Attempt taken over between two reads
#[tokio::test]
async fn the_score_of_an_attempt_taken_over_after_its_result_was_read_is_published_once() {
    let launching = Launching::new().await;
    let tool = &launching.tool;
    launching.launch(async |answer| answer.release()).await;
    pass_over_result(tool).await;

    // The relaunch records the completed attempt before it asks.
    let page = Browser::new()
        .open(tool.platform.launch_url(&launch_of("learner-1")))
        .await
        .expect("a page");
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    complete(tool, "learner-3").await;
    assert_eq!(
        users_of(&recorded_scores(&tool.platform, 3).await),
        ["learner-2", "learner-1", "learner-3"]
    );
}

/// The tool stopped once the relaunch of the test before had recorded the
/// takeover, and its launch is as old as one that can run no more.
///
/// lti/score-publication#Takeover cut off
#[tokio::test]
async fn the_score_of_a_takeover_cut_off_is_published_once_it_is_settled() {
    let launching = Launching::new().await;
    let tool = &launching.tool;
    launching.launch(async |answer| answer.release()).await;
    let attempt = only_attempt(tool).await;
    pass_over_result(tool).await;
    sqlx::query(
        "WITH taken_over AS (
             UPDATE attempt_line_items
             SET registration_id = (SELECT min(registration_id) FROM registrations)
             WHERE attempt_id = $1
             RETURNING attempt_id, registration_id, deployment_id, line_item
         )
         INSERT INTO launch_starts
             (registration_id, candidate, delivery_id, deployment_id, subject, line_item,
              launches, started_at)
         SELECT taken_over.registration_id, $2, (SELECT delivery_id FROM links), deployment_id,
                subject, line_item, 1, now() - interval '61 minutes'
         FROM taken_over JOIN attempts USING (attempt_id)",
    )
    .bind(attempt.id.as_str())
    .bind(attempt.candidate.as_str())
    .execute(&tool.database.pool)
    .await
    .expect("the takeover cut off");
    // Its event ends the wait of the read under way.
    complete(tool, "learner-3").await;
    until_settled(tool).await;
    let scores = recorded_scores(&tool.platform, 3).await;
    let mut users = users_of(&scores);
    users.sort_unstable();
    assert_eq!(users, ["learner-1", "learner-2", "learner-3"]);
}

/// Gives the one attempt of `tool` to another registration of the issuer on
/// the tenant, ends it, and waits until the follower of the learning
/// platform's has passed its result over. The kernel refuses the other's
/// credential, so its follower reads nothing.
async fn pass_over_result(tool: &Installation) {
    let tenant: String = sqlx::query_scalar("SELECT tenant_id FROM registrations")
        .fetch_one(&tool.database.pool)
        .await
        .expect("the registration's tenant");
    let refused = format!("pvk_{tenant}_{}", "1".repeat(64));
    tool.register_platform_again(&refused).await;
    sqlx::query(
        "WITH launched AS (
             UPDATE attempts SET registration_id = (SELECT max(registration_id) FROM registrations)
         )
         UPDATE attempt_line_items
         SET registration_id = (SELECT max(registration_id) FROM registrations)",
    )
    .execute(&tool.database.pool)
    .await
    .expect("the attempt launched through the other registration");
    terminate(tool).await;
    // The score of a later attempt shows that the result is read.
    complete(tool, "learner-2").await;
    recorded_scores(&tool.platform, 1).await;
}

/// The users of `scores`, in their order.
fn users_of(scores: &[Value]) -> Vec<&str> {
    scores
        .iter()
        .map(|score| score["userId"].as_str().expect("a user"))
        .collect()
}

/// A tool killed once the kernel has started the attempt of its launch of
/// `learner-1`, before it has the kernel's answer.
async fn killed_while_launching() -> Launching {
    let mut launching = Launching::new().await;
    let answer = launching.proxy.hold_answer("/attempts");
    let url = launching.tool.platform.launch_url(&launch_of("learner-1"));
    let mut launch = tokio::spawn(async move { Browser::new().open(url).await });
    tokio::select! {
        () = answer.arrived() => {}
        page = &mut launch => panic!("the launch started no attempt: {page:?}"),
    }
    launching.tool.kill();
    launch.abort();
    let recorded: i64 = sqlx::query_scalar("SELECT count(*) FROM attempts")
        .fetch_one(&launching.tool.database.pool)
        .await
        .expect("the attempts");
    assert_eq!(recorded, 0);
    launching
}

/// lti/score-publication#Tool stopped before a launch is recorded
#[tokio::test]
async fn the_score_of_an_attempt_whose_launch_was_cut_off_is_published_once() {
    let Launching {
        proxy: _proxy,
        mut tool,
    } = killed_while_launching().await;
    terminate(&tool).await;
    tool.serve_again(EXECUTABLE, &[]).await;
    assert_scored_once(&tool).await;
}

/// The kernel answers, as after it has deleted its events, that the position
/// stored has expired.
///
/// lti/score-publication#Events of a launch cut off deleted
#[tokio::test]
async fn the_score_of_a_launch_cut_off_is_published_once_the_events_are_deleted() {
    let Launching { proxy, mut tool } = killed_while_launching().await;
    terminate(&tool).await;
    let mut end = None;
    loop {
        let query = EventQuery {
            after: end.as_ref(),
            ..EventQuery::default()
        };
        let page = kernel().read_events(&query).await.expect("the log");
        end = Some(page.position);
        if page.data.is_empty() {
            break;
        }
    }
    let end = end.expect("the position of the log's end");
    sqlx::query(
        "INSERT INTO event_positions SELECT registration_id, $1 FROM registrations
         ON CONFLICT (registration_id) DO UPDATE SET position = excluded.position",
    )
    .bind(end.as_str())
    .execute(&tool.database.pool)
    .await
    .expect("the position stored");
    let read = proxy.hold("/events");
    tool.serve_again(EXECUTABLE, &[]).await;
    read.arrived().await;
    read.refuse_once(json!({
        "type": "about:blank", "title": "Gone", "status": 410, "code": "position_expired",
        "detail": "the events are deleted", "position": end.as_str(),
    }));
    assert_scored_once(&tool).await;
}

/// Makes the launches stored of `tool` as old as one that can run no more.
async fn age_launches(tool: &Installation) {
    sqlx::query("UPDATE launch_starts SET started_at = now() - interval '61 minutes'")
        .execute(&tool.database.pool)
        .await
        .expect("the launches made older");
}

/// Waits until `holds` does, which is as `what` says. The database notifies no
/// one of a change, so it is read every 100 ms.
async fn until(what: &str, mut holds: impl AsyncFnMut() -> bool) {
    tokio::time::timeout(Duration::from_secs(30), async {
        while !holds().await {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("{what} within 30 seconds"));
}

/// Waits until no launch of `tool` is stored.
async fn until_settled(tool: &Installation) {
    until("the launch is settled", async || under_way(tool).await == 0).await;
}

/// lti/score-publication#Launch cut off an hour ago
#[tokio::test]
async fn a_launch_cut_off_an_hour_ago_has_its_attempt_recorded_and_its_score_published_once() {
    let Launching {
        proxy: _proxy,
        mut tool,
    } = killed_while_launching().await;
    age_launches(&tool).await;
    tool.serve_again(EXECUTABLE, &[]).await;
    until_settled(&tool).await;
    let attempt = only_attempt(&tool).await;
    assert_eq!(recorded_of_learner_1(&tool).await, [attempt.id.as_str()]);
    terminate(&tool).await;
    assert_scored_once(&tool).await;
}

/// lti/personal-data#Launch cut off without an attempt
#[tokio::test]
async fn a_launch_cut_off_an_hour_ago_whose_candidate_is_erased_leaves_nothing() {
    let Launching {
        proxy: _proxy,
        mut tool,
    } = killed_while_launching().await;
    let attempt = only_attempt(&tool).await;
    kernel()
        .erase_candidate(&attempt.candidate, attempt.id.as_str())
        .await
        .expect("the erasure");
    age_launches(&tool).await;
    tool.serve_again(EXECUTABLE, &[]).await;
    until_settled(&tool).await;
    assert_eq!(recorded_of_learner_1(&tool).await, Vec::<String>::new());
}

/// The attempts of `learner-1` that `tool` has recorded.
async fn recorded_of_learner_1(tool: &Installation) -> Vec<String> {
    sqlx::query_scalar("SELECT attempt_id FROM attempts WHERE subject = 'learner-1'")
        .fetch_all(&tool.database.pool)
        .await
        .expect("the attempts of the learner")
}

/// How many launches of `tool` are stored as under way.
async fn under_way(tool: &Installation) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM launch_starts")
        .fetch_one(&tool.database.pool)
        .await
        .expect("the launches under way")
}

#[tokio::test]
async fn a_launch_recorded_or_refused_an_attempt_is_no_longer_under_way() {
    let launching = Launching::new().await;
    let tool = &launching.tool;
    launching.launch(async |answer| answer.release()).await;
    assert_eq!(under_way(tool).await, 0, "recorded");

    // A delivery the kernel does not hold.
    sqlx::query("UPDATE links SET delivery_id = 'dlv_01m92q79rwft48nwwxbdjt2j29'")
        .execute(&tool.database.pool)
        .await
        .expect("the link is bound elsewhere");
    let page = Browser::new()
        .open(tool.platform.launch_url(&launch_of("learner-1")))
        .await
        .expect("a page");
    assert_eq!(page.status, StatusCode::NOT_FOUND, "{}", page.body);
    assert_eq!(under_way(tool).await, 0, "refused");
}
