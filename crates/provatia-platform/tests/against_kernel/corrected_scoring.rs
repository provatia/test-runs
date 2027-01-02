//! An examination rescored with the corrected scoring of its test: what its
//! results, cohort scores, ranks, and reports then say, and the list of what
//! was corrected since it.

use std::time::Duration;

use provatia_kernel_client::EventQuery;
use provatia_kernel_testing::recording::RecordingProxy;
use provatia_platform::access::Role;
use provatia_service_testing::content;
use reqwest::header::CONTENT_TYPE;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::assembled_tests::{assembled, imported_items};
use crate::cohort_scores::{self, PU_STD, cohort_package, standardised};
use crate::instance::{Answer, SendChecked};
use crate::pass_marks::scored_package;
use crate::release_at_completion::read_results;
use crate::rescoring::{Rescored, rescore_with, rescored_events};
use crate::score_reports::{issued, look_up, reports_once, with_reports};
use crate::support::{
    Published, Unserved, answer_deleted, end, essay_worth, essays_written, examination_of,
    hold_next_page, import_package, open_window, package_of, publish, respond, signed_in,
    taken_attempt, with_document, with_test, within, work_done, work_due,
};
use crate::two_markers::take_and_mark;

/// The files of a package.
type Files = Vec<(String, Vec<u8>)>;

/// How soon what follows the end of a rescoring is made: the 60 seconds of
/// `specs/platform/cohort-scoring` "When cohort scores are computed".
const MADE_WITHIN: Duration = Duration::from_secs(60);

/// The planets package with the cohort score `PU_STD`, whose test converts
/// the number of right answers to `SCALED`, from 70 for two to `none` for
/// none, which candidates read as `label` with the greatest score `maximum`.
fn converting(none: u32, label: &str, maximum: u32) -> Files {
    let scaled = format!(
        r#"
  <qti-outcome-declaration identifier="SCALED" cardinality="single" base-type="float" view="candidate" interpretation="{label}" normal-maximum="{maximum}">
    <qti-interpolation-table>
      <qti-interpolation-table-entry source-value="2" target-value="70"/>
      <qti-interpolation-table-entry source-value="1" target-value="50"/>
      <qti-interpolation-table-entry source-value="0" target-value="{none}"/>
    </qti-interpolation-table>
  </qti-outcome-declaration>"#
    );
    let end = "</qti-outcome-processing>";
    let convert = r#"<qti-lookup-outcome-value identifier="SCALED"><qti-variable identifier="SCORE"/></qti-lookup-outcome-value>"#;
    with_test(&cohort_package(&format!("{PU_STD}{scaled}")), |test| {
        assert!(test.contains(end), "the test ends with {end}");
        test.replace(end, &format!("{convert}{end}"))
    })
}

/// The planets package with `edit`, what is replaced in the file `path` and
/// what stands in its place.
fn planets_with(path: &str, (replaced, replacement): (&str, &str)) -> Files {
    let mut files = content::files();
    let (_, bytes) = files
        .iter_mut()
        .find(|(name, _)| name == path)
        .expect("the file");
    let text = String::from_utf8(bytes.clone()).expect("the file is UTF-8");
    assert!(text.contains(replaced), "{path} holds {replaced}");
    *bytes = text.replace(replaced, replacement).into_bytes();
    files
}

/// The version of the test that an import of the package of `files`, with
/// `session`, stores.
async fn test_version(published: &Published, session: &str, files: &Files) -> Value {
    let imported = import_package(&published.instance, session, files)
        .await
        .json_with(StatusCode::CREATED);
    assert_eq!(imported["content"][0]["kind"], "test", "{imported}");
    imported["content"][0]["version"].clone()
}

/// The answer to a request with `session` to rescore the examination of
/// `published` with the version `version` of its test.
async fn rescore(published: &Published, session: &str, version: &Value) -> Answer {
    let path = format!("/v1/examinations/{}/rescoring", published.examination);
    let test = json!({ "test_version": version, "reason": "Wrong points" });
    published.instance.post(&path, session, &test).await
}

/// The version of its test that each `examination.rescored` event of
/// `published` says scores the examination.
async fn scored_by(published: &Published) -> Vec<Value> {
    let events = rescored_events(published).await;
    events
        .into_iter()
        .map(|mut state| state["scored_test_version"].take())
        .collect()
}

