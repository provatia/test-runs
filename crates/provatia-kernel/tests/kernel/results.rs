//! The results of completed attempts.

use provatia_kernel::id::ItemId;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::support::documents::{
    ESSAY, ITEM_TYPE, PDF, TEST_TYPE, essays, item, item_package, item_ref, package,
    processed_item_of, templated_item, test,
};
use crate::support::{
    CANDIDATE, CandidateAttempt, Checked, SCOPES, Tenant, TenantClient, choice, float,
};

/// The candidate's answer to [`ESSAY`].
const ANSWER: &str = "Iron oxide covers its surface.";

/// The outcome variables of an item or test whose `SCORE` is `value`.
fn score(value: f64) -> Value {
    json!({ "SCORE": { "base": { "float": value } } })
}

/// The UUID the database holds for the item whose identifier is `id`.
fn item_uuid(id: &Value) -> Uuid {
    id.as_str()
        .expect("the item has an identifier")
        .parse::<ItemId>()
        .expect("an item identifier")
        .uuid()
}

/// An attempt of the planets test whose item `I1` is [`ESSAY`], which the
/// candidate answers with [`ANSWER`] and submits before ending the
/// attempt, so that its result awaits a score.
async fn essay_answered() -> CandidateAttempt {
    let attempt = essay_submitted(ESSAY).await;
    attempt.end().await;
    attempt
}

/// The attempt of [`essay_answered`] before its end, whose item is `essay`.
async fn essay_submitted(essay: &str) -> CandidateAttempt {
    let files: Vec<(String, Vec<u8>)> = provatia_service_testing::content::files()
        .into_iter()
        .map(|(name, bytes)| {
            if name == "items/item-1.xml" {
                (name, essay.as_bytes().to_vec())
            } else {
                (name, bytes)
            }
        })
        .collect();
    let attempt = CandidateAttempt::start_of_package(&files).await;
    attempt.item().await;
    let answer = json!({ "RESPONSE": { "base": { "string": ANSWER } } });
    let saved = attempt.save_responses("I1", "save-1", 0, &answer).await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    attempt.submit("I1", 1).await;
    attempt
}

/// Starts an attempt of `delivery` for `candidate`, a preview when
/// `preview` holds, and terminates it before any item is presented, so
/// that its result is final; returns the attempt's identifier.
async fn completed(
    client: &TenantClient,
    delivery: &str,
    candidate: &str,
    preview: bool,
) -> String {
    let started = client
        .post_json(
            &format!("/v1/deliveries/{delivery}/attempts"),
            &json!({ "candidate": candidate, "preview": preview }),
            None,
        )
        .await;
    assert_eq!(started.status, StatusCode::CREATED, "{}", started.text());
    let id = started.json()["attempt"]["id"]
        .as_str()
        .expect("the attempt has an identifier")
        .to_owned();
    let terminated = client
        .send(client.request(Method::POST, &format!("/v1/attempts/{id}/termination")))
        .await;
    assert_eq!(terminated.status, StatusCode::OK, "{}", terminated.text());
    id
}

/// A client of the tenant of `attempt` with the scope `results:score`, and
/// the scopes to read results and events.
pub(crate) async fn scorer(attempt: &CandidateAttempt) -> TenantClient {
    attempt
        .tenant
        .client_with(&["results:read", "results:score", "events:read"])
        .await
}

/// Supplies, as `client`, `value` as the score `rater-12` gave the outcome
/// `outcome` of the item `I1` of the result of `attempt`.
pub(crate) async fn supply(
    client: &TenantClient,
    attempt: &CandidateAttempt,
    outcome: &str,
    value: Value,
) -> Checked {
    client
        .post_json(
            &format!("/v1/attempts/{}/result/scores", attempt.id),
            &json!({
                "scorer": "rater-12",
                "scores": [{ "key": "I1", "outcome": outcome, "value": value }]
            }),
            None,
        )
        .await
}

/// Content takes identifiers of up to 1,024 bytes.
#[tokio::test]
async fn an_essay_of_the_longest_reference_and_outcome_takes_its_score() {
    let (reference, outcome) = ("I".repeat(1_024), "S".repeat(1_024));
    let essay = ESSAY.replace("\"SCORE\"", &format!("\"{outcome}\""));
    let references = item_ref(&reference, "essay.xml");
    let attempt = CandidateAttempt::start_of_package(&package(&[
        (TEST_TYPE, "test.xml".to_owned(), test("essay", &references)),
        (ITEM_TYPE, "essay.xml".to_owned(), essay),
    ]))
    .await;
    attempt.item().await;
    attempt.end().await;

    let scored = scorer(&attempt)
        .await
        .post_json(
            &format!("/v1/attempts/{}/result/scores", attempt.id),
            &json!({
                "scorer": "rater-12",
                "scores": [{ "key": reference, "outcome": outcome, "value": { "base": { "float": 3.0 } } }]
            }),
            None,
        )
        .await;

    assert_eq!(scored.status, StatusCode::OK, "{}", scored.text());
    assert_eq!(scored.json()["status"], "final");
}

/// The attempts of the results of `delivery` listed with the query
/// `query`, in the order listed.
async fn listed_attempts(client: &TenantClient, delivery: &str, query: &str) -> Vec<String> {
    let listed = client
        .get(&format!("/v1/deliveries/{delivery}/results?{query}"))
        .await;
    assert_eq!(listed.status, StatusCode::OK, "{}", listed.text());
    listed.json()["data"]
        .as_array()
        .expect("the list holds results")
        .iter()
        .map(|result| {
            result["attempt"]
                .as_str()
                .expect("a result names its attempt")
                .to_owned()
        })
        .collect()
}

/// Checks that the result of `attempt`, whose items `I1` and `I2` the
/// candidate answered `ChoiceB` and `ChoiceC` and the API lists as `items`,
/// and whose item `I3` they never opened, is stored in its form as it now is,
/// which an API field's renaming must not change.
async fn assert_stored_form(attempt: &CandidateAttempt, items: &[Value]) {
    let (stored, presented, stored_items): (Value, Value, Value) =
        sqlx::query_as("SELECT content, presented, items FROM result_revisions")
            .fetch_one(&attempt.tenant.database())
            .await
            .expect("the stored result is read");
    let presented_item = |index: usize, answer: &str| {
        json!({
            "key": items[index]["key"],
            "item": item_uuid(&items[index]["item"]),
            "delivered_version": 1,
            "responses": choice(answer),
            "num_attempts": 1,
            "duration": presented[index]["duration"],
        })
    };
    assert_eq!(
        stored,
        json!({
            "version": 1,
            "scored_test_version": 1,
            "test_outcomes": score(2.0),
        })
    );
    assert_eq!(
        presented,
        json!([presented_item(0, "ChoiceB"), presented_item(1, "ChoiceC")])
    );
    assert_eq!(
        stored_items,
        json!({
            "I1": { "scored_version": 1, "outcomes": score(1.0) },
            "I2": { "scored_version": 1, "outcomes": score(1.0) },
            "I3": { "outcomes": score(0.0) },
        })
    );
}

