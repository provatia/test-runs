//! Results their candidates keep or cancel, where the examination offers
//! it: read before the choice, chosen once, kept at the close without a
//! choice, and left out of what a cancelled result would count in.

use std::time::Duration;

use provatia_kernel_client::ReviewPolicy;
use provatia_kernel_testing::recording::RecordingProxy;
use provatia_platform::access::Role;
use provatia_platform::results::releases;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::release_at_completion::{answer, started};
use crate::support::{
    Published, Unserved, access_codes, end, hold_next_page, open_window, publish, taken_attempt,
    within, work_done,
};

/// The members of an examination open now whose candidates read `SCORE`,
/// may cancel it, and are ranked by it, and whose results are released as
/// `released`.
pub(crate) fn cancelling(released: &str) -> Value {
    let mut members = open_window();
    members["candidates_read"] = json!("score");
    members["results_released"] = json!(released);
    members["candidates_may_cancel"] = json!(true);
    members["rank"] = json!({ "outcomes": ["SCORE"], "shown_to_candidates": false });
    members
}

/// The planets examination with `entries` entries, as `cancelling` gives it,
/// conducted by an administrator.
async fn planets(entries: usize, released: &str) -> Published {
    Published::by_administrator(
        (&provatia_service_testing::content::files(), entries),
        &cancelling(released),
    )
    .await
}

/// The entry token of the entry numbered `entry`, whose candidate has ended
/// their attempt, once the assessment platform has learnt of it, and the
/// attempt.
async fn ended(published: &Published, entry: usize) -> (String, String) {
    let entry_token = published.enter(published.codes[entry].0).await;
    let admitted = published.admit(published.codes[entry].0).await;
    assert_eq!(admitted.status(), StatusCode::OK);
    let (token, attempt) = taken_attempt(published, &entry_token).await;
    end(&token, &attempt).await;
    within(Duration::from_secs(30), || async {
        followed(published, &entry_token).await["state"] == "completed"
    })
    .await;
    (entry_token, attempt)
}

/// The entry the entry token `token` follows.
async fn followed(published: &Published, token: &str) -> Value {
    published
        .as_candidate(Method::GET, "/v1/entry", token)
        .await
        .json()
}

/// The status and body of the answer to the choice `choice` of the result of
/// `attempt`, made with the entry token `token` as [`Published::choose`] has it.
pub(crate) async fn choose(
    published: &Published,
    token: &str,
    attempt: &str,
    choice: &str,
) -> (StatusCode, Value) {
    let answer = published.choose(token, attempt, choice).await;
    (answer.status(), answer.json())
}

/// The status and body of a candidate's request with `token` to `path`.
pub(crate) async fn as_candidate(
    published: &Published,
    path: &str,
    token: &str,
) -> (StatusCode, Value) {
    let answer = published.as_candidate(Method::GET, path, token).await;
    (answer.status(), answer.json())
}

/// The events of the organisation of `published` of the type `kind`, as
/// `session` reads them.
pub(crate) async fn events_of(published: &Published, session: &str, kind: &str) -> Vec<Value> {
    let events = published.instance.read("/v1/events", session).await;
    events["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|event| event["type"] == kind)
        .cloned()
        .collect()
}

/// The results of the examination of `published`, by entry, as `session`
/// reads them.
async fn results_of(published: &Published, session: &str) -> Value {
    let path = format!("/v1/examinations/{}/results", published.examination);
    published.instance.read(&path, session).await
}

/// The results of the entry numbered `entry` among `listed`.
fn of_entry<'a>(published: &Published, listed: &'a Value, entry: usize) -> &'a Value {
    listed["data"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|results| results["entry"] == published.codes[entry].0.to_string())
        .expect("the entry's results")
}

/// The status and the rank of each row of the export of the results of
/// `published`, as `session` downloads it, in order of status and rank.
async fn exported(published: &Published, session: &str) -> Vec<[String; 2]> {
    let exported = published
        .instance
        .get(
            &format!("/v1/examinations/{}/results/export", published.examination),
            session,
        )
        .await;
    let mut statuses = exported.columns(["status", "rank"]);
    statuses.sort_unstable();
    statuses
}

