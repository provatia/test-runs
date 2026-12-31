//! The pass mark of an assembled test: who reaches it, what the candidate
//! reads, and a rescoring that changes it or the score it is held against.

use std::time::Duration;

use provatia_kernel_testing::send_as_candidate;
use provatia_platform::access::Role;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::assembled_tests::{assemble, assembled, imported_items};
use crate::instance::Instance;
use crate::rescoring::rescore;
use crate::support::{
    PreviewAttempt, Published, end, examination_of, import_package, open_window, package_of,
    publish, signed_in, taken_attempt, within,
};

/// The points of each item, of which `PU` holds the first two and `PK` the
/// others.
const POINTS: [u32; 4] = [12, 4, 9, 4];

/// A package of an item of each of [`POINTS`], of the right answer `A`, but
/// the last of `last`.
pub(crate) fn package(last: &str) -> Vec<(String, Vec<u8>)> {
    let [first, second, third, fourth] = POINTS;
    scored_package(&[(first, "A"), (second, "A"), (third, "A"), (fourth, last)])
}

/// A package of an item of each of `items`, the points of its right answer
/// and that answer, `A` or `B`.
pub(crate) fn scored_package(items: &[(u32, &str)]) -> Vec<(String, Vec<u8>)> {
    let items: Vec<(String, String)> = items
        .iter()
        .enumerate()
        .map(|(place, (points, right))| {
            let item = format!(
                r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="q{place}" title="Question {place}" adaptive="false" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier">
    <qti-correct-response><qti-value>{right}</qti-value></qti-correct-response>
  </qti-response-declaration>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" normal-maximum="{points}"/>
  <qti-item-body>
    <qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
      <qti-simple-choice identifier="A">Yes</qti-simple-choice>
      <qti-simple-choice identifier="B">No</qti-simple-choice>
    </qti-choice-interaction>
  </qti-item-body>
  <qti-response-processing>
    <qti-response-condition>
      <qti-response-if>
        <qti-match><qti-variable identifier="RESPONSE"/><qti-correct identifier="RESPONSE"/></qti-match>
        <qti-set-outcome-value identifier="SCORE"><qti-base-value base-type="float">{points}</qti-base-value></qti-set-outcome-value>
      </qti-response-if>
    </qti-response-condition>
  </qti-response-processing>
</qti-assessment-item>"#
            );
            (format!("items/q{place}.xml"), item)
        })
        .collect();
    package_of("points", &items)
}

/// The section `identifier` of `items`, with the least score `least`.
fn section(identifier: &str, least: u32, items: &[String]) -> Value {
    let items: Vec<Value> = items.iter().map(|item| json!({ "item": item })).collect();
    json!({
        "title": identifier,
        "qti_identifier": identifier,
        "pass_score": least,
        "items": items,
    })
}

/// An assembly of the sections `PU`, with a least score of 12, and `PK`, with 10, and a
/// least score of 25 for the test, each in a test part of its own, of `items`,
/// those of [`package`].
pub(crate) fn tryout(items: &[String]) -> Value {
    let part = |identifier: &str, least: u32, items: &[String]| json!({ "title": identifier, "sections": [section(identifier, least, items)] });
    json!({
        "title": "Tryout",
        "navigation_mode": "nonlinear",
        "scores_shown": { "total_label": "Total" },
        "pass_score": 25,
        "pass_label": "Passed",
        "parts": [part("PU", 12, &items[..2]), part("PK", 10, &items[2..])],
    })
}

/// Answers the items in order with `choices` as the candidate of `token`,
/// leaving the first test part after the item at `last_of_first`, if any, and
/// ends the attempt.
pub(crate) async fn take(
    token: &str,
    attempt: &str,
    choices: &[&str],
    last_of_first: Option<usize>,
) {
    let shown = ["v1", "attempts", attempt, "item"];
    for (place, choice) in choices.iter().enumerate() {
        let item = send_as_candidate(token, Method::GET, &shown, None).await;
        let key = item["item"].as_str().expect("an item");
        let saved = json!({
            "save": key,
            "revision": item["revision"],
            "responses": { "RESPONSE": { "base": { "identifier": choice } } },
        });
        let responses = ["v1", "attempts", attempt, "items", key, "responses"];
        send_as_candidate(token, Method::POST, &responses, Some(saved)).await;
        let on = if Some(place) == last_of_first {
            "end_test_part"
        } else if place + 1 < choices.len() {
            "next"
        } else {
            break;
        };
        let left = json!({ "save": format!("move-{key}"), "from": key, "move": on });
        let moves = ["v1", "attempts", attempt, "moves"];
        send_as_candidate(token, Method::POST, &moves, Some(left)).await;
    }
    end(token, attempt).await;
}

