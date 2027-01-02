//! The pass mark of an assembled test: who reaches it, what the candidate
//! reads, and a rescoring that changes it or the score it is held against.

use std::time::Duration;

use provatia_kernel_client::{Rescoring, ScoringVersion};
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

/// Which rescorings a result took in, by the reason of each: the versions that
/// it put in place, and the pass marks that it moved.
fn named(result: &Value) -> Value {
    let revisions = result["revisions"].as_array().expect("the revisions");
    let named = revisions
        .iter()
        .flat_map(|revision| revision["rescorings"].as_array().expect("the rescorings"))
        .map(|rescoring| {
            let versions = rescoring["versions"].as_array().expect("the versions");
            let versions: Vec<Value> = versions
                .iter()
                .map(|of| json!([of["id"], of["replaced_version"], of["version"]]))
                .collect();
            let moved = rescoring["pass_marks"].as_array().expect("the pass marks");
            let moved: Vec<Value> = moved
                .iter()
                .map(|mark| json!([mark["identifier"], mark["before"], mark["after"]]))
                .collect();
            json!([rescoring["reason"], versions, moved])
        });
    named.collect()
}

/// A published try-out that candidates took, with every answer right.
struct Taken {
    published: Published,
    /// The items of its test, in order.
    items: Vec<String>,
    /// The test, as its assembly was answered.
    test: Value,
    attempts: Vec<String>,
}

impl Taken {
    /// One that `candidates` took.
    async fn by(candidates: usize) -> Self {
        let (instance, session, credential) = signed_in(&[Role::Administrator]).await;
        let items = imported_items(&instance, &session, &package("A")).await;
        let test = assembled(&instance, &session, &tryout(&items)).await;
        let of = (&test, candidates);
        let examination = examination_of(&instance, &session, of, &open_window()).await;
        let answer = publish(&instance, &session, &examination).await;
        let published =
            Published::conducted((instance, session, credential), examination, &answer).await;
        let taken = published.codes.iter().map(async |(entry, _)| {
            let entry_token = published.enter(*entry).await;
            assert_eq!(published.admit(*entry).await.status(), StatusCode::OK);
            let (token, attempt) = taken_attempt(&published, &entry_token).await;
            take(&token, &attempt, &["A"; 4], Some(1)).await;
            attempt
        });
        let attempts = futures_util::future::join_all(taken).await;
        let completed = i64::try_from(candidates).expect("a number of candidates");
        published.completed(completed).await;
        Self {
            published,
            items,
            test,
            attempts,
        }
    }

    /// The identifier of its test.
    fn id(&self) -> &str {
        self.test["id"].as_str().expect("an identifier")
    }

    /// Stores another version of its test, which `least` points pass, with the
    /// latest version of each item.
    async fn store_passed_from(&self, least: u32) {
        let mut revised = self.test["assembly"].clone();
        revised["pass_score"] = json!(least);
        let path = format!("/v1/tests/{}/versions", self.id());
        let Published {
            instance, session, ..
        } = &self.published;
        let stored = instance.post(&path, session, &revised).await;
        stored.json_with(StatusCode::CREATED);
    }

    /// Stores another version of its last item, whose right answer is `B`.
    async fn correct_the_last_item(&self) {
        let Published {
            instance, session, ..
        } = &self.published;
        let corrected = import_package(instance, session, &package("B")).await;
        assert_eq!(corrected.status(), StatusCode::CREATED);
    }

    /// The rescorings that the result of `attempt` took in, as [`named`] gives
    /// them.
    async fn named(&self, attempt: &str) -> Value {
        let path = format!("/v1/attempts/{attempt}/result");
        let result = self.published.instance.read(&path, &self.published.session);
        named(&result.await)
    }
}