/// kernel/results#Attempt completed
/// kernel/results#Fully machine-scored test
#[tokio::test]
async fn the_result_of_a_completed_attempt_holds_its_item_and_test_outcomes() {
    let attempt = CandidateAttempt::start().await;
    attempt.item().await;
    attempt.save("I1", "save-1", 0, "ChoiceB").await;
    attempt.submit("I1", 1).await;
    attempt.move_from("I1", "next").await;
    attempt.save("I2", "save-2", 0, "ChoiceC").await;
    let before = attempt
        .tenant
        .client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await;
    assert_eq!(
        (before.status, before.code()),
        (StatusCode::NOT_FOUND, json!("not_found")),
        "an attempt in progress has no result"
    );
    attempt.end().await;

    let response = attempt
        .tenant
        .client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await;
    assert_eq!(response.status, StatusCode::OK);
    let result = response.json();
    assert!(
        result["id"]
            .as_str()
            .expect("the result has an identifier")
            .starts_with("res_")
    );
    assert_eq!(
        (
            &result["attempt"],
            &result["candidate"],
            &result["status"],
            &result["revision"]
        ),
        (
            &json!(attempt.id),
            &json!(CANDIDATE),
            &json!("final"),
            &json!(1)
        )
    );
    assert_eq!(
        result["test_outcomes"],
        score(2.0),
        "the test sums its items' scores"
    );
    let items = result["items"]
        .as_array()
        .expect("the result lists the items presented");
    let presented: Vec<&Value> = items.iter().map(|item| &item["key"]).collect();
    assert_eq!(
        presented,
        ["I1", "I2"],
        "the item never presented is none of them"
    );
    for (item, answer) in items.iter().zip(["ChoiceB", "ChoiceC"]) {
        let versions = (&item["delivered_version"], &item["scored_version"]);
        assert_eq!(
            (&item["outcomes"], &item["responses"], versions),
            (&score(1.0), &choice(answer), (&json!(1), &json!(1))),
            "{item}"
        );
        assert_eq!(item["num_attempts"], 1, "{item}");
        assert!(
            item["duration"]
                .as_f64()
                .is_some_and(|duration| duration >= 0.0),
            "{item}"
        );
    }

    assert_stored_form(&attempt, items).await;
}

/// The first revision of a result is written at completion, and stays
/// retrievable by its number.
#[tokio::test]
async fn a_results_first_revision_records_the_completion_and_is_retrieved_by_number() {
    let attempt = CandidateAttempt::start().await;
    attempt.end().await;
    let client = &attempt.tenant.client;
    let result = client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await
        .json();
    assert_eq!(
        (&result["revision"], &result["reason"]),
        (&json!(1), &json!("completion"))
    );
    let first = client
        .get(&format!("/v1/attempts/{}/result/revisions/1", attempt.id))
        .await;
    assert_eq!((first.status, first.json()), (StatusCode::OK, result));
    for missing in ["2", "0", "first"] {
        let response = client
            .get(&format!(
                "/v1/attempts/{}/result/revisions/{missing}",
                attempt.id
            ))
            .await;
        assert_eq!(
            (response.status, response.code()),
            (StatusCode::NOT_FOUND, json!("not_found")),
            "revision {missing}"
        );
    }
}

/// kernel/results#Templated item
#[tokio::test]
async fn the_result_of_a_templated_item_holds_the_values_its_candidate_received() {
    let members = format!(
        r#"<qti-item-session-control allow-comment="true"/>{}"#,
        item_ref("I1", "items/far.xml")
    );
    let attempt = CandidateAttempt::start_of_package(&package(&[
        (TEST_TYPE, "test.xml".to_owned(), test("far", &members)),
        (ITEM_TYPE, "items/far.xml".to_owned(), templated_item("far")),
    ]))
    .await;
    let view = attempt.item().await.json();
    let distance: i64 = view["markup"]
        .as_str()
        .and_then(|markup| markup.split("Which planet is ").nth(1))
        .and_then(|rest| rest.split(' ').next())
        .and_then(|distance| distance.parse().ok())
        .expect("the item prints the distance drawn");
    let commented = attempt.comment("I1", "comment-1", 0, "Check units").await;
    assert_eq!(commented.status, StatusCode::OK, "{}", commented.text());
    attempt.end().await;

    let result = attempt
        .tenant
        .client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await
        .json();
    let item = &result["items"][0];
    assert_eq!(
        (&item["template_values"], &item["comment"]),
        (
            &json!({ "DISTANCE": { "base": { "integer": distance } } }),
            &json!("Check units")
        )
    );
}

/// kernel/results#File response
#[tokio::test]
async fn the_result_of_an_uploaded_file_references_the_file_a_client_downloads() {
    let attempt = CandidateAttempt::presenting(
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="file"/>"#,
        r#"<qti-upload-interaction response-identifier="RESPONSE">
             <qti-prompt>Upload your report on Mars.</qti-prompt>
           </qti-upload-interaction>"#,
    )
    .await;
    let uploaded = attempt
        .upload(
            "I1",
            ("upload-1", 0),
            ("report.pdf", "application/pdf"),
            PDF.to_vec(),
        )
        .await;
    assert_eq!(uploaded.status, StatusCode::OK, "{}", uploaded.text());
    attempt.end().await;

    let client = &attempt.tenant.client;
    let result = client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await
        .json();
    let file = &result["items"][0]["responses"]["RESPONSE"]["base"]["file"];
    assert_eq!(
        (&file["mime"], &file["name"]),
        (&json!("application/pdf"), &json!("report.pdf"))
    );
    let id = file["id"].as_str().expect("the result names the file");
    let downloaded = client.get(&format!("/v1/files/{id}")).await;
    assert_eq!(
        (downloaded.status, downloaded.body()),
        (StatusCode::OK, PDF)
    );
}

/// kernel/results#Test with an essay item
#[tokio::test]
async fn the_result_of_an_attempt_with_an_externally_scored_item_awaits_its_score() {
    let attempt = essay_answered().await;
    let result = attempt
        .tenant
        .client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await
        .json();
    assert_eq!(result["status"], "pending_external_scoring");
    assert_eq!(
        result["items"][0]["outcomes"],
        json!({ "SCORE": { "base": { "float": 0.0 } } }),
        "the outcome keeps the value it started with"
    );
}

/// kernel/results#Essay not yet marked
/// kernel/results#Essay given 0
#[tokio::test]
async fn a_result_names_of_each_item_the_outcomes_that_await_their_score() {
    let attempt = essay_submitted(ESSAY).await;
    attempt.move_from("I1", "next").await;
    attempt.end().await;
    let client = scorer(&attempt).await;
    let awaited = async |path: &str| {
        let result = client.get(path).await.json();
        let of = |item: usize| {
            let item = &result["items"][item];
            json!([item["key"], item["awaiting_scores"]])
        };
        [of(0), of(1)]
    };
    let current = format!("/v1/attempts/{}/result", attempt.id);
    let unmarked = [json!(["I1", ["SCORE"]]), json!(["I2", []])];
    assert_eq!(awaited(&current).await, unmarked);

    let marked = supply(&client, &attempt, "SCORE", float(0.0)).await;
    assert_eq!(marked.status, StatusCode::OK, "{}", marked.text());
    assert_eq!(
        awaited(&current).await,
        [json!(["I1", []]), json!(["I2", []])]
    );
    let first = format!("{current}/revisions/1");
    assert_eq!(awaited(&first).await, unmarked);
}

