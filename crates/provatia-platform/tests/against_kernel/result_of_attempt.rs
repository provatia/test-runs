//! The result of one attempt: its outcomes, its revisions, and, with the
//! scope that reads content, the candidate's responses, files, and
//! comments.

use provatia_kernel_client::{AttemptId, QtiValue, SuppliedScore, SupplyScores};
use provatia_platform::access::Role;
use reqwest::header::CONTENT_DISPOSITION;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::finding_content::passage_package;
use crate::instance::SendChecked;
use crate::release_at_completion::answer;
use crate::support::{
    Published, drawing_bytes, end, essay_package, essays_written, open_window, taken_attempt,
    the_attempt, with_document, written_and_drawn,
};

/// Supplies `score` for the item `key` of `attempt` to the kernel, as another
/// client of the tenant does.
pub(crate) async fn score(published: &Published, attempt: &AttemptId, key: &str, score: f64) {
    scored(published, attempt, (key, score), None).await;
}

/// As [`score`], and why, where it is a correction.
async fn scored(
    published: &Published,
    attempt: &AttemptId,
    (key, score): (&str, f64),
    explanation: Option<&str>,
) {
    published
        .kernel
        .supply_external_scores(
            attempt,
            &SupplyScores {
                scorer: "stf_01m9tjr2q8e4yv5s0w7n3xkc6b".to_owned(),
                explanation: explanation.map(str::to_owned),
                scores: vec![SuppliedScore {
                    key: Some(key.to_owned()),
                    outcome: "SCORE".to_owned().into(),
                    value: QtiValue(json!({ "base": { "float": score } })),
                }],
            },
            &format!("{key}-{score}"),
        )
        .await
        .expect("the kernel takes the score");
}

/// The item `key` of `result`.
fn item<'r>(result: &'r Value, key: &str) -> &'r Value {
    result["items"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|item| item["key"] == key)
        .unwrap_or_else(|| panic!("the result holds {key}"))
}

/// platform/results#Revisions after a correction
/// platform/results#Comment and file of a candidate
/// platform/results#Administrator reading a result
#[tokio::test]
async fn an_administrator_reads_the_revisions_the_responses_the_file_and_the_comment() {
    let published = written_and_drawn().await;
    let attempt = the_attempt(&published).await;
    let marker = published
        .staff_session("budi@example.org", &[Role::Marker])
        .await;
    let mark_item = async |item: &str, score: u32| -> String {
        let taken: Value = published.take_item(&marker, item).await.json();
        let response = taken["id"].as_str().expect("an identifier");
        let mark = json!({ "SCORE": score });
        let recorded = published.mark(&marker, response, &mark).await;
        assert_eq!(recorded.status(), StatusCode::CREATED);
        response.to_owned()
    };
    mark_item("DRAWING", 5).await;
    let essay = mark_item("ESSAY", 4).await;
    published.final_results(1).await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let correction = json!({ "outcome": "SCORE", "value": 3, "reason": "Rubric misread" });
    let corrected = published
        .instance
        .correct(&essay, &administrator, &correction)
        .await;
    assert_eq!(corrected.status(), StatusCode::CREATED);

    let result = published
        .instance
        .read(&format!("/v1/attempts/{attempt}/result"), &administrator)
        .await;

    assert_eq!(result["examination"], published.examination);
    assert_eq!(result["entry"], published.entry().to_string());
    assert_eq!(result["reference"], "2027-0001");
    assert_eq!(result["status"], "final");
    assert!(result.get("released_at").is_none(), "{result}");
    assert_eq!(
        result["outcomes"],
        json!([{ "identifier": "SCORE", "value": { "base": { "float": 8.0 } }, "maximum": 12.0 }])
    );
    let revisions: Vec<(&Value, &Value)> = result["revisions"]
        .as_array()
        .expect("the revisions")
        .iter()
        .map(|revision| (&revision["number"], &revision["kind"]))
        .collect();
    assert_eq!(
        revisions,
        [
            (&json!(1), &json!("completion")),
            (&json!(2), &json!("mark")),
            (&json!(3), &json!("mark")),
            (&json!(4), &json!("correction")),
        ]
    );
    assert_eq!(result["revisions"][0]["revised_at"], result["completed_at"]);
    let corrected = &result["revisions"][3];
    assert_eq!(corrected["response"], essay);
    let became = |before: f64, after: f64| {
        let [before, after] = [before, after].map(|value| json!({ "base": { "float": value } }));
        json!([{ "identifier": "SCORE", "before": before, "after": after }])
    };
    assert_eq!(
        (&corrected["given"], &corrected["changed"]),
        (&became(4.0, 3.0), &became(9.0, 8.0))
    );
    assert_eq!(result["candidate_outcomes"], result["outcomes"]);
    assert_eq!(
        (&result["test_title"], &result["test_version"]),
        (&json!("Mars examination"), &json!(1))
    );
    let essay = item(&result, "ESSAY");
    assert_eq!(essay["number"], 3);
    assert_eq!(
        essay["outcomes"]["SCORE"],
        json!({ "base": { "float": 3.0 } })
    );
    assert!(essay["duration"].is_number(), "{essay}");
    assert_eq!(
        essay["responses"]["RESPONSE"],
        json!({ "base": { "string": "Iron oxide in its dust" } })
    );
    assert_eq!(essay["comment"], "Check the dust");
    let drawing = item(&result, "DRAWING");
    assert!(drawing.get("comment").is_none(), "{drawing}");
    let file = &drawing["responses"]["RESPONSE"]["base"]["file"];
    assert_eq!(file["name"], "orbits.png");

    let download = published
        .instance
        .get(
            &format!(
                "/v1/attempts/{attempt}/files/{}",
                file["id"].as_str().expect("an identifier")
            ),
            &administrator,
        )
        .await;

    assert_eq!(download.status(), StatusCode::OK);
    assert_eq!(download.content_type(), "image/png");
    assert_eq!(download.headers()[CONTENT_DISPOSITION], "attachment");
    assert_eq!(download.body(), drawing_bytes());
}