/// The kernel scores one attempt after the other, so that the second version
/// reaches most of these together with the first, and the others after it.
///
/// platform/results#Two versions of the test at once
#[tokio::test]
async fn each_of_two_versions_of_a_test_is_named_with_what_it_changed_however_fast_they_follow() {
    let taken = Taken::by(12).await;
    taken.store_passed_from(28).await;
    taken.correct_the_last_item().await;
    taken.store_passed_from(28).await;
    let published = &taken.published;
    let (instance, session) = (&published.instance, &published.session);
    let colleague = published
        .staff_session("budi@example.org", &[Role::Administrator])
        .await;
    let path = format!("/v1/examinations/{}", published.examination);
    for (administrator, version, why) in [(session, 2, "28 to pass"), (&colleague, 3, "B is right")]
    {
        let asked = json!({ "test_version": version, "reason": why });
        let rescoring = format!("{path}/rescoring");
        let accepted = instance.post(&rescoring, administrator, &asked).await;
        assert_eq!(
            accepted.status(),
            StatusCode::ACCEPTED,
            "{}",
            accepted.text()
        );
    }
    within(Duration::from_secs(30), async || {
        let examination = instance.read(&path, session).await;
        examination.get("rescoring").is_none()
    })
    .await;

    let (id, item) = (taken.id(), &taken.items[3]);
    for attempt in &taken.attempts {
        assert_eq!(
            taken.named(attempt).await,
            json!([
                ["28 to pass", [[id, 1, 2]], [["SCORE", 25.0, 28.0]]],
                ["B is right", [[id, 2, 3], [item, 1, 2]], []],
            ])
        );
    }
}

/// platform/results#Question put back and brought again by the test
#[tokio::test]
async fn a_question_that_the_test_brings_again_is_laid_to_who_asked_for_the_test() {
    let taken = Taken::by(1).await;
    taken.correct_the_last_item().await;
    taken.store_passed_from(28).await;
    let (id, item) = (taken.id(), &taken.items[3]);

    for asked in [
        json!({ "item": item, "version": 2, "reason": "B is right" }),
        json!({ "item": item, "version": 1, "reason": "A after all" }),
        json!({ "test_version": 2, "reason": "28 to pass" }),
    ] {
        rescore(&taken.published, &taken.published.session, &asked).await;
    }

    assert_eq!(
        taken.named(&taken.attempts[0]).await,
        json!([
            ["B is right", [[item, 1, 2]], []],
            ["A after all", [[item, 2, 1]], []],
            [
                "28 to pass",
                [[id, 1, 2], [item, 1, 2]],
                [["SCORE", 25.0, 28.0]]
            ],
        ])
    );
}

/// platform/results#Question corrected after its test and put back
#[tokio::test]
async fn a_version_of_a_question_put_back_is_laid_to_who_put_it_back() {
    let taken = Taken::by(1).await;
    taken.store_passed_from(26).await;
    taken.correct_the_last_item().await;
    taken.store_passed_from(27).await;
    let Published {
        instance, session, ..
    } = &taken.published;
    let third = import_package(instance, session, &package("A")).await;
    assert_eq!(third.status(), StatusCode::CREATED);
    let (id, item) = (taken.id(), &taken.items[3]);

    for asked in [
        json!({ "test_version": 3, "reason": "27 to pass" }),
        json!({ "item": item, "version": 3, "reason": "A is right" }),
        json!({ "item": item, "version": 2, "reason": "B after all" }),
    ] {
        rescore(&taken.published, session, &asked).await;
    }

    assert_eq!(
        taken.named(&taken.attempts[0]).await,
        json!([
            [
                "27 to pass",
                [[id, 1, 3], [item, 1, 2]],
                [["SCORE", 25.0, 27.0]]
            ],
            ["A is right", [[item, 2, 3]], []],
            ["B after all", [[item, 3, 2]], []],
        ])
    );
}

/// platform/results#Test corrected by another client in between
#[tokio::test]
async fn a_version_of_the_test_that_another_client_put_in_place_is_laid_to_nobody() {
    let taken = Taken::by(1).await;
    for least in [26, 27, 28] {
        taken.store_passed_from(least).await;
    }
    let published = &taken.published;
    let asked = |version: u32, why: &str| json!({ "test_version": version, "reason": why });

    rescore(published, &published.session, &asked(2, "26 to pass")).await;
    let elsewhere = Rescoring::ScoringVersion(ScoringVersion { test_version: 3 });
    let accepted = published
        .kernel
        .rescore_delivery(&published.delivery, &elsewhere, "elsewhere")
        .await;
    accepted.expect("another client rescores the delivery");
    within(Duration::from_secs(30), async || {
        let delivery = published.kernel.get_delivery(&published.delivery).await;
        delivery.expect("the delivery").rescoring.is_none()
    })
    .await;
    rescore(published, &published.session, &asked(4, "28 to pass")).await;

    let id = taken.id();
    assert_eq!(
        taken.named(&taken.attempts[0]).await,
        json!([
            ["26 to pass", [[id, 1, 2]], [["SCORE", 25.0, 26.0]]],
            [null, [[id, 2, 3]], [["SCORE", 26.0, 27.0]]],
            ["28 to pass", [[id, 3, 4]], [["SCORE", 27.0, 28.0]]],
        ])
    );
}

