//! A faulty question of an examination annulled: everyone given it has its
//! points, and their results say who annulled it, when, and why.

use std::time::Duration;

use provatia_platform::access::Role;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::{Answer, SendChecked};
use crate::release_at_completion::answer;
use crate::rescoring::{Rescored, rescored_events};
use crate::support::{
    Published, end, essay_package, open_window, taken_attempt, with_test, within,
};

/// The planets package whose question `I2`, `faulty`, is worth 5 points, for
/// the choice `key` alone.
fn faulty(key: &str) -> Vec<(String, Vec<u8>)> {
    let question = format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="faulty" title="Oxide" adaptive="false" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier">
    <qti-correct-response><qti-value>{key}</qti-value></qti-correct-response>
    <qti-mapping default-value="0"><qti-map-entry map-key="{key}" mapped-value="5"/></qti-mapping>
  </qti-response-declaration>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" normal-maximum="5"/>
  <qti-item-body>
    <qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
      <qti-simple-choice identifier="A">Copper</qti-simple-choice>
      <qti-simple-choice identifier="B">Iron</qti-simple-choice>
      <qti-simple-choice identifier="C">Steel</qti-simple-choice>
    </qti-choice-interaction>
  </qti-item-body>
  <qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/map_response.xml"/>
</qti-assessment-item>"#
    );
    let worth_7 = |test: &str| test.replace(r#"normal-maximum="3""#, r#"normal-maximum="7""#);
    let mut files = with_test(&provatia_service_testing::content::files(), worth_7);
    for (path, bytes) in &mut files {
        if path == "items/item-2.xml" {
            *bytes = question.clone().into_bytes();
        }
    }
    files
}

/// An examination of [`faulty`] with the key `B` and `entries` entries, the
/// first of whose candidates have ended their attempts, each having answered the
/// question with that of `choices`, `None` for one who never opened it.
async fn sat(entries: usize, choices: &[Option<&str>]) -> Rescored {
    let mut members = open_window();
    members["candidates_read"] = json!("score");
    members["rank"] = json!({ "outcomes": ["SCORE"], "shown_to_candidates": false });
    let published = Published::of_members((&faulty("B"), entries), &members).await;
    for ((entry, _), choice) in published.codes.iter().zip(choices) {
        let (token, attempt) = started(&published, *entry).await;
        if let Some(choice) = choice {
            answer(&token, &attempt, "I2", choice).await;
        }
        end(&token, &attempt).await;
    }
    let completed = i64::try_from(choices.len()).expect("a count");
    published.completed(completed).await;
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    Rescored {
        published,
        administrator,
    }
}

/// The candidate session token and the attempt of `entry`, whose candidate has
/// started it.
async fn started(published: &Published, entry: provatia_platform::id::EntryId) -> (String, String) {
    let entry_token = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    taken_attempt(published, &entry_token).await
}

/// The identifier of the item with the QTI identifier `qti_identifier`.
async fn item_of(rescored: &Rescored, qti_identifier: &str) -> String {
    let content = rescored
        .published
        .instance
        .read("/v1/content?kind=item", &rescored.administrator)
        .await;
    let listed = content["data"].as_array().expect("the items");
    let item = listed
        .iter()
        .find(|item| item["qti_identifier"] == qti_identifier)
        .and_then(|item| item["id"].as_str());
    item.expect("the item").to_owned()
}

/// What annuls `item`.
fn annulment(item: &str) -> Value {
    json!({ "item": item, "annulled": true, "reason": "B and C are both right" })
}

/// The answer to whom annulling `item` reaches.
async fn reach(rescored: &Rescored, item: &str) -> Value {
    let examination = &rescored.published.examination;
    let path = format!("/v1/examinations/{examination}/annulments/{item}");
    let instance = &rescored.published.instance;
    instance.read(&path, &rescored.administrator).await
}

/// Waits until `count` rescorings have ended.
async fn ended(rescored: &Rescored, count: usize) {
    within(Duration::from_secs(30), async || {
        rescored_events(&rescored.published).await.len() == count
    })
    .await;
}

