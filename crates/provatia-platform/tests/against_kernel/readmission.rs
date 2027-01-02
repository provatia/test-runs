//! Entries that wait while their attempt is open, as on a second computer,
//! and those admitted again to start a further attempt, with the one browser
//! in which an attempt goes on.

use provatia_kernel_client::AttemptState;
use provatia_platform::id::EntryId;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::waiting::told_of;
use crate::support::{Published, end, taken_attempt, timed_package};

/// How long a request waits for a change of the entry.
const FOLLOW: &str = "/v1/entry?seen=waiting&wait=55";

/// The state of the entry as the browser of `entry_token` reads it, with
/// what else it reads.
async fn followed(published: &Published, entry_token: &str) -> Value {
    let followed = published
        .as_candidate(Method::GET, "/v1/entry", entry_token)
        .await;
    assert_eq!(followed.status(), StatusCode::OK);
    followed.json()
}

/// The status of the kernel's answer to a read of `attempt` with the
/// candidate session token `token`.
async fn kernel_status(token: &str, attempt: &str) -> StatusCode {
    provatia_kernel_testing::candidate_status(token, &["v1", "attempts", attempt, "state"]).await
}

/// The seconds the test of `attempt` has left, as the candidate of `token`
/// reads them.
async fn remaining(token: &str, attempt: &str) -> f64 {
    let state = provatia_kernel_testing::send_as_candidate(
        token,
        Method::GET,
        &["v1", "attempts", attempt, "state"],
        None,
    )
    .await;
    state["remaining_times"][0]["seconds"]
        .as_f64()
        .expect("the seconds remaining")
}

/// The type of each event of `entry`, with the attempt it names.
async fn events(published: &Published, entry: EntryId) -> Vec<(String, Option<String>)> {
    sqlx::query_as(
        "SELECT type, state->>'attempt' FROM events WHERE resource = $1 ORDER BY sequence",
    )
    .bind(entry.to_string())
    .fetch_all(&published.instance.database.pool)
    .await
    .expect("the events")
}

/// The entry token of `entry`, entered and admitted.
async fn admitted(published: &Published, entry: EntryId) -> String {
    let entry_token = published.enter(entry).await;
    let admitted = published.admit(entry).await;
    assert_eq!(admitted.status(), StatusCode::OK, "{}", admitted.text());
    entry_token
}

/// platform/admission#Candidate moves to another computer
/// platform/admission#Earlier entry token after a readmission
/// platform/events#Readmission
#[tokio::test]
async fn a_readmitted_attempt_goes_on_in_the_second_browser_alone() {
    let published = Published::of_package(&timed_package(1..=2, 3_000), 1).await;
    let entry = published.entry();
    let first = admitted(&published, entry).await;
    let (first_token, attempt) = taken_attempt(&published, &first).await;
    let left = remaining(&first_token, &attempt).await;
    let second = published.enter(entry).await;
    assert_eq!(kernel_status(&first_token, &attempt).await, StatusCode::OK);

    let readmitted = published.admit(entry).await;

    assert_eq!(readmitted.status(), StatusCode::OK);
    assert_eq!(readmitted.json::<Value>()["attempt_count"], 1);
    let (second_token, same) = taken_attempt(&published, &second).await;
    assert_eq!(same, attempt);
    let left_now = remaining(&second_token, &attempt).await;
    assert!(
        (0.0..60.0).contains(&(left - left_now)),
        "{left} {left_now}"
    );
    assert_eq!(
        kernel_status(&first_token, &attempt).await,
        StatusCode::UNAUTHORIZED
    );
    let refused = published
        .as_candidate(Method::POST, "/v1/entry/candidate-session-tokens", &first)
        .await;
    assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(followed(&published, &first).await["ended"], "replaced");
    assert_eq!(published.attempts(None).await, [AttemptState::InProgress]);
    let named = |kind: &str, attempt: Option<&String>| (kind.to_owned(), attempt.cloned());
    assert_eq!(
        events(&published, entry).await,
        [
            named("entry.added", None),
            named("entry.waiting", None),
            named("entry.admitted", None),
            named("attempt.started", Some(&attempt)),
            named("entry.waiting", Some(&attempt)),
            named("entry.admitted", Some(&attempt)),
        ]
    );
}

