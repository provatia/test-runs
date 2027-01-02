//! Annulling an item of a delivery: every candidate given it has its points.

use std::slice;

use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::rescoring::{
    branching, delivered_test, delivery, reader, rescore_accepted, rescored, result, revise_item_of,
};
use crate::results::{labelled_choice, scorer, supply};
use crate::support::documents::{
    ESSAY, ITEM_TYPE, TEST_TYPE, item, item_ref, package, templated_item, test,
};
use crate::support::{
    CANDIDATE, CandidateAttempt, Checked, TenantClient, choice, float, intervene,
};

/// [`branching`], whose `I2` is worth 5 points for `Mars`.
fn faulty() -> Vec<(String, Vec<u8>)> {
    let mut files = branching();
    for (path, bytes) in &mut files {
        if path == "items/item-2.xml" {
            *bytes = labelled_choice("faulty", 5).into_bytes();
        }
    }
    files
}

/// The package of a test of `documents`, the items `I1` and on.
fn package_of(documents: &[String]) -> Vec<(String, Vec<u8>)> {
    let named = |place: usize| format!("{place}.xml");
    let places = 1..=documents.len();
    let members: String = places
        .clone()
        .map(|place| item_ref(&format!("I{place}"), &named(place)))
        .collect();
    let mut files = vec![(TEST_TYPE, "test.xml".to_owned(), test("faulty", &members))];
    let items = places.zip(documents);
    files.extend(items.map(|(place, item)| (ITEM_TYPE, named(place), item.clone())));
    package(&files)
}

/// Answers each item in turn from `I1` on with that of `answers`, `None` for one
/// left empty, and stays at the last.
async fn answer(attempt: &CandidateAttempt, answers: &[Option<&str>]) {
    for (place, answer) in (1..).zip(answers) {
        attempt.view().await;
        let key = format!("I{place}");
        if let Some(answer) = answer {
            let saved = attempt.save(&key, &format!("save-{key}"), 0, answer).await;
            assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
        }
        if place < answers.len() {
            let moved = attempt.move_from(&key, "next").await;
            assert_eq!(moved.status, StatusCode::OK, "{}", moved.text());
        }
    }
}

/// Ends `attempt`.
async fn end(attempt: &CandidateAttempt) {
    let ended = attempt.end().await;
    assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
}

/// The identifier of the item of the reference `reference` of the test that the
/// delivery of `attempt` delivers.
pub(crate) async fn item_at(
    attempt: &CandidateAttempt,
    reader: &TenantClient,
    reference: &str,
) -> String {
    let test = delivered_test(attempt, reader).await;
    let mut pins = test["items"].as_array().expect("its pins").iter();
    let pinned = pins.find(|pinned| pinned["reference"] == reference);
    let item = pinned.and_then(|pinned| pinned["item"].as_str());
    item.expect("the test pins the item").to_owned()
}

/// Asks to annul `item` in the delivery of `attempt`.
async fn annul(attempt: &CandidateAttempt, item: &str) -> Checked {
    let path = format!("/v1/deliveries/{}/rescoring", attempt.delivery);
    let body = json!({ "item": item, "annulled": true });
    attempt.tenant.client.post_json(&path, &body, None).await
}

/// [`annul`], which the kernel accepts and carries out: the delivery has been
/// rescored `count` times by then.
pub(crate) async fn annulled(
    attempt: &CandidateAttempt,
    reader: &TenantClient,
    item: &str,
    count: usize,
) {
    let accepted = annul(attempt, item).await;
    assert_eq!(accepted.status, StatusCode::ACCEPTED, "{}", accepted.text());
    rescored(reader, count).await;
}

/// What annulling `item` in the delivery of `attempt` reaches.
async fn reach(attempt: &CandidateAttempt, reader: &TenantClient, item: &str) -> Checked {
    let path = format!("/v1/deliveries/{}/annulments/{item}", attempt.delivery);
    reader.get(&path).await
}

