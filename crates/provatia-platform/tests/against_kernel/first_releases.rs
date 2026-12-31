//! The first release of an examination while what its candidates read is
//! changed: whatever order the requests to the kernel arrive in, the
//! delivery's review policy is the one of what they read once it is made
//! (`specs/platform/results-release` "Review policy at the release").

use provatia_kernel_client::ReviewPolicy;
use provatia_kernel_testing::recording::{Held, RecordingProxy};
use provatia_platform::access::Role;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::following::attempt_of_no_entry;
use crate::instance::{SendChecked, wait_for_locks};
use crate::moves::{make_up, move_entry};
use crate::release_at_completion::{read_results, started};
use crate::releases::{recorded, unfollowed};
use crate::support::{Published, Unserved, end, hold_next_page, open_window, within};

/// The planets examination of `entries` entries, whose candidates read
/// `candidates_read`, with `members`, which reaches the kernel through
/// `proxy`.
async fn planets(
    proxy: &RecordingProxy,
    entries: usize,
    candidates_read: &str,
    members: &Value,
) -> Published {
    let mut given = open_window();
    given["candidates_read"] = json!(candidates_read);
    for (name, value) in members.as_object().into_iter().flatten() {
        given[name] = value.clone();
    }
    Published::as_staff(
        Unserved::new(proxy.url().as_str()).await,
        (&provatia_service_testing::content::files(), entries),
        &given,
        &[Role::Administrator],
    )
    .await
}

/// The next change of the delivery of `published` through `proxy`, held.
fn hold_policy(proxy: &RecordingProxy, published: &Published) -> Held {
    proxy.hold_change(&path_end(published))
}

/// The end of the path of the delivery of `published`.
fn path_end(published: &Published) -> String {
    format!("/deliveries/{}", published.delivery)
}

/// Has the candidates of `published` read `candidates_read`.
async fn change(published: &Published, candidates_read: &str) {
    let changed = published
        .change(&json!({ "candidates_read": candidates_read }))
        .await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
}

/// The review policy of the delivery of `published`.
async fn policy(published: &Published) -> ReviewPolicy {
    published
        .kernel
        .get_delivery(&published.delivery)
        .await
        .expect("the delivery")
        .review_policy
}

/// platform/results-release#Slower of two first releases
#[tokio::test]
async fn a_slower_first_release_leaves_the_policy_of_the_one_that_released() {
    let proxy = RecordingProxy::start().await;
    let published = planets(&proxy, 1, "score_responses_and_solutions", &json!({})).await;
    let (_, token, attempt) = started(&published, 0).await;
    end(&token, &attempt).await;
    published.completed(1).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let slower = hold_policy(&proxy, &published);

    let (_, ()) = tokio::join!(published.release(&published.session, None), async {
        slower.arrived().await;
        change(&published, "score_and_responses").await;
        let released = published.release(&published.session, None).await;
        assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
        slower.release();
    });

    assert_eq!(policy(&published).await, ReviewPolicy::Responses);
}

/// The kernel takes the policy of a first release once the request has given
/// up on its answer, and another release was made meanwhile with what its
/// candidates read since.
///
/// platform/results-release#First release whose answer came too late
#[tokio::test]
async fn a_first_release_whose_answer_was_lost_gives_no_policy_after_another_released() {
    let proxy = RecordingProxy::start().await;
    let published = planets(&proxy, 1, "score_responses_and_solutions", &json!({})).await;
    let (entry_token, token, attempt) = started(&published, 0).await;
    end(&token, &attempt).await;
    published.completed(1).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let late = hold_policy(&proxy, &published);

    let (failed, ()) = tokio::join!(published.release(&published.session, None), async {
        late.arrived().await;
        change(&published, "score_and_responses").await;
        let released = published.release(&published.session, None).await;
        assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
        let answer = proxy.hold_answer(&path_end(&published));
        late.release();
        answer.arrived().await;
        answer.refuse_once(json!({
            "type": "about:blank", "title": "Internal Server Error", "status": 500,
            "code": "internal_error", "detail": "the answer is lost",
        }));
    });

    assert!(failed.status().is_server_error(), "{}", failed.text());
    let results = read_results(&published, &entry_token).await;
    assert_eq!(results["reviewable"], true, "{results}");
    assert_eq!(policy(&published).await, ReviewPolicy::Responses);
}