/// platform/admission#Code used by someone else
#[tokio::test]
async fn an_attempt_is_not_interrupted_by_another_person_who_is_refused() {
    let published = Published::with_entries(1).await;
    let entry = published.entry();
    let candidate = admitted(&published, entry).await;
    let (token, attempt) = taken_attempt(&published, &candidate).await;
    let other = published.enter(entry).await;
    assert_eq!(followed(&published, &candidate).await["state"], "admitted");
    assert_eq!(followed(&published, &other).await["state"], "waiting");
    let untaken = published
        .as_candidate(Method::POST, "/v1/entry/candidate-session-tokens", &other)
        .await;
    assert_eq!(untaken.status(), StatusCode::CONFLICT);
    let waiting = published.as_candidate(Method::GET, FOLLOW, &other);
    let refusal = format!("entries/{entry}/refusal");

    let pool = &published.instance.database.pool;
    let (reported, refused) = told_of(pool, waiting, published.act(&refusal)).await;

    assert_eq!(refused.json::<Value>()["state"], "admitted");
    assert_eq!(reported.json::<Value>()["ended"], "refused");
    assert_eq!(kernel_status(&token, &attempt).await, StatusCode::OK);
    let (reloaded, same) = taken_attempt(&published, &candidate).await;
    assert_eq!(same, attempt);
    assert_eq!(kernel_status(&reloaded, &attempt).await, StatusCode::OK);
    let ended = published
        .as_candidate(Method::POST, "/v1/entry/candidate-session-tokens", &other)
        .await;
    assert_eq!(ended.status(), StatusCode::UNAUTHORIZED);
}

/// The browser admitted before is reloaded while the entry waits for
/// another one, and takes the attempt again.
#[tokio::test]
async fn the_browser_admitted_before_keeps_the_attempt_while_the_entry_waits() {
    let published = Published::with_entries(1).await;
    let entry = published.entry();
    let first = admitted(&published, entry).await;
    let (_, attempt) = taken_attempt(&published, &first).await;
    published.enter(entry).await;

    let (reloaded, same) = taken_attempt(&published, &first).await;

    assert_eq!(same, attempt);
    assert_eq!(kernel_status(&reloaded, &attempt).await, StatusCode::OK);
}

/// platform/entries#Code replaced during the attempt
/// platform/entries#Another candidate let in with the code during the attempt
#[tokio::test]
async fn a_code_replaced_during_the_attempt_leaves_it_to_its_candidate() {
    let published = Published::of_package(&timed_package(1..=2, 3_000), 1).await;
    let entry = published.entry();
    let first = admitted(&published, entry).await;
    let (_, attempt) = taken_attempt(&published, &first).await;
    let other = published.enter(entry).await;

    let code = published.replace_code(entry).await;

    assert_eq!(followed(&published, &other).await["ended"], "replaced");
    let nobody = published.admit(entry).await;
    assert_eq!(
        nobody.json_with(StatusCode::CONFLICT)["code"],
        "entry_not_waiting"
    );
    let (_, same) = taken_attempt(&published, &first).await;
    assert_eq!(same, attempt);
    let entered = published.instance.enter(&code).await;
    let entered = entered.json_with(StatusCode::CREATED);
    assert_eq!(entered["candidate_entry"]["state"], "waiting", "{entered}");
    assert_eq!(followed(&published, &first).await["state"], "admitted");
}