/// kernel/results#Item annulled that a test holds in two versions
#[tokio::test]
async fn an_annulled_item_gives_the_points_of_the_latest_version_the_test_pins() {
    let first =
        CandidateAttempt::start_of_package(&package_of(&[labelled_choice("faulty", 1)])).await;
    let reader = reader(&first).await;
    let worth_more = labelled_choice("faulty", 5);
    let (item, _) = revise_item_of("I1", &first, &reader, "later.xml", &worth_more).await;
    let client = &first.tenant.client;
    let delivered = delivered_test(&first, &reader).await;
    let root = delivered["root"].as_str().expect("the test has a root");
    let members = item_ref("I1", "1.xml") + &item_ref("I2", "later.xml");
    let both = client
        .create_content(root, "both.xml", &test("both", &members), None)
        .await
        .created_id();
    let delivery = client.deliver_test(&both).await;
    let attempt = CandidateAttempt::start_through(first.tenant.clone(), &delivery, CANDIDATE).await;
    end(&attempt).await;

    let told = reach(&attempt, &reader, &item).await.json();
    annulled(&attempt, &reader, &item, 1).await;

    assert_eq!(told["maximum_score"], 5.0, "{told}");
    let given = result(&reader, &attempt).await["unopened_items"].clone();
    for place in ["I1", "I2"] {
        assert_eq!(given[place]["SCORE"], float(5.0), "{given}");
    }
}

/// `I2` is worth 5 points, and `I1` and `I3` one each.
///
/// kernel/results#Question without a right answer
/// kernel/results#Question never opened that is annulled
/// kernel/results#Question on another route
/// kernel/results#Attempts open and started as an item is annulled
#[tokio::test]
async fn everyone_given_an_annulled_item_has_its_points() {
    let right = CandidateAttempt::start_of_package(&faulty()).await;
    let reader = reader(&right).await;
    let item = item_at(&right, &reader, "I2").await;
    let [wrong, empty, never, past, open] = [
        right.start_for("wrong").await,
        right.start_for("empty").await,
        right.start_for("never").await,
        right.start_for("past").await,
        right.start_for("open").await,
    ];
    answer(&right, &[Some("ChoiceA"), Some("Mars")]).await;
    answer(&wrong, &[Some("ChoiceA"), Some("Venus")]).await;
    answer(&empty, &[Some("ChoiceA"), None]).await;
    answer(&never, &[Some("ChoiceA")]).await;
    answer(&past, &[Some("ChoiceB")]).await;
    let moved = past.move_from("I1", "next").await;
    assert_eq!(moved.status, StatusCode::OK, "{}", moved.text());
    answer(&open, &[Some("ChoiceA"), Some("Venus")]).await;
    for attempt in [&right, &wrong, &empty, &never, &past] {
        end(attempt).await;
    }
    let read = async |attempt: &CandidateAttempt| {
        let result = result(&reader, attempt).await;
        let score = result["test_outcomes"]["SCORE"].clone();
        (
            result["revision"].clone(),
            score,
            result["annulled_items"].clone(),
        )
    };
    let mut before = Vec::new();
    for attempt in [&right, &wrong, &empty, &never, &past] {
        before.push(read(attempt).await.1);
    }
    assert_eq!(before, [5.0, 0.0, 0.0, 0.0, 1.0].map(float));

    annulled(&right, &reader, &item, 1).await;
    let later = right.start_for("later").await;
    answer(&later, &[Some("ChoiceA"), Some("Venus")]).await;
    end(&later).await;
    end(&open).await;

    let by_the_first = json!([{ "item": item, "rescoring": 1 }]);
    for (attempt, revision, score, annulled) in [
        (&right, 2, 5.0, &by_the_first),
        (&wrong, 2, 5.0, &by_the_first),
        (&empty, 2, 5.0, &by_the_first),
        (&never, 2, 5.0, &by_the_first),
        (&past, 1, 1.0, &json!([])),
        (&open, 1, 5.0, &by_the_first),
        (&later, 1, 5.0, &by_the_first),
    ] {
        assert_eq!(
            read(attempt).await,
            (json!(revision), float(score), annulled.clone()),
            "{}",
            attempt.id
        );
    }
    let unopened = result(&reader, &never).await["unopened_items"].clone();
    assert_eq!(unopened["I2"]["SCORE"], float(5.0));
    let revised = result(&reader, &wrong).await;
    assert_eq!(
        (&revised["reason"], &revised["change"]),
        (
            &json!("rescored"),
            &json!({ "kind": "rescoring", "rescorings": [] })
        )
    );
}

