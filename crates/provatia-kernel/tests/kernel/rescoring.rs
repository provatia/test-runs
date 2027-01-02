//! Rescoring a delivery with another version of one of its items.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use provatia_test_cat_engine::{Operation, SectionSettings, TestCatEngine};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::OffsetDateTime;

use crate::large_tests::start_beside;
use crate::results::supply;
use crate::support::adaptive::{
    adaptive_attempt, adaptive_section, answer_and_move, first_score_told, presented, two_stages,
};
use crate::support::documents::{
    ESSAY, ITEM_TYPE, QTI, TEST_TYPE, item, item_of, item_ref, package, processed_item_of,
    templated_item, test,
};
use crate::support::{
    CandidateAttempt, TenantClient, attempt_uuid, float, hold_after_insertion,
    hold_before_deletion, poll, poll_within, server_process, without_grants,
};

/// The candidates of the attempts the tests complete after the first.
const CANDIDATES: [&str; 2] = ["cand-42", "cand-58"];

/// The kernel's lock timeout (`provatia-service`'s `database.rs`): a worker
/// waiting longer for a row a test holds fails.
const LOCK_TIMEOUT: Duration = Duration::from_secs(10);

/// The longest a test waits, while it holds up the kernel, for one change
/// it observes: it waits for at most two that the kernel makes in its own
/// time before it releases what it holds, which stays within
/// [`LOCK_TIMEOUT`].
const HOLD_LIMIT: Duration = Duration::from_secs(4);

/// The planets test's item `I1`, the red planet, with `correct` as its correct
/// response in the place of `ChoiceB`.
pub(crate) fn red_planet(correct: &str) -> String {
    String::from_utf8(provatia_service_testing::content::file("items/item-1.xml"))
        .expect("the item is UTF-8")
        .replace(
            "<qti-value>ChoiceB</qti-value>",
            &format!("<qti-value>{correct}</qti-value>"),
        )
}

/// [`red_planet`] with `correct` as its correct response, whose prompt says
/// "called" in the place of "known as".
fn reworded(correct: &str) -> String {
    red_planet(correct).replace(
        "Which planet is known as the red planet?",
        "Which planet is called the red planet?",
    )
}

/// A client of the tenant of `attempt` that reads deliveries, events, and
/// results.
pub(crate) async fn reader(attempt: &CandidateAttempt) -> TenantClient {
    attempt
        .tenant
        .client_with(&["deliveries:read", "events:read", "results:read"])
        .await
}

/// Retrieves the first item, `I1`, of `attempt`, answers it with `answer`
/// when given, and ends the attempt.
async fn answer_and_end(attempt: &CandidateAttempt, answer: Option<&str>) {
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    if let Some(answer) = answer {
        let saved = attempt.save("I1", "save-1", 0, answer).await;
        assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    }
    let ended = attempt.end().await;
    assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
}

/// An attempt of a delivery of the planets test, completed with `answer`.
pub(crate) async fn answered(answer: Option<&str>) -> CandidateAttempt {
    let attempt = CandidateAttempt::start().await;
    answer_and_end(&attempt, answer).await;
    attempt
}

/// An attempt of the delivery of `attempt`, for `candidate`, completed with
/// `answer`.
async fn answered_for(
    attempt: &CandidateAttempt,
    candidate: &str,
    answer: Option<&str>,
) -> CandidateAttempt {
    let another = attempt.start_for(candidate).await;
    answer_and_end(&another, answer).await;
    another
}

/// The test the delivery of `attempt` delivers, as `reader` finds it.
pub(crate) async fn delivered_test(attempt: &CandidateAttempt, reader: &TenantClient) -> Value {
    let delivered = delivery(reader, attempt).await;
    attempt
        .tenant
        .client
        .get(&format!(
            "/v1/content/{}",
            delivered["test"].as_str().expect("the delivery's test")
        ))
        .await
        .json()
}

/// Stores `document` as the next version of the item of the reference `I1`
/// of the test the delivery of `attempt` delivers, at `path` of the test's
/// root, as `reader` finds the test; returns the item's identifier and the
/// version's number.
pub(crate) async fn revise_item(
    attempt: &CandidateAttempt,
    reader: &TenantClient,
    path: &str,
    document: &str,
) -> (String, i64) {
    revise_item_of("I1", attempt, reader, path, document).await
}

/// [`revise_item`], for the item of the reference `reference`.
pub(crate) async fn revise_item_of(
    reference: &str,
    attempt: &CandidateAttempt,
    reader: &TenantClient,
    path: &str,
    document: &str,
) -> (String, i64) {
    let client = &attempt.tenant.client;
    let test = delivered_test(attempt, reader).await;
    let item = test["items"]
        .as_array()
        .expect("the test pins items")
        .iter()
        .find(|pinned| pinned["reference"] == reference)
        .and_then(|pinned| pinned["item"].as_str())
        .expect("the test pins an item for the reference")
        .to_owned();
    let root = test["root"].as_str().expect("the test has a root");
    let revised = client
        .create_version(&item, root, path, document, None)
        .await;
    assert_eq!(revised.status, StatusCode::CREATED, "{}", revised.text());
    let version = revised.json()["version"]
        .as_i64()
        .expect("the version's number");
    (item, version)
}

/// Asks to rescore the delivery of `attempt` with version `version` of
/// `item`.
async fn rescore(attempt: &CandidateAttempt, item: &str, version: i64) -> (StatusCode, Value) {
    let response = attempt
        .tenant
        .client
        .post_json(
            &format!("/v1/deliveries/{}/rescoring", attempt.delivery),
            &json!({ "item": item, "version": version }),
            None,
        )
        .await;
    (response.status, response.json())
}

/// [`rescore`], which the kernel accepts.
pub(crate) async fn rescore_accepted(
    attempt: &CandidateAttempt,
    item: &str,
    version: i64,
) -> Value {
    let (status, accepted) = rescore(attempt, item, version).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{accepted}");
    accepted
}

/// The result of `attempt`, as `reader` reads it.
pub(crate) async fn result(reader: &TenantClient, attempt: &CandidateAttempt) -> Value {
    let response = reader
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.text());
    response.json()
}

/// The delivery of `attempt`, as `reader` reads it.
pub(crate) async fn delivery(reader: &TenantClient, attempt: &CandidateAttempt) -> Value {
    reader
        .get(&format!("/v1/deliveries/{}", attempt.delivery))
        .await
        .json()
}

/// The `delivery.rescored` events `reader` reads once there are `count`.
pub(crate) async fn rescored(reader: &TenantClient, count: usize) -> Vec<Value> {
    reader
        .events("delivery.rescored", |events| events.len() >= count)
        .await
}

/// A transaction of the test that holds up the kernel.
struct Holding {
    transaction: sqlx::Transaction<'static, sqlx::Postgres>,
    /// The server process of the transaction's session.
    pid: i32,
    /// When the lock was taken.
    since: Instant,
}

impl Holding {
    /// Begins a transaction on `database` that locks the record of
    /// `attempt`.
    async fn new(database: &PgPool, attempt: &CandidateAttempt) -> Self {
        let mut transaction = database.begin().await.expect("a transaction begins");
        sqlx::query("SELECT FROM attempts WHERE attempt_id = $1 FOR UPDATE")
            .bind(attempt_uuid(&attempt.id))
            .execute(&mut *transaction)
            .await
            .expect("the attempt's row is locked");
        Self::by(transaction).await
    }

    /// The hold of `transaction`, which has just taken its lock.
    async fn by(mut transaction: sqlx::Transaction<'static, sqlx::Postgres>) -> Self {
        Self {
            pid: server_process(&mut transaction).await,
            transaction,
            since: Instant::now(),
        }
    }

    /// The sessions of `database` that wait for the lock, once there are
    /// `count` or [`HOLD_LIMIT`] passes. A second session waiting for a row
    /// waits for the first, which holds the row's tuple lock, so the count
    /// follows each session's blockers back to the transaction.
    async fn waiting(&self, database: &PgPool, count: i64) -> i64 {
        poll_within(
            HOLD_LIMIT,
            async || {
                sqlx::query_scalar::<_, i64>(
                    "WITH RECURSIVE waiting (pid) AS (
                         SELECT pid FROM pg_stat_activity WHERE $1 = ANY(pg_blocking_pids(pid))
                         UNION
                         SELECT activity.pid FROM pg_stat_activity activity, waiting
                         WHERE waiting.pid = ANY(pg_blocking_pids(activity.pid))
                     )
                     SELECT count(*) FROM waiting",
                )
                .bind(self.pid)
                .fetch_one(database)
                .await
                .expect("the sessions waiting for the lock are read")
            },
            |waiting| *waiting >= count,
        )
        .await
    }

    /// Releases the lock, asserting that it was held for less than
    /// [`LOCK_TIMEOUT`], so that no worker's wait for it failed.
    async fn release(self) {
        let held = self.since.elapsed();
        assert!(held < LOCK_TIMEOUT, "the lock was held for {held:?}");
        self.transaction
            .commit()
            .await
            .expect("the lock is released");
    }
}