/// kernel/results#Essay scored by two criteria
#[tokio::test]
async fn a_result_names_the_score_that_adds_up_what_a_person_gives_until_all_is_given() {
    let essay = processed_item_of(
        "criteria",
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-outcome-declaration identifier="CONTENT" cardinality="single" base-type="float" external-scored="human"/>
  <qti-outcome-declaration identifier="LANGUAGE" cardinality="single" base-type="float" external-scored="human"/>"#,
        r#"<qti-extended-text-interaction response-identifier="RESPONSE"/>"#,
        r#"<qti-set-outcome-value identifier="SCORE"><qti-sum><qti-variable identifier="CONTENT"/><qti-variable identifier="LANGUAGE"/></qti-sum></qti-set-outcome-value>"#,
    );
    let attempt = essay_submitted(&essay).await;
    attempt.end().await;
    let client = scorer(&attempt).await;
    let read = async || {
        let path = format!("/v1/attempts/{}/result", attempt.id);
        let item = client.get(&path).await.json()["items"][0].take();
        json!([
            item["awaiting_scores"],
            item["unsettled_outcomes"],
            item["outcomes"]["SCORE"]
        ])
    };
    assert_eq!(
        read().await,
        json!([
            ["CONTENT", "LANGUAGE"],
            ["SCORE", "CONTENT", "LANGUAGE"],
            float(0.0)
        ])
    );

    supply(&client, &attempt, "CONTENT", float(3.0)).await;
    assert_eq!(
        read().await,
        json!([["LANGUAGE"], ["SCORE", "LANGUAGE"], float(3.0)])
    );

    supply(&client, &attempt, "LANGUAGE", float(1.0)).await;
    assert_eq!(read().await, json!([[], [], float(4.0)]));
}

/// kernel/results#Test whose outcome processing stopped
#[tokio::test]
async fn the_result_of_a_test_whose_outcome_processing_stopped_is_not_final() {
    let letters = "a".repeat(1_600);
    let processing = format!(
        r#"<qti-outcome-processing>
    <qti-set-outcome-value identifier="TOTAL"><qti-sum><qti-test-variables variable-identifier="SCORE"/></qti-sum></qti-set-outcome-value>
    <qti-set-outcome-value identifier="COPIES"><qti-repeat number-repeats="65536"><qti-base-value base-type="string">{letters}</qti-base-value></qti-repeat></qti-set-outcome-value>
  </qti-outcome-processing>
</qti-assessment-test>"#
    );
    let test = test("planets", &item_ref("I1", "item.xml"))
        .replace(
            "<qti-test-part",
            r#"<qti-outcome-declaration identifier="TOTAL" cardinality="single" base-type="float"/>
  <qti-outcome-declaration identifier="COPIES" cardinality="ordered" base-type="string"/>
  <qti-test-part"#,
        )
        .replace("</qti-assessment-test>", &processing);
    let attempt = CandidateAttempt::start_of_package(&package(&[
        (TEST_TYPE, "test.xml".to_owned(), test),
        (
            ITEM_TYPE,
            "item.xml".to_owned(),
            item("planet", "Planet", None),
        ),
    ]))
    .await;
    attempt.item().await;
    let saved = attempt.save("I1", "save-1", 0, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    attempt.end().await;

    let result = attempt
        .tenant
        .client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await
        .json();
    assert_eq!(
        json!([
            result["status"],
            result["outcome_processing_stopped"],
            result["unsettled_outcomes"],
            result["test_outcomes"]["TOTAL"]["base"]["float"],
            result["items"][0]["outcomes"]["SCORE"]["base"]["float"],
        ]),
        json!([
            "pending_external_scoring",
            true,
            ["TOTAL", "COPIES"],
            0.0,
            1.0,
        ])
    );
}

/// kernel/results#Results awaiting scoring
#[tokio::test]
async fn results_listed_by_status_are_those_with_that_status() {
    let attempt = essay_answered().await;
    let client = &attempt.tenant.client;
    let machine_scored = completed(client, &attempt.delivery, "cand-42", false).await;
    for (status, listed) in [
        ("pending_external_scoring", &attempt.id),
        ("final", &machine_scored),
    ] {
        assert_eq!(
            listed_attempts(client, &attempt.delivery, &format!("status={status}")).await,
            [listed.as_str()],
            "{status}"
        );
    }
}

/// kernel/results#Results of one candidate
#[tokio::test]
async fn results_listed_for_a_candidate_are_only_that_candidates() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let (_, delivery) = client.deliver_planets().await;
    let first = completed(client, &delivery, "cand-17", false).await;
    completed(client, &delivery, "cand-42", false).await;
    assert_eq!(
        listed_attempts(client, &delivery, "candidate=cand-17").await,
        [first.as_str()]
    );
}

/// kernel/results#Results of named attempts
#[tokio::test]
async fn results_listed_for_attempts_are_only_those_attempts() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let (_, delivery) = client.deliver_planets().await;
    let mut attempts = Vec::new();
    for candidate in ["cand-17", "cand-42", "cand-61"] {
        attempts.push(completed(client, &delivery, candidate, false).await);
    }
    let (open, _) = client.start_attempt(&delivery, "cand-90").await;
    let named = format!("attempts={},{},{open}", attempts[2], attempts[0]);
    assert_eq!(
        listed_attempts(client, &delivery, &named).await,
        [attempts[0].clone(), attempts[2].clone()]
    );
    let many = vec![attempts[0].as_str(); 101].join(",");
    for (refused, detail) in [
        (delivery.as_str(), "attempt"),
        (many.as_str(), "more than 100"),
    ] {
        let refused = client
            .get(&format!(
                "/v1/deliveries/{delivery}/results?attempts={refused}"
            ))
            .await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
        );
        let error = &refused.json()["errors"][0];
        assert_eq!(error["field"], "attempts");
        assert!(
            error["detail"]
                .as_str()
                .is_some_and(|text| text.contains(detail)),
            "{error}"
        );
    }
}

/// kernel/results#Previews left out
#[tokio::test]
async fn results_of_previews_are_not_listed() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let (_, delivery) = client.deliver_planets().await;
    completed(client, &delivery, "author-1", true).await;
    let others = [
        completed(client, &delivery, "cand-17", false).await,
        completed(client, &delivery, "cand-42", false).await,
    ];
    assert_eq!(listed_attempts(client, &delivery, "").await, others);
}

/// kernel/deliveries#Results after close
#[tokio::test]
async fn the_results_of_a_closed_delivery_are_listed() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let (_, delivery) = client.deliver_planets().await;
    let completed = [
        completed(client, &delivery, "cand-17", false).await,
        completed(client, &delivery, "cand-42", false).await,
    ];
    assert_eq!(
        client.close_delivery(&delivery, None).await.status,
        StatusCode::OK
    );
    assert_eq!(listed_attempts(client, &delivery, "").await, completed);
}