/// The candidate chose `Jupiter`, which neither version gives a point for.
///
/// kernel/results#Annulment listed
/// kernel/results#Version in the place of an annulment
/// kernel/results#Answer to an annulled question
#[tokio::test]
async fn a_version_of_an_annulled_item_takes_the_place_of_its_points() {
    let first = labelled_choice("faulty", 5);
    let attempt = CandidateAttempt::start_of_package(&package_of(slice::from_ref(&first))).await;
    let reader = reader(&attempt).await;
    answer(&attempt, &[Some("Jupiter")]).await;
    end(&attempt).await;
    let corrected = first.replace(
        "<qti-value>Mars</qti-value>",
        "<qti-value>Venus</qti-value>",
    );
    let (item, version) = revise_item_of("I1", &attempt, &reader, "1.xml", &corrected).await;
    rescore_accepted(&attempt, &item, version).await;
    rescored(&reader, 1).await;
    let read = async || {
        let result = result(&reader, &attempt).await;
        let score = result["items"][0]["outcomes"]["SCORE"].clone();
        (score, result["annulled_items"].clone())
    };
    let answers = async || {
        let path = format!("/v1/attempts/{}/result/answers", attempt.id);
        let answer = reader.get(&path).await.json()["answers"][0].take();
        ["correct", "correct_labels", "maximum_score"].map(|member| answer[member].clone())
    };
    assert_eq!(read().await, (float(0.0), json!([])));
    assert_eq!(answers().await, [json!(false), json!(["A"]), json!(5.0)]);

    annulled(&attempt, &reader, &item, 2).await;
    let by_the_second = json!([{ "item": item, "rescoring": 2 }]);
    assert_eq!(read().await, (float(5.0), by_the_second));
    assert_eq!(answers().await, [Value::Null, json!(["A"]), json!(5.0)]);
    let version_2 = json!({ "item": item, "version": 2 });
    let accepted = json!([version_2, { "item": item, "annulled": true }]);
    let listed = delivery(&reader, &attempt).await;
    assert_eq!(
        (&listed["replacements"], &listed["accepted_rescorings"]),
        (&json!([version_2]), &accepted)
    );

    rescore_accepted(&attempt, &item, version).await;
    rescored(&reader, 3).await;
    assert_eq!(read().await, (float(0.0), json!([])));
    let revised = result(&reader, &attempt).await;
    let taken_in = json!([{ "number": 3, "replacements": [version_2] }]);
    assert_eq!(revised["change"]["rescorings"], taken_in);
}

/// The version 2 prints another number than the candidate was shown, so that it
/// scores no attempt, before the annulment and after it.
///
/// kernel/results#Item that an earlier rescoring left out
#[tokio::test]
async fn an_annulled_item_has_its_points_where_a_version_cannot_score_it() {
    let worth_1 = templated_item("far").replace(
        r#"identifier="SCORE" cardinality="single" base-type="float""#,
        r#"identifier="SCORE" cardinality="single" base-type="float" normal-maximum="1""#,
    );
    let attempt = CandidateAttempt::start_of_package(&package_of(slice::from_ref(&worth_1))).await;
    let reader = reader(&attempt).await;
    answer(&attempt, &[Some("Venus")]).await;
    end(&attempt).await;
    let nearer = worth_1.replace(
        r#"<qti-random-integer min="100" max="999"/>"#,
        r#"<qti-base-value base-type="integer">5</qti-base-value>"#,
    );
    let (item, version) = revise_item_of("I1", &attempt, &reader, "1.xml", &nearer).await;
    let read = async || {
        let result = result(&reader, &attempt).await;
        let item = &result["items"][0];
        json!([
            item["outcomes"]["SCORE"],
            item["left_out"],
            result["annulled_items"]
        ])
    };
    let left_out = json!({ "version": 2, "reason": "other_values" });
    rescore_accepted(&attempt, &item, version).await;
    rescored(&reader, 1).await;
    assert_eq!(read().await, json!([float(0.0), left_out, []]));

    annulled(&attempt, &reader, &item, 2).await;
    let by_the_second = json!([{ "item": item, "rescoring": 2 }]);
    assert_eq!(read().await, json!([float(1.0), null, by_the_second]));

    rescore_accepted(&attempt, &item, version).await;
    rescored(&reader, 3).await;
    assert_eq!(read().await, json!([float(1.0), left_out, by_the_second]));
}

