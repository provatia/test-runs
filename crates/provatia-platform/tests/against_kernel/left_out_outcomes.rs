//! A test outcome given from outside the test: the ability an adaptive test
//! declares and its CAT engine never reports. The result says so, no release
//! takes it, and staff give it, change it, or do without it, which the
//! result's revisions tell.

use std::time::Duration;

use provatia_kernel_client::{QtiValue, SuppliedScore, SupplyScores};
use provatia_kernel_testing::recording::RecordingProxy;
use provatia_kernel_testing::send_as_candidate;
use provatia_platform::access::Role;
use provatia_test_cat_engine::{CLIENT_SECRET, TestCatEngine};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::Answer;
use crate::publications::{Draft, credentials};
use crate::release_at_completion::{answer, read_results, started};
use crate::rescoring::rescore;
use crate::result_of_attempt::score;
use crate::support::{
    Published, adaptive_package, end, import_package, the_attempt, within, work_due,
};

/// The adaptive package of `engine`, which reports no outcome, with the
/// test outcomes `declared`, as QTI, in place of its own, and the outcome
/// processing `processing`, if any.
fn package(engine: &TestCatEngine, declared: &str, processing: &str) -> Vec<(String, Vec<u8>)> {
    adaptive_package(engine)
        .into_iter()
        .map(|(path, bytes)| {
            let edited = match path.as_str() {
                "test.xml" => {
                    let test = String::from_utf8(bytes).expect("the test is UTF-8");
                    let start = test.find("<qti-outcome-declaration").expect("an outcome");
                    let end = test.find("<qti-test-part").expect("a test part");
                    let part = "</qti-test-part>";
                    let parts = test[end..].replace(part, &format!("{part}{processing}"));
                    format!("{}{declared}{parts}", &test[..start]).into_bytes()
                }
                "cat/S1.json" => {
                    let mut settings: Value = serde_json::from_slice(&bytes).expect("settings");
                    settings["outcomes"] = json!([]);
                    settings.to_string().into_bytes()
                }
                _ => bytes,
            };
            (path, edited)
        })
        .collect()
}

/// The declaration of `THETA`, from -4 to 4, which a CAT engine sets, and of
/// `SCORE`.
const ABILITY: &str = r#"<qti-outcome-declaration identifier="THETA" cardinality="single" base-type="float" external-scored="externalMachine" interpretation="Ability" normal-minimum="-4" normal-maximum="4"/><qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>"#;

/// The item of the adaptive sample that a candidate is given first.
const FIRST_ITEM: &str = "items/nearest.xml";

/// The declaration of a level in words, which a CAT engine sets.
const LEVEL: &str = r#"<qti-outcome-declaration identifier="LEVEL" cardinality="single" base-type="identifier" external-scored="externalMachine"/>"#;

/// The declarations of `SKD`, of 550, which comes from outside the test, of
/// `SKB`, which is 25 of 500, and of `FINAL`, which candidates read.
const TWO_SCORES: &str = r#"<qti-outcome-declaration identifier="SKD" cardinality="single" base-type="float" external-scored="externalMachine" interpretation="SKD score" normal-minimum="0" normal-maximum="550"/><qti-outcome-declaration identifier="SKB" cardinality="single" base-type="float" normal-maximum="500"><qti-default-value><qti-value>25</qti-value></qti-default-value></qti-outcome-declaration><qti-outcome-declaration identifier="FINAL" cardinality="single" base-type="float" view="candidate" interpretation="Final score" normal-maximum="100"/>"#;

/// The processing that counts `SKD` for 40 of the 100 of `FINAL`, and `SKB`
/// for 60.
const WEIGHTED: &str = r#"<qti-outcome-processing><qti-set-outcome-value identifier="FINAL"><qti-sum><qti-divide><qti-product><qti-variable identifier="SKD"/><qti-base-value base-type="float">40</qti-base-value></qti-product><qti-base-value base-type="float">550</qti-base-value></qti-divide><qti-divide><qti-product><qti-variable identifier="SKB"/><qti-base-value base-type="float">60</qti-base-value></qti-product><qti-base-value base-type="float">500</qti-base-value></qti-divide></qti-sum></qti-set-outcome-value></qti-outcome-processing>"#;