/// The count of bulk jobs of `database`, once none is left or the poll's
/// deadline passes.
async fn jobs_ended(database: &PgPool) -> i64 {
    poll(
        async || {
            sqlx::query_scalar("SELECT count(*) FROM bulk_jobs")
                .fetch_one(database)
                .await
                .expect("the bulk jobs are counted")
        },
        |jobs| *jobs == 0,
    )
    .await
}

/// kernel/results#Wrong answer key corrected
/// kernel/results#Progress during rescoring
/// kernel/results#Replacements listed
#[tokio::test]
async fn a_corrected_answer_key_revises_every_result_that_holds_the_item() {
    let right = answered(Some("ChoiceB")).await;
    let reader = reader(&right).await;
    let wrong = answered_for(&right, CANDIDATES[0], Some("ChoiceA")).await;
    let unanswered = answered_for(&right, CANDIDATES[1], None).await;
    assert_eq!(delivery(&reader, &right).await["replacements"], json!([]));
    let (item, version) =
        revise_item(&right, &reader, "items/item-1.xml", &red_planet("ChoiceA")).await;

    // The job re-evaluates the attempts in the order they started, and waits
    // for the second while the test holds its row.
    let database = right.tenant.database();
    let holding = Holding::new(&database, &wrong).await;
    let asked = async || {
        let path = format!("/v1/deliveries/{}/rescoring", right.delivery);
        let body = json!({ "item": item, "version": version });
        let client = &right.tenant.client;
        let answer = client.post_json(&path, &body, Some("rescoring")).await;
        assert_eq!(answer.status, StatusCode::ACCEPTED, "{}", answer.text());
        answer.json()
    };
    let accepted = asked().await;
    assert_eq!(asked().await["replacements"], accepted["replacements"]);
    assert_eq!(
        (&accepted["rescoring"], &accepted["replacements"]),
        (
            &json!({ "attempts_rescored": 0, "attempts_skipped": 0, "attempts_remaining": 3 }),
            &json!([{ "item": item, "version": 2 }])
        )
    );
    assert_eq!(
        accepted["accepted_rescorings"],
        json!([{ "item": item, "version": 2, "idempotency_key": "rescoring" }])
    );
    let progress = poll_within(
        HOLD_LIMIT,
        async || delivery(&reader, &right).await["rescoring"].clone(),
        |progress| progress["attempts_rescored"] == 1,
    )
    .await;
    assert_eq!(
        progress,
        json!({ "attempts_rescored": 1, "attempts_skipped": 0, "attempts_remaining": 2 })
    );
    let listed = reader.get("/v1/deliveries").await.json();
    assert_eq!(listed["data"][0]["rescoring"], progress);
    holding.release().await;

    rescored(&reader, 1).await;
    assert_eq!(jobs_ended(&database).await, 0, "the job ends");
    let events = rescored(&reader, 1).await;
    assert_eq!(
        (events.len(), &events[0]["state"]),
        (1, &json!({ "attempts_skipped": 0, "skipped": [] }))
    );
    let delivered = delivery(&reader, &right).await;
    assert!(delivered.get("rescoring").is_none(), "{delivered}");
    assert_eq!(
        delivered["replacements"],
        json!([{ "item": item, "version": 2 }])
    );
    let taken_in = json!([{ "number": 1, "replacements": [{ "item": item, "version": 2 }] }]);
    let change = json!({ "kind": "rescoring", "rescorings": taken_in });
    for (attempt, score) in [(&right, 0.0), (&wrong, 1.0)] {
        let revised = result(&reader, attempt).await;
        let scored = &revised["items"][0];
        assert_eq!(
            (
                &revised["revision"],
                &revised["reason"],
                &revised["change"],
                &scored["delivered_version"],
                &scored["scored_version"],
                &scored["outcomes"]["SCORE"],
                &revised["test_outcomes"]["SCORE"]
            ),
            (
                &json!(2),
                &json!("rescored"),
                &change,
                &json!(1),
                &json!(2),
                &float(score),
                &float(score)
            ),
            "{}",
            attempt.id
        );
    }
    let kept = result(&reader, &unanswered).await;
    assert_eq!(
        (
            &kept["revision"],
            &kept["items"][0]["scored_version"],
            &kept["test_outcomes"]["SCORE"]
        ),
        (&json!(2), &json!(2), &float(0.0)),
        "a score that stays is said to be the replacement's"
    );
}

/// A result awaiting the score of `I2`, an essay, stays awaiting it when the
/// rescoring of `I1` revises it.
#[tokio::test]
async fn a_rescored_result_awaiting_an_external_score_keeps_awaiting_it() {
    let files: Vec<(String, Vec<u8>)> = provatia_service_testing::content::files()
        .into_iter()
        .map(|(name, bytes)| {
            if name == "items/item-2.xml" {
                (name, ESSAY.as_bytes().to_vec())
            } else {
                (name, bytes)
            }
        })
        .collect();
    let attempt = CandidateAttempt::start_of_package(&files).await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let saved = attempt.save("I1", "save-1", 0, "ChoiceA").await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    let moved = attempt.move_from("I1", "next").await;
    assert_eq!(moved.status, StatusCode::OK, "{}", moved.text());
    let revision = moved.json()["revision"].as_i64().expect("a revision");
    let essay = json!({ "RESPONSE": { "base": { "string": "Iron oxide covers it." } } });
    let saved = attempt
        .save_responses("I2", "save-2", revision, &essay)
        .await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    let revision = saved.json()["revision"].as_i64().expect("a revision");
    let submitted = attempt.submit("I2", revision).await;
    assert_eq!(submitted.status, StatusCode::OK, "{}", submitted.text());
    let ended = attempt.end().await;
    assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
    let reader = reader(&attempt).await;
    assert_eq!(
        result(&reader, &attempt).await["status"],
        "pending_external_scoring"
    );
    let (item, version) = revise_item(
        &attempt,
        &reader,
        "items/item-1.xml",
        &red_planet("ChoiceA"),
    )
    .await;
    rescore_accepted(&attempt, &item, version).await;
    rescored(&reader, 1).await;
    let revised = result(&reader, &attempt).await;
    assert_eq!(
        (&revised["revision"], &revised["reason"], &revised["status"]),
        (
            &json!(2),
            &json!("rescored"),
            &json!("pending_external_scoring")
        )
    );
    let events = reader
        .events("result.revised", |events| !events.is_empty())
        .await;
    assert_eq!(
        events
            .iter()
            .map(|event| (&event["state"]["status"], &event["state"]["revision"]))
            .collect::<Vec<_>>(),
        [(&json!("pending_external_scoring"), &json!(2))]
    );
}

/// kernel/content-repository#Delivery whose test is being read
#[tokio::test]
async fn a_rescoring_that_reads_its_version_keeps_no_start_waiting() {
    let attempt = CandidateAttempt::start().await;
    let reader = reader(&attempt).await;
    let (item, version) = revise_item(
        &attempt,
        &reader,
        "items/item-1.xml",
        &red_planet("ChoiceA"),
    )
    .await;
    let rescoring = rescore(&attempt, &item, version);
    let (status, answer) = start_beside(&attempt.tenant, &attempt.delivery, rescoring).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{answer}");
}