/// platform/results#Score that rests on answers not marked
/// platform/results#Essay not marked among the items
/// platform/results#Platform credential without the content
/// platform/results#Result without the content scope
#[tokio::test]
async fn a_credential_without_the_content_scope_reads_no_response_file_or_comment() {
    let published = written_and_drawn().await;
    let attempt = the_attempt(&published).await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let issued = published
        .instance
        .platform_credential(&administrator, &["results:read"])
        .await;
    let secret = issued["secret"].as_str().expect("a secret");
    let path = format!("/v1/attempts/{attempt}/result");
    let whole = published.instance.read(&path, &administrator).await;

    let answer = published
        .instance
        .request(Method::GET, &path)
        .bearer_auth(secret)
        .send_checked()
        .await;

    assert_eq!(answer.status(), StatusCode::OK);
    let mut without = whole.clone();
    for item in without["items"].as_array_mut().expect("the items") {
        let item = item.as_object_mut().expect("an item");
        for member in [
            "title",
            "chosen_labels",
            "correct_labels",
            "correct_responses",
            "responses",
            "comment",
            "marks",
        ] {
            item.remove(member);
        }
    }
    assert_eq!(answer.json::<Value>(), without);
    assert_eq!(without["status"], "awaiting_marking");
    // The kernel counts each score awaited as 0, which nobody reads.
    let awaited = json!([{ "identifier": "SCORE", "maximum": 12.0 }]);
    assert_eq!(without["candidate_outcomes"], awaited);
    assert_eq!(without["outcomes"], awaited);
    let essay = item(&without, "ESSAY");
    assert_eq!(
        (&essay["maximum"], &essay["outcomes"]),
        (&json!(5.0), &json!({}))
    );
    assert_eq!(
        item(&without, "MOONS")["outcomes"]["SCORE"]["base"]["float"],
        0.0
    );
}