/// kernel/results#Scoring an essay
#[tokio::test]
async fn a_scorer_reads_an_essay_with_its_rubric_the_candidates_text_and_the_score_awaited() {
    let attempt = essay_answered().await;
    let client = &attempt.tenant.client;
    let path = format!("/v1/attempts/{}/result/items/I1", attempt.id);
    let viewed = client.get(&format!("{path}?view=scorer")).await;
    assert_eq!(viewed.status, StatusCode::OK, "{}", viewed.text());
    let viewed = viewed.json();
    let markup = viewed["markup"].as_str().expect("the item is given as XML");
    assert!(
        markup.contains("Award a point for each cause named."),
        "{markup}"
    );
    assert!(
        !markup.contains("Write at least two sentences."),
        "{markup}"
    );
    assert_eq!(
        (
            &viewed["view"],
            &viewed["responses"],
            &viewed["outcomes"],
            &viewed["awaiting_scores"]
        ),
        (
            &json!("scorer"),
            &json!({ "RESPONSE": { "base": { "string": ANSWER } } }),
            &json!({ "SCORE": { "base": { "float": 0.0 } } }),
            &json!(["SCORE"])
        )
    );

    for query in ["view=teacher", ""] {
        let refused = client.get(&format!("{path}?{query}")).await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request")),
            "{query}"
        );
    }
    let unpresented = client
        .get(&format!(
            "/v1/attempts/{}/result/items/I2?view=scorer",
            attempt.id
        ))
        .await;
    assert_eq!(
        (unpresented.status, unpresented.code()),
        (StatusCode::NOT_FOUND, json!("not_found")),
        "an item the attempt never presented is not in its result"
    );
}

/// kernel/results#Question as the candidate saw it
/// kernel/results#Scoring a question drawn from a template
#[tokio::test]
async fn a_drawn_and_shuffled_item_is_read_as_its_candidate_saw_it_and_by_a_scorer_with_its_rubric()
{
    let rubric = r#"<qti-rubric-block use="scoring" view="scorer"><qti-content-body><p>Mars is <qti-printed-variable identifier="DISTANCE"/> million km away.</p></qti-content-body></qti-rubric-block>"#;
    let question = "<p>Which planet is ";
    let item = templated_item("far").replace(question, &format!("{rubric}{question}"));
    let attempt = CandidateAttempt::start_of_package(&package(&[
        (
            TEST_TYPE,
            "test.xml".to_owned(),
            test("far", &item_ref("I1", "items/far.xml")),
        ),
        (ITEM_TYPE, "items/far.xml".to_owned(), item),
    ]))
    .await;
    let seen = attempt.view().await;
    attempt.end().await;

    let mut markups = Vec::new();
    for view in ["candidate", "scorer"] {
        let path = format!("/v1/attempts/{}/result/items/I1?view={view}", attempt.id);
        let viewed = attempt.tenant.client.get(&path).await;
        assert_eq!(viewed.status, StatusCode::OK, "{}", viewed.text());
        markups.push(viewed.json()["markup"].as_str().map(str::to_owned));
    }
    let [Some(candidate), Some(scorer)] = markups.as_slice() else {
        panic!("each view gives the item as XML: {markups:?}")
    };
    assert_eq!(*candidate, seen["markup"]);
    assert!(!candidate.contains("qti-correct-response"), "{candidate}");
    let asked = &candidate[candidate.find(question).expect("the question")..];
    let asked = &asked[..asked.find("</qti-item-body>").expect("its end")];
    let distance = asked[question.len()..]
        .split(' ')
        .next()
        .expect("a distance");
    assert!(scorer.contains(asked), "{asked}\nis not in\n{scorer}");
    for theirs in [
        format!("Mars is {distance} million km away.").as_str(),
        "<qti-correct-response>",
    ] {
        assert!(scorer.contains(theirs), "{scorer}");
    }
}

/// Response processing that gives `SCORE` what the mapping of `RESPONSE` does.
const MAPPED: &str = r#"<qti-set-outcome-value identifier="SCORE"><qti-map-response identifier="RESPONSE"/></qti-set-outcome-value>"#;

/// A choice of Venus, Mars, and Jupiter, shown as A, B, and C, whose right one
/// is Mars, which gives `points`.
pub(crate) fn labelled_choice(identifier: &str, points: u32) -> String {
    processed_item_of(
        identifier,
        &format!(
            r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"><qti-correct-response><qti-value>Mars</qti-value></qti-correct-response><qti-mapping default-value="0"><qti-map-entry map-key="Mars" mapped-value="{points}"/></qti-mapping></qti-response-declaration><qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" normal-maximum="{points}"/>"#
        ),
        r#"<qti-choice-interaction response-identifier="RESPONSE" max-choices="1" class="qti-labels-upper-alpha"><qti-simple-choice identifier="Venus">Venus</qti-simple-choice><qti-simple-choice identifier="Mars">Mars</qti-simple-choice><qti-simple-choice identifier="Jupiter">Jupiter</qti-simple-choice></qti-choice-interaction>"#,
        MAPPED,
    )
}

/// The answers of `attempt`, completed.
async fn answers(attempt: &CandidateAttempt) -> Value {
    let path = format!("/v1/attempts/{}/result/answers", attempt.id);
    let read = attempt.tenant.client.get(&path).await;
    assert_eq!(read.status, StatusCode::OK, "{}", read.text());
    let mut answers = read.json()["answers"].take();
    for answer in answers.as_array_mut().expect("the answers") {
        let answer = answer.as_object_mut().expect("an answer");
        assert!(answer.remove("item").is_some_and(|item| item.is_string()));
    }
    answers
}

/// kernel/results#Wrong choice and a question never opened
#[tokio::test]
async fn the_answers_hold_the_label_chosen_the_right_one_and_the_items_never_opened() {
    let members = [1, 2, 3].map(|number| item_ref(&format!("I{number}"), &format!("{number}.xml")));
    let attempt = CandidateAttempt::start_of_package(&package(&[
        (
            TEST_TYPE,
            "test.xml".to_owned(),
            test("worth", &members.concat()),
        ),
        (ITEM_TYPE, "1.xml".to_owned(), labelled_choice("one", 1)),
        (ITEM_TYPE, "2.xml".to_owned(), labelled_choice("two", 5)),
        (ITEM_TYPE, "3.xml".to_owned(), ESSAY.to_owned()),
    ]))
    .await;
    attempt.item().await;
    let path = format!("/v1/attempts/{}/result/answers", attempt.id);
    let open = attempt.tenant.client.get(&path).await;
    assert_eq!(open.status, StatusCode::NOT_FOUND);
    attempt.save("I1", "save-1", 0, "Venus").await;
    attempt.end().await;

    let answers = answers(&attempt).await;

    assert_eq!(
        answers,
        json!([
            { "key": "I1", "number": 1, "title": "Planets", "version": 1, "opened": true,
              "maximum_score": 1.0, "correct": false,
              "chosen_labels": ["A"], "correct_labels": ["B"],
              "correct_responses": { "RESPONSE": { "base": { "identifier": "Mars" } } } },
            { "key": "I2", "number": 2, "title": "Planets", "version": 1, "opened": false,
              "maximum_score": 5.0, "correct": false },
            { "key": "I3", "number": 3, "title": "Red planet", "version": 1, "opened": false,
              "maximum_score": 5.0 },
        ])
    );
}