/// kernel/results#Incompatible replacement
/// kernel/results#Replacement that changes external scoring
/// kernel/results#Replacement that lacks the score
#[tokio::test]
async fn a_replacement_declaring_its_variables_otherwise_or_already_delivered_is_refused() {
    let attempt = answered(Some("ChoiceB")).await;
    let reader = reader(&attempt).await;
    let before = result(&reader, &attempt).await;
    let multiple = red_planet("ChoiceB").replace(
        r#"cardinality="single" base-type="identifier""#,
        r#"cardinality="multiple" base-type="identifier""#,
    );
    let (item, multiple) = revise_item(&attempt, &reader, "items/item-1.xml", &multiple).await;
    let externally_scored = red_planet("ChoiceA").replace(
        r#"identifier="SCORE" cardinality="single" base-type="float""#,
        r#"identifier="SCORE" cardinality="single" base-type="float" external-scored="human""#,
    );
    let (_, externally_scored) =
        revise_item(&attempt, &reader, "items/item-1.xml", &externally_scored).await;
    let renamed = item_of(
        "red-planet",
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
  <qti-outcome-declaration identifier="POINTS" cardinality="single" base-type="float"/>"#,
        r#"<qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
      <qti-simple-choice identifier="ChoiceA">Mars</qti-simple-choice>
    </qti-choice-interaction>"#,
    );
    let (_, renamed) = revise_item(&attempt, &reader, "items/item-1.xml", &renamed).await;
    let root = delivered_test(&attempt, &reader).await["root"].clone();
    let other = attempt
        .tenant
        .client
        .create_content(
            root.as_str().expect("the test has a root"),
            "items/other.xml",
            &crate::support::documents::item("other-planet", "Other planet", None),
            None,
        )
        .await;
    assert_eq!(other.status, StatusCode::CREATED, "{}", other.text());
    let other_item = other.json()["id"]
        .as_str()
        .expect("the item has an identifier")
        .to_owned();

    for (refused_item, version, member, named) in [
        (item.as_str(), multiple, "/version", "RESPONSE"),
        (item.as_str(), externally_scored, "/version", "SCORE"),
        (
            item.as_str(),
            renamed,
            "/version",
            "SCORE of the item reference I1",
        ),
        (item.as_str(), 1, "/version", "delivers"),
        (item.as_str(), 9, "/version", "9"),
        (other_item.as_str(), 1, "/item", ""),
    ] {
        let (status, refused) = rescore(&attempt, refused_item, version).await;
        assert_eq!(
            (status, &refused["code"], &refused["errors"][0]["field"]),
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                &json!("invalid_request"),
                &json!(member)
            ),
            "version {version} of {refused_item}"
        );
        let detail = refused["errors"][0]["detail"].as_str();
        assert!(
            detail.is_some_and(|detail| detail.contains(named)),
            "{refused}"
        );
    }
    assert_eq!(result(&reader, &attempt).await, before);
    let delivered = delivery(&reader, &attempt).await;
    assert!(delivered.get("rescoring").is_none(), "{delivered}");
    assert_eq!(delivered["replacements"], json!([]));
}

/// kernel/results#Replacement that presents another stimulus
#[tokio::test]
async fn a_replacement_presenting_a_stimulus_the_test_does_not_pin_is_refused() {
    let attempt = answered(Some("ChoiceB")).await;
    let reader = reader(&attempt).await;
    let root = delivered_test(&attempt, &reader).await["root"].clone();
    let passage = attempt
        .tenant
        .client
        .create_content(
            root.as_str().expect("the test has a root"),
            "stimuli/passage.xml",
            &crate::support::documents::stimulus("passage", "The red planet"),
            None,
        )
        .await;
    assert_eq!(passage.status, StatusCode::CREATED, "{}", passage.text());
    let presenting = red_planet("ChoiceB").replace(
        "<qti-stylesheet",
        r#"<qti-assessment-stimulus-ref identifier="passage" href="../stimuli/passage.xml"/>
  <qti-stylesheet"#,
    );
    let (item, version) = revise_item(&attempt, &reader, "items/item-1.xml", &presenting).await;
    let (status, refused) = rescore(&attempt, &item, version).await;
    assert_eq!(
        (status, &refused["code"], &refused["errors"][0]["field"]),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            &json!("invalid_request"),
            &json!("/version")
        ),
        "{refused}"
    );
    let later = attempt.start_for("cand-later").await;
    assert_eq!(later.item().await.status, StatusCode::OK);
}

/// kernel/results#Replacement without the portable custom interaction
#[tokio::test]
async fn a_replacement_without_the_portable_custom_interaction_of_a_response_is_refused() {
    let declarations = r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>"#;
    let likert = item_of(
        "item",
        declarations,
        r#"<qti-portable-custom-interaction response-identifier="RESPONSE"
               custom-interaction-type-identifier="urn:fdc:example.org:pci:likert" module="likert">
             <qti-interaction-modules>
               <qti-interaction-module id="likert" primary-path="modules/likert"/>
             </qti-interaction-modules>
             <qti-interaction-markup><div class="likert"/></qti-interaction-markup>
           </qti-portable-custom-interaction>"#,
    );
    let attempt = CandidateAttempt::start_of_package(&package(&[
        (
            TEST_TYPE,
            "test.xml".to_owned(),
            test("planets", &item_ref("I1", "items/item.xml")),
        ),
        (ITEM_TYPE, "items/item.xml".to_owned(), likert),
        (
            "webcontent",
            "modules/likert.js".to_owned(),
            "define([], function () { return {}; });".to_owned(),
        ),
    ]))
    .await;
    let reader = reader(&attempt).await;
    let text_entry = item_of(
        "item",
        declarations,
        r#"<p>Which planet is red? <qti-text-entry-interaction response-identifier="RESPONSE"/></p>"#,
    );
    let (item, version) = revise_item(&attempt, &reader, "items/item.xml", &text_entry).await;
    let (status, refused) = rescore(&attempt, &item, version).await;
    assert_eq!(
        (status, &refused["code"], &refused["errors"][0]["field"]),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            &json!("invalid_request"),
            &json!("/version")
        )
    );
    let delivered = delivery(&reader, &attempt).await;
    assert_eq!(delivered["replacements"], json!([]));
}

/// The planets package, whose test leads a candidate who answers `I1` right past
/// `I2` to `I3`.
pub(crate) fn branching() -> Vec<(String, Vec<u8>)> {
    provatia_service_testing::content::edited(
        "test.xml",
        r#"navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section identifier="S1" title="Planets" visible="true">
      <qti-assessment-item-ref identifier="I1" href="items/item-1.xml"/>"#,
        r#"navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section identifier="S1" title="Planets" visible="true">
      <qti-assessment-item-ref identifier="I1" href="items/item-1.xml">
        <qti-branch-rule target="I3">
          <qti-match>
            <qti-variable identifier="I1.SCORE"/>
            <qti-base-value base-type="float">1</qti-base-value>
          </qti-match>
        </qti-branch-rule>
      </qti-assessment-item-ref>"#,
    )
}

/// kernel/results#Branch already taken
#[tokio::test]
async fn a_rescored_attempt_keeps_the_items_its_branch_presented() {
    let attempt = CandidateAttempt::start_of_package(&branching()).await;
    let reader = reader(&attempt).await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    for answered in [
        attempt.save("I1", "save-1", 0, "ChoiceB").await,
        attempt.submit("I1", 1).await,
        attempt.move_from("I1", "next").await,
        attempt.end().await,
    ] {
        assert_eq!(answered.status, StatusCode::OK, "{}", answered.text());
    }
    let keys = |result: &Value| -> Vec<Value> {
        result["items"]
            .as_array()
            .expect("the result lists its items")
            .iter()
            .map(|item| item["key"].clone())
            .collect()
    };
    let before = result(&reader, &attempt).await;
    assert_eq!(
        keys(&before),
        [json!("I1"), json!("I3")],
        "the branch skipped I2"
    );
    let (item, version) = revise_item(
        &attempt,
        &reader,
        "items/item-1.xml",
        &red_planet("ChoiceA"),
    )
    .await;

    rescore_accepted(&attempt, &item, version).await;
    rescored(&reader, 1).await;
    let revised = result(&reader, &attempt).await;
    assert_eq!(
        (
            &revised["revision"],
            &revised["items"][0]["outcomes"]["SCORE"]
        ),
        (&json!(2), &float(0.0))
    );
    assert_eq!(keys(&revised), [json!("I1"), json!("I3")]);
}

