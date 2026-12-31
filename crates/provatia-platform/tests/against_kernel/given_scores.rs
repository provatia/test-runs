//! Scores that come from elsewhere, as that of an earlier stage: held by an
//! entry, and part of the results of its attempts.

use std::time::Duration;

use provatia_kernel_testing::recording::RecordingProxy;
use provatia_platform::access::Role;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::{Answer, Instance, SendChecked};
use crate::release_at_completion::{answer, read_results, started};
use crate::score_reports::{all_checked, issued, look_up, reports_once};
use crate::support::{
    Published, Unserved, end, examination_of, examination_with_entries, import_package,
    open_window, organization_of, overtaken_by, publish, second_stage_package, signed_in,
    the_attempt, within, work_due,
};

/// An examination of a second stage with one entry, conducted by an
/// administrator, that releases each result as its attempt ends.
async fn second_stage(kernel_url: &str) -> Published {
    second_stage_of(kernel_url, &released_at_completion()).await
}

/// The members of an examination open now that releases each result as its
/// attempt ends.
fn released_at_completion() -> Value {
    let mut members = open_window();
    members["results_released"] = json!("at_completion");
    members["candidates_read"] = json!("score");
    members
}

/// As [`second_stage`], of the members `members`.
async fn second_stage_of(kernel_url: &str, members: &Value) -> Published {
    Published::as_staff(
        Unserved::new(kernel_url).await,
        (&second_stage_package(), 1),
        members,
        &[Role::Administrator],
    )
    .await
}

/// Takes the one attempt of `published` to its end with `SCORE` 25, and
/// returns the entry token.
async fn taken(published: &Published) -> String {
    let (entry_token, token, attempt) = started(published, 0).await;
    answer(&token, &attempt, "I1", "ChoiceB").await;
    end(&token, &attempt).await;
    published.completed(1).await;
    entry_token
}

/// The answer to `session` giving the entry at `entry`, as it is read now, the
/// score `outcome`, as `given` states it.
pub(crate) async fn give(
    instance: &Instance,
    session: &str,
    (entry, outcome): (&str, &str),
    given: Value,
) -> Answer {
    let tag = instance.tag_of(entry, session).await;
    let path = format!("{entry}/outcomes/{outcome}");
    instance
        .replace((Method::PUT, &path), session, tag.as_deref(), &given)
        .await
}

/// The answer to the administrator of `published` giving its entry the score
/// `SKD` as `given` states it.
async fn give_skd(published: &Published, given: Value) -> Answer {
    let entry = format!(
        "/v1/examinations/{}/entries/{}",
        published.examination,
        published.entry()
    );
    give(
        &published.instance,
        &published.session,
        (&entry, "SKD"),
        given,
    )
    .await
}

/// The status of the result of the one attempt of `published`, and the final
/// score in it, to 3 decimals.
async fn result(published: &Published) -> (String, Option<f64>) {
    let path = format!("/v1/attempts/{}/result", the_attempt(published).await);
    let result = published.instance.read(&path, &published.session).await;
    (
        result["status"].as_str().expect("a status").to_owned(),
        final_score(&result),
    )
}

/// The final score among the outcomes of `result`, to 3 decimals.
fn final_score(result: &Value) -> Option<f64> {
    let outcomes = result["outcomes"].as_array().expect("the outcomes");
    let score = outcomes
        .iter()
        .find(|outcome| outcome["identifier"] == "NILAI_AKHIR")?;
    Some((score["value"]["base"]["float"].as_f64()? * 1_000.0).round() / 1_000.0)
}

/// platform/entries#Final score over two stages
#[tokio::test]
async fn a_result_released_as_the_attempt_ends_holds_the_score_of_the_earlier_stage() {
    let published = second_stage(provatia_kernel_testing::kernel_url().as_str()).await;
    let given = give_skd(&published, json!({ "value": 400 })).await;
    assert_eq!(given.status(), StatusCode::OK, "{}", given.text());

    let entry_token = taken(&published).await;

    let read = read_results(&published, &entry_token).await;
    assert_eq!(read["results"][0]["status"], "final", "{read}");
    assert_eq!(final_score(&read["results"][0]), Some(32.091), "{read}");
}