/// What was corrected since the examination of `published`, as `session`
/// lists it, each without the time, which is that of its storing.
async fn corrected(published: &Published, session: &str) -> Vec<Value> {
    let path = format!(
        "/v1/examinations/{}/corrected-content",
        published.examination
    );
    let listed = published.instance.read(&path, session).await;
    let mut corrected = listed["data"].as_array().expect("a page").clone();
    let times: Vec<String> = corrected
        .iter_mut()
        .map(|content| content["corrected_at"].take())
        .map(|time| time.as_str().expect("a time").to_owned())
        .collect();
    assert!(
        times.is_sorted_by(|later, earlier| later >= earlier),
        "{times:?}"
    );
    for content in &mut corrected {
        let members = content.as_object_mut().expect("an object");
        members.remove("corrected_at");
    }
    corrected
}

/// Of each entry of `published`, in order, the score its candidate reads,
/// its label, its maximum, and their rank.
async fn read_by_candidates(published: &Published) -> Vec<Value> {
    let mut read = Vec::new();
    for (entry, _) in &published.codes {
        let token = published.enter(*entry).await;
        let results = read_results(published, &token).await;
        let [outcome] = &results["results"][0]["outcomes"]
            .as_array()
            .expect("the outcomes")[..]
        else {
            panic!("one outcome is for candidates: {results}");
        };
        read.push(json!([
            outcome["value"]["base"]["float"],
            outcome["label"],
            outcome["maximum"],
            results["rank"]["rank"],
        ]));
    }
    read
}

/// The converted score, the cohort score, and the rank of each row of the
/// export of the results of `published`, in order of rank; no row while it is
/// refused, as no result counts.
async fn exported(published: &Published, session: &str) -> Vec<[String; 3]> {
    let path = format!("/v1/examinations/{}/results/export", published.examination);
    let exported = published.instance.get(&path, session).await;
    if exported.status() == StatusCode::CONFLICT {
        return Vec::new();
    }
    let mut rows = exported.columns(["SCALED", "PU_STD", "rank"]);
    rows.sort_unstable_by(|one, other| one[2].cmp(&other[2]));
    rows
}