/// The staff member of `rescored`, by their identifier.
async fn asker(rescored: &Rescored) -> Value {
    let instance = &rescored.published.instance;
    let mut member = instance.read("/v1/me", &rescored.administrator).await;
    member["id"].take()
}

/// What the audit trail says was annulled, in order of its name.
async fn audited(rescored: &Rescored) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT resource FROM audit_records
         WHERE action = 'examination.annul_item' AND actor = 'staff_member' ORDER BY resource",
    )
    .fetch_all(&rescored.published.instance.database.pool)
    .await
    .expect("the audit trail")
}

/// platform/rescoring#Two right answers found after the release
/// platform/rescoring#Question corrected after it was annulled
/// platform/rescoring#Annulment named
/// platform/rescoring#Last rescoring and the invigilator role
#[tokio::test]
async fn everyone_given_an_annulled_question_has_its_points_until_a_version_scores_it() {
    let rescored = sat(2, &[Some("C"), None]).await;
    let published = &rescored.published;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let released = published.release(&rescored.administrator, None).await;
    assert_eq!(released.status(), StatusCode::OK);
    let item = item_of(&rescored, "faulty").await;
    assert_eq!(rescored.scores().await, [(0.0, 1), (0.0, 1)]);

    let accepted = rescored.rescore_by(&annulment(&item), "annulment").await;
    assert_eq!(
        accepted.status(),
        StatusCode::ACCEPTED,
        "{}",
        accepted.text()
    );
    ended(&rescored, 1).await;

    let recorded = async || -> Vec<Value> {
        let mut events = rescored_events(published).await;
        (events.iter_mut())
            .map(|event| event["accepted_rescorings"].take())
            .collect()
    };
    let annulled = json!({ "item": item, "annulled": true });
    assert_eq!(recorded().await, [json!([annulled])]);
    assert_eq!(rescored.scores().await, [(5.0, 2), (5.0, 2)]);
    assert_eq!(rescored.ranks().await, [1, 1]);
    for (entry, _) in &published.codes {
        let (_, token) = published.entered(*entry).await;
        let read: Value = published
            .as_candidate(Method::GET, "/v1/entry/results", &token)
            .await
            .json();
        let score = &read["results"][0]["outcomes"][0]["value"];
        assert_eq!(*score, json!({ "base": { "float": 5.0 } }));
    }
    let mut last = rescored.examination().await["last_rescoring"].take();
    let mut with = last["rescored_with"][0].take();
    assert!(with["asked_at"].take().is_string());
    assert_eq!(
        with,
        json!({
            "id": item, "kind": "item", "title": "Oxide", "reason": "B and C are both right",
            "asked_at": null, "asked_by": "Rina Halim",
        })
    );
    assert_eq!(last["scores_changed"], 2);
    let invigilator = published
        .staff_session("eka@example.org", &[Role::Invigilator])
        .await;
    let path = format!("/v1/examinations/{}", published.examination);
    let read = published.instance.read(&path, &invigilator).await;
    assert_eq!(read["id"], json!(published.examination));
    assert!(read.get("last_rescoring").is_none(), "{read}");
    let rina = asker(&rescored).await;
    for result in rescored.results().await {
        let annulled = &result["revisions"][1]["annulled"][0];
        assert_eq!(
            [
                &annulled["item"],
                &annulled["annulled_by"],
                &annulled["reason"]
            ],
            [&json!(item), &rina, &json!("B and C are both right")]
        );
        assert!(annulled["annulled_at"].is_string(), "{annulled}");
        assert_eq!(
            result["items"][1]["annulled"], true,
            "{}",
            result["items"][1]
        );
    }

    let corrected = rescored.version_in(&faulty("C"), "faulty").await;
    let accepted = rescored.rescore(&corrected, "corrected").await;
    assert_eq!(accepted.status(), StatusCode::ACCEPTED);
    ended(&rescored, 2).await;

    let (_, version) = &corrected;
    let replaced = json!({ "item": item, "version": version });
    assert_eq!(
        recorded().await,
        [json!([annulled]), json!([annulled, replaced])]
    );
    assert_eq!(rescored.scores().await, [(5.0, 3), (0.0, 3)]);
    assert_eq!(rescored.ranks().await, [1, 2]);
    for result in rescored.results().await {
        let revisions = result["revisions"].as_array().expect("its revisions");
        let annulled = revisions
            .iter()
            .map(|revision| revision["annulled"].as_array().map_or(0, Vec::len));
        assert_eq!(annulled.collect::<Vec<_>>(), [0, 1, 0]);
        assert_eq!(result["items"][1]["annulled"], false);
    }
}