/// kernel/results#Another spelling that earns every point
#[tokio::test]
async fn an_answer_that_earns_every_point_is_right_in_another_spelling() {
    let written = processed_item_of(
        "written",
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"><qti-correct-response><qti-value>Mars</qti-value></qti-correct-response><qti-mapping default-value="0"><qti-map-entry map-key="Mars" mapped-value="1" case-sensitive="false"/></qti-mapping></qti-response-declaration><qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" normal-maximum="1"/>"#,
        r#"<p>Which planet is red? <qti-text-entry-interaction response-identifier="RESPONSE"/></p>"#,
        MAPPED,
    );
    let attempt = CandidateAttempt::start_of_package(&package(&[
        (
            TEST_TYPE,
            "test.xml".to_owned(),
            test("written", &item_ref("I1", "written.xml")),
        ),
        (ITEM_TYPE, "written.xml".to_owned(), written),
    ]))
    .await;
    attempt.item().await;
    let response = json!({ "RESPONSE": { "base": { "string": "mars" } } });
    attempt.save_responses("I1", "save-1", 0, &response).await;
    attempt.end().await;

    let answers = answers(&attempt).await;

    assert_eq!(answers[0]["correct"], true, "{answers}");
    assert_eq!(answers[0].get("chosen_labels"), None);
}

/// kernel/results#Trial question that counts for nothing
#[tokio::test]
async fn an_answer_to_a_question_worth_no_points_is_right_only_when_it_matches() {
    let keys = ["right", "wrong", "unopened"];
    let members = keys.map(|key| item_ref(key, &format!("{key}.xml")));
    let mut resources = vec![(
        TEST_TYPE,
        "test.xml".to_owned(),
        test("trial", &members.concat()),
    )];
    resources.extend(keys.map(|key| (ITEM_TYPE, format!("{key}.xml"), labelled_choice(key, 0))));
    let attempt = CandidateAttempt::start_of_package(&package(&resources)).await;
    attempt.item().await;
    attempt.save("right", "save-1", 0, "Mars").await;
    attempt.move_from("right", "next").await;
    attempt.save("wrong", "save-2", 0, "Venus").await;
    attempt.end().await;

    let answers = answers(&attempt).await;

    let told = |answer: &Value| {
        ["key", "opened", "maximum_score", "correct"].map(|member| answer[member].clone())
    };
    let answers = answers.as_array().expect("the answers");
    assert_eq!(
        json!(answers.iter().map(told).collect::<Vec<_>>()),
        json!([
            ["right", true, 0.0, true],
            ["wrong", true, 0.0, false],
            ["unopened", false, 0.0, false],
        ])
    );
}

/// kernel/results#Question of two parts that counts for nothing
#[tokio::test]
async fn an_answer_to_a_question_worth_no_points_is_right_only_when_each_part_matches() {
    let parts = ["FIRST", "SECOND"];
    let declared = parts.map(|part| {
        format!(
            r#"<qti-response-declaration identifier="{part}" cardinality="single" base-type="string"><qti-correct-response><qti-value>Mars</qti-value></qti-correct-response></qti-response-declaration>"#
        )
    });
    let asked = parts.map(|part| {
        format!(r#"<p><qti-text-entry-interaction response-identifier="{part}"/></p>"#)
    });
    let files = item_package(&declared.concat(), &asked.concat());
    let both = CandidateAttempt::start_of_package(&files).await;
    let one = both.start_for("one").await;
    for (attempt, second, right) in [(&both, "Mars", true), (&one, "Venus", false)] {
        attempt.item().await;
        let responses = json!({
            "FIRST": { "base": { "string": "Mars" } },
            "SECOND": { "base": { "string": second } },
        });
        attempt.save_responses("I1", "save-1", 0, &responses).await;
        attempt.end().await;

        let answers = answers(attempt).await;

        assert_eq!(answers[0]["correct"], right, "{answers}");
    }
}

/// kernel/results#Answer that a person marks
#[tokio::test]
async fn an_answer_that_a_person_marks_is_right_or_not_once_it_has_its_score() {
    let essay = ESSAY.replace(
        r#"base-type="string"/>"#,
        &format!(
            r#"base-type="string"><qti-correct-response><qti-value>{ANSWER}</qti-value></qti-correct-response></qti-response-declaration>"#
        ),
    );
    let attempt = essay_submitted(&essay).await;
    attempt.end().await;
    let client = scorer(&attempt).await;
    let is_right = async || answers(&attempt).await[0].get("correct").cloned();

    let awaited = is_right().await;
    supply(&client, &attempt, "SCORE", float(5.0)).await;
    let given_all = is_right().await;
    supply(&client, &attempt, "SCORE", float(3.0)).await;
    let given_less = is_right().await;

    assert_eq!(
        (awaited, given_all, given_less),
        (None, Some(json!(true)), Some(json!(false)))
    );
}

/// kernel/results#Score accepted
#[tokio::test]
async fn a_score_within_range_revises_the_result_with_the_score_and_its_scorer() {
    let attempt = essay_answered().await;
    let client = scorer(&attempt).await;
    let reader = attempt.tenant.client_with(&["results:read"]).await;
    let unscoped = supply(&reader, &attempt, "SCORE", float(4.0)).await;
    assert_eq!(
        (unscoped.status, unscoped.code()),
        (StatusCode::FORBIDDEN, json!("missing_scope"))
    );

    // The score is recorded as the outcome took it, a float.
    let accepted = supply(
        &client,
        &attempt,
        "SCORE",
        json!({ "base": { "float": 4 } }),
    )
    .await;
    assert_eq!(accepted.status, StatusCode::OK, "{}", accepted.text());
    let result = accepted.json();
    assert_eq!(
        (&result["revision"], &result["reason"], &result["change"]),
        (
            &json!(2),
            &json!("external_score"),
            &json!({
                "kind": "external_score",
                "scorer": "rater-12",
                "scores": [{ "key": "I1", "outcome": "SCORE", "value": float(4.0) }]
            })
        )
    );
    assert_eq!(
        (
            &result["items"][0]["outcomes"]["SCORE"],
            &result["test_outcomes"]["SCORE"]
        ),
        (&float(4.0), &float(4.0)),
        "the test's outcomes are processed again"
    );
    let current = client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await
        .json();
    assert_eq!(current, result);
}

/// kernel/results#Score above the declared maximum
/// kernel/results#Score of another type
/// kernel/results#Score that is not finite
#[tokio::test]
async fn a_score_out_of_range_or_of_another_type_is_refused() {
    let attempt = essay_answered().await;
    let client = scorer(&attempt).await;
    let path = format!("/v1/attempts/{}/result", attempt.id);
    let before = client.get(&path).await.json();
    for value in [
        float(7.0),
        float(-1.0),
        json!({ "base": { "float": "NaN" } }),
        json!({ "base": { "float": "-INF" } }),
        json!({ "base": { "string": "good" } }),
        json!({ "base": null }),
    ] {
        let refused = supply(&client, &attempt, "SCORE", value.clone()).await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request")),
            "{value}"
        );
        assert_eq!(
            refused.json()["errors"][0]["field"],
            "/scores/0/value",
            "{value}"
        );
    }
    assert_eq!(client.get(&path).await.json(), before);
}