/// The table gives who has no right answer the score of who has one, until it
/// is corrected.
///
/// By hand, the mean of 70, 50, and 30 is 50 and their standard deviation
/// 16.33, so that the cohort scores are 622.47, 500, and 377.53.
///
/// platform/rescoring#Wrong conversion table
/// platform/rescoring#Scoring of the test corrected
#[tokio::test]
async fn a_corrected_conversion_table_reaches_each_place_that_holds_a_score() {
    let mut members = open_window();
    members["candidates_read"] = json!("score");
    members["rank"] = json!({ "outcomes": ["SCALED"], "shown_to_candidates": true });
    let mut cohort_score = standardised(500.0);
    cohort_score["source"] = json!("SCALED");
    members["cohort_scores"] = json!([cohort_score]);
    let wrong = converting(50, "Skor", 100);
    let published = Published::by_administrator((&wrong, 3), &members).await;
    let administrator = published.session.clone();
    for (entry, right) in [(0, 2), (1, 1), (2, 0)] {
        cohort_scores::take(&published, entry, right).await;
    }
    published.completed(3).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    cohort_scores::computed(&published, &administrator).await;
    let released = published.release(&administrator, None).await;
    assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
    published.compute_ranks().await;
    assert_eq!(
        read_by_candidates(&published).await,
        [
            json!([70.0, "Skor", 100.0, 1]),
            json!([50.0, "Skor", 100.0, 2]),
            json!([50.0, "Skor", 100.0, 2]),
        ]
    );
    let right = with_test(&converting(30, "Skor TOEFL ITP", 70), |test| {
        let named = r#"identifier="planets" title="Planets""#;
        assert!(test.contains(named), "the test has {named}");
        test.replace(named, r#"identifier="planets" title="Planets, corrected""#)
    });
    let version = test_version(&published, &administrator, &right).await;
    assert_eq!(version, 2);

    let accepted = rescore(&published, &administrator, &version)
        .await
        .json_with(StatusCode::ACCEPTED);

    assert!(accepted.get("scored_test_version").is_none(), "{accepted}");
    let path = format!("/v1/examinations/{}", published.examination);
    within(MADE_WITHIN, async || {
        work_due(&published.instance, "cohort_scores").await;
        published.compute_ranks().await;
        let rows = exported(&published, &administrator).await;
        rows == [
            ["70.0", "622.47", "1"],
            ["50.0", "500.0", "2"],
            ["30.0", "377.53", "3"],
        ]
    })
    .await;
    assert_eq!(
        read_by_candidates(&published).await,
        [
            json!([70.0, "Skor TOEFL ITP", 70.0, 1]),
            json!([50.0, "Skor TOEFL ITP", 70.0, 2]),
            json!([30.0, "Skor TOEFL ITP", 70.0, 3]),
        ]
    );
    let examination = published.instance.read(&path, &administrator).await;
    for (member, value) in [
        ("test_version", json!(1)),
        ("scored_test_version", json!(2)),
        ("replacements", json!([])),
    ] {
        assert_eq!(examination[member], value, "{member}");
    }
    assert_eq!(scored_by(&published).await, [json!(2)]);
    assert_eq!(
        corrected(&published, &administrator).await,
        Vec::<Value>::new(),
        "what scores the examination is no correction of it"
    );
    let result = last_ranked(&published, &administrator).await;
    assert_eq!(
        json!([result["test_title"], result["test_version"]]),
        json!(["Planets", 1]),
        "the candidate sat the test before it was corrected"
    );
    let float = |value: f64| json!({ "base": { "float": value } });
    let changed: Vec<&Value> = result["revisions"]
        .as_array()
        .expect("the revisions")
        .iter()
        .filter(|revision| revision["kind"] == "rescored")
        .map(|revision| &revision["changed"])
        .collect();
    assert_eq!(
        changed,
        [&json!([{
            "identifier": "SCALED",
            "label": "Skor TOEFL ITP",
            "before": float(50.0),
            "after": float(30.0),
        }])]
    );
}

/// The result of the attempt that the last of the entries ranked in the
/// examination of `published` is ranked by, as `session` reads it.
async fn last_ranked(published: &Published, session: &str) -> Value {
    let path = format!("/v1/examinations/{}/results", published.examination);
    let listed = published.instance.read(&path, session).await;
    let entries = listed["data"].as_array().expect("the results");
    let last = entries
        .iter()
        .max_by_key(|entry| entry["rank"]["rank"].as_u64());
    let attempt = last.expect("an entry")["rank"]["attempt"].as_str();
    let path = format!("/v1/attempts/{}/result", attempt.expect("an identifier"));
    published.instance.read(&path, session).await
}

/// Why the one rescoring that made the second revision of `result` was asked
/// for, and each version that it put in place, with the one it replaced.
fn rescored_with(result: &Value) -> Value {
    let rescorings = &result["revisions"][1]["rescorings"];
    let [rescoring] = &rescorings.as_array().expect("the rescorings")[..] else {
        panic!("one rescoring: {rescorings}");
    };
    let versions = rescoring["versions"].as_array().expect("the versions");
    let versions: Vec<Value> = versions
        .iter()
        .map(|of| json!([of["id"], of["kind"], of["version"], of["replaced_version"]]))
        .collect();
    json!([rescoring["reason"], versions])
}

/// The examination's test is assembled here, which writes into it the sum of
/// the points of its questions.
///
/// platform/rescoring#Question worth other points
/// platform/results#Question corrected with its test
#[tokio::test]
async fn a_question_worth_other_points_is_counted_once_the_test_holds_it() {
    let (instance, author, credential) = signed_in(&[Role::Author, Role::Invigilator]).await;
    let both_right = |points: u32| scored_package(&[(points, "A"), (1, "A")]);
    let items = imported_items(&instance, &author, &both_right(1)).await;
    let held = json!([{ "item": items[0] }, { "item": items[1] }]);
    let assembly = json!({
        "title": "Numbers",
        "navigation_mode": "nonlinear",
        "parts": [{ "title": "Numbers", "sections": [{ "title": "Numbers", "items": held }] }],
    });
    let test = assembled(&instance, &author, &assembly).await;
    let examination = examination_of(&instance, &author, (&test, 1), &open_window()).await;
    let answer = publish(&instance, &author, &examination).await;
    let published =
        Published::conducted((instance, author, credential), examination, &answer).await;
    let entry_token = published.enter(published.entry()).await;
    let admitted = published.admit(published.entry()).await;
    assert_eq!(admitted.status(), StatusCode::OK);
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    for key in ["I1", "I2"] {
        let answer = json!({ "base": { "identifier": "A" } });
        respond(&token, &attempt, key, &answer).await;
    }
    end(&token, &attempt).await;
    published.completed(1).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let instance = &published.instance;
    let read = async || {
        let path = format!("/v1/attempts/{attempt}/result");
        instance.read(&path, &administrator).await
    };
    let total = async || {
        let result = read().await;
        let outcomes = result["outcomes"].as_array().expect("the outcomes");
        let total = outcomes.iter().find(|total| total["identifier"] == "SCORE");
        let total = total.expect("the total");
        [
            total["value"]["base"]["float"].clone(),
            total["maximum"].clone(),
        ]
    };
    assert_eq!(total().await, [json!(2.0), json!(2.0)]);

    imported_items(instance, &published.session, &both_right(3)).await;
    let id = test["id"].as_str().expect("an identifier");
    let mut revised = test["assembly"].clone();
    revised["parts"][0]["sections"][0]["items"][0]["version"] = json!(2);
    instance
        .post(
            &format!("/v1/tests/{id}/versions"),
            &published.session,
            &revised,
        )
        .await
        .json_with(StatusCode::CREATED);
    let listed = corrected(&published, &administrator).await;
    let said: Vec<Value> = listed
        .iter()
        .map(|content| {
            let items = content["items"].as_array().map(Vec::len);
            json!([content["kind"], items, content["differences"]])
        })
        .collect();
    assert_eq!(
        said,
        [
            json!(["test", 1, []]),
            json!(["item", null, [{ "kind": "points" }]])
        ]
    );
    let path = format!("/v1/examinations/{}/rescoring", published.examination);
    let alone = json!({ "item": items[0], "version": 2, "reason": "Wrong points" });
    let refused = instance.post(&path, &administrator, &alone).await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(total().await, [json!(2.0), json!(2.0)]);

    let accepted = rescore(&published, &administrator, &json!(2)).await;
    assert_eq!(accepted.status(), StatusCode::ACCEPTED);
    let path = format!("/v1/examinations/{}", published.examination);
    within(MADE_WITHIN, async || {
        let examination = instance.read(&path, &administrator).await;
        examination.get("rescoring").is_none()
    })
    .await;
    assert_eq!(total().await, [json!(4.0), json!(4.0)]);
    assert_eq!(
        rescored_with(&read().await),
        json!([
            "Wrong points",
            [[id, "test", 2, 1], [items[0], "item", 2, 1]]
        ])
    );
    assert_eq!(
        corrected(&published, &administrator).await,
        Vec::<Value>::new()
    );
}

/// A test of an essay of `points`, a question of 2, and one of 5 that counts
/// twice, which adds them up.
fn with_essay(points: u32) -> Files {
    let item = |files: &Files, path: &str| {
        let held = files.iter().find(|(held, _)| held == path);
        let (_, item) = held.expect("the item");
        let item = String::from_utf8(item.clone()).expect("an item is UTF-8");
        (path.to_owned(), item)
    };
    let questions = scored_package(&[(2, "A"), (5, "A")]);
    let items = [
        item(&essay_worth(points), "items/essay.xml"),
        item(&questions, "items/q0.xml"),
        item(&questions, "items/q1.xml"),
    ];
    let maximum = points + 12;
    with_test(&package_of("weighted", &items), |test| {
        [
            (
                "<qti-test-part",
                &*format!(r#"<qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" normal-maximum="{maximum}"/><qti-test-part"#),
            ),
            (
                r#"href="items/q1.xml"/>"#,
                r#"href="items/q1.xml"><qti-weight identifier="W" value="2"/></qti-assessment-item-ref>"#,
            ),
            (
                "</qti-assessment-test>",
                r#"<qti-outcome-processing>
    <qti-set-outcome-value identifier="SCORE">
      <qti-sum><qti-test-variables variable-identifier="SCORE" weight-identifier="W"/></qti-sum>
    </qti-set-outcome-value>
  </qti-outcome-processing></qti-assessment-test>"#,
            ),
        ]
        .iter()
        .fold(test.to_owned(), |test, (replaced, replacement)| {
            assert!(test.contains(replaced), "the test holds {replaced}");
            test.replacen(replaced, replacement, 1)
        })
    })
}

/// By hand, of 22 points: the first candidate has 2 + 2 × 5 + 10 = 22, and the
/// second, who misses the question of 2, 2 × 5 + 8 = 18. The essay turns out
/// to be worth 8, and the test 20: the 18 stands, and the first, who would
/// have 22 of 20, has 20 once the essay is given 8.
///
/// platform/rescoring#Essay worth fewer points
#[tokio::test]
async fn nobody_has_a_total_or_a_rank_by_a_mark_out_of_other_points_than_the_essay_is_worth() {
    let mut members = open_window();
    members["marking"] = json!({ "markers": 1 });
    members["candidates_read"] = json!("score");
    members["rank"] = json!({ "outcomes": ["SCORE"], "shown_to_candidates": true });
    let published = Published::by_administrator((&with_essay(10), 2), &members).await;
    let administrator = published.session.clone();
    let marker = published
        .staff_session("budi@example.org", &[Role::Marker])
        .await;
    // The marker is offered the essay once the assessment platform knows that
    // it awaits a mark.
    let mark = async |points: &dyn Fn(Option<f64>) -> u32| {
        within(MADE_WITHIN, async || {
            published.take_item(&marker, "I1").await.status() == StatusCode::CREATED
        })
        .await;
        let taken: Value = published.take_item(&marker, "I1").await.json();
        let response = taken["id"].as_str().expect("an identifier");
        let points = points(taken["earlier_mark"]["values"]["SCORE"].as_f64());
        let given = published
            .mark(&marker, response, &json!({ "SCORE": points }))
            .await;
        assert_eq!(given.status(), StatusCode::CREATED, "{}", given.text());
    };
    for ((entry, _), (two, points)) in published.codes.iter().zip([("A", 10), ("B", 8)]) {
        let entry_token = published.enter(*entry).await;
        assert_eq!(published.admit(*entry).await.status(), StatusCode::OK);
        let (token, attempt) = taken_attempt(&published, &entry_token).await;
        let written = json!({ "base": { "string": "Iron oxide" } });
        respond(&token, &attempt, "I1", &written).await;
        for (key, choice) in [("I2", two), ("I3", "A")] {
            let chosen = json!({ "base": { "identifier": choice } });
            respond(&token, &attempt, key, &chosen).await;
        }
        end(&token, &attempt).await;
        mark(&|_| points).await;
    }
    published.final_results(2).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let released = published.release(&administrator, None).await;
    assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
    // Of each entry, in order, where its result stands, its total of how
    // much, and its rank, as staff read them, and what its candidate reads.
    let read = async || {
        published.compute_ranks().await;
        let path = format!("/v1/examinations/{}/results", published.examination);
        let listed = published.instance.read(&path, &administrator).await;
        let listed = listed["data"].as_array().expect("the results").clone();
        let by_staff = published.codes.iter().map(|(entry, _)| {
            let of_entry = listed.iter().find(|listed| listed["entry"] == json!(entry));
            let of_entry = of_entry.expect("the entry");
            let attempt = &of_entry["attempts"][0];
            let total = &attempt["outcomes"][0];
            json!([
                attempt["status"],
                total["value"]["base"]["float"],
                total["maximum"],
                of_entry["rank"]["rank"],
            ])
        });
        let by_staff: Vec<Value> = by_staff.collect();
        json!([by_staff, read_by_candidates(&published).await])
    };
    assert_eq!(
        read().await,
        json!([
            [["final", 22.0, 22.0, 1], ["final", 18.0, 22.0, 2]],
            [[22.0, null, 22.0, 1], [18.0, null, 22.0, 2]],
        ])
    );

    rescore_with(&published, &administrator, &with_essay(8), "weighted").await;

    assert_eq!(
        read().await,
        json!([
            [
                ["awaiting_marking", null, 20.0, null],
                ["awaiting_marking", null, 20.0, null],
            ],
            [[null, null, 20.0, null], [null, null, 20.0, null]],
        ])
    );
    for _ in 0..2 {
        mark(&|earlier| if earlier == Some(10.0) { 8 } else { 4 }).await;
    }
    published.final_results(2).await;
    assert_eq!(
        read().await,
        json!([
            [["final", 20.0, 20.0, 1], ["final", 14.0, 20.0, 2]],
            [[20.0, null, 20.0, 1], [14.0, null, 20.0, 2]],
        ])
    );
}

/// The kernel has rescored, and the assessment platform has yet to read that it
/// ended, when a new title has the report checked.
///
/// platform/score-reports#Label corrected
#[tokio::test]
async fn a_corrected_label_replaces_each_report_that_shows_it_once_the_rescoring_has_ended() {
    let labelled = |label: &str| {
        let declared = r#"identifier="SCORE" cardinality="single""#;
        let read = format!(r#"{declared} view="candidate" interpretation="{label}""#);
        planets_with("test.xml", (declared, &read))
    };
    let proxy = RecordingProxy::start().await;
    let instance = Unserved::new(proxy.url().as_str()).await;
    let content = (&labelled("Skor")[..], 1);
    let roles = [Role::Administrator];
    let published = Published::as_staff(instance, content, &with_reports(), &roles).await;
    let administrator = published.session.clone();
    let entry = published.entry();
    let entry_token = published.enter(entry).await;
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    let page = hold_next_page(&proxy).await;
    end(&token, &attempt).await;
    page.arrived().await;
    let first = issued(&published, &administrator, entry).await;
    let shown = async |number: &str| {
        let (_, report) = look_up(&published, number).await;
        let outcome = &report["outcomes"][0];
        json!([report["state"], outcome["label"], outcome["value"]])
    };
    let nothing = json!({ "base": { "float": 0.0 } });
    assert_eq!(shown(&first).await, json!(["issued", "Skor", nothing]));
    let relabelled = labelled("Skor TOEFL ITP");
    let version = test_version(&published, &administrator, &relabelled).await;
    let listed = corrected(&published, &administrator).await;
    assert_eq!(listed[0]["scoring"], json!([]), "a label is no named part");

    let accepted = rescore(&published, &administrator, &version).await;
    assert_eq!(accepted.status(), StatusCode::ACCEPTED);
    let ended = proxy.hold(published.delivery.as_str());
    page.release();
    ended.arrived().await;
    let retitled = published.change(&json!({ "title": "Planets again" })).await;
    assert_eq!(retitled.status(), StatusCode::OK, "{}", retitled.text());
    work_done(&published.instance, "reports").await;

    assert_eq!(shown(&first).await, json!(["issued", "Skor", nothing]));
    let read = read_results(&published, &entry_token).await;
    let result = &read["results"][0];
    assert_eq!(result["status"], "awaiting_rescoring");
    assert_eq!(result["report_number"], Value::Null, "{result}");

    ended.release();
    let reports = reports_once(&published, &administrator, entry, |reports| {
        reports.len() == 2 && reports[0]["state"] == "withdrawn"
    })
    .await;
    assert_eq!(reports[0]["number"], first.as_str());
    let second = reports[1]["number"].as_str().expect("a number");
    assert_eq!(
        shown(second).await,
        json!(["issued", "Skor TOEFL ITP", nothing])
    );
    let read = read_results(&published, &entry_token).await;
    let result = &read["results"][0];
    assert_eq!(result["outcomes"][0]["label"], "Skor TOEFL ITP");
    assert_eq!(result["report_number"], second);
}

/// The kernel makes the rescoring with a test whose record then fails, and
/// another administrator rescores with a question.
///
/// platform/rescoring#Answer lost of a rescoring of the other kind
#[tokio::test]
async fn a_rescoring_with_a_test_whose_answer_is_lost_is_recorded_after_one_with_a_question() {
    let mut rescored = Rescored::new().await;
    let one = r#"href="items/item-1.xml"/>"#;
    let doubled = r#"href="items/item-1.xml"><qti-weight identifier="W" value="2"/></qti-assessment-item-ref>"#;
    let files = planets_with("test.xml", (one, doubled));
    let version = test_version(&rescored.published, &rescored.administrator, &files).await;
    rescored
        .rescore_failing_to_commit(&json!({ "test_version": version, "reason": "Wrong table" }))
        .await;
    let question = rescored
        .version_with("ChoiceB</qti-value>", "ChoiceA</qti-value>")
        .await;
    rescored.administrator = rescored
        .published
        .staff_session("budi@example.org", &[Role::Administrator])
        .await;
    let accepted = rescored.rescore(&question, "red-planet-again").await;
    assert_eq!(accepted.status(), StatusCode::ACCEPTED);
    assert_eq!(rescored.recorded().await, (1, 1));

    rescored.settle().await;

    assert_eq!(rescored.recorded().await, (2, 0));
    let administrators: i64 = sqlx::query_scalar(
        "SELECT count(DISTINCT actor_id) FROM audit_records WHERE action = 'examination.rescore'",
    )
    .fetch_one(&rescored.published.instance.database.pool)
    .await
    .expect("the records' actors");
    assert_eq!(administrators, 2);
}

/// The answer key of the first question, and of the second, corrected.
pub(crate) const KEYS: [(&str, (&str, &str)); 2] = [
    (
        "items/item-1.xml",
        ("ChoiceB</qti-value>", "ChoiceA</qti-value>"),
    ),
    (
        "items/item-2.xml",
        ("ChoiceC</qti-value>", "ChoiceA</qti-value>"),
    ),
];

/// platform/rescoring#Question and test corrected
/// platform/rescoring#Correction stored by a program
#[tokio::test]
async fn what_was_corrected_is_listed_with_who_stored_it() {
    let published = Published::by_administrator((&content::files(), 1), &open_window()).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let rina = published.session.clone();
    let sari = published
        .staff_session("sari@example.org", &[Role::Administrator])
        .await;
    sqlx::query(
        "UPDATE staff_members SET display_name = 'Sari Lestari' WHERE email_address = 'sari@example.org'",
    )
    .execute(&published.instance.database.pool)
    .await
    .expect("a second name");
    assert_eq!(corrected(&published, &rina).await, Vec::<Value>::new());

    let (first, key) = KEYS[0];
    let question = import_package(&published.instance, &rina, &planets_with(first, key)).await;
    assert_eq!(question.status(), StatusCode::CREATED);
    let said = |content: &Value| {
        ["kind", "title", "corrected_by", "scoring", "differences"]
            .map(|member| content.get(member).cloned())
    };
    let nothing = Some(json!([]));
    let question_of = |name: &str| {
        [
            Some(json!("item")),
            Some(json!("Red planet")),
            Some(json!(name)),
            None,
            nothing.clone(),
        ]
    };
    let listed = corrected(&published, &rina).await;
    assert_eq!(
        listed.iter().map(said).collect::<Vec<_>>(),
        [question_of("Rina Halim")]
    );
    let with_table = |files: Files| {
        with_test(&files, |test| {
            let declared = r#"base-type="float" normal-maximum="3"/>"#;
            assert!(test.contains(declared), "the test holds {declared}");
            let table = r#"base-type="float" normal-maximum="3"><qti-interpolation-table><qti-interpolation-table-entry source-value="0" target-value="0"/></qti-interpolation-table></qti-outcome-declaration>"#;
            test.replace(declared, table)
        })
    };
    let files = with_table(planets_with(first, key));
    test_version(&published, &sari, &files).await;

    // Her package holds the question too, as Rina had stored it.
    let listed = corrected(&published, &rina).await;
    assert_eq!(
        listed.iter().map(said).collect::<Vec<_>>(),
        [
            [
                Some(json!("test")),
                Some(json!("Planets")),
                Some(json!("Sari Lestari")),
                Some(json!(["conversion_table"])),
                nothing.clone(),
            ],
            question_of("Rina Halim"),
        ]
    );

    let credential = published
        .instance
        .platform_credential(&rina, &["content:write"])
        .await;
    let (second, other_key) = KEYS[1];
    let mut files = files;
    for (path, bytes) in planets_with(second, other_key) {
        if path == second {
            let held = files.iter_mut().find(|(name, _)| *name == path);
            held.expect("the second question").1 = bytes;
        }
    }
    let stored = published
        .instance
        .request(Method::POST, "/v1/packages?new_versions=true")
        .bearer_auth(credential["secret"].as_str().expect("a secret"))
        .header(CONTENT_TYPE, "application/zip")
        .body(content::archive(&files))
        .send_checked()
        .await;
    assert_eq!(stored.status(), StatusCode::CREATED, "{}", stored.text());

    let listed = corrected(&published, &rina).await;
    assert_eq!(listed.len(), 3, "{listed:?}");
    for content in listed {
        // The credential's package holds the first question as Rina stored it.
        let named = (content["title"] == "Red planet").then(|| json!("Rina Halim"));
        assert_eq!(content.get("corrected_by"), named.as_ref(), "{content}");
    }
}

/// The marks that the test corrected since gives other ranges. The essay,
/// corrected with it, has none said of it: a rescoring with it alone is refused,
/// since the test counts what it is worth.
async fn in_other_ranges(published: &Published, session: &str) -> Value {
    let listed = corrected(published, session).await;
    let [test, essay] = &listed[..] else {
        panic!("a test and an essay are corrected: {listed:?}");
    };
    assert_eq!([&test["kind"], &essay["kind"]], ["test", "item"]);
    assert_eq!(essay.get("marks_in_other_ranges"), None);
    test["marks_in_other_ranges"].clone()
}

/// What is said of `responses` marked out of `given` where the essay is worth
/// `gives`.
fn marked_out_of(responses: u32, given: u32, worth: u32) -> Value {
    let range = |maximum: u32| json!({ "minimum": 0.0, "maximum": f64::from(maximum) });
    json!([{
        "item": "Red planet, essay", "outcome": "SCORE", "responses": responses,
        "given": range(given), "gives": range(worth),
    }])
}

/// platform/rescoring#Maximum mistyped
/// platform/rescoring#Maximum raised
/// platform/rescoring#Text corrected
#[tokio::test]
async fn a_corrected_maximum_says_of_every_mark_that_it_was_given_out_of_another() {
    let marking = json!({ "markers": 1 });
    let published = essays_written(4, &essay_worth(50), &marking).await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let marker = published
        .staff_session("ani@example.org", &[Role::Marker])
        .await;
    for points in [5, 6, 50, 40] {
        let given = take_and_mark(&published, &marker, &json!(points)).await;
        assert_eq!(given.status(), StatusCode::CREATED, "{}", given.text());
    }

    let correct = async |maximum: u32| {
        let files = with_document(&essay_worth(maximum), "items/essay.xml", |essay| {
            assert!(essay.contains("</p>"), "the essay has a paragraph");
            essay.replacen("</p>", &format!(" Version {maximum}.</p>"), 1)
        });
        test_version(&published, &published.session, &files).await
    };
    for maximum in [5, 55] {
        correct(maximum).await;
        let listed = in_other_ranges(&published, &administrator).await;
        assert_eq!(listed, marked_out_of(4, 50, maximum));
    }
    correct(50).await;
    let listed = corrected(&published, &administrator).await;
    assert_eq!(listed.len(), 1, "the essay alone is corrected: {listed:?}");
    assert_eq!(listed[0]["marks_in_other_ranges"], json!([]));
}

/// Of two essays, one has the marks of both markers, and the other that of one.
#[tokio::test]
async fn an_answer_with_the_first_of_two_marks_is_among_those_to_mark_again() {
    let marking = json!({ "markers": 2, "tolerance": 2, "resolution": "mean" });
    let published = essays_written(2, &essay_worth(10), &marking).await;
    let session = async |email_address: &str, role: Role| {
        published.staff_session(email_address, &[role]).await
    };
    let first = session("ani@example.org", Role::Marker).await;
    let second = session("budi@example.org", Role::Marker).await;
    let administrator = session("dewi@example.org", Role::Administrator).await;
    for marker in [&first, &first, &second] {
        let given = take_and_mark(&published, marker, &json!(4)).await;
        assert_eq!(given.status(), StatusCode::CREATED, "{}", given.text());
    }

    test_version(&published, &published.session, &essay_worth(8)).await;

    let listed = in_other_ranges(&published, &administrator).await;
    assert_eq!(listed, marked_out_of(2, 10, 8));
}

/// The whole test gains a time limit with its corrected scoring.
#[tokio::test]
async fn a_test_that_changed_more_than_its_scoring_is_listed_with_what_else_and_refused() {
    let published = Published::by_administrator((&content::files(), 1), &open_window()).await;
    let administrator = published.session.clone();
    let start = r#"<qti-test-part identifier="P1""#;
    let limited = format!(r#"<qti-time-limits max-time="600"/>{start}"#);
    let files = planets_with("test.xml", (start, &limited));
    let files = with_test(&files, |test| {
        test.replace(r#"normal-maximum="3""#, r#"normal-maximum="4""#)
    });
    let version = test_version(&published, &administrator, &files).await;

    let listed = corrected(&published, &administrator).await;
    let refused = rescore(&published, &administrator, &version).await;

    assert_eq!(listed.len(), 1, "{listed:?}");
    assert_eq!(listed[0]["differences"], json!([{ "kind": "time_limit" }]));
    let refused = refused.json_with(StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused["errors"][0]["field"], "/test_version", "{refused}");
}

/// The kernel deletes the events of the rescoring before the assessment
/// platform reads them.
///
/// platform/operations#Rescoring ended in an event deleted before it is read
/// platform/rescoring#End the assessment platform has not read
#[tokio::test]
async fn the_version_that_scores_an_examination_is_learnt_after_its_events_are_deleted() {
    let proxy = RecordingProxy::start().await;
    let instance = Unserved::new(proxy.url().as_str()).await;
    let published = Published::on(instance, (&content::files(), 1), &open_window()).await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    // Whose erasure ends the read that waits.
    let of_none = crate::following::attempt_of_no_entry(&published).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let maximum = (r#"normal-maximum="3""#, r#"normal-maximum="4""#);
    let files = planets_with("test.xml", maximum);
    let version = test_version(&published, &administrator, &files).await;
    let kernel = &published.kernel;
    let page = hold_next_page(&proxy).await;
    let of_none = kernel.get_attempt(&of_none).await.expect("the attempt");
    kernel
        .erase_candidate(&of_none.candidate, "of-no-entry")
        .await
        .expect("the candidate is erased");
    page.arrived().await;
    let accepted = rescore(&published, &administrator, &version).await;
    assert_eq!(accepted.status(), StatusCode::ACCEPTED);
    let query = EventQuery::default();
    within(MADE_WITHIN, async || {
        let log = kernel.read_events(&query).await.expect("the log");
        log.data
            .iter()
            .any(|event| event.event_type == "delivery.rescored")
    })
    .await;
    let path = format!("/v1/examinations/{}", published.examination);
    let unread = published.instance.read(&path, &administrator).await;
    assert_eq!(
        unread["rescoring"],
        json!({ "attempts_rescored": 0, "attempts_skipped": 0, "attempts_remaining": 0 })
    );

    answer_deleted(&page, kernel).await;

    within(MADE_WITHIN, async || {
        let examination = published.instance.read(&path, &administrator).await;
        let ended = examination.get("rescoring").is_none();
        assert_eq!(ended, examination["scored_test_version"] == version);
        ended
    })
    .await;
    assert_eq!(scored_by(&published).await, [version]);
}