/// platform/rescoring#Candidate who still writes
/// platform/rescoring#Annulment without a reason
/// platform/rescoring#Two administrators annul one question
#[tokio::test]
async fn a_question_says_whom_annulling_it_reaches_and_is_annulled_once_with_a_reason() {
    let rescored = sat(4, &[Some("C"), None]).await;
    let published = &rescored.published;
    started(published, published.codes[2].0).await;
    let item = item_of(&rescored, "faulty").await;
    assert_eq!(
        reach(&rescored, &item).await,
        json!({ "candidates": 3, "still_writing": 1, "maximum": 5.0, "leaves_engine_score": false })
    );

    let without = json!({ "item": item, "annulled": true });
    let refused = rescored.rescore_by(&without, "without-a-reason").await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused.json::<Value>()["errors"][0]["field"], "/reason");
    assert_eq!(rescored.recorded().await, (0, 0));

    let budi = published
        .staff_session("budi@example.org", &[Role::Administrator])
        .await;
    let path = format!("/v1/examinations/{}/rescoring", published.examination);
    let annul = async |session: &str, key: &str| -> Answer {
        published
            .instance
            .with_session(Method::POST, &path, session)
            .header("Idempotency-Key", key)
            .json(&annulment(&item))
            .send_checked()
            .await
    };
    let (one, another) = tokio::join!(
        annul(&rescored.administrator, "one"),
        annul(&budi, "another")
    );
    let mut statuses = [one.status(), another.status()];
    statuses.sort();
    assert_eq!(
        statuses,
        [StatusCode::ACCEPTED, StatusCode::UNPROCESSABLE_ENTITY]
    );
    assert_eq!(
        audited(&rescored).await,
        [published.examination.clone(), item.clone()]
    );
    assert_eq!(reach(&rescored, &item).await["refusal"], "annulled");
}

/// platform/rescoring#Answer lost of an annulment
#[tokio::test]
async fn an_annulment_whose_answer_is_lost_is_recorded_for_who_asked() {
    let rescored = sat(1, &[Some("C")]).await;
    let item = item_of(&rescored, "faulty").await;
    rescored.rescore_failing_to_commit(&annulment(&item)).await;
    assert_eq!(audited(&rescored).await, Vec::<String>::new());
    ended(&rescored, 1).await;

    rescored.settle().await;

    assert_eq!(rescored.recorded().await, (0, 0));
    assert_eq!(
        audited(&rescored).await,
        [rescored.published.examination.clone(), item]
    );
    let result = rescored.results().await.remove(0);
    let annulled = &result["revisions"][1]["annulled"][0];
    assert_eq!(annulled["annulled_by"], asker(&rescored).await);
}

/// platform/rescoring#Essay that a person marks
#[tokio::test]
async fn a_question_that_a_person_marks_is_not_annulled() {
    let published = Published::of_package(&essay_package(), 1).await;
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let rescored = Rescored {
        published,
        administrator,
    };
    let essay = item_of(&rescored, "examination-essay").await;
    assert_eq!(
        reach(&rescored, &essay).await,
        json!({ "candidates": 0, "still_writing": 0, "refusal": "marked", "leaves_engine_score": false })
    );
    let refused = rescored.rescore_by(&annulment(&essay), "essay").await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused.json::<Value>()["errors"][0]["field"], "/item");
    assert_eq!(rescored.recorded().await, (0, 0));
}