/// Whether the result of each of `attempts` can still be cancelled, as
/// `session` reads it, and how many candidates an observation counts who may
/// still cancel theirs.
async fn cancellable(
    published: &Published,
    session: &str,
    attempts: [&str; 3],
) -> ([bool; 3], Value) {
    let mut each = [false; 3];
    for (cancellable, attempt) in each.iter_mut().zip(attempts) {
        let path = format!("/v1/attempts/{attempt}/result");
        *cancellable = published.instance.read(&path, session).await["cancellable"] == true;
    }
    let path = format!(
        "/v1/examinations/{}/observation/counts",
        published.examination
    );
    let counts = published.instance.read(&path, session).await;
    (each, counts["may_cancel_result"].clone())
}

/// Releases what the close of `published` kept, as the queue's worker does
/// within 15 seconds, which no test may wait for.
pub(crate) async fn release_at_close(published: &Published) {
    releases::release_due(&published.tenant().await)
        .await
        .expect("the results kept are released");
}

/// platform/results-release#Cancelling offered
/// platform/results-release#Result cancelled at the end
/// platform/results-release#Result kept
/// platform/results-release#Choice repeated and changed
/// platform/results-release#Cancel after a kept result is released
/// platform/results#Cancelled result among the results
/// platform/events#Result cancelled by its candidate
#[tokio::test]
async fn a_result_is_kept_or_cancelled_once_after_its_outcomes_are_read() {
    let published = planets(2, "at_completion").await;
    assert_eq!(published.read().await["candidates_may_cancel"], true);
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let (cancelling, cancelled) = ended(&published, 0).await;
    let entry = followed(&published, &cancelling).await;
    assert_eq!(
        (&entry["candidates_may_cancel"], &entry["result_choice"]),
        (&json!(true), &json!("open"))
    );
    let (status, offered) = as_candidate(&published, "/v1/entry/choice", &cancelling).await;
    assert_eq!(status, StatusCode::OK, "{offered}");
    assert_eq!(offered["attempt"], cancelled);
    assert_eq!(
        offered["outcomes"],
        json!([{ "identifier": "SCORE", "value": { "base": { "float": 0.0 } }, "maximum": 3.0 }])
    );
    let (status, _) = as_candidate(&published, "/v1/entry/results", &cancelling).await;
    assert_eq!(status, StatusCode::CONFLICT);

    for _ in 0..2 {
        let (status, chosen) = choose(&published, &cancelling, &cancelled, "cancelled").await;
        assert_eq!(status, StatusCode::OK, "{chosen}");
        assert_eq!(
            chosen,
            json!({ "attempt": cancelled, "choice": "cancelled" })
        );
    }
    let (status, refused) = choose(&published, &cancelling, &cancelled, "kept").await;
    assert_eq!(
        (status, &refused["code"]),
        (StatusCode::CONFLICT, &json!("result_chosen"))
    );
    let (status, refused) = as_candidate(&published, "/v1/entry/choice", &cancelling).await;
    assert_eq!(
        (status, &refused["code"]),
        (StatusCode::CONFLICT, &json!("result_chosen"))
    );
    assert_eq!(
        followed(&published, &cancelling).await["result_choice"],
        "cancelled"
    );
    let cancels = events_of(&published, &administrator, "result.cancelled").await;
    assert_eq!(cancels.len(), 1, "{cancels:?}");
    assert_eq!(cancels[0]["actor"], "candidate");
    assert_eq!(cancels[0]["resource"], published.codes[0].0.to_string());
    assert_eq!(
        cancels[0]["state"],
        json!({ "examination": published.examination, "attempt": cancelled })
    );

    let (keeping, kept) = ended(&published, 1).await;
    let (status, _) = choose(&published, &keeping, &kept, "kept").await;
    assert_eq!(status, StatusCode::OK);
    let (status, released) = as_candidate(&published, "/v1/entry/results", &keeping).await;
    assert_eq!(status, StatusCode::OK, "{released}");
    assert_eq!(released["results"][0]["attempt"], kept);
    let (status, refused) = choose(&published, &keeping, &kept, "cancelled").await;
    assert_eq!(
        (status, &refused["code"]),
        (StatusCode::CONFLICT, &json!("result_chosen"))
    );
    assert_eq!(
        followed(&published, &keeping).await["results_readable"],
        true
    );
    let release_events = events_of(&published, &administrator, "results.released").await;
    assert_eq!(release_events.len(), 1, "{release_events:?}");
    assert_eq!(release_events[0]["actor"], "assessment_platform");

    published.compute_ranks().await;
    let listed = results_of(&published, &administrator).await;
    let cancelled_results = of_entry(&published, &listed, 0);
    assert_eq!(cancelled_results["attempts"][0]["status"], "cancelled");
    assert_eq!(
        cancelled_results["attempts"][0]["outcomes"][0]["value"],
        json!({ "base": { "float": 0.0 } })
    );
    assert!(
        cancelled_results.get("rank").is_none(),
        "{cancelled_results}"
    );
    assert_eq!(of_entry(&published, &listed, 1)["rank"]["ranked"], 1);

    assert_eq!(published.close().await.status(), StatusCode::OK);
    let (entry, token) = published.entered(published.codes[0].0).await;
    assert_eq!(
        (&entry["result_choice"], &entry["results_readable"]),
        (&json!("cancelled"), &json!(false))
    );
    let (status, _) = as_candidate(&published, "/v1/entry/results", &token).await;
    assert_eq!(status, StatusCode::CONFLICT);
}