/// The kernel stops between the two requests of a first release: nothing is
/// released, shown, reported, or recorded until it is repeated, and then
/// once.
///
/// platform/results-release#First release cut off half-way
#[tokio::test]
async fn a_first_release_cut_off_between_its_requests_releases_once_repeated() {
    let proxy = RecordingProxy::start().await;
    let members = json!({ "score_reports": true });
    let published = planets(&proxy, 2, "score_and_responses", &members).await;
    let (_, token, attempt) = started(&published, 1).await;
    end(&token, &attempt).await;
    let (entry_token, token, attempt) = started(&published, 0).await;
    end(&token, &attempt).await;
    published.completed(2).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    unfollowed(&published, published.codes[1].0).await;
    let release = || {
        published
            .instance
            .with_session(
                Method::POST,
                &format!("/v1/examinations/{}/release", published.examination),
                &published.session,
            )
            .header("Idempotency-Key", "release-january")
            .send_checked()
    };
    let read = async |path: &str, method| {
        let answer = published.as_candidate(method, path, &entry_token).await;
        (answer.status(), answer.json::<Value>()["code"].clone())
    };
    let review = format!("/v1/entry/attempts/{attempt}/candidate-session-tokens");
    let reports = async || -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM score_reports")
            .fetch_one(&published.instance.database.pool)
            .await
            .expect("the reports")
    };

    proxy.stop_after("/candidate-session-tokens", 1);
    let cut_off = release().await;
    proxy.restart();

    assert_eq!(cut_off.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(policy(&published).await, ReviewPolicy::None);
    let not_released = (StatusCode::CONFLICT, json!("results_not_released"));
    assert_eq!(read("/v1/entry/results", Method::GET).await, not_released);
    assert_eq!(read(&review, Method::POST).await, not_released);
    assert_eq!(recorded(&published).await, (0, 0));
    assert_eq!(reports().await, 0);

    let repeated = release().await;
    let again = release().await;

    assert_eq!(repeated.status(), StatusCode::OK, "{}", repeated.text());
    assert_eq!(repeated.json::<Value>(), again.json::<Value>());
    assert_eq!(policy(&published).await, ReviewPolicy::Responses);
    let results = read_results(&published, &entry_token).await;
    assert_eq!(results["reviewable"], true, "{results}");
    assert_eq!(recorded(&published).await, (1, 1));
    within(std::time::Duration::from_secs(60), async || {
        reports().await == 1
    })
    .await;
}

/// A move records the attempt it ends as completed before the kernel completes
/// it, and before the follower ends its session tokens.
///
/// platform/results-release#First release just after a move
#[tokio::test]
async fn a_first_release_just_after_a_move_ends_the_token_of_the_moved_attempt() {
    let proxy = RecordingProxy::start().await;
    let published = planets(&proxy, 2, "score_and_responses", &json!({})).await;
    let (_, token, attempt) = started(&published, 0).await;
    end(&token, &attempt).await;
    published.completed(1).await;
    let (_, token, attempt) = started(&published, 1).await;
    let followed = proxy.hold("/candidate-session-tokens");
    let entry = published.codes[1].0.to_string();
    let to = make_up(&published).await;
    let moved = move_entry(&published, &published.session, (&entry, &to), "Ill").await;
    assert_eq!(moved.status(), StatusCode::OK, "{}", moved.text());
    followed.arrived().await;
    assert_eq!(published.close().await.status(), StatusCode::OK);

    let released = published.release(&published.session, None).await;

    assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
    assert_eq!(policy(&published).await, ReviewPolicy::Responses);
    let review = ["v1", "attempts", &attempt, "review"];
    let reviewed = provatia_kernel_testing::candidate_status(&token, &review).await;
    assert_eq!(reviewed, StatusCode::UNAUTHORIZED);
    followed.release();
}