/// kernel/results#Item whose answer could not be read
#[tokio::test]
async fn an_item_whose_answer_could_not_be_read_awaits_its_score_until_it_is_annulled() {
    let worth_5 = labelled_choice("faulty", 5);
    let attempt = CandidateAttempt::start_of_package(&package_of(slice::from_ref(&worth_5))).await;
    let reader = reader(&attempt).await;
    answer(&attempt, &[Some("Mars")]).await;
    terminated_with(&attempt, "session = '{}'").await;
    let read = async || {
        let result = result(&reader, &attempt).await;
        let item = &result["items"][0];
        json!([
            result["status"],
            item["stopped_processing"],
            item["outcomes"]["SCORE"],
            item["left_out"]
        ])
    };
    let awaited = "pending_external_scoring";
    assert_eq!(read().await, json!([awaited, "response", float(0.0), null]));

    let corrected = worth_5.replace("normal-maximum=\"5\"", "normal-maximum=\"4\"");
    let (item, version) = revise_item_of("I1", &attempt, &reader, "1.xml", &corrected).await;
    let left_out = json!({ "version": version, "reason": "unreadable_answer" });
    rescore_accepted(&attempt, &item, version).await;
    rescored(&reader, 1).await;
    assert_eq!(
        read().await,
        json!([awaited, "response", float(0.0), left_out])
    );

    annulled(&attempt, &reader, &item, 2).await;
    assert_eq!(read().await, json!(["final", null, float(4.0), null]));

    rescore_accepted(&attempt, &item, version).await;
    rescored(&reader, 3).await;
    assert_eq!(read().await, json!(["final", null, float(4.0), left_out]));
}

/// kernel/attempts#Page of instructions that could not be read
#[tokio::test]
async fn a_result_awaits_nothing_of_a_page_of_instructions_that_could_not_be_read() {
    let page = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="page" title="Instructions" time-dependent="false"><qti-item-body><p>Read each question.</p></qti-item-body></qti-assessment-item>"#;
    let documents = [page.to_owned(), labelled_choice("sound", 5)];
    let attempt = CandidateAttempt::start_of_package(&package_of(&documents)).await;
    let reader = reader(&attempt).await;
    answer(&attempt, &[None, Some("Mars")]).await;
    terminated_with(&attempt, "session = '{}' WHERE plan_index = 0").await;

    let result = result(&reader, &attempt).await;

    let [page, question] = [&result["items"][0], &result["items"][1]];
    assert_eq!(
        json!([
            result["status"],
            page["stopped_processing"],
            page["unsettled_outcomes"],
            question["outcomes"]["SCORE"],
        ]),
        json!(["final", null, [], float(5.0)]),
        "{result}"
    );
}