/// Staff release the results once the examination is closed. The one candidate
/// who has ended opened a single question, and cancelled the result: it is
/// counted, as one whose item declares no greatest score.
///
/// platform/results-release#Wrong key where candidates may cancel a result
#[tokio::test]
async fn the_keys_are_checked_a_day_after_a_candidate_has_ended_who_may_cancel_the_result() {
    let published = planets(2, "by_staff").await;
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let (entry, token, attempt) = started(&published, 0).await;
    answer(&token, &attempt, "I1", "ChoiceB").await;
    end(&token, &attempt).await;
    within(Duration::from_secs(30), || async {
        followed(&published, &entry).await["state"] == "completed"
    })
    .await;
    let (status, _) = choose(&published, &entry, &attempt, "cancelled").await;
    assert_eq!(status, StatusCode::OK);

    let brought_forward = sqlx::query(
        "UPDATE right_answers SET due_at = now()
         WHERE due_at BETWEEN now() + interval '23 hours' AND now() + interval '1 day'",
    )
    .execute(&published.instance.database.pool)
    .await
    .expect("the day has passed");
    assert_eq!(brought_forward.rows_affected(), 1);
    work_done(&published.instance, "right_answers").await;

    assert_eq!(published.read().await["state"], "published");
    let path = format!("/v1/examinations/{}/release", published.examination);
    let counts = published.instance.read(&path, &administrator).await;
    assert_eq!(
        (&counts["keys_counted"], &counts["keys_unchecked"]),
        (
            &json!(true),
            &json!([{ "reason": "no_greatest_score", "questions": 1 }])
        )
    );
}