/// platform/results-release#What candidates read changed during a first release
#[tokio::test]
async fn a_result_kept_as_what_candidates_read_changes_opens_what_they_read_then() {
    let proxy = RecordingProxy::start().await;
    let members = json!({ "results_released": "at_completion", "candidates_may_cancel": true });
    let published = planets(&proxy, 1, "score", &members).await;
    let (entry_token, token, attempt) = started(&published, 0).await;
    end(&token, &attempt).await;
    published.completed(1).await;
    let asked = hold_policy(&proxy, &published);

    let pool = &published.instance.database.pool;
    let mut changing = pool.begin().await.expect("a transaction");
    // As a change of the examination updates it, committed once the keeping
    // waits for it.
    sqlx::query("UPDATE examinations SET candidates_read = 'score_and_responses'")
        .execute(&mut *changing)
        .await
        .expect("the examination changed");
    let (kept, ()) = tokio::join!(published.choose(&entry_token, &attempt, "kept"), async {
        asked.arrived().await;
        asked.release();
        wait_for_locks(pool, 1).await;
        changing.commit().await.expect("the change commits");
    });

    assert_eq!(kept.status(), StatusCode::OK, "{}", kept.text());
    let results = read_results(&published, &entry_token).await;
    assert_eq!(results["reviewable"], true, "{results}");
    assert_eq!(policy(&published).await, ReviewPolicy::Responses);
}

#[tokio::test]
async fn a_first_release_as_what_candidates_read_changes_is_refused_and_made_again() {
    let proxy = RecordingProxy::start().await;
    let published = planets(&proxy, 1, "score", &json!({})).await;
    let (entry_token, token, attempt) = started(&published, 0).await;
    end(&token, &attempt).await;
    published.completed(1).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let asked = hold_policy(&proxy, &published);

    let pool = &published.instance.database.pool;
    let mut changing = pool.begin().await.expect("a transaction");
    sqlx::query("UPDATE examinations SET candidates_read = 'score_and_responses'")
        .execute(&mut *changing)
        .await
        .expect("the examination changed");
    let (refused, ()) = tokio::join!(published.release(&published.session, None), async {
        asked.arrived().await;
        asked.release();
        wait_for_locks(pool, 1).await;
        changing.commit().await.expect("the change commits");
    });

    assert_eq!(refused.status(), StatusCode::CONFLICT, "{}", refused.text());
    assert_eq!(refused.json::<Value>()["code"], "examination_changed");
    let released = published.release(&published.session, None).await;
    assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
    let results = read_results(&published, &entry_token).await;
    assert_eq!(results["reviewable"], true, "{results}");
}

/// platform/results-release#Slower of two first releases
#[tokio::test]
async fn a_slower_keeping_leaves_the_policy_of_the_one_that_released() {
    let proxy = RecordingProxy::start().await;
    let members = json!({ "results_released": "at_completion", "candidates_may_cancel": true });
    let published = planets(&proxy, 2, "score", &members).await;
    let (slow_entry, slow_token, slow_attempt) = started(&published, 0).await;
    let (entry_token, token, attempt) = started(&published, 1).await;
    end(&slow_token, &slow_attempt).await;
    end(&token, &attempt).await;
    published.completed(2).await;
    let slower = hold_policy(&proxy, &published);

    let (kept, ()) = tokio::join!(
        published.choose(&slow_entry, &slow_attempt, "kept"),
        async {
            slower.arrived().await;
            change(&published, "score_and_responses").await;
            let kept = published.choose(&entry_token, &attempt, "kept").await;
            assert_eq!(kept.status(), StatusCode::OK, "{}", kept.text());
            slower.release();
        }
    );

    assert_eq!(kept.status(), StatusCode::OK, "{}", kept.text());
    assert_eq!(policy(&published).await, ReviewPolicy::Responses);
}

/// platform/results-release#What candidates read changed during a first release
#[tokio::test]
async fn a_completion_released_as_what_candidates_read_changes_opens_what_they_read_then() {
    let proxy = RecordingProxy::start().await;
    let members = json!({ "results_released": "at_completion" });
    let published = planets(&proxy, 1, "score_and_responses", &members).await;
    let (entry_token, token, attempt) = started(&published, 0).await;
    let asked = hold_policy(&proxy, &published);
    end(&token, &attempt).await;
    asked.arrived().await;

    change(&published, "score").await;
    asked.release();

    let results = read_results(&published, &entry_token).await;
    assert_eq!(results["reviewable"], false, "{results}");
    assert_eq!(policy(&published).await, ReviewPolicy::None);
}