/// platform/results#Question never opened
/// platform/results#Results role before and after the close
/// platform/audit#Answers of a result read
#[tokio::test]
async fn the_results_role_reads_the_answers_of_a_result_once_no_candidate_can_meet_them() {
    let files = provatia_service_testing::content::files();
    let published = Published::by_administrator((&files, 1), &open_window()).await;
    let entry_token = published.started(published.entry()).await;
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    answer(&token, &attempt, "I1", "ChoiceA").await;
    end(&token, &attempt).await;
    published.final_results(1).await;
    let staff = published
        .staff_session("tuti@example.org", &[Role::Results])
        .await;
    let instance = &published.instance;
    let path = format!("/v1/attempts/{attempt}/result");
    let question = format!("{path}/items/I1");

    let open = instance.read(&path, &staff).await;
    let refused = instance.get(&question, &staff).await;

    let of_each = |result: &Value, member: &str| -> Vec<Value> {
        let items = result["items"].as_array().expect("the items");
        items.iter().map(|item| item[member].clone()).collect()
    };
    assert_eq!(of_each(&open, "number"), [1, 2, 3]);
    assert_eq!(of_each(&open, "opened"), [true, false, false]);
    assert_eq!(of_each(&open, "correct"), [false, false, false]);
    assert_eq!(open["items"][0].get("correct_responses"), None, "{open}");
    assert_eq!(open["items"][0].get("title"), None, "{open}");
    assert_eq!(refused.status(), StatusCode::CONFLICT);
    assert_eq!(refused.json::<Value>()["code"], "examination_not_closed");

    assert_eq!(published.close().await.status(), StatusCode::OK);
    let closed = instance.read(&path, &staff).await;
    let asked = instance.read(&question, &staff).await;

    let first = &closed["items"][0];
    assert_eq!(
        (&first["responses"], &first["correct_responses"]),
        (
            &json!({ "RESPONSE": { "base": { "identifier": "ChoiceA" } } }),
            &json!({ "RESPONSE": { "base": { "identifier": "ChoiceB" } } })
        )
    );
    assert_eq!(closed["items"][1].get("correct_responses"), None);
    let markup = asked["markup"].as_str().expect("the question");
    assert!(markup.contains("qti-simple-choice"), "{markup}");
    assert!(!markup.contains("qti-correct-response"), "{markup}");
    let item = first["item"].as_str().expect("the item");
    let bank = instance.get(&format!("/v1/content/{item}"), &staff).await;
    assert_eq!(bank.status(), StatusCode::FORBIDDEN);
    let read = instance
        .read("/v1/audit-records?action=content.read", &published.session)
        .await;
    let mut read: Vec<&str> = (read["data"].as_array().expect("the records").iter())
        .filter_map(|record| record["resource"].as_str())
        .map(|resource| &resource[..4])
        .collect();
    read.sort_unstable();
    assert_eq!(read, ["itm_", "tst_"]);
}

#[tokio::test]
async fn an_attempt_in_progress_has_no_result() {
    let published = Published::with_entries(1).await;
    let entry_token = published.enter(published.entry()).await;
    assert_eq!(
        published.admit(published.entry()).await.status(),
        StatusCode::OK
    );
    let (_, attempt) = taken_attempt(&published, &entry_token).await;
    let attempt = attempt.as_str();
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;

    let refused = published
        .instance
        .get(&format!("/v1/attempts/{attempt}/result"), &administrator)
        .await;

    assert_eq!(refused.status(), StatusCode::NOT_FOUND);
    assert_eq!(refused.json::<Value>()["code"], "not_found");
}

/// platform/results#Question as it was asked
#[tokio::test]
async fn an_item_of_a_result_is_read_with_the_passage_it_was_asked_about() {
    let content = (&passage_package()[..], 1);
    let published = Published::by_administrator(content, &open_window()).await;
    let entry_token = published.started(published.entry()).await;
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    provatia_kernel_testing::move_to_item(&token, &attempt, "I1").await;
    end(&token, &attempt).await;
    published.completed(1).await;

    let path = format!("/v1/attempts/{attempt}/result/items/I1");
    let item = published.instance.read(&path, &published.session).await;

    let stimuli = item["stimuli"].as_array().expect("the passages");
    assert_eq!(stimuli.len(), 1, "{item}");
    assert_eq!(stimuli[0]["identifier"], "passage");
    let markup = stimuli[0]["markup"].as_str().expect("the passage");
    assert!(
        markup.contains("Mars orbits the Sun in 687 days."),
        "{markup}"
    );
}