/// platform/results-release#Choice made in another browser
/// platform/results-release#Outcomes before the choice
/// platform/results-release#Counted with a cancelled result
/// platform/results-release#Named entry whose result was cancelled
/// platform/results-release#Cancelled result left out of the release
/// platform/results#Export with a rank
/// platform/results#Result that can still be cancelled
/// platform/admission#Attempt limit reached
/// platform/invigilation#Result not chosen yet
#[tokio::test]
async fn a_result_not_chosen_by_the_close_is_kept_and_released_by_staff_with_those_kept() {
    let published = planets(3, "by_staff").await;
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let (_, unchosen) = ended(&published, 0).await;
    let (cancelling, cancelled) = ended(&published, 1).await;
    let (keeping, kept) = ended(&published, 2).await;
    for (session, attempt, choice) in [
        (&cancelling, &cancelled, "cancelled"),
        (&keeping, &kept, "kept"),
    ] {
        let (status, _) = choose(&published, session, attempt, choice).await;
        assert_eq!(status, StatusCode::OK);
    }

    let attempts = [&unchosen, &cancelled, &kept].map(String::as_str);
    let before = cancellable(&published, &administrator, attempts).await;
    assert_eq!(before, ([true, false, false], json!(1)));

    let (entry, elsewhere) = published.entered(published.codes[0].0).await;
    assert_eq!(
        (&entry["state"], &entry["result_choice"]),
        (&json!("completed"), &json!("open"))
    );
    let (status, offered) = as_candidate(&published, "/v1/entry/choice", &elsewhere).await;
    assert_eq!(
        (status, &offered["attempt"]),
        (StatusCode::OK, &json!(unchosen))
    );
    let refused = published.instance.enter(&published.codes[2].1).await;
    assert_eq!(refused.status(), StatusCode::CONFLICT);
    assert_eq!(refused.json::<Value>()["code"], "attempt_limit_reached");

    assert_eq!(published.close().await.status(), StatusCode::OK);
    let after = cancellable(&published, &administrator, attempts).await;
    assert_eq!(after, ([false; 3], json!(0)));
    let (status, refused) = choose(&published, &elsewhere, &unchosen, "cancelled").await;
    assert_eq!(
        (status, &refused["code"]),
        (StatusCode::CONFLICT, &json!("choice_closed"))
    );
    let (status, refused) = choose(&published, &keeping, &kept, "cancelled").await;
    assert_eq!(
        (status, &refused["code"]),
        (StatusCode::CONFLICT, &json!("result_chosen"))
    );
    let (entry, after_close) = published.entered(published.codes[2].0).await;
    assert_eq!(
        (&entry["result_choice"], &entry["results_readable"]),
        (&json!("kept"), &json!(false))
    );
    let (status, refused) = as_candidate(&published, "/v1/entry/results", &after_close).await;
    assert_eq!(
        (status, &refused["code"]),
        (StatusCode::CONFLICT, &json!("results_not_released"))
    );

    let path = format!("/v1/examinations/{}/release", published.examination);
    let counts = published.instance.read(&path, &administrator).await;
    let named = counts["releasable_entries"].clone();
    assert_eq!(
        counts,
        json!({
            "releasable": 2,
            "releasable_entries": named,
            "releasable_with_incidents": [],
            "not_final": 0,
            "held": 0,
            "held_entries": [],
            "released": 0,
            "results": 2,
            "to_rank": 0,
            "not_rescored": 0,
            "keys_to_check": [],
            // By then the answers may be counted or not.
            "keys_unchecked": counts["keys_unchecked"],
            "keys_counted": counts["keys_counted"],
            "wrong_options_lead": false,
            "corrected_content": [],
        })
    );
    let every: Vec<_> = published.codes.iter().map(|(entry, _)| *entry).collect();
    let refused = published.release(&administrator, Some(&every)).await;
    assert_eq!(refused.status(), StatusCode::CONFLICT);
    let refused: Value = refused.json();
    assert_eq!(
        refused["errors"].as_array().map(Vec::len),
        Some(1),
        "{refused}"
    );
    assert_eq!(refused["errors"][0]["field"], "/entries/1");
    let released: Value = published.release(&administrator, None).await.json();
    assert_eq!(released["not_released"], json!([]));
    let mut expected = [0, 2].map(|entry| json!(published.codes[entry].0));
    expected.sort_by_key(ToString::to_string);
    let mut entries = released["released"].as_array().cloned().unwrap_or_default();
    entries.sort_by_key(ToString::to_string);
    assert_eq!(entries, expected);
    let (entry, _) = published.entered(published.codes[1].0).await;
    assert_eq!(
        (&entry["result_choice"], &entry["results_readable"]),
        (&json!("cancelled"), &json!(false))
    );

    assert_eq!(
        exported(&published, &administrator).await,
        [["cancelled", ""], ["final", "1"], ["final", "1"]]
    );
}

/// platform/results-release#No choice by the close
/// platform/results-release#Release at completion
#[tokio::test]
async fn a_result_not_chosen_is_released_at_the_close_where_results_are_released_at_completion() {
    let mut members = cancelling("at_completion");
    members["candidates_read"] = json!("score_and_responses");
    let published =
        Published::by_administrator((&provatia_service_testing::content::files(), 1), &members)
            .await;
    let (entry_token, attempt) = ended(&published, 0).await;
    assert_eq!(
        followed(&published, &entry_token).await["results_readable"],
        false
    );

    assert_eq!(published.close().await.status(), StatusCode::OK);
    release_at_close(&published).await;

    assert_eq!(
        followed(&published, &entry_token).await["results_readable"],
        true
    );
    let review = published
        .kernel
        .get_delivery(&published.delivery)
        .await
        .expect("the delivery")
        .review_policy;
    assert_eq!(review, ReviewPolicy::Responses);
    let (status, refused) = choose(&published, &entry_token, &attempt, "cancelled").await;
    assert_eq!(
        (status, &refused["code"]),
        (StatusCode::CONFLICT, &json!("choice_closed"))
    );
}