/// platform/results-release#What candidates read changed during a first release
#[tokio::test]
async fn a_completion_waits_for_a_change_of_what_candidates_read() {
    let proxy = RecordingProxy::start().await;
    let members = json!({ "results_released": "at_completion" });
    let published = planets(&proxy, 1, "score_and_responses", &members).await;
    let (entry_token, token, attempt) = started(&published, 0).await;
    let asked = hold_policy(&proxy, &published);
    end(&token, &attempt).await;
    asked.arrived().await;
    let pool = &published.instance.database.pool;
    let mut changing = pool.begin().await.expect("a transaction");
    sqlx::query("UPDATE examinations SET candidates_read = 'score'")
        .execute(&mut *changing)
        .await
        .expect("the examination changed");

    asked.release();
    wait_for_locks(pool, 1).await;
    changing.commit().await.expect("the change commits");

    read_results(&published, &entry_token).await;
    assert_eq!(policy(&published).await, ReviewPolicy::None);
}

/// platform/results-release#First release as the delivery closes
#[tokio::test]
async fn solutions_are_shown_when_the_first_release_and_the_close_are_learnt_of_together() {
    let proxy = RecordingProxy::start().await;
    let members = json!({ "results_released": "at_completion" });
    let published = planets(&proxy, 1, "score_responses_and_solutions", &members).await;
    let (entry_token, token, attempt) = started(&published, 0).await;
    // An event of no entry ends the read that waits, so that the next holds
    // both events.
    let page = hold_next_page(&proxy).await;
    let of_no_entry = attempt_of_no_entry(&published).await;
    published
        .kernel
        .terminate_attempt(&of_no_entry, "ended")
        .await
        .expect("the attempt ends");
    page.arrived().await;
    end(&token, &attempt).await;
    published
        .kernel
        .close_delivery(&published.delivery, "close")
        .await
        .expect("the delivery is closed");
    page.release();

    read_results(&published, &entry_token).await;
    within(std::time::Duration::from_secs(10), async || {
        published.read().await["state"] == "closed"
    })
    .await;

    assert_eq!(
        policy(&published).await,
        ReviewPolicy::ResponsesAndSolutions
    );
}

/// The attempts that the close ends, and their release, are followed before the
/// request that closes the examination has recorded it.
///
/// platform/results-release#Close by staff before anybody has finished
#[tokio::test]
async fn solutions_are_shown_when_the_close_by_staff_ends_every_attempt() {
    let proxy = RecordingProxy::start().await;
    let members = json!({ "results_released": "at_completion" });
    let published = planets(&proxy, 1, "score_responses_and_solutions", &members).await;
    let (entry_token, _, _) = started(&published, 0).await;
    let answer = proxy.hold_answer("/termination");

    let (closed, results) = tokio::join!(published.close(), async {
        answer.arrived().await;
        let results = read_results(&published, &entry_token).await;
        answer.release();
        results
    });

    assert_eq!(closed.status(), StatusCode::OK, "{}", closed.text());
    assert_eq!(results["reviewable"], true, "{results}");
    assert_eq!(
        policy(&published).await,
        ReviewPolicy::ResponsesAndSolutions
    );
}

/// The kernel gives the policy of the keeping, closes the delivery, and ends the
/// other attempt, and the platform follows both, before the result is released.
///
/// platform/results-release#First result kept as staff close the examination
#[tokio::test]
async fn solutions_are_shown_when_the_first_result_is_kept_during_the_close() {
    let proxy = RecordingProxy::start().await;
    let members = json!({ "results_released": "at_completion", "candidates_may_cancel": true });
    let published = planets(&proxy, 2, "score_responses_and_solutions", &members).await;
    let (entry_token, token, attempt) = started(&published, 0).await;
    started(&published, 1).await;
    end(&token, &attempt).await;
    published.completed(1).await;
    let opened = hold_policy(&proxy, &published);

    let (kept, closed) = tokio::join!(published.choose(&entry_token, &attempt, "kept"), async {
        opened.arrived().await;
        let answer = proxy.hold_answer(&path_end(&published));
        opened.release();
        answer.arrived().await;
        let ended = proxy.hold_answer("/termination");
        let (closed, ()) = tokio::join!(published.close(), async {
            ended.arrived().await;
            published.completed(2).await;
            answer.release();
            read_results(&published, &entry_token).await;
            ended.release();
        });
        closed
    });

    assert_eq!(kept.status(), StatusCode::OK, "{}", kept.text());
    assert_eq!(closed.status(), StatusCode::OK, "{}", closed.text());
    assert_eq!(
        policy(&published).await,
        ReviewPolicy::ResponsesAndSolutions
    );
}