/// The result that the candidate with every point reads once released, and what
/// they read after the examination was rescored with the assembly that
/// `corrected` makes of `assembly`.
async fn read_before_and_after(
    assembly: impl Fn(&[String]) -> Value,
    corrected: impl Fn(&mut Value),
) -> [Value; 2] {
    let (instance, session, credential) = signed_in(&[Role::Administrator]).await;
    let items = imported_items(&instance, &session, &package("A")).await;
    let test = assembled(&instance, &session, &assembly(&items)).await;
    let examination = examination_of(&instance, &session, (&test, 1), &open_window()).await;
    let answer = publish(&instance, &session, &examination).await;
    let published =
        Published::conducted((instance, session, credential), examination, &answer).await;
    let (instance, session) = (&published.instance, &published.session);
    let entry_token = published.enter(published.entry()).await;
    let admitted = published.admit(published.entry()).await;
    assert_eq!(admitted.status(), StatusCode::OK);
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    take(&token, &attempt, &["A"; 4], Some(1)).await;
    published.completed(1).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let released = published.release(session, None).await;
    assert_eq!(released.status(), StatusCode::OK);
    let read = async || {
        let results = published.as_candidate(Method::GET, "/v1/entry/results", &entry_token);
        results.await.json::<Value>()["results"][0].clone()
    };
    let before = read().await;

    let mut revised = test["assembly"].clone();
    corrected(&mut revised);
    let id = test["id"].as_str().expect("an identifier");
    instance
        .post(&format!("/v1/tests/{id}/versions"), session, &revised)
        .await
        .json_with(StatusCode::CREATED);
    let asked = json!({ "test_version": 2, "reason": "The decree says 28" });
    rescore(&published, session, &asked).await;
    [before, read().await]
}

/// The value of the outcome `identifier` of `result`, as a candidate reads it,
/// and the least that passes, NULL for what they do not read.
fn told(result: &Value, identifier: &str) -> Value {
    let mut outcomes = result["outcomes"].as_array().expect("outcomes").iter();
    let read = outcomes.find(|outcome| outcome["identifier"] == identifier);
    read.map_or(Value::Null, |outcome| {
        json!([outcome["value"]["base"], outcome["pass_score"]])
    })
}

/// platform/results-release#Pass mark moved after the release
#[tokio::test]
async fn a_pass_mark_moved_after_the_release_corrects_the_result_of_who_passes_as_before() {
    let [before, after] =
        read_before_and_after(tryout, |test| test["pass_score"] = json!(28)).await;

    assert_eq!(told(&before, "SCORE"), json!([{ "float": 29.0 }, 25.0]));
    assert_eq!(told(&after, "SCORE"), json!([{ "float": 29.0 }, 28.0]));
    assert_eq!(told(&after, "PASS"), told(&before, "PASS"));
    assert_eq!(before.get("corrected_at"), None, "{before}");
    assert!(after["corrected_at"].is_string(), "{after}");
}

/// platform/results-release#Score that nobody awaited
#[tokio::test]
async fn a_pass_mark_introduced_after_the_release_corrects_the_result() {
    let without = |items: &[String]| {
        json!({
            "title": "Tryout",
            "navigation_mode": "nonlinear",
            "scores_shown": { "total_label": "Total" },
            "parts": [
                { "title": "PU", "sections": [{ "title": "PU", "items": [
                    { "item": items[0] }, { "item": items[1] }] }] },
                { "title": "PK", "sections": [{ "title": "PK", "items": [
                    { "item": items[2] }, { "item": items[3] }] }] },
            ],
        })
    };
    let introduced = |test: &mut Value| {
        test["pass_score"] = json!(28);
        test["pass_label"] = json!("Passed");
    };

    let [before, after] = read_before_and_after(without, introduced).await;

    assert_eq!(told(&before, "PASS"), Value::Null);
    assert_eq!(told(&after, "PASS"), json!([{ "boolean": true }, null]));
    assert_eq!(before.get("corrected_at"), None, "{before}");
    assert!(after["corrected_at"].is_string(), "{after}");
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