/// A closed examination of an adaptive test that declares `declared`, with
/// the outcome processing `processing`, whose one attempt the close ended
/// before its engine reported any outcome.
async fn without(declared: &str, processing: &str) -> (Published, String) {
    let kernel_url = provatia_kernel_testing::kernel_url();
    without_through(kernel_url.as_str(), declared, processing).await
}

/// As [`without`], on an instance that reaches the kernel at `kernel_url`, as
/// through a proxy.
async fn without_through(
    kernel_url: &str,
    declared: &str,
    processing: &str,
) -> (Published, String) {
    let engine = TestCatEngine::start().await;
    let draft = Draft::through(kernel_url, &package(&engine, declared, processing)).await;
    let published = draft
        .published_with(&credentials(&engine, CLIENT_SECRET))
        .await;
    published.started(published.entry()).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    published.completed(1).await;
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    (published, administrator)
}

/// As [`without_through`] of [`ABILITY`], with a first question, `A1`, that the
/// candidate answered and a person scores.
async fn awaiting_a_mark_through(kernel_url: &str) -> Published {
    let engine = TestCatEngine::start().await;
    let mut files = package(&engine, ABILITY, "");
    let question = files
        .iter_mut()
        .find(|(path, _)| path == "items/nearest.xml");
    let (_, item) = question.expect("the first question");
    let scored = r#"identifier="SCORE" external-scored="human""#;
    *item = String::from_utf8_lossy(item)
        .replace(r#"identifier="SCORE""#, scored)
        .into_bytes();
    let published = Draft::through(kernel_url, &files)
        .await
        .published_with(&credentials(&engine, CLIENT_SECRET))
        .await;
    let (_, token, attempt) = started(&published, 0).await;
    presented(&token, &attempt, "A1").await;
    answer(&token, &attempt, "A1", "ChoiceA").await;
    end(&token, &attempt).await;
    published.completed(1).await;
    published
}

/// Returns once the candidate of `attempt`, who holds `token`, is at the
/// question `item`, for which the attempt waits until the engine names it.
pub(crate) async fn presented(token: &str, attempt: &str, item: &str) {
    let path = ["v1", "attempts", attempt, "state"];
    within(Duration::from_secs(30), async || {
        send_as_candidate(token, Method::GET, &path, None).await["position"] == item
    })
    .await;
}

/// The result of the one attempt of `published`.
async fn result(published: &Published, administrator: &str) -> Value {
    let attempt = the_attempt(published).await;
    let path = format!("/v1/attempts/{attempt}/result");
    published.instance.read(&path, administrator).await
}

/// The answer to `session` giving `outcome` of the one attempt `value`.
async fn give(published: &Published, session: &str, outcome: &str, value: &Value) -> Answer {
    send(published, session, outcome, &json!({ "value": value })).await
}

/// The answer to `session` sending `body` to give `outcome` of the one
/// attempt, made on its result as it is read now.
async fn send(published: &Published, session: &str, outcome: &str, body: &Value) -> Answer {
    let attempt = the_attempt(published).await;
    let result = format!("/v1/attempts/{attempt}/result");
    let tag = published.instance.tag_of(&result, session).await;
    let path = format!("{result}/outcomes/{outcome}");
    published
        .instance
        .replace((Method::PUT, &path), session, tag.as_deref(), body)
        .await
}

/// The outcomes the audit trail says the action `action` gave, as it names
/// them.
async fn recorded(published: &Published, action: &str) -> Vec<String> {
    sqlx::query_scalar("SELECT resource FROM audit_records WHERE action = $1")
        .bind(action)
        .fetch_all(&published.instance.database.pool)
        .await
        .expect("the audit trail")
}

/// platform/cohort-scoring#Ability a CAT engine reports
/// platform/results#Engine that reports no ability
/// platform/results#Ability given by an administrator
/// platform/results#Released score changed without a reason
#[tokio::test]
async fn an_ability_the_engine_left_out_holds_the_release_back_until_staff_give_it() {
    let (published, administrator) = without(ABILITY, "").await;
    let left_out = result(&published, &administrator).await;
    assert_eq!(left_out["status"], "awaiting_outcome", "{left_out}");
    assert_eq!(
        left_out["engine_outcomes"],
        json!([{ "identifier": "THETA", "label": "Ability", "number_type": "float",
                 "minimum": -4.0, "maximum": 4.0, "awaited": true, "outdated": false }])
    );
    let released: Value = published.release(&administrator, None).await.json();
    assert_eq!(
        released["not_released"][0]["reason"], "result_not_final",
        "{released}"
    );

    let given = give(&published, &administrator, "THETA", &json!(0.7)).await;
    assert_eq!(given.status(), StatusCode::OK, "{}", given.text());

    let settled = result(&published, &administrator).await;
    assert_eq!(settled["status"], "final", "{settled}");
    // Named still, so that a value given wrongly is put right.
    assert_eq!(settled["engine_outcomes"][0]["identifier"], "THETA");
    assert_eq!(settled["engine_outcomes"][0]["awaited"], false);
    assert_eq!(settled["revisions"].as_array().map(Vec::len), Some(2));
    let again = give(&published, &administrator, "THETA", &json!(0.7)).await;
    assert_eq!(again.status(), StatusCode::OK);
    let unchanged = result(&published, &administrator).await;
    assert_eq!(unchanged["revisions"], settled["revisions"]);
    let ability = format!("{}/outcomes/THETA", the_attempt(&published).await);
    assert_eq!(recorded(&published, "outcome.supply").await, [ability]);
    let released: Value = published.release(&administrator, None).await.json();
    assert_eq!(released["not_released"], json!([]), "{released}");

    let unexplained = give(&published, &administrator, "THETA", &json!(0.9)).await;
    assert_eq!(unexplained.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(unexplained.json::<Value>()["errors"][0]["field"], "/reason");
    let again = give(&published, &administrator, "THETA", &json!(0.7)).await;
    assert_eq!(again.status(), StatusCode::OK);
    let unchanged = result(&published, &administrator).await;
    assert_eq!(unchanged["revisions"], settled["revisions"]);
    assert_eq!(recorded(&published, "outcome.supply").await.len(), 1);
}

/// platform/results#Two people give one ability at the same moment
#[tokio::test]
async fn of_two_abilities_given_at_once_one_is_taken_and_the_other_refused() {
    let proxy = RecordingProxy::start().await;
    let (published, administrator) = without_through(proxy.url().as_str(), ABILITY, "").await;
    let colleague = published
        .staff_session("budi@example.org", &[Role::Administrator])
        .await;
    let attempt = the_attempt(&published).await;
    let read = format!("/v1/attempts/{attempt}/result");
    let path = format!("{read}/outcomes/THETA");
    let tag = published.instance.tag_of(&read, &administrator).await;
    let give = async |session: &str, value: f64| {
        let (request, body) = ((Method::PUT, path.as_str()), json!({ "value": value }));
        published
            .instance
            .replace(request, session, tag.as_deref(), &body)
            .await
    };

    let sent = proxy.hold_change("/result/scores");
    let (late, taken) = tokio::join!(give(&administrator, 0.7), async {
        sent.arrived().await;
        let taken = give(&colleague, 0.9).await;
        sent.release();
        taken
    });
    let after = give(&administrator, 0.7).await;
    let again = give(&administrator, 0.9).await;

    assert_eq!(taken.status(), StatusCode::OK, "{}", taken.text());
    for refused in [late, after] {
        assert_eq!(refused.status(), StatusCode::PRECONDITION_FAILED);
        assert_eq!(refused.json::<Value>()["code"], "precondition_failed");
    }
    // What the result holds is given, whoever asks for it.
    assert_eq!(again.status(), StatusCode::OK, "{}", again.text());
    let settled = result(&published, &administrator).await;
    let revisions = settled["revisions"].as_array().expect("the revisions");
    assert_eq!(revisions.len(), 2, "{settled}");
    assert_eq!(
        revisions[1]["given"][0]["after"],
        json!({ "base": { "float": 0.9 } })
    );
    assert_eq!(recorded(&published, "outcome.supply").await.len(), 1);
    let asked: i64 = sqlx::query_scalar("SELECT count(*) FROM unconfirmed_records")
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("what was asked of the kernel");
    assert_eq!(asked, 0);
}

/// platform/results#Ability given while a mark is taken
/// platform/results#Two abilities given while a mark is taken
#[tokio::test]
async fn an_ability_given_while_a_mark_is_taken_replaces_none_but_the_one_it_was_given_on() {
    for (of_colleague, answered, held) in [
        (None, (StatusCode::OK, Value::Null), 0.7),
        (
            Some(0.9),
            (
                StatusCode::PRECONDITION_FAILED,
                json!("precondition_failed"),
            ),
            0.9,
        ),
    ] {
        let proxy = RecordingProxy::start().await;
        let published = awaiting_a_mark_through(proxy.url().as_str()).await;
        let [administrator, colleague] = [
            published
                .staff_session("ani@example.org", &[Role::Administrator])
                .await,
            published
                .staff_session("budi@example.org", &[Role::Administrator])
                .await,
        ];
        let attempt = the_attempt(&published).await;

        let sent = proxy.hold_change("/result/scores");
        let ability = json!(0.7);
        let given = give(&published, &administrator, "THETA", &ability);
        let (given, ()) = tokio::join!(given, async {
            sent.arrived().await;
            score(&published, &attempt, "A1", 1.0).await;
            if let Some(value) = of_colleague {
                let taken = give(&published, &colleague, "THETA", &json!(value)).await;
                assert_eq!(taken.status(), StatusCode::OK, "{}", taken.text());
            }
            sent.release();
        });

        let code = given.json::<Value>()["code"].clone();
        assert_eq!((given.status(), code), answered, "{}", given.text());
        let result = published.kernel.get_result_scores(&attempt).await;
        let result = result.expect("the result");
        // The end of the attempt, the mark, and one ability.
        assert_eq!(
            (result.test_outcomes["THETA"].number(), result.revision),
            (Some(held), 3)
        );
    }
}

/// platform/results#Final score before a score from elsewhere is given
#[tokio::test]
async fn a_score_nobody_gave_and_one_that_counts_it_have_no_value_in_a_result_or_a_list() {
    let (published, administrator) = without(TWO_SCORES, WEIGHTED).await;
    let list = format!("/v1/examinations/{}/results", published.examination);

    let read = result(&published, &administrator).await;
    let listed = published.instance.read(&list, &administrator).await;

    let outcomes = json!([
        { "identifier": "FINAL", "label": "Final score", "maximum": 100.0 },
        { "identifier": "SKB", "value": { "base": { "float": 25.0 } }, "maximum": 500.0 },
        { "identifier": "SKD", "label": "SKD score", "maximum": 550.0 },
    ]);
    assert_eq!(read["outcomes"], outcomes);
    assert_eq!(listed["data"][0]["attempts"][0]["outcomes"], outcomes);
}

/// platform/results#Score from elsewhere changed after the release
#[tokio::test]
async fn a_score_changed_after_the_release_is_a_revision_that_says_who_why_and_what_it_changed() {
    let (published, administrator) = without(TWO_SCORES, WEIGHTED).await;
    let me = published.instance.read("/v1/me", &administrator).await["id"].clone();
    let first = give(&published, &administrator, "SKD", &json!(350)).await;
    assert_eq!(first.status(), StatusCode::OK, "{}", first.text());
    published.release(&administrator, None).await;

    let reason = "Typed wrong: the announcement says 450";
    let body = json!({ "value": 450, "reason": reason });
    let changed = send(&published, &administrator, "SKD", &body).await;

    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    let mut result = result(&published, &administrator).await;
    let revisions = result["revisions"].as_array_mut().expect("the revisions");
    let mut finals = Vec::new();
    for revision in &mut *revisions {
        let time = revision
            .as_object_mut()
            .and_then(|it| it.remove("revised_at"));
        assert!(time.is_some_and(|time| time.is_string()), "{revision}");
        // The final score is a number computed in two steps.
        for changed in revision["changed"].as_array_mut().expect("a list") {
            let changed = changed.as_object_mut().expect("a change");
            for value in ["before", "after"].map(|name| changed.remove(name)) {
                let value = value.and_then(|value| value["base"]["float"].as_f64());
                finals.push(value.map(|value| (value * 1_000.0).round() / 1_000.0));
            }
        }
    }
    let float = |value: f64| json!({ "base": { "float": value } });
    let read = json!([{ "identifier": "FINAL", "label": "Final score" }]);
    assert_eq!(
        result["revisions"],
        json!([
            { "number": 1, "kind": "completion", "given": [], "annulled": [], "changed": [] },
            { "number": 2, "kind": "outcome_given", "given_by": me,
              "given": [{ "identifier": "SKD", "label": "SKD score", "after": float(350.0) }],
              "annulled": [], "changed": read },
            { "number": 3, "kind": "outcome_given", "given_by": me, "reason": reason,
              "given": [{ "identifier": "SKD", "label": "SKD score",
                          "before": float(350.0), "after": float(450.0) }],
              "annulled": [], "changed": read },
        ])
    );
    assert_eq!(finals, [None, Some(28.455), Some(28.455), Some(35.727)]);
    assert_eq!(
        published.told_of_results().await,
        [
            json!(["result.finalized", 1, 2]),
            json!(["result.revised", 1, 3])
        ]
    );
}

/// An examination of the adaptive sample as an author copies it, whose engine
/// `engine` set the ability of the one attempt by the answer `ChoiceA` to the
/// first question; and the session of an administrator.
async fn with_an_ability_of(engine: &TestCatEngine) -> (Published, String) {
    let draft = Draft::of(&adaptive_package(engine)).await;
    let published = draft
        .published_with(&credentials(engine, CLIENT_SECRET))
        .await;
    let (_, token, attempt) = started(&published, 0).await;
    let send = async |method: Method, path: &[&str], body: Option<Value>| {
        let path = [&["v1", "attempts", attempt.as_str()], path].concat();
        send_as_candidate(&token, method, &path, body).await
    };
    presented(&token, &attempt, "A1").await;
    let saved = answer(&token, &attempt, "A1", "ChoiceA").await;
    let submitted = json!({ "save": "submission-1", "revision": saved["revision"] });
    let submission = ["items", "A1", "submission"];
    send(Method::POST, &submission, Some(submitted)).await;
    let next = json!({ "save": "move-1", "from": "A1", "move": "next" });
    send(Method::POST, &["moves"], Some(next)).await;
    presented(&token, &attempt, "A2").await;
    end(&token, &attempt).await;
    published.completed(1).await;
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    (published, administrator)
}

/// Nothing is left for staff to give.
#[tokio::test]
async fn an_ability_the_engine_sets_makes_the_result_final() {
    let engine = TestCatEngine::start().await;
    let (published, administrator) = with_an_ability_of(&engine).await;

    let result = result(&published, &administrator).await;

    assert_eq!(result["status"], "final", "{result}");
    assert_eq!(result["engine_outcomes"][0]["identifier"], "THETA");
    assert_eq!(result["engine_outcomes"][0]["awaited"], false);
    let ability = result["outcomes"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|outcome| outcome["identifier"] == "THETA")
        .map(|outcome| &outcome["value"]);
    assert_eq!(ability, Some(&json!({ "base": { "float": 0.4 } })));
}

/// platform/rescoring#Key corrected in an adaptive test
#[tokio::test]
async fn an_ability_by_an_answer_scored_otherwise_since_is_outdated_until_it_is_given() {
    let engine = TestCatEngine::start().await;
    let (published, administrator) = with_an_ability_of(&engine).await;
    let instance = &published.instance;
    let examination = format!("/v1/examinations/{}", published.examination);
    // Whether the result says that its ability is outdated, whether the list
    // does of the attempt, and how many results the release counts so.
    let told = async || {
        let read = async |path: &str| {
            let path = format!("{examination}/{path}");
            instance.read(&path, &administrator).await
        };
        let result = result(&published, &administrator).await;
        let ability = &result["engine_outcomes"][0];
        assert_eq!(result["status"], "final", "{result}");
        json!([
            ability["outdated"],
            read("results").await["data"][0]["attempts"][0]["not_rescored"],
            read("release").await["not_rescored"],
        ])
    };
    assert_eq!(told().await, json!([false, false, 0]));

    let corrected: Vec<(String, Vec<u8>)> = adaptive_package(&engine)
        .into_iter()
        .map(|(path, bytes)| {
            if path != FIRST_ITEM {
                return (path, bytes);
            }
            let item = String::from_utf8(bytes).expect("the item is UTF-8");
            let [right, wrong] =
                ["A", "B"].map(|key| format!("<qti-value>Choice{key}</qti-value>"));
            assert!(item.contains(&right), "{item}");
            (path, item.replace(&right, &wrong).into_bytes())
        })
        .collect();
    let imported = import_package(instance, &published.session, &corrected).await;
    assert_eq!(imported.status(), StatusCode::CREATED);
    let path = format!("{examination}/corrected-content");
    let listed = instance.read(&path, &administrator).await;
    let item = &listed["data"][0];
    assert_eq!(item["leaves_engine_score"], true, "{listed}");
    let id = item["id"].as_str().expect("an item");
    let path = format!("{examination}/annulments/{id}");
    let annulment = instance.read(&path, &administrator).await;
    assert_eq!(annulment["leaves_engine_score"], true, "{annulment}");

    let version = json!({ "item": id, "version": item["version"] });
    rescore(&published, &administrator, &version).await;
    assert_eq!(told().await, json!([true, true, 1]));

    let same = give(&published, &administrator, "THETA", &json!(0.4)).await;
    assert_eq!(same.status(), StatusCode::OK, "{}", same.text());
    within(Duration::from_secs(30), || async {
        told().await == json!([false, false, 0])
    })
    .await;
}

/// platform/audit#Outcome whose answer was lost
#[tokio::test]
async fn an_outcome_the_kernel_took_whose_commit_was_lost_is_in_the_audit_trail() {
    let (published, administrator) = without(ABILITY, "").await;
    let instance = &published.instance;
    let read = format!("/v1/attempts/{}/result", the_attempt(&published).await);
    let tag = instance.tag_of(&read, &administrator).await;
    let (request, given) = (format!("{read}/outcomes/THETA"), json!({ "value": 0.7 }));
    let database = &instance.database;
    database.fail_commits_writing("audit_records").await;
    let failed = instance
        .replace(
            (Method::PUT, &request),
            &administrator,
            tag.as_deref(),
            &given,
        )
        .await;
    assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
    database.allow_commits_writing("audit_records").await;
    let taken = result(&published, &administrator).await;
    assert_eq!(taken["status"], "final", "{taken}");
    // As an examination that computes scores from what was given states some.
    sqlx::query(
        "UPDATE examinations SET cohort_scores = '[{\"method\": \"standardised\",
           \"source\": \"THETA\", \"mean\": 500, \"standard_deviation\": 100,
           \"target\": \"PU_STD\"}]'",
    )
    .execute(&database.pool)
    .await
    .expect("the cohort scores");
    sqlx::query("UPDATE unconfirmed_records SET recorded_at = recorded_at - interval '2 minutes'")
        .execute(&database.pool)
        .await
        .expect("the record of 2 minutes ago");
    work_due(&published.instance, "unconfirmed_records").await;

    within(Duration::from_secs(60), || async {
        recorded(&published, "outcome.supply_unconfirmed").await
            == [format!("{}/outcomes/THETA", the_attempt(&published).await)]
    })
    .await;
    let computed: i64 = sqlx::query_scalar("SELECT count(*) FROM cohort_computations")
        .fetch_one(&database.pool)
        .await
        .expect("the computations");
    assert_eq!(computed, 1);
}

/// platform/results#Result that goes without the ability
#[tokio::test]
async fn a_result_given_null_for_an_ability_is_final_without_it() {
    let (published, administrator) = without(ABILITY, "").await;

    let given = give(&published, &administrator, "THETA", &Value::Null).await;

    assert_eq!(given.status(), StatusCode::OK, "{}", given.text());
    let settled = result(&published, &administrator).await;
    assert_eq!(settled["status"], "final", "{settled}");
    let released: Value = published.release(&administrator, None).await.json();
    assert_eq!(released["not_released"], json!([]), "{released}");
}

/// platform/ranks#Ability that never came
/// platform/results-release#Score that never came
/// platform/score-reports#Report of a result without a score
#[tokio::test]
async fn a_result_without_its_ability_has_no_rank_and_no_report_and_says_that_it_has_no_score() {
    let scale = r#"<qti-outcome-declaration identifier="SCALE" cardinality="single" base-type="float" view="candidate" interpretation="Scale" normal-minimum="100" normal-maximum="900"/>"#;
    let scaled = r#"<qti-outcome-processing><qti-set-outcome-value identifier="SCALE"><qti-sum><qti-product><qti-variable identifier="THETA"/><qti-base-value base-type="float">100</qti-base-value></qti-product><qti-base-value base-type="float">500</qti-base-value></qti-sum></qti-set-outcome-value></qti-outcome-processing>"#;
    let engine = TestCatEngine::start().await;
    let files = package(&engine, &format!("{ABILITY}{scale}"), scaled);
    let published = Draft::entering(&files, 2)
        .await
        .published_with(&credentials(&engine, CLIENT_SECRET))
        .await;
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let settings = json!({
        "candidates_read": "score",
        "score_reports": true,
        "rank": {
            "outcomes": ["SCALE"],
            "shown_to_candidates": true,
            "cut": { "places": 2, "multiple": 1.0, "label": "2 places" },
        },
    });
    let path = format!("/v1/examinations/{}", published.examination);
    let changed = published
        .instance
        .patch(&path, &administrator, &settings)
        .await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    let mut tokens = Vec::new();
    for (entry, _) in &published.codes {
        tokens.push(published.started(*entry).await);
    }
    assert_eq!(published.close().await.status(), StatusCode::OK);
    published.completed(2).await;
    let results = format!("{path}/results");
    let listed = published.instance.read(&results, &administrator).await;
    for (place, value) in [json!(0.7), Value::Null].iter().enumerate() {
        let attempt = &listed["data"][place]["attempts"][0]["attempt"];
        let result = format!(
            "/v1/attempts/{}/result",
            attempt.as_str().expect("an attempt")
        );
        let tag = published.instance.tag_of(&result, &administrator).await;
        let given = published
            .instance
            .replace(
                (Method::PUT, &format!("{result}/outcomes/THETA")),
                &administrator,
                tag.as_deref(),
                &json!({ "value": value }),
            )
            .await;
        assert_eq!(given.status(), StatusCode::OK, "{}", given.text());
    }
    let released: Value = published.release(&administrator, None).await.json();
    assert_eq!(released["not_released"], json!([]), "{released}");
    let pool = &published.instance.database.pool;
    within(Duration::from_secs(60), async || {
        let due: i64 = sqlx::query_scalar("SELECT count(*) FROM due_reports")
            .fetch_one(pool)
            .await
            .expect("the reports to look at");
        due == 0
    })
    .await;

    let mut read = Vec::new();
    for token in &tokens {
        read.push(read_results(&published, token).await);
    }
    read.sort_by_key(|results| results["rank"].is_null());
    let [scored, without] = read.as_slice() else {
        panic!("two results");
    };
    assert_eq!(scored["rank"]["rank"], 1, "{scored}");
    assert_eq!(scored["rank"]["ranked"], 1, "{scored}");
    assert_eq!(scored["rank"]["cut"]["within"], true, "{scored}");
    assert_eq!(without["rank_to_come"], false, "{without}");
    let result = &without["results"][0];
    assert_eq!(
        result["outcomes"],
        json!([{ "identifier": "SCALE", "label": "Scale", "value": { "base": null },
                 "minimum": 100.0, "maximum": 900.0 }])
    );
    assert_eq!(result["report_absence"], "no_score", "{result}");
    let reports: i64 = sqlx::query_scalar("SELECT count(*) FROM score_reports")
        .fetch_one(pool)
        .await
        .expect("the reports");
    assert_eq!(reports, 1);
}

/// An outcome that is no number, which an engine set, is taken away as one of
/// a number is.
#[tokio::test]
async fn a_result_given_null_for_a_text_the_engine_set_goes_without_it() {
    let (published, administrator) = without(LEVEL, "").await;
    let level = json!({ "base": { "identifier": "B2" } });
    // As the CAT engine that sets it would have the kernel hold it.
    published
        .kernel
        .supply_external_scores(
            &the_attempt(&published).await,
            &SupplyScores {
                scorer: "engine".to_owned(),
                explanation: None,
                scores: vec![SuppliedScore {
                    key: None,
                    outcome: "LEVEL".to_owned().into(),
                    value: QtiValue(level.clone()),
                }],
            },
            "engine-level",
        )
        .await
        .expect("the kernel takes the level");
    let held = async || {
        let result = result(&published, &administrator).await;
        result["outcomes"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|outcome| outcome["identifier"] == "LEVEL")
            .map(|outcome| outcome["value"].clone())
    };
    assert_eq!(held().await, Some(level));

    let given = give(&published, &administrator, "LEVEL", &Value::Null).await;

    assert_eq!(given.status(), StatusCode::OK, "{}", given.text());
    assert_eq!(held().await, Some(json!({ "base": null })));
}

/// platform/results#Outcome the test computes
#[tokio::test]
async fn an_outcome_is_given_by_who_releases_results_within_its_range_and_no_other_is() {
    let (published, administrator) = without(ABILITY, "").await;

    let computed = give(&published, &administrator, "SCORE", &json!(5)).await;
    assert_eq!(computed.status(), StatusCode::NOT_FOUND);
    for value in [json!(4.5), json!("high"), json!([1])] {
        let refused = give(&published, &administrator, "THETA", &value).await;
        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(refused.json::<Value>()["errors"][0]["field"], "/value");
    }
    let invigilator = give(&published, &published.session, "THETA", &json!(1)).await;
    assert_eq!(invigilator.status(), StatusCode::FORBIDDEN);

    assert_eq!(
        result(&published, &administrator).await["status"],
        "awaiting_outcome"
    );
    assert_eq!(
        recorded(&published, "outcome.supply").await,
        Vec::<String>::new()
    );
}

/// platform/cohort-scoring#Human outcome of an adaptive test
#[tokio::test]
async fn an_adaptive_test_with_an_outcome_a_person_scores_is_refused_naming_it() {
    let engine = TestCatEngine::start().await;
    let declared = r#"<qti-outcome-declaration identifier="INTERVIEW" cardinality="single" base-type="float" external-scored="human"/>"#;
    let draft = Draft::of(&package(&engine, declared, "")).await;

    let refused = draft
        .publish_with(&credentials(&engine, CLIENT_SECRET))
        .await;

    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let detail = refused.json::<Value>()["errors"][0]["detail"].to_string();
    assert!(detail.contains("INTERVIEW"), "{detail}");
}