/// kernel/results#Score below 0
#[tokio::test]
async fn a_score_below_0_is_refused_of_a_person_where_no_minimum_is_declared() {
    let of_person =
        r#"identifier="SCORE" cardinality="single" base-type="float" external-scored="human""#;
    let minimum = r#"normal-minimum="0" "#;
    assert!(ESSAY.contains(of_person) && ESSAY.contains(minimum));
    let of_machine = of_person
        .replace("SCORE", "ABILITY")
        .replace("human", "externalMachine");
    let essay = ESSAY.replace(minimum, "").replace(
        "<qti-item-body>",
        &format!(r#"<qti-outcome-declaration {of_machine} normal-maximum="5"/><qti-item-body>"#),
    );
    let attempt = essay_submitted(&essay).await;
    attempt.end().await;
    let client = scorer(&attempt).await;

    let refused = supply(&client, &attempt, "SCORE", float(-1.0)).await;
    let taken = supply(&client, &attempt, "ABILITY", float(-1.0)).await;

    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        refused.json()["errors"][0]["detail"],
        "-1 is below the default minimum 0"
    );
    assert_eq!(taken.status, StatusCode::OK, "{}", taken.text());
    assert_eq!(taken.json()["items"][0]["outcomes"]["ABILITY"], float(-1.0));
}

/// kernel/results#Score for a machine-scored outcome
#[tokio::test]
async fn a_score_for_an_outcome_response_processing_sets_is_refused() {
    let attempt = CandidateAttempt::start().await;
    attempt.item().await;
    attempt.save("I1", "save-1", 0, "ChoiceB").await;
    attempt.end().await;
    let client = scorer(&attempt).await;
    let path = format!("/v1/attempts/{}/result", attempt.id);
    let before = client.get(&path).await.json();
    let refused = supply(&client, &attempt, "SCORE", float(3.0)).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    assert_eq!(refused.json()["errors"][0]["field"], "/scores/0/outcome");
    assert_eq!(client.get(&path).await.json(), before);
}

/// kernel/results#External score corrected
#[tokio::test]
async fn a_corrected_score_makes_a_revision_and_the_earlier_one_keeps_its_score() {
    let attempt = essay_answered().await;
    let client = scorer(&attempt).await;
    supply(&client, &attempt, "SCORE", float(3.0)).await;
    let corrected = supply(&client, &attempt, "SCORE", float(4.0)).await.json();
    assert_eq!(
        (
            &corrected["revision"],
            &corrected["reason"],
            &corrected["items"][0]["outcomes"]["SCORE"]
        ),
        (&json!(3), &json!("external_score_corrected"), &float(4.0))
    );
    let earlier = client
        .get(&format!("/v1/attempts/{}/result/revisions/2", attempt.id))
        .await
        .json();
    assert_eq!(
        (
            &earlier["reason"],
            &earlier["items"][0]["outcomes"]["SCORE"]
        ),
        (&json!("external_score"), &float(3.0))
    );
}

/// kernel/results#Last missing external score
/// kernel/results#Correction on a final result
#[tokio::test]
async fn the_last_missing_score_finalizes_the_result_and_a_later_correction_revises_it() {
    let attempt = essay_answered().await;
    let client = scorer(&attempt).await;
    let revisions = async |count: usize| -> Vec<(Value, Value, Value)> {
        client
            .events("result.revised,result.finalized", |events| {
                events.len() >= count
            })
            .await
            .iter()
            .map(|event| {
                (
                    event["type"].clone(),
                    event["state"]["status"].clone(),
                    event["state"]["revision"].clone(),
                )
            })
            .collect()
    };

    let last = supply(&client, &attempt, "SCORE", float(4.0)).await.json();
    assert_eq!(
        (&last["status"], &last["test_outcomes"]["SCORE"]),
        (&json!("final"), &float(4.0)),
        "the test's outcomes are processed again"
    );
    assert_eq!(
        revisions(1).await,
        [(json!("result.finalized"), json!("final"), json!(2))]
    );

    let corrected = supply(&client, &attempt, "SCORE", float(5.0)).await.json();
    assert_eq!(
        (&corrected["status"], &corrected["revision"]),
        (&json!("final"), &json!(3))
    );
    assert_eq!(
        revisions(2).await,
        [
            (json!("result.finalized"), json!("final"), json!(2)),
            (json!("result.revised"), json!("final"), json!(3)),
        ]
    );
}

/// kernel/results#Page of long results
/// kernel/results#Results without their items
#[tokio::test]
async fn a_page_of_results_ends_before_they_take_more_than_8_mib() {
    let first = CandidateAttempt::start_of_package(&essays(ESSAY, 2)).await;
    let second = first.start_for("candidate-5c1d").await;
    let third = first.start_for("candidate-9b2e").await;
    for attempt in [&first, &second, &third] {
        attempt.write_essays(&[2_000_000, 1_000_000]).await;
        attempt.end().await;
    }
    let client = &first.tenant.client;
    let mut path = format!(
        "/v1/deliveries/{}/results?attempts={},{},{}",
        first.delivery, first.id, second.id, third.id
    );
    let mut pages = Vec::new();
    loop {
        let page = client.get(&path).await;
        assert_eq!(page.status, StatusCode::OK, "{}", page.code());
        let page = page.json();
        let attempts: Vec<Value> = page["data"]
            .as_array()
            .expect("a page has data")
            .iter()
            .map(|result| result["attempt"].clone())
            .collect();
        pages.push(json!(attempts));
        let Some(cursor) = page["next_cursor"].as_str() else {
            break;
        };
        path = format!(
            "{}&cursor={cursor}",
            path.split("&cursor").next().unwrap_or(&path)
        );
    }
    assert_eq!(
        pages,
        [json!([first.id, second.id]), json!([third.id])],
        "each result is on one page"
    );

    let path = format!("/v1/deliveries/{}/results", first.delivery);
    let listed = client.get(&format!("{path}?items=false")).await.json();
    let mut expected = Vec::new();
    for attempt in [&first, &second, &third] {
        let result = format!("/v1/attempts/{}/result", attempt.id);
        let mut result = client.get(&result).await.json();
        let members = result.as_object_mut().expect("a result is an object");
        for left_out in ["items", "unopened_items"] {
            assert!(members.remove(left_out).is_some(), "it has its {left_out}");
        }
        expected.push(result);
    }
    for result in listed["data"].as_array().expect("a page has data") {
        // First, since the comparison would print 6 MB of essays in one line.
        assert!(result.get("items").is_none(), "a result has its items");
    }
    assert_eq!(listed, json!({ "data": expected }));

    let refused = client.get(&format!("{path}?items=no")).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused.json()["errors"][0]["field"], "items");
}

