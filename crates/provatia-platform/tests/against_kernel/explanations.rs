//! The solutions and the explanations of a test assembled in the item bank,
//! from its assembly to the review a candidate reads.

use provatia_kernel_testing::{candidate_request, move_to_item};
use provatia_platform::access::Role;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::release_at_completion::{read_results, read_review, started};
use crate::support::{
    Published, end, examination_members, import_package, open_window, package_of, publish, read,
    send, signed_in,
};

/// The explanation of each item of [`explained`].
const EXPLANATION: &str = "Mars has two moons.";

/// An item titled `title`, whose right answer is `B`, and whose feedback,
/// whatever the response, is [`EXPLANATION`].
fn explained(title: &str) -> String {
    format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="{title}" title="{title}" adaptive="false" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"><qti-correct-response><qti-value>B</qti-value></qti-correct-response></qti-response-declaration>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>
  <qti-item-body>
    <qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
      <qti-simple-choice identifier="A">Venus</qti-simple-choice>
      <qti-simple-choice identifier="B">Mars</qti-simple-choice>
    </qti-choice-interaction>
  </qti-item-body>
  <qti-response-processing><qti-set-outcome-value identifier="FEEDBACK"><qti-base-value base-type="identifier">EXPLANATION</qti-base-value></qti-set-outcome-value></qti-response-processing>
  <qti-modal-feedback outcome-identifier="FEEDBACK" identifier="EXPLANATION" show-hide="show"><qti-content-body><p>{EXPLANATION}</p></qti-content-body></qti-modal-feedback>
</qti-assessment-item>"#
    )
}

/// An examination open now, created with `members`, of a test assembled from
/// two items of [`explained`] in one test part that states `explanations`
/// besides its navigation; with its one candidate's entry token, session
/// token, and attempt.
async fn assembled(explanations: &Value, members: &Value) -> (Published, (String, String, String)) {
    let (instance, session, credential) = signed_in(&[Role::Administrator, Role::Author]).await;
    let files = package_of(
        "explained",
        &["moons", "colour"].map(|name| (format!("items/{name}.xml"), explained(name))),
    );
    let imported: Value = import_package(&instance, &session, &files).await.json();
    let items: Vec<Value> = imported["content"]
        .as_array()
        .expect("the content imported")
        .iter()
        .filter(|content| content["kind"] == "item")
        .map(|item| json!({ "item": item["id"] }))
        .collect();
    assert_eq!(items.len(), 2, "{imported}");
    let mut assembly = json!({
        "title": "Mars",
        "navigation_mode": "nonlinear",
        "parts": [{ "title": "Mars", "sections": [{ "title": "Mars", "items": items }] }],
    });
    for (name, value) in explanations.as_object().expect("members") {
        assembly[name] = value.clone();
    }
    let request = async |path: &str, body: &Value, status| {
        send(
            &instance,
            &session,
            (Method::POST, path),
            Some(body),
            status,
        )
        .await
    };
    let test = request("/v1/tests", &assembly, StatusCode::CREATED).await;
    let created = request(
        "/v1/examinations",
        &examination_members(&test, members),
        StatusCode::CREATED,
    )
    .await;
    let record = json!({ "name": "Candidate 1", "reference": "2027-0001" });
    let record = request("/v1/candidate-records", &record, StatusCode::CREATED).await;
    let examination = created["id"].as_str().expect("an identifier").to_owned();
    request(
        &format!("/v1/examinations/{examination}/entries"),
        &json!({ "candidate_records": [record["id"]] }),
        StatusCode::OK,
    )
    .await;
    let answer = publish(&instance, &session, &examination).await;
    let signed_in = (instance, session, credential);
    let published = Published::conducted(signed_in, examination, &answer).await;
    let candidate = started(&published, 0).await;
    (published, candidate)
}

/// The members of an examination open now whose candidates read
/// `candidates_read` as each result is released.
fn at_completion(candidates_read: &str) -> Value {
    let mut members = open_window();
    members["results_released"] = json!("at_completion");
    members["candidates_read"] = json!(candidates_read);
    if candidates_read == "score_responses_and_solutions" {
        members["solutions_shown"] = json!("at_completion");
    }
    members
}