/// The number or the truth value that the result of `attempt` holds for each
/// of `outcomes`, as `administrator` reads it, NULL for one without a value.
pub(crate) async fn values(
    instance: &Instance,
    administrator: &str,
    attempt: &str,
    outcomes: &[&str],
) -> Vec<Value> {
    let result = instance
        .read(&format!("/v1/attempts/{attempt}/result"), administrator)
        .await;
    let held = result["outcomes"].as_array().expect("the outcomes");
    outcomes
        .iter()
        .map(|identifier| {
            let outcome = held
                .iter()
                .find(|outcome| outcome["identifier"] == *identifier)
                .expect("the outcome");
            let base = outcome["value"]["base"].as_object();
            let value = base.and_then(|base| base.values().next());
            value.cloned().unwrap_or_default()
        })
        .collect()
}

/// platform/test-assembly#Least score of each section
#[tokio::test]
async fn a_candidate_passes_who_reaches_the_least_score_of_each_section() {
    let (instance, session, credential) = signed_in(&[Role::Author]).await;
    let points = scored_package(&[(65, "A"), (80, "A"), (165, "A"), (1, "A")]);
    let items = imported_items(&instance, &session, &points).await;
    let assembly = json!({
        "title": "SKD CPNS",
        "navigation_mode": "nonlinear",
        "pass_label": "Passed",
        "parts": [{
            "title": "SKD",
            "sections": [
                section("TWK", 65, &items[..1]),
                section("TIU", 80, &items[1..2]),
                section("TKP", 166, &items[2..]),
            ],
        }],
    });
    let test = assembled(&instance, &session, &assembly).await;
    for (last, reached, passes) in [("A", 166.0, true), ("B", 165.0, false)] {
        let preview = PreviewAttempt::start(&instance, &session, &test, 1).await;
        for (key, choice) in [("I1", "A"), ("I2", "A"), ("I3", "A"), ("I4", last)] {
            preview.answer(key, choice).await;
        }
        let ended = preview.ended(&credential).await;
        let scores = ["TWK", "TIU", "TKP"].map(|section| ended[section]["base"]["float"].as_f64());
        assert_eq!(scores, [65.0, 80.0, reached].map(Some));
        assert_eq!(ended["PASS"]["base"]["boolean"], passes, "{scores:?}");
    }
}

/// platform/results-release#Told nothing of a score that nobody reads
#[tokio::test]
async fn candidates_who_read_nothing_are_not_told_what_a_score_asks_for() {
    let (instance, session, credential) = signed_in(&[Role::Author, Role::Invigilator]).await;
    let items = imported_items(&instance, &session, &package("A")).await;
    let test = assembled(&instance, &session, &tryout(&items)).await;
    let mut members = open_window();
    members["candidates_read"] = json!("nothing");
    let examination = examination_of(&instance, &session, (&test, 1), &members).await;
    let answer = publish(&instance, &session, &examination).await;
    let published =
        Published::conducted((instance, session, credential), examination, &answer).await;
    let entry_token = published.enter(published.codes[0].0).await;

    // The kernel describes the test, of 4 questions, within its second, or a
    // later one.
    within(Duration::from_secs(10), async || {
        let told: Value = published
            .as_candidate(Method::GET, "/v1/entry", &entry_token)
            .await
            .json();
        (&told["questions"], &told["to_pass"]) == (&json!(4), &json!([]))
    })
    .await;
}