/// An attempt of the planets test, answered and ended, whose test declares
/// `PU_STD` and `PK_STD` `externalMachine`, with a maximum of 800, and sets
/// `TOTAL` to their sum, so that its result awaits their scores.
async fn cohort_scored() -> CandidateAttempt {
    let declared = r#"<qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" normal-maximum="3"/>
  <qti-outcome-declaration identifier="PU_STD" cardinality="single" base-type="float" normal-maximum="800" external-scored="externalMachine"/>
  <qti-outcome-declaration identifier="PK_STD" cardinality="single" base-type="float" normal-maximum="800" external-scored="externalMachine"/>
  <qti-outcome-declaration identifier="TOTAL" cardinality="single" base-type="float"/>"#;
    let total = r#"<qti-outcome-processing>
    <qti-set-outcome-value identifier="TOTAL">
      <qti-sum><qti-variable identifier="PU_STD"/><qti-variable identifier="PK_STD"/></qti-sum>
    </qti-set-outcome-value>"#;
    let files: Vec<(String, Vec<u8>)> = provatia_service_testing::content::files()
        .into_iter()
        .map(|(name, bytes)| {
            if name != "test.xml" {
                return (name, bytes);
            }
            let test = String::from_utf8(bytes).expect("the test is UTF-8");
            let edited = test
                .replace(
                    r#"<qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" normal-maximum="3"/>"#,
                    declared,
                )
                .replace("<qti-outcome-processing>", total);
            assert_ne!(edited, test, "the test is edited");
            (name, edited.into_bytes())
        })
        .collect();
    let attempt = CandidateAttempt::start_of_package(&files).await;
    attempt.item().await;
    attempt.end().await;
    attempt
}

/// Supplies, as `client`, the scores `cohort-scoring` gave the test outcomes
/// of the result of `attempt`, in one request, whose idempotency key is
/// `key`.
async fn supply_together(
    client: &TenantClient,
    attempt: &CandidateAttempt,
    scores: &[(&str, Value)],
    key: Option<&str>,
) -> Checked {
    let scores: Vec<Value> = scores
        .iter()
        .map(|(outcome, value)| json!({ "outcome": outcome, "value": value }))
        .collect();
    client
        .post_json(
            &format!("/v1/attempts/{}/result/scores", attempt.id),
            &json!({ "scorer": "cohort-scoring", "scores": scores }),
            key,
        )
        .await
}

/// Supplies `value` as the score of the one test outcome `outcome`, as
/// [`supply_together`] does.
async fn supply_test(
    client: &TenantClient,
    attempt: &CandidateAttempt,
    outcome: &str,
    value: Value,
) -> Checked {
    supply_together(client, attempt, &[(outcome, value)], None).await
}

/// The members at fault that `answer`, a refusal as invalid, names.
fn at_fault(answer: &Checked) -> Vec<Value> {
    assert_eq!(
        (answer.status, answer.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    answer.json()["errors"]
        .as_array()
        .expect("the refusal lists its errors")
        .iter()
        .map(|error| error["field"].clone())
        .collect()
}

/// kernel/results#Test outcome scored outside the kernel
/// kernel/results#Score of a test outcome
/// kernel/results#Total of two awaited scores
#[tokio::test]
async fn a_test_outcome_scored_outside_the_kernel_holds_its_score_in_the_test_outcomes() {
    let attempt = cohort_scored().await;
    let client = scorer(&attempt).await;
    let path = format!("/v1/attempts/{}/result", attempt.id);
    let completed = client.get(&path).await.json();
    assert_eq!(
        (
            &completed["status"],
            &completed["awaiting_scores"],
            &completed["unsettled_outcomes"],
        ),
        (
            &json!("pending_external_scoring"),
            &json!(["PU_STD", "PK_STD"]),
            &json!(["PU_STD", "PK_STD", "TOTAL"]),
        )
    );

    let first = supply_test(&client, &attempt, "PK_STD", float(612.40)).await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.text());
    let scored = supply_test(&client, &attempt, "PU_STD", float(541.29))
        .await
        .json();
    assert_eq!(
        (
            &scored["status"],
            &scored["revision"],
            &scored["test_outcomes"]["PU_STD"],
            &scored["test_outcomes"]["TOTAL"],
            &scored["awaiting_scores"],
            &scored["unsettled_outcomes"],
        ),
        (
            &json!("final"),
            &json!(3),
            &float(541.29),
            &float(541.29 + 612.40),
            &json!([]),
            &json!([]),
        )
    );
    assert_eq!(
        scored["change"],
        json!({
            "kind": "external_score",
            "scorer": "cohort-scoring",
            "scores": [{ "outcome": "PU_STD", "value": float(541.29) }]
        })
    );
    let beyond = supply_test(&client, &attempt, "PU_STD", float(812.45)).await;
    assert_eq!(at_fault(&beyond), ["/scores/0/value"]);
    let processed = supply_test(&client, &attempt, "TOTAL", float(1.0)).await;
    assert_eq!(at_fault(&processed), ["/scores/0/outcome"]);
}

/// kernel/results#Two scores in one request
/// kernel/results#Score on an earlier revision
/// kernel/results#Score sent again after a lost answer
#[tokio::test]
async fn a_score_on_an_earlier_revision_is_refused_and_one_sent_again_answered_as_at_first() {
    let attempt = cohort_scored().await;
    let client = scorer(&attempt).await;
    let result = format!("/v1/attempts/{}/result", attempt.id);
    let supply_on = async |tag: &str, value: f64, key: &str| {
        let scores = json!([{ "outcome": "PU_STD", "value": float(value) }]);
        let request = client
            .request(Method::POST, &format!("{result}/scores"))
            .header("if-match", tag)
            .header("idempotency-key", key)
            .json(&json!({ "scorer": "rater-12", "scores": scores }));
        client.send(request).await
    };
    let listed = format!("/v1/deliveries/{}/results?items=false", attempt.delivery);
    let listed = client.get(&listed).await.json();
    let read = listed["data"][0]["etag"].as_str().expect("a tag");

    let first = supply_on(read, 541.29, "first").await;
    let late = supply_on(read, 612.40, "late").await;
    let again = supply_on(read, 541.29, "first").await;
    let held = client.get(&result).await;
    let next = supply_on(first.header("etag"), 550.0, "next").await;

    assert_eq!(first.status, StatusCode::OK, "{}", first.text());
    assert_eq!(
        (late.status, late.code()),
        (
            StatusCode::PRECONDITION_FAILED,
            json!("precondition_failed")
        )
    );
    for same in [&again, &held] {
        assert_eq!(
            (same.header("etag"), same.json()),
            (first.header("etag"), first.json())
        );
    }
    assert_eq!(next.status, StatusCode::OK, "{}", next.text());
    assert_eq!(next.json()["revision"], 3);
}

/// kernel/results#Scores sent twice
#[tokio::test]
async fn two_scores_of_one_request_make_one_revision_and_one_event() {
    let attempt = cohort_scored().await;
    let client = scorer(&attempt).await;
    let both = [("PU_STD", float(541.29)), ("PK_STD", float(612.40))];
    let scored = supply_together(&client, &attempt, &both, Some("both")).await;
    assert_eq!(scored.status, StatusCode::OK, "{}", scored.text());
    let result = scored.json();
    assert_eq!(
        (
            &result["status"],
            &result["revision"],
            &result["reason"],
            &result["test_outcomes"]["TOTAL"],
            &result["change"],
        ),
        (
            &json!("final"),
            &json!(2),
            &json!("external_score"),
            &float(541.29 + 612.40),
            &json!({
                "kind": "external_score",
                "scorer": "cohort-scoring",
                "scores": [
                    { "outcome": "PU_STD", "value": float(541.29) },
                    { "outcome": "PK_STD", "value": float(612.40) }
                ]
            }),
        )
    );

    let again = supply_together(&client, &attempt, &both, Some("both")).await;
    assert_eq!((again.status, again.json()), (StatusCode::OK, result));
    let other = supply_together(&client, &attempt, &both[..1], Some("both")).await;
    assert_eq!(
        (other.status, other.code()),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!("idempotency_key_reused")
        )
    );
    // The correction that follows shows that no event came between.
    supply_test(&client, &attempt, "PU_STD", float(550.0)).await;
    let recorded: Vec<(Value, Value)> = client
        .events("result.revised,result.finalized", |events| {
            events.len() >= 2
        })
        .await
        .iter()
        .map(|event| (event["type"].clone(), event["state"]["revision"].clone()))
        .collect();
    assert_eq!(
        recorded,
        [
            (json!("result.finalized"), json!(2)),
            (json!("result.revised"), json!(3)),
        ]
    );
}