/// kernel/attempts#Unread answer that the test scores itself
/// kernel/attempts#Unread answer that nothing scores
#[tokio::test]
async fn a_result_awaits_an_answer_that_could_not_be_read_only_where_something_scores_it() {
    let unprocessed = |identifier: &str| {
        let item = labelled_choice(identifier, 5);
        let (item, _) = item
            .split_once("<qti-response-processing")
            .expect("the item has response processing");
        format!("{item}</qti-assessment-item>")
    };
    let of_nothing = package_of(&[unprocessed("first"), unprocessed("second")]);
    let point = |item: &str| {
        format!(
            r#"<qti-outcome-condition><qti-outcome-if><qti-match><qti-variable identifier="{item}.RESPONSE"/><qti-base-value base-type="identifier">Mars</qti-base-value></qti-match><qti-set-outcome-value identifier="SCORE"><qti-sum><qti-variable identifier="SCORE"/><qti-base-value base-type="float">1</qti-base-value></qti-sum></qti-set-outcome-value></qti-outcome-if></qti-outcome-condition>"#
        )
    };
    let mut of_the_test = of_nothing.clone();
    for (path, bytes) in &mut of_the_test {
        if path == "test.xml" {
            let test = String::from_utf8_lossy(bytes)
                .replace(
                    "<qti-test-part",
                    r#"<qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/><qti-test-part"#,
                )
                .replace(
                    "</qti-assessment-test>",
                    &format!(
                        "<qti-outcome-processing>{}{}</qti-outcome-processing></qti-assessment-test>",
                        point("I1"),
                        point("I2")
                    ),
                );
            *bytes = test.into_bytes();
        }
    }
    let settled = json!(["final", [], null]);
    let unsettled = json!(["pending_external_scoring", ["SCORE"], null]);
    for (files, expected) in [(of_nothing, settled), (of_the_test, unsettled)] {
        let attempt = CandidateAttempt::start_of_package(&files).await;
        let reader = reader(&attempt).await;
        answer(&attempt, &[Some("Mars"), Some("Mars")]).await;
        terminated_with(&attempt, "session = '{}' WHERE plan_index = 0").await;

        let result = result(&reader, &attempt).await;

        assert_eq!(
            json!([
                result["status"],
                result["unsettled_outcomes"],
                result["items"][0]["stopped_processing"],
            ]),
            expected,
            "{result}"
        );
        let item = item_at(&attempt, &reader, "I1").await;
        let reached = reach(&attempt, &reader, &item).await.json();
        assert_eq!(reached["refusal"], "no_highest_score", "{reached}");
    }
}

