//! Scores out of 100: a result with an essay before and after its mark, and
//! the questions of which no such score can be made.

use std::time::Duration;

use provatia_platform::access::Role;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::assembled_tests::{assemble, assembled, imported_items};
use crate::pass_marks::{scored_package, values};
use crate::support::questions_of_each_kind::question;
use crate::support::{
    Published, end, examination_of, open_window, publish, read, respond, send, signed_in,
    taken_attempt, within,
};

/// An assembly of a test part of `sections`, whose score is out of 100.
fn out_of_100(sections: &Value) -> Value {
    json!({
        "title": "Out of 100",
        "score_scale": "out_of_100",
        "navigation_mode": "nonlinear",
        "parts": [{ "title": "Questions", "sections": sections }],
    })
}

/// platform/test-assembly#Essay still to be marked
#[tokio::test]
async fn a_result_out_of_100_waits_for_the_mark_of_an_essay() {
    let (instance, session, credential) = signed_in(&[Role::Author, Role::Invigilator]).await;
    let mut items =
        imported_items(&instance, &session, &scored_package(&[(2, "A"), (2, "A")])).await;
    let essay = send(
        &instance,
        &session,
        (Method::POST, "/v1/questions"),
        Some(&question("essay", &json!({ "points": 6 }))),
        StatusCode::CREATED,
    )
    .await;
    items.push(essay["id"].as_str().expect("an identifier").to_owned());
    let items: Vec<Value> = items.iter().map(|item| json!({ "item": item })).collect();
    let mut stated = out_of_100(&json!([{ "title": "Questions", "items": items }]));
    stated["scores_shown"] = json!({ "total_label": "Total" });
    stated["pass_score"] = json!(60);
    stated["pass_label"] = json!("Passed");
    let test = assembled(&instance, &session, &stated).await;
    assert_eq!(test["assembly"]["score_scale"], "out_of_100");

    let examination = examination_of(&instance, &session, (&test, 1), &open_window()).await;
    let answer = publish(&instance, &session, &examination).await;
    let published =
        Published::conducted((instance, session, credential), examination, &answer).await;
    let entry_token = published.enter(published.entry()).await;
    let admitted = published.admit(published.entry()).await;
    assert_eq!(admitted.status(), StatusCode::OK);
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    for (key, choice) in [("I1", "A"), ("I2", "B")] {
        let answer = json!({ "base": { "identifier": choice } });
        respond(&token, &attempt, key, &answer).await;
    }
    let answer = json!({ "base": { "string": "Iron oxide in its dust" } });
    respond(&token, &attempt, "I3", &answer).await;
    end(&token, &attempt).await;
    published.completed(1).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);

    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let held = async || {
        let path = format!("/v1/examinations/{}/results", published.examination);
        let results = read(&published.instance, &administrator, &path).await;
        let status = results["data"][0]["attempts"][0]["status"].clone();
        let outcomes = ["SCORE", "PASS"];
        let values = values(&published.instance, &administrator, &attempt, &outcomes).await;
        [vec![status], values].concat()
    };
    assert_eq!(
        held().await,
        [json!("awaiting_marking"), json!(20.0), json!(false)]
    );

    let marking = Duration::from_secs(30);
    within(marking, || async { published.responses().await == 1 }).await;
    let marker = published
        .staff_session("budi@example.org", &[Role::Marker])
        .await;
    let essay: Value = published.take_item(&marker, "I3").await.json();
    let response = essay["id"].as_str().expect("an identifier");
    let given = published
        .mark(&marker, response, &json!({ "SCORE": 4 }))
        .await;
    assert_eq!(given.status(), StatusCode::CREATED);
    within(marking, async || held().await[0] == "final").await;
    assert_eq!(held().await, [json!("final"), json!(60.0), json!(true)]);

    let released = published.release(&administrator, None).await;
    assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
    let shown: Value = published
        .as_candidate(Method::GET, "/v1/entry/results", &entry_token)
        .await
        .json();
    let score = &shown["results"][0]["outcomes"][0];
    assert_eq!(
        [&score["label"], &score["value"], &score["maximum"]],
        [
            &json!("Total"),
            &json!({ "base": { "float": 60.0 } }),
            &json!(100.0)
        ]
    );
}

/// platform/test-assembly#Imported question without a maximum
/// platform/test-assembly#Question set with a question without a maximum
/// platform/test-assembly#Selection that may hold no point
#[tokio::test]
async fn questions_without_a_share_of_100_are_refused_by_their_place() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let mut files = scored_package(&[(1, "A"), (5, "A"), (0, "A"), (3, "A")]);
    let unbounded = files
        .iter_mut()
        .find(|(path, _)| path == "items/q3.xml")
        .expect("the fourth item");
    let declared = String::from_utf8(std::mem::take(&mut unbounded.1)).expect("an item is UTF-8");
    unbounded.1 = declared.replace(r#" normal-maximum="3""#, "").into_bytes();
    let items = imported_items(&instance, &session, &files).await;
    let [one, five, none, unbounded] = [0, 1, 2, 3].map(|place| json!({ "item": items[place] }));
    let section = |items: Value| json!({ "title": "Questions", "items": items });
    let selecting = |items: Value| json!({ "title": "Questions", "select": 1, "items": items });
    let set = send(
        &instance,
        &session,
        (Method::POST, "/v1/question-sets"),
        Some(&json!({ "title": "Set", "items": [five, unbounded] })),
        StatusCode::CREATED,
    )
    .await;

    for (sections, field) in [
        (
            json!([section(json!([one, five, unbounded]))]),
            "/parts/0/sections/0/items/2",
        ),
        (
            json!([section(json!([one])), { "question_set": set["id"] }]),
            "/parts/0/sections/1/question_set",
        ),
        (json!([selecting(json!([five, none]))]), "/score_scale"),
        (json!([section(json!([none]))]), "/score_scale"),
    ] {
        let refused = assemble(&instance, &session, &out_of_100(&sections)).await;
        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let problem: Value = refused.json();
        let fields: Vec<&Value> = problem["errors"]
            .as_array()
            .expect("the invalid fields")
            .iter()
            .map(|error| &error["field"])
            .collect();
        assert_eq!(fields, [field], "{problem}");
    }

    // One question of points among those that every candidate is given is enough.
    let sections = json!([selecting(json!([five, none])), section(json!([one]))]);
    assembled(&instance, &session, &out_of_100(&sections)).await;
}