/// kernel/results#One of two scores refused
/// kernel/results#Outcome named twice
/// kernel/results#More scores than a request takes
#[tokio::test]
async fn a_request_with_a_score_that_is_refused_takes_none() {
    let attempt = cohort_scored().await;
    let client = scorer(&attempt).await;
    let path = format!("/v1/attempts/{}/result", attempt.id);
    let before = client.get(&path).await.json();
    let (pu, pk) = (("PU_STD", float(541.29)), ("PK_STD", float(612.40)));
    let beyond = ("PK_STD", float(812.45));
    let many = vec![pu.clone(); 101];
    for (scores, named) in [
        (vec![pu.clone(), beyond.clone()], vec!["/scores/1/value"]),
        (
            vec![("TOTAL", float(1.0)), pu.clone(), beyond],
            vec!["/scores/0/outcome", "/scores/2/value"],
        ),
        (vec![pu.clone(), pk, pu], vec!["/scores/2/outcome"]),
        (many, vec!["/scores"]),
        (Vec::new(), vec!["/scores"]),
    ] {
        let refused = supply_together(&client, &attempt, &scores, Some("some")).await;
        assert_eq!(at_fault(&refused), named);
        assert_eq!(client.get(&path).await.json(), before);
    }
}

/// kernel/results#Correction beside a first score
#[tokio::test]
async fn a_correction_beside_a_first_score_makes_a_revision_of_a_correction() {
    let attempt = cohort_scored().await;
    let client = scorer(&attempt).await;
    let first = supply_test(&client, &attempt, "PU_STD", float(541.29)).await;
    assert_eq!(first.json()["reason"], "external_score");
    let both = [("PU_STD", float(550.0)), ("PK_STD", float(612.40))];
    let corrected = supply_together(&client, &attempt, &both, None).await.json();
    assert_eq!(
        (
            &corrected["revision"],
            &corrected["reason"],
            &corrected["status"]
        ),
        (
            &json!(3),
            &json!("external_score_corrected"),
            &json!("final")
        )
    );
}

/// kernel/results#Score explained
#[tokio::test]
async fn a_score_is_kept_with_the_explanation_of_who_gave_it() {
    let attempt = cohort_scored().await;
    let client = scorer(&attempt).await;
    supply_test(&client, &attempt, "PU_STD", float(350.0)).await;
    let result = format!("/v1/attempts/{}/result", attempt.id);
    let explained = |explanation: &str| {
        json!({
            "scorer": "rater-12",
            "explanation": explanation,
            "scores": [{ "outcome": "PU_STD", "value": float(450.0) }],
        })
    };
    let supply = async |explanation: &str| {
        client
            .post_json(&format!("{result}/scores"), &explained(explanation), None)
            .await
    };

    let too_long = supply(&"x".repeat(2_001)).await;
    let supplied = supply("Typed wrong: the announcement says 450").await;

    assert_eq!(at_fault(&too_long), ["/explanation"]);
    assert_eq!(supplied.status, StatusCode::OK, "{}", supplied.text());
    let revision = client.get(&format!("{result}/revisions/3")).await.json();
    let mut change = explained("Typed wrong: the announcement says 450");
    change["kind"] = json!("external_score");
    assert_eq!(revision["change"], change);
}

/// The scores of two items in one request are kept with each item: a later
/// score of the first leaves the second's as it was.
#[tokio::test]
async fn the_scores_of_two_items_in_one_request_are_kept_with_each() {
    let attempt = CandidateAttempt::start_of_package(&essays(ESSAY, 2)).await;
    attempt.write_essays(&[10, 10]).await;
    attempt.end().await;
    let client = scorer(&attempt).await;
    let path = format!("/v1/attempts/{}/result/scores", attempt.id);
    let of =
        |key: &str, points: f64| json!({ "key": key, "outcome": "SCORE", "value": float(points) });
    let both = json!({ "scorer": "rater-12", "scores": [of("I1", 4.0), of("I2", 3.0)] });
    let scored = client.post_json(&path, &both, None).await;
    assert_eq!(scored.status, StatusCode::OK, "{}", scored.text());
    let outcomes =
        |result: &Value| [0, 1].map(|index| result["items"][index]["outcomes"]["SCORE"].clone());
    let result = scored.json();
    assert_eq!(
        (&result["revision"], &result["status"], outcomes(&result)),
        (&json!(2), &json!("final"), [float(4.0), float(3.0)])
    );
    let corrected = supply(&client, &attempt, "SCORE", float(5.0)).await.json();
    assert_eq!(outcomes(&corrected), [float(5.0), float(3.0)]);
}

/// kernel/results#Test outcome settled with no value
#[tokio::test]
async fn null_settles_a_test_outcome_with_no_value() {
    let attempt = cohort_scored().await;
    let client = scorer(&attempt).await;
    let settled = supply_test(&client, &attempt, "PU_STD", json!({ "base": null })).await;
    assert_eq!(settled.status, StatusCode::OK, "{}", settled.text());
    let settled = settled.json();
    assert_eq!(
        (
            &settled["test_outcomes"]["PU_STD"],
            &settled["awaiting_scores"]
        ),
        (&json!({ "base": null }), &json!(["PK_STD"]))
    );
}

/// kernel/results#NULL for an item outcome
#[tokio::test]
async fn null_for_an_items_outcome_is_refused() {
    let attempt = essay_answered().await;
    let client = scorer(&attempt).await;
    let path = format!("/v1/attempts/{}/result", attempt.id);
    let before = client.get(&path).await.json();
    let refused = supply(&client, &attempt, "SCORE", json!({ "base": null })).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    assert_eq!(client.get(&path).await.json(), before);
}