/// kernel/results#Time that runs out at the first question
/// kernel/results#Question never opened that is rescored
#[tokio::test]
async fn a_result_holds_what_each_item_never_opened_is_worth_as_its_last_version_says() {
    let of_difficulty = |default: &str| {
        let declared = r#"<qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>"#;
        let difficulty = format!(
            r#"{declared}<qti-outcome-declaration identifier="DIFFICULTY" cardinality="single" base-type="float"><qti-default-value><qti-value>{default}</qti-value></qti-default-value></qti-outcome-declaration>"#
        );
        item("hard", "Hard", None).replace(declared, &difficulty)
    };
    let never = r#"<qti-pre-condition><qti-base-value base-type="boolean">false</qti-base-value></qti-pre-condition>"#;
    let part = |identifier: &str, held: &str| {
        format!(
            r#"<qti-test-part identifier="{identifier}" navigation-mode="linear" submission-mode="individual">{held}</qti-assessment-section></qti-test-part>"#
        )
    };
    let section = |identifier: &str| {
        format!(
            r#"<qti-assessment-section identifier="{identifier}" title="Planets" visible="true">"#
        )
    };
    let given = [
        section("S1"),
        item_ref("I1", "easy.xml"),
        item_ref("I2", "easy.xml"),
        item_ref("I3", "hard.xml"),
    ];
    let passed_over = [never.to_owned(), section("S2"), item_ref("I4", "easy.xml")];
    let parts = part("P1", &given.concat()) + &part("P2", &passed_over.concat());
    let test = format!(
        r#"<qti-assessment-test xmlns="{QTI}" identifier="planets" title="Planets">{parts}</qti-assessment-test>"#
    );
    let attempt = CandidateAttempt::start_of_package(&package(&[
        (TEST_TYPE, "test.xml".to_owned(), test),
        (ITEM_TYPE, "easy.xml".to_owned(), item("easy", "Easy", None)),
        (ITEM_TYPE, "hard.xml".to_owned(), of_difficulty("1.5")),
    ]))
    .await;
    let reader = reader(&attempt).await;
    answer_and_end(&attempt, Some("ChoiceB")).await;

    let first = result(&reader, &attempt).await;
    let presented: Vec<&Value> = first["items"]
        .as_array()
        .expect("the result lists the items presented")
        .iter()
        .map(|item| &item["key"])
        .collect();
    assert_eq!(presented, ["I1"]);
    let unopened = |difficulty: f64| {
        json!({
            "I2": { "SCORE": float(0.0) },
            "I3": { "SCORE": float(0.0), "DIFFICULTY": float(difficulty) },
        })
    };
    assert_eq!(first["unopened_items"], unopened(1.5));

    let (item, version) =
        revise_item_of("I3", &attempt, &reader, "hard.xml", &of_difficulty("0.5")).await;
    rescore_accepted(&attempt, &item, version).await;
    rescored(&reader, 1).await;
    let revised = result(&reader, &attempt).await;
    assert_eq!(
        (&revised["revision"], &revised["unopened_items"]),
        (&json!(2), &unopened(0.5))
    );

    // One that stands for no question, as a page of instructions does, is in
    // the result no longer, and in each earlier revision as it was.
    let page = of_difficulty("0.5").replace(
        r#"identifier="hard""#,
        r#"identifier="hard" data-questions="0""#,
    );
    let (item, version) = revise_item_of("I3", &attempt, &reader, "hard.xml", &page).await;
    rescore_accepted(&attempt, &item, version).await;
    rescored(&reader, 2).await;
    for (revision, expected) in [
        (3, json!({ "I2": { "SCORE": float(0.0) } })),
        (2, unopened(0.5)),
        (1, unopened(1.5)),
    ] {
        let path = format!("/v1/attempts/{}/result/revisions/{revision}", attempt.id);
        let read = reader.get(&path).await.json();
        assert_eq!(read["unopened_items"], expected, "revision {revision}");
    }
}

