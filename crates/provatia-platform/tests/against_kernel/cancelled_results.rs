//! Results their candidates keep or cancel, where the examination offers
//! it: read before the choice, chosen once, kept at the close without a
//! choice, and left out of what a cancelled result would count in.

use std::time::Duration;

use provatia_kernel_client::ReviewPolicy;
use provatia_platform::access::Role;
use provatia_platform::database::Database;
use provatia_platform::kernel::Kernel;
use provatia_platform::results::choices;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::{SendChecked, sealing_key};
use crate::support::{
    Published, access_codes, end, examination_members, open_window, publish, read, send, signed_in,
    taken_attempt, within,
};

/// The members of an examination open now whose candidates read `SCORE`,
/// may cancel it, and are ranked by it, and whose results are released as
/// `released`.
fn cancelling(released: &str) -> Value {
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

/// The answer to the choice `choice` of the result of `attempt`, made with
/// the entry token `token`.
async fn choose(
    published: &Published,
    token: &str,
    attempt: &str,
    choice: &str,
) -> (StatusCode, Value) {
    let answer = published
        .instance
        .request(
            Method::POST,
            &format!("/v1/entry/attempts/{attempt}/choice"),
        )
        .bearer_auth(token)
        .json(&json!({ "choice": choice }))
        .send_checked()
        .await;
    (answer.status(), answer.json())
}

/// The status and body of a candidate's request with `token` to `path`.
async fn as_candidate(published: &Published, path: &str, token: &str) -> (StatusCode, Value) {
    let answer = published.as_candidate(Method::GET, path, token).await;
    (answer.status(), answer.json())
}

/// The events of the organisation of `published` of the type `kind`, as
/// `session` reads them.
async fn events_of(published: &Published, session: &str, kind: &str) -> Vec<Value> {
    let events = read(&published.instance, session, "/v1/events").await;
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
    read(&published.instance, session, &path).await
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
        .with_session(
            Method::GET,
            &format!("/v1/examinations/{}/results/export", published.examination),
            session,
        )
        .send_checked()
        .await;
    let mut statuses = exported.columns(["status", "rank"]);
    statuses.sort_unstable();
    statuses
}

/// Releases what the close of `published` kept, as the queue's worker does
/// within 15 seconds, which no test may wait for.
async fn release_at_close(published: &Published) {
    let database = Database::open(published.instance.database.pool.clone())
        .await
        .expect("the outbox of another instance");
    let kernel = Kernel::new(
        provatia_kernel_client::KernelUrl::new(provatia_kernel_testing::kernel_url())
            .expect("a kernel URL"),
    );
    choices::release_at_close(
        &database,
        &kernel,
        &sealing_key(),
        published.organization().await,
    )
    .await
    .expect("the results kept are released");
}

/// platform/examinations#Cancelling offered
/// platform/results#Result cancelled at the end
/// platform/results#Result kept
/// platform/results#Choice repeated and changed
/// platform/results#Cancel after a kept result is released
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

/// platform/results#Choice made in another browser
/// platform/results#Outcomes before the choice
/// platform/results#Counted with a cancelled result
/// platform/results#Named entry whose result was cancelled
/// platform/results#Cancelled result left out of the release
/// platform/results#Export with a rank
/// platform/admission#Attempt limit reached
#[tokio::test]
async fn a_result_not_chosen_by_the_close_is_kept_and_released_by_staff_with_those_kept() {
    let published = planets(3, "by_staff").await;
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let (_, unchosen) = ended(&published, 0).await;
    let (cancelling, cancelled) = ended(&published, 1).await;
    let (keeping, kept) = ended(&published, 2).await;
    assert_eq!(
        choose(&published, &cancelling, &cancelled, "cancelled")
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        choose(&published, &keeping, &kept, "kept").await.0,
        StatusCode::OK
    );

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
    let refused = published
        .instance
        .request(Method::POST, "/v1/entry")
        .json(&json!({ "access_code": published.codes[2].1 }))
        .send_checked()
        .await;
    assert_eq!(refused.status(), StatusCode::CONFLICT);
    assert_eq!(refused.json::<Value>()["code"], "attempt_limit_reached");

    assert_eq!(published.close().await.status(), StatusCode::OK);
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

    let counts = read(
        &published.instance,
        &administrator,
        &format!("/v1/examinations/{}/release", published.examination),
    )
    .await;
    let named = counts["releasable_entries"].clone();
    assert_eq!(
        counts,
        json!({
            "releasable": 2,
            "releasable_entries": named,
            "not_final": 0,
            "released": 0,
            "results": 2,
            "not_rescored": 0,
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

/// platform/results#No choice by the close
/// platform/results#Release at completion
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
    let entered: Value = published
        .instance
        .request(Method::POST, "/v1/entry")
        .json(&json!({ "access_code": codes[0].1 }))
        .send_checked()
        .await
        .json();
    let entry_token = entered["entry_token"].as_str().expect("an entry token");
    let act = async |action: &str| {
        let acted = published
            .instance
            .with_session(Method::POST, &format!("{path}/{action}"), session)
            .send_checked()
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

/// platform/examinations#Cancelling where candidates read nothing
/// platform/access#Cancelling offered by an invigilator
#[tokio::test]
async fn cancelling_is_refused_where_candidates_read_nothing_and_to_who_may_not_release() {
    let (instance, administrator, _) = signed_in(&[Role::Administrator]).await;
    let test = json!({ "id": "tst_01m92pkxq2ebc9va3d6mefk9v4", "version": 1 });
    let mut members = examination_members(&test, &open_window());
    members["candidates_may_cancel"] = json!(true);
    members["candidates_read"] = json!("nothing");
    let refused = send(
        &instance,
        &administrator,
        (Method::POST, "/v1/examinations"),
        Some(&members),
        StatusCode::UNPROCESSABLE_ENTITY,
    )
    .await;
    assert_eq!(refused["errors"][0]["field"], "/candidates_may_cancel");

    let organization: uuid::Uuid = sqlx::query_scalar("SELECT organization_id FROM organizations")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the organisation");
    let invigilator = instance
        .staff_session(
            organization.into(),
            "citra@example.org",
            &[Role::Invigilator],
        )
        .await;
    members["candidates_read"] = json!("score");
    let forbidden = send(
        &instance,
        &invigilator,
        (Method::POST, "/v1/examinations"),
        Some(&members),
        StatusCode::FORBIDDEN,
    )
    .await;
    assert_eq!(forbidden["code"], "missing_scope");
    assert!(
        forbidden["detail"]
            .as_str()
            .is_some_and(|detail| detail.contains("results:release")),
        "{forbidden}"
    );
    let listed = read(&instance, &administrator, "/v1/examinations").await;
    assert_eq!(listed["data"], json!([]));
}