/// kernel/attempts#Score given beside an answer that could not be read
#[tokio::test]
async fn a_mark_settles_only_what_an_answer_that_could_not_be_read_does_not_score() {
    let marked = |rule: &str| {
        labelled_choice("faulty", 5)
            .replace(
                "<qti-item-body>",
                r#"<qti-outcome-declaration identifier="ESSAY" cardinality="single" base-type="float" external-scored="human" normal-maximum="3"/><qti-item-body>"#,
            )
            .replace(r#"<qti-map-response identifier="RESPONSE"/>"#, rule)
    };
    let mark = r#"<qti-variable identifier="ESSAY"/>"#;
    let both = format!(r#"<qti-sum><qti-map-response identifier="RESPONSE"/>{mark}</qti-sum>"#);
    let first = CandidateAttempt::start_of_package(&package_of(&[marked(&both)])).await;
    let of_the_mark = CandidateAttempt::start_of_package(&package_of(&[marked(mark)])).await;
    let unsettled = json!([
        "pending_external_scoring",
        "response",
        float(0.0),
        ["SCORE"]
    ]);
    let settled = json!(["final", null, float(3.0), []]);
    for (attempt, expected) in [(&first, unsettled), (&of_the_mark, settled)] {
        answer(attempt, &[Some("Mars")]).await;
        terminated_with(attempt, "session = '{}'").await;
        let client = scorer(attempt).await;
        let result = supply(&client, attempt, "ESSAY", float(3.0)).await.json();
        let item = &result["items"][0];
        assert_eq!(
            json!([
                result["status"],
                item["stopped_processing"],
                item["outcomes"]["SCORE"],
                item["unsettled_outcomes"]
            ]),
            expected,
            "{result}"
        );
    }

    let reader = reader(&first).await;
    let refused = annul(&first, &item_at(&first, &reader, "I1").await).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(refused.text().contains("ESSAY"), "{}", refused.text());
}

/// Terminates `attempt`, the only open one, once `spoilt`, an assignment to a
/// column of `item_sessions` with the condition of its rows, if any, has put
/// there what no kernel reads.
async fn terminated_with(attempt: &CandidateAttempt, spoilt: &str) {
    let spoil = format!("UPDATE item_sessions SET {spoilt}");
    sqlx::query(sqlx::AssertSqlSafe(spoil))
        .execute(&attempt.tenant.database())
        .await
        .expect("what is stored is spoilt");
    let terminated = intervene(&attempt.tenant.client, &attempt.id, "termination", None).await;
    assert_eq!(terminated.status, StatusCode::OK, "{}", terminated.text());
}

/// kernel/results#Answer read beside states that could not be
#[tokio::test]
async fn an_answer_that_was_read_beside_states_that_were_not_is_rescored() {
    let faulty = labelled_choice("faulty", 5);
    let attempt = CandidateAttempt::start_of_package(&package_of(slice::from_ref(&faulty))).await;
    let reader = reader(&attempt).await;
    answer(&attempt, &[Some("Venus")]).await;
    terminated_with(&attempt, "interaction_states = '{}'").await;
    let read = async || {
        let result = result(&reader, &attempt).await;
        let item = &result["items"][0];
        json!([item["outcomes"]["SCORE"], item["left_out"]])
    };
    assert_eq!(read().await, json!([float(0.0), null]));

    let corrected = faulty.replace(r#"map-key="Mars""#, r#"map-key="Venus""#);
    let (item, version) = revise_item_of("I1", &attempt, &reader, "1.xml", &corrected).await;
    rescore_accepted(&attempt, &item, version).await;
    rescored(&reader, 1).await;
    assert_eq!(read().await, json!([float(5.0), null]));
}

/// kernel/results#Unreadable answer to a version already in place
#[tokio::test]
async fn an_annulled_item_has_the_points_of_the_version_its_unreadable_answer_was_given_to() {
    let worth_5 = labelled_choice("faulty", 5);
    let first = CandidateAttempt::start_of_package(&package_of(slice::from_ref(&worth_5))).await;
    let reader = reader(&first).await;
    let worth_4 = worth_5
        .replace("normal-maximum=\"5\"", "normal-maximum=\"4\"")
        .replace("<qti-value>Mars", "<qti-value>Venus");
    let (item, version) = revise_item_of("I1", &first, &reader, "1.xml", &worth_4).await;
    rescore_accepted(&first, &item, version).await;
    rescored(&reader, 1).await;
    end(&first).await;

    let attempt = first.start_for("later").await;
    answer(&attempt, &[Some("Mars")]).await;
    terminated_with(&attempt, "session = '{}'").await;
    annulled(&first, &reader, &item, 2).await;
    let result = result(&reader, &attempt).await;
    let annulled = &result["items"][0];
    assert_eq!(
        json!([annulled["outcomes"]["SCORE"], annulled["left_out"]]),
        json!([float(4.0), null]),
        "{result}"
    );
    let path = format!("/v1/attempts/{}/result/answers", attempt.id);
    let answers = reader.get(&path).await.json();
    assert_eq!(
        answers["answers"][0]["correct_responses"],
        choice("Venus"),
        "{answers}"
    );
}

/// kernel/results#Whom an annulment reaches
#[tokio::test]
async fn the_candidates_an_annulment_reaches_are_those_given_the_item() {
    let first = CandidateAttempt::start_of_package(&faulty()).await;
    let reader = reader(&first).await;
    let item = item_at(&first, &reader, "I2").await;
    let given = [Some("ChoiceA"), Some("Venus")];
    answer(&first, &given).await;
    end(&first).await;
    let again = first.start_for(CANDIDATE).await;
    answer(&again, &given).await;
    end(&again).await;
    let past = first.start_for("past").await;
    answer(&past, &[Some("ChoiceB")]).await;
    let moved = past.move_from("I1", "next").await;
    assert_eq!(moved.status, StatusCode::OK, "{}", moved.text());
    let body = json!({ "candidate": "author", "preview": true });
    let client = &first.tenant.client;
    let (id, token) = client.start_attempt_with(&first.delivery, &body).await;
    let mut preview = first.with_token(token);
    preview.id = id;
    answer(&preview, &given).await;
    let open = first.start_for("open").await;
    answer(&open, &[Some("ChoiceA")]).await;
    let reached = async || {
        let answer = reach(&first, &reader, &item).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.text());
        answer.json()
    };
    assert_eq!(
        reached().await,
        json!({ "candidates": 1, "candidates_open": 0, "maximum_score": 5.0 }),
        "an open attempt is yet to be given it"
    );
    let moved = open.move_from("I1", "next").await;
    assert_eq!(moved.status, StatusCode::OK, "{}", moved.text());
    assert_eq!(
        reached().await,
        json!({ "candidates": 2, "candidates_open": 1, "maximum_score": 5.0 })
    );
}

/// kernel/results#Essay annulled
/// kernel/results#Item annulled twice
#[tokio::test]
async fn an_item_is_annulled_once_and_never_where_it_names_no_points() {
    let documents = [
        labelled_choice("faulty", 5),
        ESSAY.to_owned(),
        item("unbounded", "Planet", None),
    ];
    let attempt = CandidateAttempt::start_of_package(&package_of(&documents)).await;
    let reader = reader(&attempt).await;
    for (reference, refusal) in [("I2", "scored_externally"), ("I3", "no_highest_score")] {
        let item = item_at(&attempt, &reader, reference).await;
        let answer = reach(&attempt, &reader, &item).await.json();
        assert_eq!(
            answer,
            json!({ "candidates": 1, "candidates_open": 1, "refusal": refusal })
        );
        let refused = annul(&attempt, &item).await;
        let errors = refused.json()["errors"].take();
        assert_eq!(
            (refused.status, &errors[0]["field"]),
            (StatusCode::UNPROCESSABLE_ENTITY, &json!("/item"))
        );
        let detail = errors[0]["detail"].as_str().expect("why");
        assert!(detail.contains("SCORE"), "{detail}");
    }

    let item = item_at(&attempt, &reader, "I1").await;
    let (one, another) = tokio::join!(annul(&attempt, &item), annul(&attempt, &item));
    let mut statuses = [one.status, another.status];
    statuses.sort();
    assert_eq!(
        statuses,
        [StatusCode::ACCEPTED, StatusCode::UNPROCESSABLE_ENTITY]
    );
    let answer = reach(&attempt, &reader, &item).await.json();
    assert_eq!(answer["refusal"], "annulled");
    let listed = delivery(&reader, &attempt).await;
    assert_eq!(
        listed["accepted_rescorings"],
        json!([{ "item": item, "annulled": true }])
    );

    let elsewhere = CandidateAttempt::start().await;
    let own = crate::rescoring::reader(&elsewhere).await;
    let foreign = item_at(&elsewhere, &own, "I1").await;
    let unknown = reach(&attempt, &reader, &foreign).await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
    let refused = annul(&attempt, &foreign).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
}

/// The template processing of the item copies a text past the bound on its
/// work, so that its result would await a score for ever.
///
/// kernel/results#Annulled item whose processing stopped
#[tokio::test]
async fn a_result_whose_processing_stopped_is_final_once_the_item_is_annulled() {
    let copies = format!(
        r#"<qti-template-declaration identifier="COPIES" cardinality="ordered" base-type="string"/>
  <qti-template-processing>
    <qti-set-template-value identifier="COPIES"><qti-repeat number-repeats="65536"><qti-base-value base-type="string">{}</qti-base-value></qti-repeat></qti-set-template-value>
  </qti-template-processing>
  <qti-item-body>"#,
        "a".repeat(1_600)
    );
    let whole = labelled_choice("faulty", 5);
    assert!(whole.contains("<qti-item-body>"), "{whole}");
    let stopping = whole.replace("<qti-item-body>", &copies);
    let attempt = CandidateAttempt::start_of_package(&package_of(&[stopping])).await;
    let reader = reader(&attempt).await;
    answer(&attempt, &[Some("Venus")]).await;
    end(&attempt).await;
    let scored = async || {
        let result = result(&reader, &attempt).await;
        let item = &result["items"][0];
        json!([
            result["status"],
            item["outcomes"]["SCORE"]["base"]["float"],
            item["stopped_processing"],
        ])
    };
    assert_eq!(
        scored().await,
        json!(["pending_external_scoring", 0.0, "template"])
    );

    let item = item_at(&attempt, &reader, "I1").await;
    annulled(&attempt, &reader, &item, 1).await;

    assert_eq!(scored().await, json!(["final", 5.0, null]));
}