/// The status and the outcomes of the one attempt of `published`, as its
/// results are exported.
async fn exported(published: &Published) -> [String; 4] {
    let path = format!("/v1/examinations/{}/results/export", published.examination);
    let export = published.instance.get(&path, &published.session).await;
    let rows = export.columns(["status", "SCORE", "SKD", "NILAI_AKHIR"]);
    rows.into_iter().next().expect("a row")
}

/// platform/entries#Score that arrives after the test
/// platform/entries#Score put right after the release
/// platform/results#Candidate without the score of an earlier stage
/// platform/results#Score from elsewhere changed after the release
/// platform/results-release#Score from elsewhere still to come
/// platform/events#Score from elsewhere changed after the release
#[tokio::test]
async fn a_score_given_after_the_test_completes_the_result_and_another_with_its_reason_corrects_it()
{
    let published = second_stage(provatia_kernel_testing::kernel_url().as_str()).await;
    let me = published.instance.read("/v1/me", &published.session).await["id"].clone();
    let entry_token = taken(&published).await;
    let awaited = result(&published).await;
    let without = exported(&published).await;
    let to_come = read_results(&published, &entry_token).await;

    let first = give_skd(&published, json!({ "value": 350 })).await;
    let settled = result(&published).await;
    let with = exported(&published).await;
    let unexplained = give_skd(&published, json!({ "value": 450 })).await;
    let explained = give_skd(&published, json!({ "value": 450, "reason": "Mistyped" })).await;

    assert_eq!(awaited.0, "awaiting_outcome");
    assert_eq!(without, ["awaiting_outcome", "25.0", "", ""]);
    assert_eq!(to_come["results"][0]["status"], "awaiting_outcome");
    assert_eq!(
        to_come["results"][0]["outcomes"],
        json!([{ "identifier": "NILAI_AKHIR", "label": "NILAI_AKHIR" }])
    );
    assert_eq!(first.status(), StatusCode::OK, "{}", first.text());
    assert_eq!(with[..3], ["final", "25.0", "350.0"]);
    assert!(with[3].starts_with("28.45"), "{with:?}");
    assert_eq!(settled, ("final".to_owned(), Some(28.455)));
    assert_eq!(unexplained.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(unexplained.json::<Value>()["errors"][0]["field"], "/reason");
    assert_eq!(explained.status(), StatusCode::OK, "{}", explained.text());
    let read = read_results(&published, &entry_token).await;
    assert_eq!(final_score(&read["results"][0]), Some(35.727), "{read}");
    let path = format!("/v1/attempts/{}/result", the_attempt(&published).await);
    let told = published.instance.read(&path, &published.session).await;
    let last = told["revisions"].as_array().and_then(|told| told.last());
    let float = |value: f64| json!({ "base": { "float": value } });
    assert_eq!(
        last.map(|last| json!([
            last["kind"],
            last["given_by"],
            last["reason"],
            last["given"]
        ])),
        Some(json!(["outcome_given", me, "Mistyped", [
            { "identifier": "SKD", "label": "Nilai SKD", "before": float(350.0), "after": float(450.0) },
        ]])),
        "{told}"
    );
    assert_eq!(told["engine_outcomes"], json!([]));
    assert_eq!(
        published.told_of_results().await,
        [
            json!(["result.finalized", 1, 2]),
            json!(["result.revised", 1, 3])
        ]
    );
}

/// platform/results#Two people give an entry one score
/// platform/results#Score of a program that has not read the entry
/// platform/results#Score sent again after a lost answer
#[tokio::test]
async fn a_score_given_on_an_entry_read_before_another_gave_it_one_is_refused() {
    let (instance, rina, _) = signed_in(&[Role::Administrator]).await;
    let examination = examination_with_entries(
        &instance,
        &rina,
        (&second_stage_package(), 1),
        &open_window(),
    )
    .await;
    let organization = organization_of(&instance).await;
    let budi = instance
        .staff_session(organization, "budi@example.org", &[Role::Administrator])
        .await;
    let entries = format!("/v1/examinations/{examination}/entries");
    let listed = instance.read(&entries, &rina).await;
    let entry = format!(
        "{entries}/{}",
        listed["data"][0]["id"].as_str().expect("an entry")
    );
    let path = format!("{entry}/outcomes/SKD");
    let send = async |session: &str, tag: Option<&str>, value: u16| {
        let request = (Method::PUT, path.as_str());
        let answer = instance
            .replace(request, session, tag, &json!({ "value": value }))
            .await;
        let problem = answer.json::<Value>()["code"].clone();
        let held = instance.read(&entry, session).await["outcomes"]["SKD"].clone();
        (answer.status().as_u16(), problem, held)
    };
    assert_eq!(
        send(&rina, Some("*"), 350).await,
        (200, Value::Null, json!(350.0))
    );

    let read = instance.tag_of(&entry, &rina).await;
    let first = send(&rina, read.as_deref(), 450).await;
    let second = send(&budi, read.as_deref(), 355).await;
    let again = send(&rina, read.as_deref(), 450).await;
    let without = send(&budi, None, 398).await;
    let whatever = send(&budi, Some("*"), 398).await;

    assert_eq!(first, (200, Value::Null, json!(450.0)));
    assert_eq!(second, (412, json!("precondition_failed"), json!(450.0)));
    assert_eq!(again, (200, Value::Null, json!(450.0)));
    assert_eq!(without, (428, json!("precondition_required"), json!(450.0)));
    assert_eq!(whatever, (200, Value::Null, json!(398.0)));
    let given: i64 =
        sqlx::query_scalar("SELECT count(*) FROM audit_records WHERE action = 'outcome.supply'")
            .fetch_one(&instance.database.pool)
            .await
            .expect("the audit trail");
    assert_eq!(given, 3);
}

/// platform/entries#Score given twice before the attempt
/// platform/audit#Score replaced
#[tokio::test]
async fn each_score_an_entry_was_given_stands_in_its_record_and_its_outcome_in_the_trail() {
    let (instance, rina, _) = signed_in(&[Role::Administrator]).await;
    let stage = second_stage_package();
    let examination = examination_with_entries(&instance, &rina, (&stage, 1), &open_window()).await;
    let organization = organization_of(&instance).await;
    let budi = instance
        .staff_session(organization, "budi@example.org", &[Role::Administrator])
        .await;
    let entries = format!("/v1/examinations/{examination}/entries");
    let listed = instance.read(&entries, &rina).await["data"][0].clone();
    let entry = format!("{entries}/{}", listed["id"].as_str().expect("an entry"));
    let list = json!({
        "reason": "Objection 14 upheld",
        "candidates": [{ "reference": listed["reference"], "outcomes": { "SKD": 450 } }],
    });

    let give_skd = async |value: Value| {
        let value = json!({ "value": value });
        let given = give(&instance, &rina, (&entry, "SKD"), value).await;
        assert_eq!(given.status(), StatusCode::OK, "{}", given.text());
    };

    give_skd(json!(350)).await;
    give_skd(json!(350)).await;
    let import = format!("{entries}/import");
    let taken = instance.post(&import, &budi, &list).await;
    assert_eq!(taken.status(), StatusCode::OK, "{}", taken.text());
    give_skd(json!(null)).await;

    let record = instance.read(&format!("{entry}/record"), &rina).await;
    let mut ids = Vec::new();
    for session in [&rina, &budi] {
        ids.push(instance.read("/v1/me", session).await["id"].clone());
    }
    let given: Vec<Value> = (record["happenings"].as_array().expect("happenings").iter())
        .filter(|happening| happening["type"] == "entry.score_given")
        .map(|given| {
            assert_eq!(given["outcome"], "SKD");
            json!([given["actor"], given["score"], given["stated_reason"]])
        })
        .collect();
    assert_eq!(
        given,
        [
            json!([ids[0], 350.0, null]),
            json!([ids[1], 450.0, "Objection 14 upheld"]),
            json!([ids[0], null, null]),
        ]
    );
    let trail = instance
        .read("/v1/audit-records?action=outcome.supply", &rina)
        .await;
    let changes: Vec<&Value> = (trail["data"].as_array().expect("the audit trail").iter())
        .map(|record| &record["changes"])
        .collect();
    assert_eq!(changes, [&json!([{ "field": "/outcomes/SKD" }]); 3]);

    let deletion = instance.with_session(Method::DELETE, &entry, &rina);
    let deleted = deletion.send_checked().await.status();
    assert_eq!(deleted, StatusCode::NO_CONTENT);
    let kept: i64 = sqlx::query_scalar("SELECT count(*) FROM entry_scores")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the scores given");
    assert_eq!(kept, 0);
}

/// platform/entries#Corrected list after the release
#[tokio::test]
async fn a_list_corrects_a_released_result_for_its_one_reason() {
    let published = second_stage(provatia_kernel_testing::kernel_url().as_str()).await;
    let entry_token = taken(&published).await;
    let first = give_skd(&published, json!({ "value": 350 })).await;
    assert_eq!(first.status(), StatusCode::OK, "{}", first.text());
    let entries = published.entries().await;
    let path = format!("/v1/examinations/{}/entries/import", published.examination);
    let give = async |members: Value| {
        let mut list = members;
        list["candidates"] =
            json!([{ "reference": entries[0]["reference"], "outcomes": { "SKD": 450 } }]);
        published
            .instance
            .post(&path, &published.session, &list)
            .await
    };

    let asked = give(json!({ "preview": true })).await;
    let unexplained = give(json!({})).await;
    let explained = give(json!({ "reason": "Corrected list of the first stage" })).await;

    assert_eq!(asked.json_with(StatusCode::OK)["released"], 1);
    assert_eq!(unexplained.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(unexplained.json::<Value>()["errors"][0]["field"], "/reason");
    assert_eq!(explained.status(), StatusCode::OK, "{}", explained.text());
    within(Duration::from_mins(1), async || {
        let read = read_results(&published, &entry_token).await;
        final_score(&read["results"][0]) == Some(35.727)
    })
    .await;
}

/// platform/entries#Candidate who has no such score
#[tokio::test]
async fn a_result_whose_candidate_has_no_such_score_is_final_without_it() {
    let published = second_stage(provatia_kernel_testing::kernel_url().as_str()).await;
    taken(&published).await;

    let given = give_skd(&published, json!({ "value": null })).await;

    assert_eq!(given.status(), StatusCode::OK, "{}", given.text());
    assert_eq!(given.json::<Value>()["outcomes"], json!({ "SKD": null }));
    assert_eq!(result(&published).await, ("final".to_owned(), None));
}

/// platform/entries#Score put right before a release
#[tokio::test]
async fn a_result_holds_no_score_until_the_kernel_has_the_one_its_entry_was_given() {
    let proxy = RecordingProxy::start().await;
    let published = second_stage_of(proxy.url().as_str(), &open_window()).await;
    taken(&published).await;
    let first = give_skd(&published, json!({ "value": 350 })).await;
    assert_eq!(first.status(), StatusCode::OK, "{}", first.text());
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let settled = result(&published).await;

    let sent = proxy.hold_change("/result/scores");
    let released = async || -> Value { published.release(&published.session, None).await.json() };
    let (corrected, (awaiting, row, early)) =
        tokio::join!(give_skd(&published, json!({ "value": 450 })), async {
            sent.arrived().await;
            let awaiting = result(&published).await;
            let row = exported(&published).await;
            let early = released().await;
            sent.release();
            (awaiting, row, early)
        });

    assert_eq!(settled, ("final".to_owned(), Some(28.455)));
    assert_eq!(corrected.status(), StatusCode::OK, "{}", corrected.text());
    assert_eq!(awaiting, ("awaiting_outcome".to_owned(), None));
    assert_eq!(row, ["awaiting_outcome", "", "", ""]);
    let entry = published.entry();
    assert_eq!(
        early,
        json!({
            "released": [],
            "not_released": [{ "entry": entry, "reason": "result_not_final" }],
        })
    );
    assert_eq!(result(&published).await, ("final".to_owned(), Some(35.727)));
    assert_eq!(released().await["released"], json!([entry]));
}

/// The follower reads of the revision before the request that sent the score
/// has its answer, while no score of the result counts yet.
///
/// platform/entries#Score put right after its report
#[tokio::test]
async fn a_rank_and_a_report_follow_a_corrected_score_whose_answer_from_the_kernel_is_late() {
    let proxy = RecordingProxy::start().await;
    let mut members = released_at_completion();
    members["score_reports"] = json!(true);
    members["rank"] = json!({ "outcomes": ["NILAI_AKHIR"], "shown_to_candidates": false });
    let published = second_stage_of(proxy.url().as_str(), &members).await;
    taken(&published).await;
    let first = give_skd(&published, json!({ "value": 350 })).await;
    assert_eq!(first.status(), StatusCode::OK, "{}", first.text());
    let (session, entry) = (&published.session, published.entry());
    let earlier = issued(&published, session, entry).await;
    let rank = async || {
        published.compute_ranks().await;
        let path = format!("/v1/examinations/{}/results", published.examination);
        published.instance.read(&path, session).await["data"][0]["rank"]["rank"].clone()
    };
    within(Duration::from_secs(30), async || rank().await == 1).await;

    let answered = proxy.hold_answer("/result/scores");
    let corrected = json!({ "value": 450, "reason": "Mistyped" });
    let (corrected, (meanwhile, withdrawn)) =
        tokio::join!(give_skd(&published, corrected), async {
            within(Duration::from_secs(30), async || {
                sqlx::query_scalar(
                    "SELECT coalesce(numeric_outcomes -> 'SKD' = '450', false) FROM entry_attempts",
                )
                .fetch_one(&published.instance.database.pool)
                .await
                .expect("the outcomes read")
            })
            .await;
            let meanwhile = rank().await;
            let withdrawn = reports_once(&published, session, entry, |reports| {
                reports.iter().all(|report| report["state"] != "issued")
            })
            .await;
            all_checked(&published).await;
            answered.release();
            (meanwhile, withdrawn)
        });

    assert_eq!(corrected.status(), StatusCode::OK, "{}", corrected.text());
    assert_eq!(meanwhile, Value::Null);
    assert_eq!(withdrawn[0]["number"], earlier);
    assert_eq!(rank().await, 1);
    let later = issued(&published, session, entry).await;
    let (_, shown) = look_up(&published, &later).await;
    assert_eq!(final_score(&shown), Some(35.727), "{shown}");
}

/// platform/entries#Kernel gone as the score is given
#[tokio::test]
async fn a_score_given_while_the_kernel_is_gone_completes_the_result_once_it_answers() {
    let proxy = RecordingProxy::start().await;
    let published = second_stage(proxy.url().as_str()).await;
    taken(&published).await;
    // The instance keeps what the test needs.
    published.read().await;

    proxy.stop_after("/never", 0);
    let given = give_skd(&published, json!({ "value": 350 })).await;
    proxy.restart();

    assert_eq!(given.status(), StatusCode::OK, "{}", given.text());
    assert_eq!(given.json::<Value>()["outcomes"], json!({ "SKD": 350.0 }));
    sqlx::query("UPDATE entries SET outcomes_due_at = now() WHERE outcomes_due_at IS NOT NULL")
        .execute(&published.instance.database.pool)
        .await
        .expect("the score is due");
    work_due(&published.instance, "given_scores").await;
    within(Duration::from_secs(60), async || {
        result(&published).await == ("final".to_owned(), Some(28.455))
    })
    .await;
}

/// platform/entries#Score put right as the attempt ends
#[tokio::test]
async fn a_score_put_right_as_the_attempt_ends_is_the_one_that_counts() {
    let proxy = RecordingProxy::start().await;
    let published = second_stage(proxy.url().as_str()).await;
    let mistaken = give_skd(&published, json!({ "value": 400 })).await;
    assert_eq!(mistaken.status(), StatusCode::OK, "{}", mistaken.text());

    let sent = proxy.hold_change("/result/scores");
    let (_, token, attempt) = started(&published, 0).await;
    answer(&token, &attempt, "I1", "ChoiceB").await;
    end(&token, &attempt).await;
    sent.arrived().await;
    let put_right = give_skd(&published, json!({ "value": 450 })).await;
    sent.release();

    assert_eq!(put_right.status(), StatusCode::OK, "{}", put_right.text());
    published.completed(1).await;
    within(Duration::from_mins(1), async || {
        result(&published).await == ("final".to_owned(), Some(35.727))
    })
    .await;
}

/// platform/entries#Earlier score that the kernel takes last
#[tokio::test]
async fn an_earlier_score_that_the_kernel_takes_last_does_not_stand() {
    let proxy = RecordingProxy::start().await;
    let published = second_stage(proxy.url().as_str()).await;
    taken(&published).await;

    let sent = proxy.hold_change("/result/scores");
    let (mistaken, (put_right, taken_first)) =
        tokio::join!(give_skd(&published, json!({ "value": 350 })), async {
            sent.arrived().await;
            let given = json!({ "value": 450, "reason": "Mistyped" });
            let put_right = give_skd(&published, given).await;
            let taken_first = result(&published).await;
            sent.release();
            (put_right, taken_first)
        });

    assert_eq!(mistaken.status(), StatusCode::OK, "{}", mistaken.text());
    assert_eq!(put_right.status(), StatusCode::OK, "{}", put_right.text());
    assert_eq!(taken_first, ("final".to_owned(), Some(35.727)));
    within(Duration::from_mins(1), async || {
        result(&published).await == ("final".to_owned(), Some(35.727))
    })
    .await;
}

/// platform/entries#Score of an earlier stage given before the test
/// platform/entries#Score above its range
/// platform/entries#Outcome that the test computes
/// platform/entries#Score that the test needs no more
#[tokio::test]
async fn an_entry_takes_the_scores_its_test_needs_and_no_other() {
    let (instance, administrator, _) = signed_in(&[Role::Administrator]).await;
    let examination = examination_with_entries(
        &instance,
        &administrator,
        (&second_stage_package(), 1),
        &open_window(),
    )
    .await;
    let organization = organization_of(&instance).await;
    let invigilator = instance
        .staff_session(organization, "ani@example.org", &[Role::Invigilator])
        .await;
    let entries = format!("/v1/examinations/{examination}/entries");
    let listed = instance.read(&entries, &invigilator).await;
    let id = listed["data"][0]["id"].as_str().expect("an entry");
    let entry = format!("{entries}/{id}");

    for (session, outcome, value, status) in [
        (
            &administrator,
            "SKD",
            4_000,
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        (&administrator, "SCORE", 90, StatusCode::NOT_FOUND),
        (&invigilator, "SKD", 398, StatusCode::FORBIDDEN),
    ] {
        let refused = give(
            &instance,
            session,
            (&entry, outcome),
            json!({ "value": value }),
        )
        .await;
        assert_eq!(refused.status(), status, "{}", refused.text());
    }
    assert_eq!(
        instance.read(&entry, &invigilator).await["outcomes"],
        Value::Null
    );
    for _ in 0..2 {
        let given = give(
            &instance,
            &administrator,
            (&entry, "SKD"),
            json!({ "value": 398 }),
        )
        .await;
        assert_eq!(given.status(), StatusCode::OK, "{}", given.text());
    }

    let held = instance.read(&entry, &invigilator).await;
    assert_eq!(held["outcomes"], json!({ "SKD": 398.0 }));
    let recorded: Vec<String> =
        sqlx::query_scalar("SELECT resource FROM audit_records WHERE action = 'outcome.supply'")
            .fetch_all(&instance.database.pool)
            .await
            .expect("the audit trail");
    assert_eq!(recorded, [id]);

    let planets = provatia_service_testing::content::files();
    let other: Value = import_package(&instance, &administrator, &planets)
        .await
        .json();
    let other = json!({ "test": other["content"][0]["id"], "test_version": 2 });
    let path = format!("/v1/examinations/{examination}");
    let changed = instance.patch(&path, &administrator, &other).await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    let refused = publish(&instance, &administrator, &examination).await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        refused.json::<Value>()["errors"][0]["field"],
        format!("/entries/{id}/outcomes/SKD")
    );
}

/// platform/access#Needs of a later version
/// platform/access#Examinations of two tests
#[tokio::test]
async fn a_test_and_its_examinations_name_the_scores_they_need_of_each_candidate() {
    let (instance, administrator, _) = signed_in(&[Role::Administrator]).await;
    let planets = provatia_service_testing::content::files();
    let first: Value = import_package(&instance, &administrator, &planets)
        .await
        .json();
    let second = import_package(&instance, &administrator, &second_stage_package()).await;
    let second: Value = second.json();
    let test = first["content"][0]["id"].as_str().expect("a test");
    let skd = json!({
        "identifier": "SKD", "label": "Nilai SKD", "number_type": "float",
        "minimum": 0.0, "maximum": 550.0,
    });
    let needs = |scores: &[&Value]| json!({ "scores": scores, "parts": [] });

    let path = format!("/v1/tests/{test}");
    for (version, needed) in [("?version=1", needs(&[])), ("", needs(&[&skd]))] {
        let read = instance
            .read(&format!("{path}{version}"), &administrator)
            .await;
        assert_eq!(read["candidate_needs"], needed, "{version}");
    }
    let absent = instance
        .get(&format!("{path}?version=3"), &administrator)
        .await;
    assert_eq!(absent.status(), StatusCode::NOT_FOUND, "{}", absent.text());

    let computed = json!([{
        "method": "standardised", "source": "SCORE", "mean": 500, "standard_deviation": 100,
        "target": "SKD",
    }]);
    let mut counted = skd.clone();
    counted["missing"] = json!(0);
    for (cohort_scores, needed) in [(json!([]), needs(&[&counted])), (computed, needs(&[]))] {
        let mut members = open_window();
        members["cohort_scores"] = cohort_scores;
        let content = (&second["content"][0], 0);
        let examination = examination_of(&instance, &administrator, content, &members).await;
        let path = format!("/v1/examinations/{examination}");
        let read = instance.read(&path, &administrator).await;
        assert_eq!(read["candidate_needs"], needed);
    }
}

/// platform/entries#Cohort score stated as a score is given
#[tokio::test]
async fn a_score_given_as_a_cohort_score_comes_to_stand_for_its_outcome_is_refused() {
    let published = second_stage(provatia_kernel_testing::kernel_url().as_str()).await;

    let refused = overtaken_by(
        &published.instance,
        r#"UPDATE examinations SET cohort_scores =
           '[{"method": "standardised", "source": "SCORE", "target": "SKD", "mean": 500,
              "standard_deviation": 100}]'"#,
        give_skd(&published, json!({ "value": 400 })),
    )
    .await;

    assert_eq!(refused.conflict(), "examination_changed");
    let entries = published.entries().await;
    assert_eq!(entries[0].get("outcomes"), None, "{entries:?}");
}