/// The follower reads that the close ended the attempts only once the queue has
/// released what the close kept.
///
/// platform/results-release#Attempts ended by the close
#[tokio::test]
async fn the_results_of_attempts_that_the_close_ends_are_released_however_late_they_are_followed() {
    let mut members = cancelling("at_completion");
    members["admitted_by"] = json!("automatic");
    let proxy = RecordingProxy::start().await;
    let instance = Unserved::new(proxy.url().as_str()).await;
    let content = (&provatia_service_testing::content::files()[..], 2);
    let published = Published::as_staff(instance, content, &members, &[Role::Administrator]).await;
    let [writing, ended] = [0, 1].map(|entry| published.codes[entry].0);
    let writing = published.enter(writing).await;
    taken_attempt(&published, &writing).await;
    let ended = published.enter(ended).await;
    let (token, attempt) = taken_attempt(&published, &ended).await;
    let page = hold_next_page(&proxy).await;
    // An event ends the read at work, so that the next is held.
    end(&token, &attempt).await;
    page.arrived().await;

    assert_eq!(published.close().await.status(), StatusCode::OK);
    work_done(&published.instance, "releases").await;
    page.release();

    for token in [&writing, &ended] {
        within(Duration::from_secs(30), || async {
            followed(&published, token).await["results_readable"] == true
        })
        .await;
    }
}

/// platform/results-release#Entry reinstated after the close
/// platform/results-release#Release at completion
#[tokio::test]
async fn an_entry_withdrawn_while_its_candidate_had_not_chosen_is_released_once_it_is_reinstated() {
    let published = planets(1, "at_completion").await;
    ended(&published, 0).await;
    let entry = published.entry();
    let act = async |action: &str| {
        let path = format!("/v1/examinations/{}/{action}", published.examination);
        let acted = published
            .instance
            .post(
                &path,
                &published.session,
                &json!({ "reason": "Another person" }),
            )
            .await;
        assert_eq!(acted.status(), StatusCode::OK, "{}", acted.text());
    };
    act(&format!("entries/{entry}/withdrawal")).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    work_done(&published.instance, "releases").await;
    assert_eq!(released(&published).await, 0);

    act(&format!("entries/{entry}/reinstatement")).await;

    let (_, token) = published.entered(entry).await;
    within(Duration::from_secs(60), || async {
        followed(&published, &token).await["results_readable"] == true
    })
    .await;
}

/// How many entries of `published` are released.
async fn released(published: &Published) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM entries WHERE released_at IS NOT NULL")
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("the entries")
}

/// An examination whose delivery another client of the tenant deleted, for
/// which the kernel refuses every request, holds up no other's release.
#[tokio::test]
async fn a_release_at_the_close_the_kernel_refuses_holds_up_no_other_examination() {
    let mut members = cancelling("at_completion");
    members["candidates_read"] = json!("score_and_responses");
    let files = provatia_service_testing::content::files();
    let published = Published::by_administrator((&files, 1), &members).await;
    ended(&published, 0).await;
    let record = published.entries().await[0]["candidate_record"].clone();
    let other = published
        .another_examination("Planets, February", &[&record])
        .await;
    let path = format!("/v1/examinations/{other}");
    let mut change = members.clone();
    for given in ["opens_at", "closes_at"] {
        change.as_object_mut().map(|change| change.remove(given));
    }
    let session = &published.session;
    let changed = published.instance.patch(&path, session, &change).await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    let opened = publish(&published.instance, session, &other).await;
    assert_eq!(opened.status(), StatusCode::OK, "{}", opened.text());
    let codes = access_codes(&published.instance, session, &other).await;
    let entered: Value = published.instance.enter(&codes[0].1).await.json();
    let entry_token = entered["entry_token"].as_str().expect("an entry token");
    let act = async |action: &str| {
        let acted = published
            .instance
            .post(&format!("{path}/{action}"), session, None)
            .await;
        assert_eq!(acted.status(), StatusCode::OK, "{}", acted.text());
    };
    act(&format!("entries/{}/admission", codes[0].0)).await;
    let (token, attempt) = taken_attempt(&published, entry_token).await;
    end(&token, &attempt).await;
    published.completed(2).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    act("close").await;
    published
        .kernel
        .delete_delivery(&published.delivery)
        .await
        .expect("the delivery is deleted");
    // Neither released yet, where the queue's worker was quicker.
    sqlx::query("UPDATE entries SET released_at = NULL, released_by = NULL")
        .execute(&published.instance.database.pool)
        .await
        .expect("the entries are not released");

    release_at_close(&published).await;

    assert_eq!(
        followed(&published, entry_token).await["results_readable"],
        true
    );
}