/// platform/entries#Somebody else who writes with the code
#[tokio::test]
async fn whoever_writes_with_a_code_seen_is_put_out_and_its_candidate_goes_on() {
    let published = Published::of_package(&timed_package(1..=2, 3_000), 1).await;
    let entry = published.entry();
    let stranger = admitted(&published, entry).await;
    let (token, attempt) = taken_attempt(&published, &stranger).await;
    let examination = format!("/v1/examinations/{}", published.examination);
    let (instance, session) = (&published.instance, &published.session);
    let listed = format!("{examination}/access-codes");
    let listed: Value = instance.get(&listed, session).await.json();
    assert_eq!(listed["data"][0]["attempt_open"], true, "{listed}");

    let replaced = instance
        .post(
            &format!("{examination}/entries/{entry}/access-code"),
            session,
            &json!({ "include_open_attempt": true }),
        )
        .await;

    let code = replaced.json_with(StatusCode::OK)["access_code"].clone();
    assert_eq!(
        kernel_status(&token, &attempt).await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(followed(&published, &stranger).await["ended"], "replaced");
    let refused = published
        .as_candidate(
            Method::POST,
            "/v1/entry/candidate-session-tokens",
            &stranger,
        )
        .await;
    assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(published.entries().await[0]["state"], "admitted");
    let entered = instance.enter(code.as_str().expect("a code")).await;
    let entered = entered.json_with(StatusCode::CREATED);
    published.admit(entry).await;
    let candidate = entered["entry_token"].as_str().expect("an entry token");
    let (renewed, same) = taken_attempt(&published, candidate).await;
    assert_eq!(same, attempt);
    assert_eq!(kernel_status(&renewed, &attempt).await, StatusCode::OK);
}

/// platform/admission#Time runs out while waiting for a readmission
#[tokio::test]
async fn an_entry_whose_attempt_runs_out_while_it_waits_is_completed_and_says_so() {
    let published = Published::of_package(&timed_package(1..=1, 8), 1).await;
    let entry = published.entry();
    let first = admitted(&published, entry).await;
    let (token, _) = taken_attempt(&published, &first).await;
    // The test's time runs from the first item the candidate reads.
    provatia_kernel_testing::move_to_item(&token, &taken(&published).await, "I1").await;
    let second = published.enter(entry).await;

    let reported = published.as_candidate(Method::GET, FOLLOW, &second).await;

    assert_eq!(reported.status(), StatusCode::OK);
    let reported: Value = reported.json();
    assert_eq!(reported["ended"], "completed");
    let again = published
        .as_candidate(Method::GET, "/v1/entry", &second)
        .await;
    assert_eq!(again.json::<Value>(), reported);
    let late = published.admit(entry).await;
    assert_eq!(late.status(), StatusCode::CONFLICT);
    assert_eq!(late.json::<Value>()["code"], "entry_not_waiting");
}

/// The attempt of the one entry of `published`.
async fn taken(published: &Published) -> String {
    published.entries().await[0]["attempt"]
        .as_str()
        .expect("an attempt")
        .to_owned()
}

/// platform/admission#Second attempt of two
#[tokio::test]
async fn an_entry_with_an_attempt_left_is_admitted_to_a_second() {
    let published = Published::with_two_attempts().await;
    let entry = published.entry();
    let first = admitted(&published, entry).await;
    let (token, attempt) = taken_attempt(&published, &first).await;
    end(&token, &attempt).await;
    published.completed(1).await;

    let second = published.enter(entry).await;
    let admitted = published.admit(entry).await;

    assert_eq!(admitted.status(), StatusCode::OK);
    let admitted: Value = admitted.json();
    assert_eq!(admitted["attempt_count"], 1);
    assert_eq!(admitted["attempt_open"], false);
    let (token, second_attempt) = taken_attempt(&published, &second).await;
    assert_ne!(second_attempt, attempt);
    assert_eq!(published.entries().await[0]["attempt_count"], 2);
    let mut attempts = published.attempts(None).await;
    attempts.sort_by_key(|state| *state == AttemptState::Completed);
    assert_eq!(
        attempts,
        [AttemptState::InProgress, AttemptState::Completed]
    );
    end(&token, &second_attempt).await;
    published.completed(1).await;
    let refused = published.instance.enter(&published.codes[0].1).await;
    assert_eq!(refused.status(), StatusCode::CONFLICT, "both are made");
}

/// platform/admission#Entry waiting with an attempt open
#[tokio::test]
async fn an_admission_of_every_waiting_entry_leaves_one_with_an_open_attempt_waiting() {
    let published = Published::with_entries(3).await;
    let moving = published.codes[2].0;
    let earlier = admitted(&published, moving).await;
    let (token, attempt) = taken_attempt(&published, &earlier).await;
    for (entry, _) in &published.codes {
        published.enter(*entry).await;
    }

    let answered: Value = published.act("admission").await.json();

    assert_eq!(answered["admitted"], 2);
    let left = answered["not_admitted"].as_array().expect("the entries");
    assert_eq!(left.len(), 1);
    assert_eq!(left[0]["entry"], moving.to_string());
    assert_eq!(left[0]["reason"], "attempt_open");
    let listed = published.entries().await;
    let state = |entry: EntryId| {
        listed
            .iter()
            .find(|listed| listed["id"] == entry.to_string())
            .map(|listed| listed["state"].clone())
    };
    assert_eq!(state(moving), Some(json!("waiting")));
    assert_eq!(state(published.codes[0].0), Some(json!("admitted")));
    assert_eq!(kernel_status(&token, &attempt).await, StatusCode::OK);
}