/// platform/results#Question as it was asked
#[tokio::test]
async fn an_item_of_a_result_is_read_as_it_was_asked_and_answered_with_its_greatest_score() {
    let published = written_and_drawn().await;
    let attempt = the_attempt(&published).await;
    score(&published, &attempt, "ESSAY", 4.0).await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let path = |key: &str| format!("/v1/attempts/{attempt}/result/items/{key}");

    let essay = published
        .instance
        .read(&path("ESSAY"), &administrator)
        .await;

    assert_eq!(essay["title"], "Red planet, essay");
    let markup = essay["markup"].as_str().expect("the item");
    assert!(markup.contains("Why is Mars red?"), "{markup}");
    assert!(
        markup.contains("Give 5 for rust, or iron oxide"),
        "{markup}"
    );
    assert_eq!(
        essay["responses"]["RESPONSE"],
        json!({ "base": { "string": "Iron oxide in its dust" } })
    );
    let scored = essay["outcomes"]
        .as_array()
        .expect("the outcomes")
        .iter()
        .find(|outcome| outcome["identifier"] == "SCORE");
    assert_eq!(
        scored,
        Some(
            &json!({ "identifier": "SCORE", "value": { "base": { "float": 4.0 } }, "maximum": 5.0 })
        )
    );

    let issued = published
        .instance
        .platform_credential(&administrator, &["results:read"])
        .await;
    let without_content = published
        .instance
        .request(Method::GET, &path("ESSAY"))
        .bearer_auth(issued["secret"].as_str().expect("a secret"))
        .send_checked()
        .await;
    assert_eq!(without_content.status(), StatusCode::FORBIDDEN);
    assert_eq!(without_content.json::<Value>()["code"], "missing_scope");
    let unknown = published.instance.get(&path("RINGS"), &administrator).await;
    assert_eq!(unknown.status(), StatusCode::NOT_FOUND);
    assert_eq!(unknown.json::<Value>()["code"], "not_found");
}

/// The essay package whose essay has as `SCORE` the sum of what a person gives
/// for `CONTENT` and for `LANGUAGE`.
fn essay_of_two_criteria() -> Vec<(String, Vec<u8>)> {
    let given = |outcome: &str, maximum: u8| {
        format!(
            r#"<qti-outcome-declaration identifier="{outcome}" cardinality="single" base-type="float" external-scored="human" normal-minimum="0" normal-maximum="{maximum}"/>"#
        )
    };
    let sum = r#"<qti-response-processing><qti-set-outcome-value identifier="SCORE"><qti-sum>
      <qti-variable identifier="CONTENT"/><qti-variable identifier="LANGUAGE"/>
    </qti-sum></qti-set-outcome-value></qti-response-processing>"#;
    with_document(&essay_package(), "items/essay.xml", |essay| {
        essay
            .replace(r#" external-scored="human""#, "")
            .replace(
                "<qti-item-body>",
                &format!(
                    "{}{}<qti-item-body>",
                    given("CONTENT", 3),
                    given("LANGUAGE", 2)
                ),
            )
            .replace("</qti-item-body>", &format!("</qti-item-body>{sum}"))
    })
}

/// platform/results#Essay of two criteria
#[tokio::test]
async fn an_essay_of_two_criteria_has_no_score_until_both_are_given() {
    let files = essay_of_two_criteria();
    let published = essays_written(1, &files, &json!({ "markers": 1 })).await;
    let attempt = the_attempt(&published).await;
    let session = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    // Its score in the result, and read alone.
    let scores = async || {
        let path = format!("/v1/attempts/{attempt}/result");
        let result = published.instance.read(&path, &session).await;
        let items = result["items"].as_array().expect("the items");
        let listed = items.iter().find(|item| item["key"] == "ESSAY");
        let alone = published
            .instance
            .read(&format!("{path}/items/ESSAY"), &session)
            .await;
        let alone = alone["outcomes"].as_array().expect("the outcomes");
        let alone = alone.iter().find(|held| held["identifier"] == "SCORE");
        json!([
            listed.expect("the essay")["outcomes"].get("SCORE"),
            alone.expect("its score").get("value"),
        ])
    };

    assert_eq!(scores().await, json!([null, null]));

    let marker = published
        .staff_session("budi@example.org", &[Role::Marker])
        .await;
    let taken: Value = published.take_item(&marker, "ESSAY").await.json();
    let response = taken["id"].as_str().expect("an identifier");
    let given = json!({ "CONTENT": 2, "LANGUAGE": 1 });
    let answer = published.mark(&marker, response, &given).await;
    assert_eq!(answer.status(), StatusCode::CREATED, "{}", answer.text());

    let score = json!({ "base": { "float": 3.0 } });
    assert_eq!(scores().await, json!([score, score]));
}