/// kernel/results#Rescored item viewed
#[tokio::test]
async fn a_rescored_item_is_shown_as_delivered_with_the_outcomes_of_its_replacement() {
    let attempt = answered(Some("ChoiceB")).await;
    let reader = reader(&attempt).await;
    let client = &attempt.tenant.client;
    let updated = client
        .merge_patch(
            &format!("/v1/deliveries/{}", attempt.delivery),
            &json!({ "review_policy": "responses" }),
        )
        .await;
    assert_eq!(updated.status, StatusCode::OK, "{}", updated.text());
    // Stored one folder deeper, the replacement refers to the same files by
    // other relative paths. That it states 10 questions changes no number the
    // candidate has read.
    let deeper = reworded("ChoiceA")
        .replace("../images/mars.png", "../../images/mars.png")
        .replace("../styles/planets.css", "../../styles/planets.css")
        .replacen(
            " time-dependent=",
            r#" data-questions="10" time-dependent="#,
            1,
        );
    assert!(deeper.contains(r#"data-questions="10""#), "{deeper}");
    let (item, version) =
        revise_item(&attempt, &reader, "items/corrected/item-1.xml", &deeper).await;
    rescore_accepted(&attempt, &item, version).await;
    rescored(&reader, 1).await;

    let viewed = reader
        .get(&format!(
            "/v1/attempts/{}/result/items/I1?view=scorer",
            attempt.id
        ))
        .await;
    assert_eq!(viewed.status, StatusCode::OK, "{}", viewed.text());
    let viewed = viewed.json();
    let review = attempt
        .get(
            &format!("/v1/attempts/{}/review", attempt.id),
            &attempt.token,
        )
        .await;
    assert_eq!(review.status, StatusCode::OK, "{}", review.text());
    let review = review.json();
    let reviewed = &review["items"][0];
    assert_eq!(
        (
            &reviewed["number"],
            &reviewed["last_number"],
            &review["not_presented"]
        ),
        (&json!(1), &Value::Null, &json!([2, 3]))
    );
    assert_eq!(
        viewed["outcomes"]["SCORE"],
        float(0.0),
        "the replacement's answer key scores the item"
    );
    for markup in [&viewed["markup"], &reviewed["markup"]] {
        let markup = markup.as_str().expect("the item is given as XML");
        assert!(
            markup.contains("Which planet is known as the red planet?"),
            "{markup}"
        );
        let image = client.api.load(crate::support::image_source(markup)).await;
        assert_eq!(image.status, StatusCode::OK, "{markup}");
        assert_eq!(
            image.body(),
            provatia_service_testing::content::file("images/mars.png")
        );
    }
}

/// kernel/results#Labels of a rescored question
#[tokio::test]
async fn the_choices_of_a_rescored_item_keep_the_labels_its_candidate_saw() {
    let interaction = "<qti-choice-interaction ";
    let labelled = |labels: &str| format!(r#"{interaction}class="qti-labels-{labels}" "#);
    let attempt = CandidateAttempt::start_of_package(&provatia_service_testing::content::edited(
        "items/item-1.xml",
        interaction,
        &labelled("upper-alpha"),
    ))
    .await;
    answer_and_end(&attempt, Some("ChoiceB")).await;
    let reader = reader(&attempt).await;
    let document = red_planet("ChoiceA").replace(interaction, &labelled("decimal"));
    let (item, version) = revise_item(&attempt, &reader, "items/item-1.xml", &document).await;
    rescore_accepted(&attempt, &item, version).await;
    rescored(&reader, 1).await;

    let path = format!("/v1/attempts/{}/result/answers", attempt.id);
    let answers = reader.get(&path).await.json();

    let answer = &answers["answers"][0];
    assert_eq!(
        (
            &answer["version"],
            &answer["chosen_labels"],
            &answer["correct_labels"]
        ),
        (&json!(version), &json!(["B"]), &json!(["A"])),
        "{answers}"
    );
}

/// The rescoring has written the attempt and waits before it commits. A lock
/// of the whole table of item sessions then waits for it, so that a review
/// and a scorer's view, which have read the record, read them after the
/// commit.
///
/// kernel/results#Item viewed as a rescoring takes effect
#[tokio::test]
async fn an_item_read_as_a_rescoring_commits_has_the_outcomes_of_one_scoring() {
    let attempt = answered(Some("ChoiceB")).await;
    let reader = reader(&attempt).await;
    let (item, version) = revise_item(
        &attempt,
        &reader,
        "items/item-1.xml",
        &red_planet("ChoiceA"),
    )
    .await;
    let database = attempt.tenant.database();
    let holding = Holding::by(hold_after_insertion(&database, "result_revisions").await).await;
    rescore_accepted(&attempt, &item, version).await;
    assert_eq!(holding.waiting(&database, 1).await, 1, "the rescoring");
    let pool = database.clone();
    let table = tokio::spawn(async move {
        let mut transaction = pool.begin().await.expect("a transaction begins");
        sqlx::query("LOCK TABLE item_sessions")
            .execute(&mut *transaction)
            .await
            .expect("the table is locked");
        transaction.commit().await.expect("the table is released");
    });
    assert_eq!(holding.waiting(&database, 2).await, 2, "and the table");

    let review = format!("/v1/attempts/{}/review", attempt.id);
    let view = format!("/v1/attempts/{}/result/items/I1?view=scorer", attempt.id);
    let (review, view, ()) = tokio::join!(
        attempt.get(&review, &attempt.token),
        reader.get(&view),
        async {
            assert_eq!(holding.waiting(&database, 4).await, 4, "and both readings");
            holding.release().await;
        }
    );

    table.await.expect("the table was locked");
    assert_eq!(review.status, StatusCode::OK, "{}", review.text());
    assert_eq!(view.status, StatusCode::OK, "{}", view.text());
    assert_eq!(view.json()["outcomes"]["SCORE"], float(1.0));
}

/// kernel/results#Attempt that cannot be re-evaluated
#[tokio::test]
async fn an_attempt_that_cannot_be_re_evaluated_is_skipped_and_the_rescoring_ends() {
    let unusable = answered(Some("ChoiceB")).await;
    let reader = reader(&unusable).await;
    let usable = answered_for(&unusable, CANDIDATES[0], Some("ChoiceB")).await;
    let database = unusable.tenant.database();
    // No kernel writes an item session of version 0: only a broken database holds one.
    sqlx::query("UPDATE item_sessions SET session = '{\"version\": 0}' WHERE attempt_id = $1")
        .bind(attempt_uuid(&unusable.id))
        .execute(&database)
        .await
        .expect("the attempt's item sessions are spoilt");
    let (item, version) = revise_item(
        &unusable,
        &reader,
        "items/item-1.xml",
        &red_planet("ChoiceA"),
    )
    .await;

    // The job visits the attempts in the order they were started.
    let holding = Holding::new(&database, &usable).await;
    rescore_accepted(&unusable, &item, version).await;
    let progress = poll_within(
        HOLD_LIMIT,
        async || delivery(&reader, &unusable).await["rescoring"].clone(),
        |progress| progress["attempts_skipped"] == 1,
    )
    .await;
    assert_eq!(
        progress,
        json!({ "attempts_rescored": 0, "attempts_skipped": 1, "attempts_remaining": 1 })
    );
    holding.release().await;
    let events = rescored(&reader, 1).await;
    assert_eq!(
        events[0]["state"],
        json!({ "attempts_skipped": 1, "skipped": [unusable.id] })
    );
    assert_eq!(
        (
            &result(&reader, &unusable).await["revision"],
            &result(&reader, &usable).await["test_outcomes"]["SCORE"]
        ),
        (&json!(1), &float(0.0)),
        "the attempt skipped keeps its result, and the other is rescored"
    );
}

/// kernel/results#Question of a CAT engine rescored
/// kernel/results#Ability that a corrected key outdates
#[tokio::test]
async fn a_rescored_item_of_an_adaptive_section_leaves_what_the_engine_chose_and_gave() {
    let engine = TestCatEngine::start().await;
    let pool = ["Q1", "Q2", "Q3"];
    let mut section = adaptive_section("S1", engine.url().as_str(), &pool);
    let exposure = json!({
        "identifier": "EXPOSURE",
        "cardinality": "single",
        "baseType": "float",
        "value": [{ "value": "0.2" }],
    });
    section.settings = Some(SectionSettings {
        item_outcomes: BTreeMap::from([("Q1".to_owned(), vec![exposure])]),
        ..two_stages(&pool)
    });
    let attempt = adaptive_attempt(&[&engine], &[section], None).await;
    let reader = reader(&attempt).await;
    let take = async |attempt: &CandidateAttempt| {
        let mut left = None;
        for item in pool {
            assert_eq!(presented(attempt, left).await["position"], item);
            answer_and_move(attempt, item).await;
            left = Some(item);
        }
        let ended = poll(
            async || attempt.follow(None, 0).await,
            |state| state["state"] == "completed",
        )
        .await;
        assert_eq!(ended["state"], "completed", "the engine ended the test");
    };
    let read = async |attempt: &CandidateAttempt| {
        let result = result(&reader, attempt).await;
        let items = result["items"].as_array().expect("the items").iter();
        let scores: Vec<_> = items
            .map(|item| json!([item["key"], item["outcomes"]["SCORE"]["base"]["float"]]))
            .collect();
        json!([
            scores,
            result["items"][0]["outcomes"]["EXPOSURE"]["base"]["float"],
            result["test_outcomes"]["THETA"]["base"]["float"],
            result["outdated_outcomes"],
        ])
    };
    take(&attempt).await;
    assert_eq!(
        read(&attempt).await,
        json!([[["Q1", 1.0], ["Q2", 1.0], ["Q3", 1.0]], 0.2, 0.4, []])
    );
    let reported = engine.received_for(Operation::SubmitResults).len();

    let other_key = item("Q1", "Red planet", None).replace(
        "<qti-value>ChoiceB</qti-value>",
        "<qti-value>ChoiceA</qti-value>",
    );
    let (item, version) = revise_item_of("Q1", &attempt, &reader, "items/Q1.xml", &other_key).await;
    rescore_accepted(&attempt, &item, version).await;
    let events = rescored(&reader, 1).await;
    assert_eq!(
        events[0]["state"],
        json!({ "attempts_skipped": 0, "skipped": [] })
    );
    let corrected = |outdated: Value| {
        let scores = json!([["Q1", 0.0], ["Q2", 1.0], ["Q3", 1.0]]);
        json!([scores, 0.2, 0.4, outdated])
    };
    assert_eq!(read(&attempt).await, corrected(json!(["THETA"])));
    assert_eq!(
        engine.received_for(Operation::SubmitResults).len(),
        reported,
        "the engine is told of no attempt that has ended"
    );

    let given = json!({
        "scorer": "engine",
        "scores": [{ "outcome": "THETA", "value": float(0.4) }],
    });
    let path = format!("/v1/attempts/{}/result/scores", attempt.id);
    let scorer = attempt.tenant.client_with(&["results:score"]).await;
    let given = scorer.post_json(&path, &given, None).await;
    assert_eq!(given.status, StatusCode::OK, "{}", given.text());
    assert_eq!(
        read(&attempt).await,
        corrected(json!([])),
        "the engine's owner computed the same again"
    );

    let later = attempt.start_for(CANDIDATES[1]).await;
    take(&later).await;
    assert_eq!(
        read(&later).await,
        corrected(json!([])),
        "with the same answers"
    );
    assert_eq!(
        first_score_told(&engine.received_for(Operation::SubmitResults)[reported]),
        "0",
        "the engine chooses for who starts afterwards by the corrected key"
    );
}

/// An adaptive choice of a planet, `ChoiceB` right for `worth` less half a
/// point for each attempt before it that was wrong.
fn penalised(worth: &str) -> String {
    let choices = r#"<qti-choice-interaction response-identifier="RESPONSE" max-choices="1"><qti-simple-choice identifier="ChoiceA">Venus</qti-simple-choice><qti-simple-choice identifier="ChoiceB">Mars</qti-simple-choice></qti-choice-interaction>"#;
    let rules = format!(
        r#"<qti-response-condition>
  <qti-response-if>
    <qti-match><qti-variable identifier="RESPONSE"/><qti-base-value base-type="identifier">ChoiceB</qti-base-value></qti-match>
    <qti-set-outcome-value identifier="SCORE"><qti-subtract><qti-base-value base-type="float">{worth}</qti-base-value><qti-variable identifier="PENALTY"/></qti-subtract></qti-set-outcome-value>
    <qti-set-outcome-value identifier="completionStatus"><qti-base-value base-type="identifier">completed</qti-base-value></qti-set-outcome-value>
  </qti-response-if>
  <qti-response-else>
    <qti-set-outcome-value identifier="PENALTY"><qti-sum><qti-variable identifier="PENALTY"/><qti-base-value base-type="float">0.5</qti-base-value></qti-sum></qti-set-outcome-value>
  </qti-response-else>
</qti-response-condition>"#
    );
    processed_item_of(
        "penalised",
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-outcome-declaration identifier="PENALTY" cardinality="single" base-type="float"/>"#,
        choices,
        &rules,
    )
    .replace(r#"title="Planets""#, r#"title="Planets" adaptive="true""#)
}

/// [`ESSAY`] worth `maximum` points at most.
pub(crate) fn essay_worth(maximum: &str) -> String {
    ESSAY.replace(
        r#"normal-maximum="5""#,
        &format!(r#"normal-maximum="{maximum}""#),
    )
}

/// kernel/results#Replacement with a lower maximum
#[tokio::test]
async fn an_external_score_the_replacement_does_not_allow_awaits_another_and_the_rest_stays() {
    let members = item_ref("I1", "items/essay.xml") + &item_ref("I2", "items/plain.xml");
    let high = CandidateAttempt::start_of_package(&package(&[
        (TEST_TYPE, "test.xml".to_owned(), test("planets", &members)),
        (ITEM_TYPE, "items/essay.xml".to_owned(), essay_worth("10")),
        (ITEM_TYPE, "items/plain.xml".to_owned(), plain("ChoiceB")),
    ]))
    .await;
    let reader = reader(&high).await;
    let scorer = high.tenant.client_with(&["results:score"]).await;
    let low = high.start_for(CANDIDATES[0]).await;
    let awaiting = high.start_for(CANDIDATES[1]).await;
    let essay = json!({ "RESPONSE": { "base": { "string": "Iron oxide covers it." } } });
    for attempt in [&high, &low, &awaiting] {
        assert_eq!(attempt.item().await.status, StatusCode::OK);
        let saved = attempt.save_responses("I1", "save-1", 0, &essay).await;
        assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
        let moved = attempt.move_from("I1", "next").await;
        assert_eq!(moved.status, StatusCode::OK, "{}", moved.text());
        assert_eq!(attempt.item().await.status, StatusCode::OK);
        let saved = attempt.save("I2", "save-2", 0, "ChoiceB").await;
        assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
        let ended = attempt.end().await;
        assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
    }
    for (attempt, score) in [(&high, 8.0), (&low, 4.0)] {
        let supplied = supply(&scorer, attempt, "SCORE", float(score)).await;
        assert_eq!(supplied.status, StatusCode::OK, "{}", supplied.text());
    }
    let read = async |attempt: &CandidateAttempt| {
        let result = result(&reader, attempt).await;
        let items = &result["items"];
        json!([
            result["status"],
            items[0]["scored_version"],
            items[0]["outcomes"]["SCORE"]["base"]["float"],
            items[0]["awaiting_scores"],
            items[1]["outcomes"]["SCORE"]["base"]["float"],
        ])
    };

    let (item, version) =
        revise_item_of("I1", &high, &reader, "items/essay.xml", &essay_worth("5")).await;
    rescore_accepted(&high, &item, version).await;
    let events = rescored(&reader, 1).await;
    assert_eq!(
        events[0]["state"],
        json!({ "attempts_skipped": 0, "skipped": [] })
    );
    let awaits = json!(["pending_external_scoring", version, 0.0, ["SCORE"], 1.0]);
    assert_eq!(read(&high).await, awaits);
    assert_eq!(read(&awaiting).await, awaits);
    assert_eq!(read(&low).await, json!(["final", version, 4.0, [], 1.0]));
    let before = reader
        .get(&format!("/v1/attempts/{}/result/revisions/2", high.id))
        .await
        .json();
    assert_eq!(before["items"][0]["outcomes"]["SCORE"], float(8.0));

    for attempt in [&high, &awaiting] {
        for (score, status) in [
            (8.0, StatusCode::UNPROCESSABLE_ENTITY),
            (5.0, StatusCode::OK),
        ] {
            let supplied = supply(&scorer, attempt, "SCORE", float(score)).await;
            assert_eq!(supplied.status, status, "{score}: {}", supplied.text());
        }
        assert_eq!(read(attempt).await, json!(["final", version, 5.0, [], 1.0]));
    }
}

/// The second version leaves every outcome as the first did, so that it alone
/// is what changed: a client that holds a score which the first refused learns
/// from the event that another may take it.
///
/// kernel/results#Two versions that do not allow a score
#[tokio::test]
async fn a_result_that_awaits_a_score_is_revised_by_a_version_that_leaves_its_outcomes() {
    let members = item_ref("I1", "items/essay.xml");
    let attempt = CandidateAttempt::start_of_package(&package(&[
        (TEST_TYPE, "test.xml".to_owned(), test("planets", &members)),
        (ITEM_TYPE, "items/essay.xml".to_owned(), essay_worth("10")),
    ]))
    .await;
    let reader = reader(&attempt).await;
    let scorer = attempt.tenant.client_with(&["results:score"]).await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let essay = json!({ "RESPONSE": { "base": { "string": "Iron oxide covers it." } } });
    let saved = attempt.save_responses("I1", "save-1", 0, &essay).await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    let ended = attempt.end().await;
    assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
    let supplied = supply(&scorer, &attempt, "SCORE", float(8.0)).await;
    assert_eq!(supplied.status, StatusCode::OK, "{}", supplied.text());

    let mut last = 0;
    for (count, maximum) in [(1, "5"), (2, "4")] {
        let document = essay_worth(maximum);
        let (item, version) =
            revise_item_of("I1", &attempt, &reader, "items/essay.xml", &document).await;
        rescore_accepted(&attempt, &item, version).await;
        rescored(&reader, count).await;
        last = version;
    }

    let revised = result(&reader, &attempt).await;
    let held = &revised["items"][0];
    assert_eq!(
        json!([
            revised["revision"],
            revised["status"],
            held["scored_version"],
            held["awaiting_scores"]
        ]),
        json!([4, "pending_external_scoring", last, ["SCORE"]])
    );
    let events = reader
        .events("result.revised", |events| !events.is_empty())
        .await;
    let revisions: Vec<&Value> = events
        .iter()
        .map(|event| &event["state"]["revision"])
        .collect();
    assert_eq!(revisions, [3, 4]);
}

/// A choice of a planet that is not adaptive, `correct` right for 1.
fn plain(correct: &str) -> String {
    item("plain", "Planets", None).replace(
        "<qti-value>ChoiceB</qti-value>",
        &format!("<qti-value>{correct}</qti-value>"),
    )
}

/// Answers `I1`, [`penalised`], with each of `answers`, an attempt each, and
/// `I2`, [`plain`], with `ChoiceB`.
async fn answer_in_attempts(attempt: &CandidateAttempt, answers: &[&str]) {
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    for (number, answer) in (0..).zip(answers) {
        let saved = attempt
            .save("I1", &format!("save-{number}"), 2 * number, answer)
            .await;
        assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
        let submitted = attempt.submit("I1", 2 * number + 1).await;
        assert_eq!(submitted.status, StatusCode::OK, "{}", submitted.text());
    }
    let moved = attempt.move_from("I1", "next").await;
    assert_eq!(moved.status, StatusCode::OK, "{}", moved.text());
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let saved = attempt.save("I2", "save-I2", 0, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
}

/// kernel/results#Adaptive item answered in several attempts
#[tokio::test]
async fn an_adaptive_item_of_several_attempts_keeps_its_score_and_the_rest_is_rescored() {
    let members = item_ref("I1", "items/penalised.xml") + &item_ref("I2", "items/plain.xml");
    let several = CandidateAttempt::start_of_package(&package(&[
        (TEST_TYPE, "test.xml".to_owned(), test("planets", &members)),
        (ITEM_TYPE, "items/penalised.xml".to_owned(), penalised("1")),
        (ITEM_TYPE, "items/plain.xml".to_owned(), plain("ChoiceB")),
    ]))
    .await;
    let reader = reader(&several).await;
    answer_in_attempts(&several, &["ChoiceA", "ChoiceB"]).await;
    let one = several.start_for(CANDIDATES[0]).await;
    answer_in_attempts(&one, &["ChoiceB"]).await;
    let open = several.start_for(CANDIDATES[1]).await;
    answer_in_attempts(&open, &["ChoiceA", "ChoiceB"]).await;
    for attempt in [&several, &one] {
        let ended = attempt.end().await;
        assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
    }

    let scores = async |attempt: &CandidateAttempt| {
        let result = result(&reader, attempt).await;
        let [first, second] = result["items"].as_array().expect("the items").as_slice() else {
            panic!("the result holds two items: {result}");
        };
        json!([
            result["revision"],
            first["outcomes"]["SCORE"]["base"]["float"],
            first["scored_version"],
            first["left_out"],
            second["outcomes"]["SCORE"]["base"]["float"],
            second["left_out"],
        ])
    };
    let left_out = json!({ "version": 2, "reason": "several_adaptive_attempts" });

    let (item, version) = revise_item_of(
        "I1",
        &several,
        &reader,
        "items/penalised.xml",
        &penalised("2"),
    )
    .await;
    rescore_accepted(&several, &item, version).await;
    let events = rescored(&reader, 1).await;
    assert_eq!(
        events[0]["state"],
        json!({ "attempts_skipped": 0, "skipped": [] })
    );
    assert_eq!(
        scores(&several).await,
        json!([2, 0.5, 1, left_out, 1.0, null]),
        "the score of two attempts stays, and a revision says so"
    );
    assert_eq!(scores(&one).await, json!([2, 2.0, 2, null, 1.0, null]));

    let (item, version) = revise_item_of(
        "I2",
        &several,
        &reader,
        "items/plain.xml",
        &plain("ChoiceA"),
    )
    .await;
    rescore_accepted(&several, &item, version).await;
    rescored(&reader, 2).await;
    assert_eq!(
        scores(&several).await,
        json!([3, 0.5, 1, left_out, 0.0, null]),
        "the other item of the attempt is rescored"
    );
    let ended = open.end().await;
    assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
    assert_eq!(
        scores(&open).await,
        json!([1, 0.5, 1, left_out, 0.0, null]),
        "an attempt open at the rescorings completes"
    );

    let not_adaptive = penalised("3").replace(r#" adaptive="true""#, "");
    let (item, version) = revise_item_of(
        "I1",
        &several,
        &reader,
        "items/penalised.xml",
        &not_adaptive,
    )
    .await;
    rescore_accepted(&several, &item, version).await;
    rescored(&reader, 3).await;
    assert_eq!(
        scores(&several).await,
        json!([4, 3.0, 3, null, 0.0, null]),
        "a version that is not adaptive scores the last attempt alone"
    );
}

/// A choice of a planet, `ChoiceB` right for 1, whose response processing
/// then copies a text of 1,600 bytes `rounds` times, 100 units of work each.
fn copying(rounds: u32) -> String {
    let text = "a".repeat(1_600);
    let choices = r#"<qti-choice-interaction response-identifier="RESPONSE" max-choices="1"><qti-simple-choice identifier="ChoiceA">Venus</qti-simple-choice><qti-simple-choice identifier="ChoiceB">Mars</qti-simple-choice></qti-choice-interaction>"#;
    let rules = format!(
        r#"<qti-response-condition>
  <qti-response-if>
    <qti-match><qti-variable identifier="RESPONSE"/><qti-base-value base-type="identifier">ChoiceB</qti-base-value></qti-match>
    <qti-set-outcome-value identifier="SCORE"><qti-base-value base-type="float">1</qti-base-value></qti-set-outcome-value>
  </qti-response-if>
</qti-response-condition>
<qti-set-outcome-value identifier="COPIES"><qti-repeat number-repeats="{rounds}"><qti-base-value base-type="string">{text}</qti-base-value></qti-repeat></qti-set-outcome-value>"#
    );
    processed_item_of(
        "copying",
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-outcome-declaration identifier="COPIES" cardinality="ordered" base-type="string"/>"#,
        choices,
        &rules,
    )
}

/// kernel/results#Item whose processing stopped
/// kernel/results#Item scored by a version whose processing ends
#[tokio::test]
async fn an_item_whose_processing_stopped_is_final_once_a_version_scores_it() {
    let right = CandidateAttempt::start_of_package(&package(&[
        (
            TEST_TYPE,
            "test.xml".to_owned(),
            test("planets", &item_ref("I1", "items/copying.xml")),
        ),
        (ITEM_TYPE, "items/copying.xml".to_owned(), copying(65_536)),
    ]))
    .await;
    let reader = reader(&right).await;
    answer_and_end(&right, Some("ChoiceB")).await;
    let wrong = answered_for(&right, CANDIDATES[0], Some("ChoiceA")).await;
    let scored = async |attempt: &CandidateAttempt| {
        let result = result(&reader, attempt).await;
        let item = &result["items"][0];
        json!([
            result["status"],
            result["revision"],
            item["outcomes"]["SCORE"]["base"]["float"],
            item["stopped_processing"],
        ])
    };
    let stopped = json!(["pending_external_scoring", 1, 0.0, "response"]);
    assert_eq!(scored(&right).await, stopped);
    assert_eq!(scored(&wrong).await, stopped);

    let (item, version) = revise_item(&right, &reader, "items/copying.xml", &copying(1)).await;
    rescore_accepted(&right, &item, version).await;
    rescored(&reader, 1).await;
    assert_eq!(scored(&right).await, json!(["final", 2, 1.0, null]));
    assert_eq!(
        scored(&wrong).await,
        json!(["final", 2, 0.0, null]),
        "a score that stays is said to be one"
    );
    let finalized = reader
        .events("result.finalized", |events| events.len() >= 2)
        .await;
    let revisions: Vec<&Value> = finalized
        .iter()
        .map(|event| &event["state"]["revision"])
        .collect();
    assert_eq!(revisions, [&json!(2), &json!(2)]);
}

/// A replacement that draws from a wider range, offers one more choice, and
/// has another key scores the answer by what the candidate was shown, and one
/// that prints another number leaves the item as it was scored.
///
/// kernel/results#Templated item rescored
/// kernel/results#Replacement that shows other values
#[tokio::test]
async fn a_rescored_templated_item_keeps_what_its_candidate_was_shown() {
    let ended = CandidateAttempt::start_of_package(&package(&[
        (
            TEST_TYPE,
            "test.xml".to_owned(),
            test("far", &item_ref("I1", "items/far.xml")),
        ),
        (ITEM_TYPE, "items/far.xml".to_owned(), templated_item("far")),
    ]))
    .await;
    ended.set_review_policy("responses").await;
    let reader = reader(&ended).await;
    let open = ended.start_for(CANDIDATES[0]).await;
    let mut shown = Vec::new();
    for attempt in [&ended, &open] {
        shown.push(attempt.view().await["markup"].clone());
        let saved = attempt.save("I1", "save-1", 0, "Venus").await;
        assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    }
    let ending = ended.end().await;
    assert_eq!(ending.status, StatusCode::OK, "{}", ending.text());
    let received = result(&reader, &ended).await["items"][0]["template_values"].clone();
    // The result, but for the values received, and the item as reviewed.
    let read = async |attempt: &CandidateAttempt| {
        let result = result(&reader, attempt).await;
        let item = &result["items"][0];
        let review = attempt
            .get(
                &format!("/v1/attempts/{}/review", attempt.id),
                &attempt.token,
            )
            .await;
        assert_eq!(review.status, StatusCode::OK, "{}", review.text());
        (
            json!([
                result["revision"],
                item["outcomes"]["SCORE"]["base"]["float"],
                item["scored_version"],
                item["left_out"],
            ]),
            item["template_values"].clone(),
            review.json()["items"][0]["markup"].clone(),
        )
    };
    assert_eq!(
        read(&ended).await,
        (json!([1, 0.0, 1, null]), received.clone(), shown[0].clone())
    );

    let corrected = templated_item("far")
        .replace(r#"max="999""#, r#"max="9999""#)
        .replace("<qti-value>Mars</qti-value>", "<qti-value>Venus</qti-value>")
        .replace(
            r#"<qti-simple-choice identifier="Mercury">"#,
            r#"<qti-simple-choice identifier="Pluto">Pluto</qti-simple-choice><qti-simple-choice identifier="Mercury">"#,
        );
    let (item, version) = revise_item(&ended, &reader, "items/far.xml", &corrected).await;
    rescore_accepted(&ended, &item, version).await;
    rescored(&reader, 1).await;
    assert_eq!(
        read(&ended).await,
        (json!([2, 1.0, 2, null]), received.clone(), shown[0].clone())
    );

    let nearer = templated_item("far").replace(
        r#"<qti-random-integer min="100" max="999"/>"#,
        r#"<qti-base-value base-type="integer">5</qti-base-value>"#,
    );
    let (item, version) = revise_item(&ended, &reader, "items/far.xml", &nearer).await;
    rescore_accepted(&ended, &item, version).await;
    let events = rescored(&reader, 2).await;
    assert_eq!(
        events[0]["state"],
        json!({ "attempts_skipped": 0, "skipped": [] })
    );
    let left_out = json!({ "version": 3, "reason": "other_values" });
    assert_eq!(
        read(&ended).await,
        (json!([3, 1.0, 2, left_out]), received, shown[0].clone())
    );
    let ending = open.end().await;
    assert_eq!(ending.status, StatusCode::OK, "{}", ending.text());
    let (scored, _, reviewed) = read(&open).await;
    assert_eq!(
        (scored, reviewed),
        (json!([1, 1.0, 2, left_out]), shown[1].clone()),
        "an attempt open at the rescorings completes"
    );
}

/// A rescoring asked for while another runs starts the progress again, and
/// the one job re-evaluates every completed attempt against both.
///
/// kernel/results#Rescoring replaced by a later one
#[tokio::test]
async fn a_rescoring_while_one_runs_restarts_its_progress_and_shares_its_job() {
    let first = answered(Some("ChoiceB")).await;
    let reader = reader(&first).await;
    let second = answered_for(&first, CANDIDATES[0], Some("ChoiceA")).await;
    let (item, corrected) =
        revise_item(&first, &reader, "items/item-1.xml", &red_planet("ChoiceA")).await;
    let (_, restored) =
        revise_item(&first, &reader, "items/item-1.xml", &red_planet("ChoiceB")).await;
    let database = first.tenant.database();
    let holding = Holding::new(&database, &second).await;
    rescore_accepted(&first, &item, corrected).await;
    poll_within(
        HOLD_LIMIT,
        async || delivery(&reader, &first).await["rescoring"].clone(),
        |progress| progress["attempts_rescored"] == 1,
    )
    .await;

    let accepted = rescore_accepted(&first, &item, restored).await;
    assert_eq!(
        accepted["rescoring"],
        json!({ "attempts_rescored": 0, "attempts_skipped": 0, "attempts_remaining": 2 })
    );
    assert_eq!(
        (&accepted["replacements"], &accepted["accepted_rescorings"]),
        (
            &json!([{ "item": item, "version": restored }]),
            &json!([
                { "item": item, "version": corrected },
                { "item": item, "version": restored },
            ])
        )
    );
    holding.release().await;
    rescored(&reader, 1).await;
    assert_eq!(jobs_ended(&database).await, 0, "the job ends");
    let events = rescored(&reader, 1).await;
    assert_eq!(events.len(), 1, "one job ends");
    // The first attempt is re-evaluated against each version, the second
    // against the restored one only, which leaves its score as it was.
    for (attempt, revision, scored_version, score) in
        [(&first, 3, restored, 1.0), (&second, 2, restored, 0.0)]
    {
        let revised = result(&reader, attempt).await;
        assert_eq!(
            (
                &revised["revision"],
                &revised["change"]["rescorings"],
                &revised["items"][0]["scored_version"],
                &revised["test_outcomes"]["SCORE"]
            ),
            (
                &json!(revision),
                &json!([{ "number": 2, "replacements": [{ "item": item, "version": restored }] }]),
                &json!(scored_version),
                &float(score)
            ),
            "{}",
            attempt.id
        );
    }
}

/// The job is held once it has found no attempt left, as it ends.
///
/// kernel/results#Rescoring asked for as another ends
#[tokio::test]
async fn a_rescoring_asked_for_as_another_ends_reaches_every_result() {
    let attempt = answered(Some("ChoiceB")).await;
    let reader = reader(&attempt).await;
    let revise = async |key| {
        let document = red_planet(key);
        revise_item(&attempt, &reader, "items/item-1.xml", &document).await
    };
    let (item, second) = revise("ChoiceA").await;
    let (_, third) = revise("ChoiceB").await;
    let database = attempt.tenant.database();
    let holding = Holding::by(hold_before_deletion(&database, "bulk_jobs").await).await;
    rescore_accepted(&attempt, &item, second).await;
    assert_eq!(holding.waiting(&database, 1).await, 1, "the job ends");

    tokio::join!(rescore_accepted(&attempt, &item, third), async {
        let waiting = holding.waiting(&database, 2).await;
        assert_eq!(waiting, 2, "and the request behind it");
        holding.release().await;
    });

    assert_eq!(jobs_ended(&database).await, 0, "both jobs end");
    let revised = result(&reader, &attempt).await;
    assert_eq!(
        (
            &revised["items"][0]["scored_version"],
            &revised["test_outcomes"]["SCORE"]
        ),
        (&json!(third), &float(1.0))
    );
}

/// A step of a rescoring job that a second claim repeats after the first
/// claim's lease ended, as when a database pause outlasts it, changes the
/// attempt once.
#[tokio::test]
async fn a_step_repeated_after_a_lost_lease_revises_the_result_once() {
    let first = answered(Some("ChoiceB")).await;
    let _second_instance = first.tenant.serve_again().await;
    let reader = reader(&first).await;
    answered_for(&first, CANDIDATES[0], Some("ChoiceB")).await;
    let (item, version) =
        revise_item(&first, &reader, "items/item-1.xml", &red_planet("ChoiceA")).await;
    let database = first.tenant.database();
    let holding = Holding::new(&database, &first).await;
    rescore_accepted(&first, &item, version).await;
    assert_eq!(holding.waiting(&database, 1).await, 1, "a worker waits");
    // Only time ends the job's lease, and a test waits for no fixed time.
    sqlx::query("UPDATE bulk_jobs SET claimed_until = $1 - interval '1 second'")
        .bind(OffsetDateTime::now_utc())
        .execute(&database)
        .await
        .expect("the job's lease ends");
    assert_eq!(
        holding.waiting(&database, 2).await,
        2,
        "a second claim's worker waits for the same attempt"
    );
    holding.release().await;

    let events = rescored(&reader, 1).await;
    assert_eq!(
        events[0]["state"],
        json!({ "attempts_skipped": 0, "skipped": [] })
    );
    let revised = result(&reader, &first).await;
    assert_eq!(
        (&revised["revision"], &revised["test_outcomes"]["SCORE"]),
        (&json!(2), &float(0.0))
    );
}

/// The rescoring of a delivery whose deletion is asked for while it runs
/// ends with the delivery's removal, and records no `delivery.rescored`.
#[tokio::test]
async fn a_rescoring_of_a_deleted_delivery_records_no_end() {
    let first = answered(Some("ChoiceB")).await;
    let reader = first
        .tenant
        .client_with(&[
            "deliveries:read",
            "deliveries:write",
            "events:read",
            "results:read",
        ])
        .await;
    let (item, version) =
        revise_item(&first, &reader, "items/item-1.xml", &red_planet("ChoiceA")).await;
    let database = first.tenant.database();
    let holding = Holding::new(&database, &first).await;
    rescore_accepted(&first, &item, version).await;
    assert_eq!(holding.waiting(&database, 1).await, 1, "the job waits");
    let deleted = reader
        .send(reader.request(
            Method::DELETE,
            &format!("/v1/deliveries/{}", first.delivery),
        ))
        .await;
    assert_eq!(deleted.status, StatusCode::ACCEPTED, "{}", deleted.text());
    holding.release().await;

    reader
        .events("delivery.removed", |events| !events.is_empty())
        .await;
    assert_eq!(jobs_ended(&database).await, 0, "both jobs end");
    let recorded = reader.events("delivery.rescored", |_| true).await;
    assert_eq!(recorded, Vec::<Value>::new());
}

/// kernel/results#Attempt open during rescoring
/// kernel/results#Attempt started afterwards
#[tokio::test]
async fn an_open_attempt_keeps_its_item_and_is_scored_against_the_replacement_as_a_later_one_is() {
    let open = CandidateAttempt::start().await;
    let reader = reader(&open).await;
    let shown = open.item().await.json();
    let saved = open.save("I1", "save-1", 0, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());

    let (item, version) =
        revise_item(&open, &reader, "items/item-1.xml", &reworded("ChoiceA")).await;
    rescore_accepted(&open, &item, version).await;
    rescored(&reader, 1).await;
    assert_eq!(
        without_grants(&open.item().await.json()["markup"]),
        without_grants(&shown["markup"]),
        "the open attempt is presented the version it started with"
    );
    assert_eq!(open.end().await.status, StatusCode::OK);
    let scored = result(&reader, &open).await;
    let scored_item = &scored["items"][0];
    assert_eq!(
        (
            &scored["revision"],
            &scored_item["delivered_version"],
            &scored_item["scored_version"],
            &scored_item["outcomes"]["SCORE"]
        ),
        (&json!(1), &json!(1), &json!(2), &float(0.0)),
        "the answer key of the replacement scores the open attempt"
    );

    let later = open.start_for(CANDIDATES[0]).await;
    let presented = later.item().await.json();
    let markup = presented["markup"]
        .as_str()
        .expect("the item is given as XML");
    assert!(
        markup.contains("Which planet is called the red planet?"),
        "{markup}"
    );
    assert_eq!(
        later.save("I1", "save-1", 0, "ChoiceA").await.status,
        StatusCode::OK
    );
    assert_eq!(later.end().await.status, StatusCode::OK);
    let scored = result(&reader, &later).await;
    let scored_item = &scored["items"][0];
    assert_eq!(
        (
            &scored_item["delivered_version"],
            &scored_item["scored_version"],
            &scored_item["outcomes"]["SCORE"]
        ),
        (&json!(2), &json!(2), &float(1.0))
    );
}

/// A replacement that uses a feature the kernel does not deliver is refused,
/// and the delivery keeps the version it has.
#[tokio::test]
async fn a_replacement_the_kernel_does_not_deliver_is_refused() {
    let attempt = CandidateAttempt::start().await;
    let reader = reader(&attempt).await;
    let before = delivery(&reader, &attempt).await;
    let operated = red_planet("ChoiceB").replace(
        r#"<qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>"#,
        r#"<qti-response-processing>
    <qti-set-outcome-value identifier="SCORE">
      <qti-custom-operator class="org.example.Orbit"><qti-variable identifier="RESPONSE"/></qti-custom-operator>
    </qti-set-outcome-value>
  </qti-response-processing>"#,
    );
    let (item, version) = revise_item(&attempt, &reader, "items/item-1.xml", &operated).await;
    let (status, refused) = rescore(&attempt, &item, version).await;
    assert_eq!(
        (status, &refused["code"]),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            &json!("content_not_deliverable")
        )
    );
    assert_eq!(delivery(&reader, &attempt).await, before);
}