/// platform/test-assembly#Least score of the test and of its sections
/// platform/test-assembly#What the candidate reads
/// platform/test-assembly#Section below its least score
/// platform/results-release#Told what a score asks for
#[tokio::test]
async fn a_candidate_passes_who_reaches_every_least_score_also_once_rescored() {
    let (instance, session, credential) = signed_in(&[Role::Author, Role::Invigilator]).await;
    let items = imported_items(&instance, &session, &package("A")).await;
    let test = assembled(&instance, &session, &tryout(&items)).await;
    let members = open_window();
    let examination = examination_of(&instance, &session, (&test, 2), &members).await;
    let answer = publish(&instance, &session, &examination).await;
    let published =
        Published::conducted((instance, session, credential), examination, &answer).await;
    let to_pass = json!([
        { "identifier": "SCORE", "label": "Total", "maximum": 29.0, "pass_score": 25.0 },
        { "identifier": "PU", "label": "PU", "maximum": 16.0, "pass_score": 12.0 },
        { "identifier": "PK", "label": "PK", "maximum": 13.0, "pass_score": 10.0 },
    ]);
    let mut attempts = Vec::new();
    let answers = [["A", "B", "A", "A"], ["A", "A", "A", "B"]];
    for ((entry, _), choices) in published.codes.iter().zip(answers) {
        let entry_token = published.enter(*entry).await;
        // The kernel describes the test within its second, or a later one.
        within(Duration::from_secs(10), async || {
            let told: Value = published
                .as_candidate(Method::GET, "/v1/entry", &entry_token)
                .await
                .json();
            told["to_pass"] == to_pass
        })
        .await;
        assert_eq!(published.admit(*entry).await.status(), StatusCode::OK);
        let (token, attempt) = taken_attempt(&published, &entry_token).await;
        take(&token, &attempt, &choices, Some(1)).await;
        attempts.push((attempt, entry_token));
    }
    published.completed(2).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let read_values = async |attempt: &str| {
        let outcomes = ["PU", "PK", "SCORE", "PASS"];
        values(&published.instance, &administrator, attempt, &outcomes).await
    };
    assert_eq!(
        read_values(&attempts[0].0).await,
        [json!(12.0), json!(13.0), json!(25.0), json!(true)]
    );
    assert_eq!(
        read_values(&attempts[1].0).await,
        [json!(16.0), json!(9.0), json!(25.0), json!(false)]
    );

    let released = published.release(&administrator, None).await;
    assert_eq!(released.status(), StatusCode::OK);
    let shown: Value = published
        .as_candidate(Method::GET, "/v1/entry/results", &attempts[1].1)
        .await
        .json();
    let outcomes = shown["results"][0]["outcomes"]
        .as_array()
        .expect("outcomes");
    let labelled: Vec<[&Value; 3]> = outcomes
        .iter()
        .map(|outcome| {
            [
                &outcome["label"],
                &outcome["value"]["base"],
                &outcome["pass_score"],
            ]
        })
        .collect();
    assert_eq!(
        json!(labelled),
        json!([
            ["Total", { "float": 25.0 }, 25.0],
            ["Passed", { "boolean": false }, null],
            ["PU", { "float": 16.0 }, 12.0],
            ["PK", { "float": 9.0 }, 10.0],
        ])
    );

    let corrected = import_package(&published.instance, &published.session, &package("B")).await;
    assert_eq!(corrected.status(), StatusCode::CREATED);
    let rescored = published
        .instance
        .post(
            &format!("/v1/examinations/{}/rescoring", published.examination),
            &administrator,
            &json!({ "item": items[3], "version": 2, "reason": "Wrong key" }),
        )
        .await;
    assert_eq!(
        rescored.status(),
        StatusCode::ACCEPTED,
        "{}",
        rescored.text()
    );
    within(Duration::from_secs(30), async || {
        read_values(&attempts[0].0).await[3] == false
            && read_values(&attempts[1].0).await[3] == true
    })
    .await;
    assert_eq!(
        read_values(&attempts[1].0).await,
        [json!(16.0), json!(13.0), json!(29.0), json!(true)]
    );
}