/// A request for the submission of the item `key`, whose session is at
/// `revision`, as the candidate of `attempt`, who holds `token`.
async fn submit(token: &str, attempt: &str, key: &str, revision: &Value) -> (StatusCode, Value) {
    let path = ["v1", "attempts", attempt, "items", key, "submission"];
    let answer = candidate_request(token, Method::POST, &path)
        .json(&json!({ "save": format!("submission-{revision}"), "revision": revision }))
        .send()
        .await
        .expect("a response from the kernel");
    let status = answer.status();
    (status, answer.json().await.expect("a JSON answer"))
}

/// The two items of the test, each answered and opened again, as the
/// candidate of `attempt`, who holds `token`, is shown them.
async fn answered(token: &str, attempt: &str) -> Vec<Value> {
    for key in ["I1", "I2"] {
        crate::release_at_completion::answer(token, attempt, key, "A").await;
    }
    let mut shown = Vec::new();
    for key in ["I1", "I2"] {
        shown.push(move_to_item(token, attempt, key).await);
    }
    shown
}

/// platform/test-assembly#Practice test assembled in the item bank
/// platform/test-assembly#Explanations after the test
#[tokio::test]
async fn an_assembled_test_explains_and_solves_its_items_in_the_review_and_not_before() {
    let members = at_completion("score_responses_and_solutions");
    let (published, (entry, token, attempt)) = assembled(&json!({}), &members).await;

    for item in answered(&token, &attempt).await {
        assert!(!item.to_string().contains(EXPLANATION), "{item}");
    }
    let current = move_to_item(&token, &attempt, "I1").await;
    let (status, refused) = submit(&token, &attempt, "I1", &current["revision"]).await;
    assert_eq!(status, StatusCode::CONFLICT, "{refused}");
    assert_eq!(refused["code"], "simultaneous_submission");
    end(&token, &attempt).await;
    read_results(&published, &entry).await;
    let review = read_review(&published, &entry, &attempt).await;

    let items = review["items"].as_array().expect("the items");
    assert_eq!(items.len(), 2);
    for item in items {
        assert_eq!(
            item["correct_responses"]["RESPONSE"],
            json!({ "base": { "identifier": "B" } }),
            "{item}"
        );
        assert!(item.to_string().contains(EXPLANATION), "{item}");
    }
}

/// platform/test-assembly#Examination that shows no solutions
#[tokio::test]
async fn an_examination_that_shows_no_solutions_shows_none_of_an_assembled_test() {
    let members = at_completion("score_and_responses");
    let (published, (entry, token, attempt)) = assembled(&json!({}), &members).await;
    answered(&token, &attempt).await;
    end(&token, &attempt).await;
    read_results(&published, &entry).await;

    let review = read_review(&published, &entry, &attempt).await;

    let items = review["items"].as_array().expect("the items");
    assert_eq!(items.len(), 2);
    for item in items {
        assert!(item["correct_responses"].is_null(), "{item}");
        assert!(!item.to_string().contains(EXPLANATION), "{item}");
    }
}

/// platform/test-assembly#Explanation after each item
#[tokio::test]
async fn an_item_submitted_in_a_test_that_explains_each_answers_with_its_explanation() {
    let explanations = json!({ "explanations_shown": "after_each_item" });
    let (published, (_, token, attempt)) = assembled(&explanations, &open_window()).await;
    let item = crate::release_at_completion::answer(&token, &attempt, "I1", "A").await;

    let (status, submitted) = submit(&token, &attempt, "I1", &item["revision"]).await;

    assert_eq!(status, StatusCode::OK, "{submitted}");
    assert!(submitted.to_string().contains(EXPLANATION), "{submitted}");
    let examination = published.read().await;
    let path = format!(
        "/v1/tests/{}/assembly",
        examination["test"].as_str().expect("a test")
    );
    let held = read(&published.instance, &published.session, &path).await;
    assert_eq!(held["assembly"]["explanations_shown"], "after_each_item");
}