/// The least score of 25 was meant to be 28: the candidate of 25 points
/// passes until the test is stored with it and the examination is rescored,
/// and whoever enters after that is told 28.
///
/// platform/results-release#Pass mark corrected before another candidate enters
/// platform/results#Pass mark moved
#[tokio::test]
async fn a_corrected_least_score_decides_anew_who_has_passed() {
    let (instance, session, credential) = signed_in(&[Role::Administrator]).await;
    let items = imported_items(&instance, &session, &package("A")).await;
    let test = assembled(&instance, &session, &tryout(&items)).await;
    let examination = examination_of(&instance, &session, (&test, 2), &open_window()).await;
    let answer = publish(&instance, &session, &examination).await;
    let published =
        Published::conducted((instance, session, credential), examination, &answer).await;
    let (instance, session) = (&published.instance, &published.session);
    let [first, second] = [0, 1].map(|place| published.codes[place].0);
    let told = async |entry| published.entered(entry).await.0["to_pass"].clone();
    let least = |told: &Value| -> Vec<Value> {
        let scores = told.as_array().expect("the scores to pass").iter();
        scores.map(|score| score["pass_score"].clone()).collect()
    };
    let before = least(&told(first).await);
    assert!(before.contains(&json!(25.0)), "{before:?}");
    let entry_token = published.enter(first).await;
    let admitted = published.admit(first).await;
    assert_eq!(admitted.status(), StatusCode::OK);
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    take(&token, &attempt, &["A", "B", "A", "A"], Some(1)).await;
    published.completed(1).await;
    let read = async || values(instance, session, &attempt, &["SCORE", "PASS"]).await;
    assert_eq!(read().await, [json!(25.0), json!(true)]);

    let id = test["id"].as_str().expect("an identifier");
    let mut revised = test["assembly"].clone();
    revised["pass_score"] = json!(28);
    instance
        .post(&format!("/v1/tests/{id}/versions"), session, &revised)
        .await
        .json_with(StatusCode::CREATED);
    let path = format!("/v1/examinations/{}", published.examination);
    let listed = instance
        .read(&format!("{path}/corrected-content"), session)
        .await;
    let [corrected] = &listed["data"].as_array().expect("a page")[..] else {
        panic!("the test alone was corrected: {listed}");
    };
    for (member, value) in [
        ("id", &test["id"]),
        ("version", &json!(2)),
        ("corrected_by", &json!("Rina Halim")),
        ("scoring", &json!(["pass_mark"])),
        ("differences", &json!([])),
    ] {
        assert_eq!(&corrected[member], value, "{member}");
    }

    let why = "The least score was to be 28";
    let asked = json!({ "test_version": 2, "reason": why });
    rescore(&published, session, &asked).await;

    assert_eq!(read().await, [json!(25.0), json!(false)]);
    let path = format!("/v1/attempts/{attempt}/result");
    let result = instance.read(&path, session).await;
    let rescoring = &result["revisions"][1]["rescorings"][0];
    let version = &rescoring["versions"][0];
    let administrator = instance.read("/v1/me", session).await;
    assert_eq!(
        json!([
            [rescoring["asked_by"], rescoring["reason"]],
            [version["id"], version["kind"]],
            [version["replaced_version"], version["version"]],
            rescoring["pass_marks"],
        ]),
        json!([
            [administrator["id"], why],
            [id, "test"],
            [1, 2],
            [{ "identifier": "SCORE", "label": "Total", "before": 25.0, "after": 28.0 }],
        ]),
        "{result}"
    );
    assert!(rescoring["asked_at"].is_string(), "{rescoring}");
    let after = least(&told(second).await);
    let corrected = |least: &Value| {
        if *least == 25.0 {
            json!(28.0)
        } else {
            least.clone()
        }
    };
    assert_eq!(after, before.iter().map(corrected).collect::<Vec<_>>());
}

/// platform/test-assembly#Least score above the maximum
/// platform/test-assembly#Least score of a section above the maximum
#[tokio::test]
async fn a_least_score_that_nobody_can_reach_is_refused() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let items = imported_items(&instance, &session, &package("A")).await;
    let mut all = tryout(&items);
    let of = |places: [usize; 2]| places.map(|place| json!({ "item": items[place] }));
    // One of the two items worth 4 points, and both of the others.
    all["parts"][0]["sections"][0]["items"] = json!(of([1, 3]));
    all["parts"][0]["sections"][0]["select"] = json!(1);
    all["parts"][1]["sections"][0]["items"] = json!(of([0, 2]));
    all["pass_score"] = json!(25);
    all["parts"][0]["sections"][0]["pass_score"] = json!(4);
    all["parts"][1]["sections"][0]["pass_score"] = json!(21);
    assembled(&instance, &session, &all).await;
    all["pass_score"] = json!(25.01);
    all["parts"][0]["sections"][0]["pass_score"] = json!(5);
    all["parts"][1]["sections"][0]["pass_score"] = json!(22);

    let refused = assemble(&instance, &session, &all).await;

    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let problem: Value = refused.json();
    let fields: Vec<&Value> = problem["errors"]
        .as_array()
        .expect("the invalid fields")
        .iter()
        .map(|error| &error["field"])
        .collect();
    assert_eq!(
        fields,
        [
            "/pass_score",
            "/parts/0/sections/0/pass_score",
            "/parts/1/sections/0/pass_score"
        ],
        "{problem}"
    );
}
