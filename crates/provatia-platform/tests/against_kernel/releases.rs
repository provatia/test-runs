//! The release of results against a kernel: of every entry whose results
//! are final or of those a request names, and what the first release asks
//! of the kernel, so that a candidate of no released entry reviews nothing.

use provatia_kernel_client::{AttemptId, EarlierTokens, ReviewPolicy};
use provatia_platform::access::Role;
use provatia_platform::id::EntryId;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::finding_content::page_by_page;
use crate::instance::{Answer, SendChecked};
use crate::release_at_completion::{answer, read_results};
use crate::rescoring::rescore_with;
use crate::support::{
    Published, end, essay_package, open_window, taken_attempt, three_essays, three_final,
    work_done, write_essay_and_end,
};

/// The entries `published` was released for, as the database holds them.
async fn released(published: &Published) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM entries WHERE released_at IS NOT NULL")
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("the entries")
}

/// The review policy of the delivery of `published`.
async fn review_policy(published: &Published) -> ReviewPolicy {
    published
        .kernel
        .get_delivery(&published.delivery)
        .await
        .expect("the delivery")
        .review_policy
}

/// platform/results-release#Releasing every final result
/// platform/results-release#Absent entry
/// platform/results-release#Examination still published
/// platform/results#One essay not marked
#[tokio::test]
async fn every_final_result_is_released_and_the_one_awaiting_a_mark_named() {
    let published = three_essays().await;
    published.mark_essays(2).await;
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let early = published.release(&administrator, None).await;
    assert_eq!(early.status(), StatusCode::CONFLICT);
    assert_eq!(early.json::<Value>()["code"], "examination_not_closed");
    assert_eq!(published.close().await.status(), StatusCode::OK);

    let answer: Value = published.release(&administrator, None).await.json();

    assert_eq!(answer["released"].as_array().map(Vec::len), Some(2));
    let not_released = answer["not_released"]
        .as_array()
        .expect("the entries not released");
    assert_eq!(not_released.len(), 1);
    assert_eq!(not_released[0]["reason"], "result_not_final");
    let results = published
        .instance
        .read(
            &format!("/v1/examinations/{}/results", published.examination),
            &administrator,
        )
        .await;
    let attempts: Vec<&Value> = results["data"]
        .as_array()
        .expect("a page of results")
        .iter()
        .map(|entry| &entry["attempts"][0])
        .collect();
    assert_eq!(attempts.len(), 3, "the absent entry is not listed");
    let with_status = |status: &str| {
        attempts
            .iter()
            .filter(|attempt| attempt["status"] == status)
            .collect::<Vec<_>>()
    };
    assert_eq!(with_status("awaiting_marking").len(), 1);
    let finals = with_status("final");
    assert_eq!(finals.len(), 2);
    assert_eq!(
        finals[0]["outcomes"],
        json!([{ "identifier": "SCORE", "value": { "base": { "float": 4.0 } }, "maximum": 12.0 }])
    );
}

/// platform/access#Results read and released, and not changed
/// platform/assignments#Results of every room
#[tokio::test]
async fn the_results_role_reads_and_releases_the_results_of_every_room_and_changes_none() {
    let published = three_essays().await;
    published.mark_essays(3).await;
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let instance = &published.instance;
    let examination = &published.examination;
    for (place, (entry, _)) in published.codes.iter().enumerate() {
        let path = format!("/v1/examinations/{examination}/entries/{entry}");
        let room = json!({ "room": if place == 0 { "Lab 2" } else { "Lab 3" } });
        let given = instance.patch(&path, &administrator, &room).await;
        assert_eq!(given.status(), StatusCode::OK, "{}", given.text());
    }
    let closed = instance
        .post(
            &format!("/v1/examinations/{examination}/close"),
            &administrator,
            None,
        )
        .await;
    assert_eq!(closed.status(), StatusCode::OK, "{}", closed.text());
    let member = published
        .staff_session("tuti@example.org", &[Role::Results])
        .await;
    let invigilator = published
        .staff_session("wayan@example.org", &[Role::Invigilator, Role::Results])
        .await;

    let listed = instance.read("/v1/examinations", &member).await;
    let path = format!("/v1/examinations/{examination}/results");
    let results = instance.read(&path, &member).await;
    let in_no_room = instance.read(&path, &invigilator).await;
    let attempt = results["data"][0]["attempts"][0]["attempt"]
        .as_str()
        .expect("an attempt");
    let result = instance
        .read(&format!("/v1/attempts/{attempt}/result"), &member)
        .await;
    let response = result["items"]
        .as_array()
        .and_then(|items| items.iter().find_map(|item| item["response"].as_str()))
        .expect("the response to the essay");
    let marks = instance
        .read(&format!("/v1/responses/{response}/marks"), &member)
        .await;
    let released = published.release(&member, None).await;
    let refused = async |path: &str, body: &Value| {
        let answer = instance.post(path, &member, body).await;
        assert_eq!(answer.status(), StatusCode::FORBIDDEN, "{path}");
        let problem: Value = answer.json();
        assert_eq!(problem["code"], "missing_scope", "{path}");
        assert!(
            problem["detail"]
                .as_str()
                .is_some_and(|detail| detail.contains("results:write")),
            "{path}: {problem}"
        );
    };

    assert_eq!(listed["data"][0]["id"], json!(examination));
    assert_eq!(results["data"].as_array().map(Vec::len), Some(3));
    assert_eq!(in_no_room["data"].as_array().map(Vec::len), Some(3));
    assert_eq!(marks["marks"].as_array().map(Vec::len), Some(1));
    assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
    assert_eq!(
        released.json::<Value>()["released"]
            .as_array()
            .map(Vec::len),
        Some(3)
    );
    refused(
        &format!("/v1/responses/{response}/corrections"),
        &json!({ "outcome": "SCORE", "value": 2, "reason": "Marked again" }),
    )
    .await;
    refused(
        &format!("/v1/examinations/{examination}/rescoring"),
        &json!({
            "item": result["items"][0]["item"], "version": 1, "reason": "Wrong key",
        }),
    )
    .await;
}

/// platform/results-release#Counted before and after
///
/// The counts a release is confirmed with, before any and after one.
#[tokio::test]
async fn a_release_is_counted_before_it_is_made() {
    let published = three_essays().await;
    published.mark_essays(2).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let path = format!("/v1/examinations/{}/release", published.examination);

    let before = published.instance.read(&path, &administrator).await;
    let released = published.release(&administrator, None).await;
    let after = published.instance.read(&path, &administrator).await;

    assert_eq!(released.status(), StatusCode::OK);
    let released: Value = released.json();
    // Whether the answers are counted by then decides what is not checked.
    let counts = |of: &Value, releasable: &Value, not_final: i32, released: i32| {
        json!({
            "releasable": releasable.as_array().map_or(0, Vec::len),
            "releasable_entries": releasable,
            "releasable_with_incidents": [],
            "not_final": not_final,
            "held": 0,
            "held_entries": [],
            "released": released,
            "results": 3,
            "not_rescored": 0,
            "keys_to_check": [],
            "keys_unchecked": of["keys_unchecked"],
            "keys_counted": of["keys_counted"],
            "wrong_options_lead": false,
            "corrected_content": [],
        })
    };
    assert_eq!(before, counts(&before, &released["released"], 1, 0));
    assert_eq!(after, counts(&after, &json!([]), 1, 2));
}

/// Writes `new` in the place of `old` in each of `files` whose path begins
/// with `path`.
fn replace_in(files: &mut [(String, Vec<u8>)], path: &str, (old, new): (&str, &str)) {
    for (_, bytes) in files.iter_mut().filter(|(name, _)| name.starts_with(path)) {
        let text = String::from_utf8(bytes.clone()).expect("the file is UTF-8");
        assert!(text.contains(old), "the file holds {old}");
        *bytes = text.replace(old, new).into_bytes();
    }
}

/// Of 30 candidates, 20 answer the first question right, and one the second,
/// whose key names Jupiter; 29 open the third. The key is then corrected to
/// what the others chose.
///
/// platform/results-release#Key that names the wrong option
/// platform/results-release#Counted again after a rescoring
#[tokio::test]
async fn a_wrong_key_is_named_before_the_release_until_a_rescoring_corrects_it() {
    let mut files = provatia_service_testing::content::files();
    // Its questions declare no greatest score, by which an answer is right.
    let greatest = (
        r#"base-type="float"/>"#,
        r#"base-type="float" normal-maximum="1"/>"#,
    );
    replace_in(&mut files, "items/", greatest);
    let published = Published::of_package(&files, 30).await;
    let taken = published
        .codes
        .iter()
        .enumerate()
        .map(|(place, (entry, _))| {
            let published = &published;
            async move {
                let entry_token = published.enter(*entry).await;
                assert_eq!(published.admit(*entry).await.status(), StatusCode::OK);
                let (token, attempt) = taken_attempt(published, &entry_token).await;
                let first = if place < 20 { "ChoiceB" } else { "ChoiceA" };
                answer(&token, &attempt, "I1", first).await;
                let second = if place == 0 { "ChoiceC" } else { "ChoiceA" };
                answer(&token, &attempt, "I2", second).await;
                if place > 0 {
                    answer(&token, &attempt, "I3", "ChoiceA").await;
                }
                end(&token, &attempt).await;
            }
        });
    futures_util::future::join_all(taken).await;
    published.completed(30).await;
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let keys_to_check = async || {
        work_done(&published.instance, "right_answers").await;
        let path = format!("/v1/examinations/{}/release", published.examination);
        published.instance.read(&path, &administrator).await["keys_to_check"].clone()
    };
    let largest = |counted: &Value, right: (&str, u32), wrong: (&str, u32)| {
        json!({
            "number": 2,
            "opened": 30,
            "right": right.1,
            "key_doubted": right.1 < wrong.1,
            "corrected": false,
            "question": {
                "item": counted["question"]["item"],
                "version": counted["question"]["version"],
                "title": "Largest planet",
                "key": { "text": right.0, "chosen": right.1 },
                "most_chosen_wrong": { "text": wrong.0, "chosen": wrong.1 },
            },
        })
    };

    let counted = keys_to_check().await;
    assert_eq!(
        counted[0],
        largest(&counted[0], ("Jupiter", 1), ("Venus", 29))
    );
    assert_eq!(counted[1]["right"], 20);
    assert_eq!(counted[2], Value::Null);

    let key = ("ChoiceC</qti-value>", "ChoiceA</qti-value>");
    replace_in(&mut files, "items/item-2.xml", key);
    rescore_with(&published, &administrator, &files, "largest-planet").await;
    let counted = keys_to_check().await;
    assert_eq!(counted[0]["right"], 20);
    assert_eq!(
        counted[1],
        largest(&counted[1], ("Venus", 29), ("Jupiter", 1))
    );
}

/// platform/results#Result found by name or reference
#[tokio::test]
async fn results_are_found_by_the_start_of_a_reference_or_a_name() {
    let published = three_essays().await;
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let found = async |text: &str| -> Vec<Value> {
        let path = format!(
            "/v1/examinations/{}/results?starts_with={}",
            published.examination,
            text.replace(' ', "%20")
        );
        let listed = published.instance.read(&path, &administrator).await;
        listed["data"]
            .as_array()
            .expect("a page of results")
            .iter()
            .map(|entry| entry["reference"].clone())
            .collect()
    };

    assert_eq!(found("2027-0002").await, [json!("2027-0002")]);
    assert_eq!(found("candidate 3").await, [json!("2027-0003")]);

    let list = format!("/v1/examinations/{}/results", published.examination);
    let whole = published.instance.read(&list, &administrator).await;
    let paged = page_by_page(&published.instance, &administrator, &list).await;
    assert_eq!((paged.len(), &json!(paged)), (3, &whole["data"]));
}

/// platform/results-release#Result under investigation
#[tokio::test]
async fn named_entries_are_released_and_the_one_left_out_reads_nothing() {
    let (published, administrator) = three_final("score").await;
    let [first, second, held_back, _] =
        [0, 1, 2, 3].map(|position: usize| published.codes[position].0);

    let answer: Value = published
        .release(&administrator, Some(&[second, first]))
        .await
        .json();

    assert_eq!(
        answer,
        json!({ "released": [second, first], "not_released": [] })
    );
    let (entry, token) = published.entered(held_back).await;
    assert_eq!(entry["results_readable"], false);
    let refused = published
        .as_candidate(Method::GET, "/v1/entry/results", &token)
        .await;
    assert_eq!(refused.status(), StatusCode::CONFLICT);
    assert_eq!(refused.json::<Value>()["code"], "results_not_released");
    assert_eq!(published.entered(first).await.0["results_readable"], true);
}

/// Holds back the results of `entries` of `published` as the staff member of
/// `session` asks, for `reason`.
pub(crate) async fn hold(
    published: &Published,
    session: &str,
    entries: &[EntryId],
    reason: &str,
) -> Answer {
    let path = format!("/v1/examinations/{}/hold", published.examination);
    let asked = json!({ "entries": entries, "reason": reason });
    published.instance.post(&path, session, &asked).await
}

/// The code of a refusal, and the members of the request that it names.
fn faults_of(refused: &Answer) -> (String, Vec<String>) {
    let problem: Value = refused.json();
    let text = |value: &Value| value.as_str().expect("a text").to_owned();
    let errors = problem["errors"].as_array().expect("the members at fault");
    let fields = errors.iter().map(|error| text(&error["field"]));
    (text(&problem["code"]), fields.collect())
}

/// platform/results-release#Result that a colleague holds back
/// platform/results-release#Result held back before a release that names it
/// platform/results-release#Result released by name after it was held back
/// platform/results-release#Results released already
#[tokio::test]
async fn a_result_held_back_is_awaited_no_more_and_released_by_name_alone() {
    let (published, holder) = three_final("score").await;
    let [first, second, third, absent] =
        [0, 1, 2, 3].map(|position: usize| published.codes[position].0);
    let colleague = published
        .staff_session("citra@example.org", &[Role::Administrator])
        .await;
    let examination = format!("/v1/examinations/{}", published.examination);
    let read = async |path: &str| published.instance.read(path, &colleague).await;
    let counts = async || {
        let counted = read(&format!("{examination}/release")).await;
        [
            "releasable_entries",
            "not_final",
            "held",
            "held_entries",
            "released",
        ]
        .map(|name| counted[name].clone())
    };
    let of_third = async || {
        let listed = read(&format!("{examination}/results")).await;
        let entries = listed["data"].as_array().expect("the results");
        let held = entries.iter().find(|entry| entry["entry"] == json!(third));
        let held = held.expect("the result of the third").clone();
        let result = held["attempts"][0]["attempt"].as_str().expect("an attempt");
        let alone = read(&format!("/v1/attempts/{result}/result")).await;
        assert_eq!(alone["hold"], held["hold"]);
        held
    };
    assert_eq!(counts().await[2..4], [json!(0), json!([])]);

    let answer = hold(&published, &holder, &[third], "Being looked into").await;
    assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
    let again = hold(&published, &colleague, &[third], "Another reason").await;
    assert_eq!(again.status(), StatusCode::OK, "{}", again.text());

    let [releasable, not_final, held, held_entries, _] = counts().await;
    let mut to_release: Vec<EntryId> = serde_json::from_value(releasable).expect("the entries");
    to_release.sort_by_key(|entry| (*entry != first, entry.uuid()));
    assert_eq!(to_release, [first, second]);
    assert_eq!(
        [not_final, held, held_entries],
        [json!(0), json!(1), json!([third])]
    );
    let me = published.instance.read("/v1/me", &holder).await;
    let stated = of_third().await["hold"].clone();
    assert_eq!(stated["held_by"], me["id"], "{stated}");
    assert_eq!(stated["reason"], "Being looked into");

    let as_read = json!({ "entries": [first, second, third], "unless_held": true });
    let path = format!("{examination}/release");
    let refused = published.instance.post(&path, &colleague, &as_read).await;
    assert_eq!(refused.status(), StatusCode::CONFLICT);
    assert_eq!(
        faults_of(&refused),
        ("result_held".to_owned(), vec!["/entries/2".to_owned()])
    );

    let answer: Value = published.release(&colleague, None).await.json();
    assert_eq!(answer["released"].as_array().map(Vec::len), Some(2));
    let left_out = json!([{ "entry": third, "reason": "result_held" }]);
    assert_eq!(answer["not_released"], left_out);
    let alone = read(&examination).await;
    assert_eq!(alone["entries_unreleased"], 0);
    let awaiting = read("/v1/examinations?awaiting=true").await;
    assert_eq!(awaiting["data"], json!([]));
    assert_eq!(published.entered(third).await.0["results_readable"], false);

    let named: Value = published.release(&colleague, Some(&[third])).await.json();
    assert_eq!(named["released"], json!([third]));
    assert_eq!(published.entered(third).await.0["results_readable"], true);
    assert_eq!(of_third().await["hold"], stated);

    let refused = hold(&published, &holder, &[absent, third], "Too late").await;
    assert_eq!(refused.status(), StatusCode::CONFLICT);
    assert_eq!(
        faults_of(&refused),
        ("results_released".to_owned(), vec!["/entries/1".to_owned()])
    );
    let held: i64 = sqlx::query_scalar("SELECT count(*) FROM entries WHERE held_at IS NOT NULL")
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("the entries");
    assert_eq!(held, 1, "the absent entry is not held back either");
}

/// platform/results-release#Result held back before its mark
#[tokio::test]
async fn a_result_held_back_before_its_mark_and_the_close_is_left_out_of_the_release() {
    let published = three_essays().await;
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let first = published.codes[0].0;
    let held = hold(&published, &administrator, &[first], "Being looked into").await;
    assert_eq!(held.status(), StatusCode::OK, "{}", held.text());
    published.mark_essays(3).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);

    let answer: Value = published.release(&administrator, None).await.json();

    assert_eq!(answer["released"].as_array().map(Vec::len), Some(2));
    let left_out = json!([{ "entry": first, "reason": "result_held" }]);
    assert_eq!(answer["not_released"], left_out);
}

/// platform/results-release#Named entry awaiting marking
#[tokio::test]
async fn a_release_that_names_an_entry_without_a_final_result_releases_none() {
    let published = three_essays().await;
    published.mark_essays(2).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let entries: Vec<EntryId> = published.codes.iter().map(|(entry, _)| *entry).collect();
    let awaiting: String =
        sqlx::query_scalar("SELECT entry_id::text FROM responses WHERE state <> 'settled'")
            .fetch_one(&published.instance.database.pool)
            .await
            .expect("the response that awaits its mark");
    let position = entries
        .iter()
        .position(|entry| entry.uuid().to_string() == awaiting)
        .expect("an entry of the examination");

    let refused = published.release(&administrator, Some(&entries)).await;

    assert_eq!(refused.status(), StatusCode::CONFLICT);
    let problem: Value = refused.json();
    assert_eq!(problem["code"], "result_not_final");
    let named: Vec<&Value> = problem["errors"]
        .as_array()
        .expect("the entries at fault")
        .iter()
        .map(|error| &error["field"])
        .collect();
    assert_eq!(
        named,
        [&json!(format!("/entries/{position}")), &json!("/entries/3")],
        "the entry that awaits its mark, and the one that made no attempt"
    );
    assert_eq!(released(&published).await, 0);

    let unknown = published
        .release(&administrator, Some(&[entries[0], EntryId::generate()]))
        .await;
    assert_eq!(unknown.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        unknown.json::<Value>()["errors"][0]["field"],
        "/entries/1",
        "an entry the examination does not have"
    );
    assert_eq!(released(&published).await, 0);
}

/// platform/results-release#Examination whose candidates read the score alone
#[tokio::test]
async fn a_release_of_the_score_alone_shows_no_review() {
    let (published, administrator) = three_final("score").await;

    let answer = published.release(&administrator, None).await;

    assert_eq!(answer.status(), StatusCode::OK);
    assert_eq!(review_policy(&published).await, ReviewPolicy::None);
    let (_, token) = published.entered(published.entry()).await;
    let refused = published
        .as_candidate(Method::POST, "/v1/entry/candidate-session-tokens", &token)
        .await;
    assert_eq!(refused.status(), StatusCode::CONFLICT);
    assert!(
        !refused.text().contains("candidate_session_token"),
        "{}",
        refused.text()
    );
}

/// Has the assessment platform hold the attempt of `entry`, of `published`, as
/// one that completed while it was stopped, which no request can stage: open.
/// Returns the attempt.
pub(crate) async fn unfollowed(published: &Published, entry: EntryId) -> String {
    sqlx::query_scalar(
        "UPDATE entry_attempts SET completed_at = NULL, attempt_end = NULL WHERE entry_id = $1
         RETURNING attempt_id",
    )
    .bind(entry.uuid())
    .fetch_one(&published.instance.database.pool)
    .await
    .expect("the attempt of the entry")
}

/// platform/results-release#Examination whose candidates read their responses
/// platform/results-release#Release while a completion is not applied
#[tokio::test]
async fn the_first_release_lets_the_released_review_and_ends_every_earlier_token() {
    for (reads, policy) in [
        ("score_and_responses", ReviewPolicy::Responses),
        ("score", ReviewPolicy::None),
    ] {
        let (published, administrator) = three_final(reads).await;
        let left_out = published.codes[2].0;
        let attempt = unfollowed(&published, left_out).await;
        let token = published
            .kernel
            .issue_candidate_session_token(
                &AttemptId::from(attempt.clone()),
                EarlierTokens::Revoked,
            )
            .await
            .expect("a candidate session token")
            .token;
        let review = async || {
            provatia_kernel_testing::candidate_status(
                &token,
                &["v1", "attempts", &attempt, "review"],
            )
            .await
        };
        assert_ne!(review().await, StatusCode::UNAUTHORIZED);

        let answer: Value = published.release(&administrator, None).await.json();

        assert_eq!(answer["released"].as_array().map(Vec::len), Some(2));
        assert_eq!(answer["not_released"][0]["entry"], json!(left_out));
        assert_eq!(review_policy(&published).await, policy, "{reads}");
        assert_eq!(review().await, StatusCode::UNAUTHORIZED, "{reads}");
    }
}

#[tokio::test]
async fn a_first_release_repeated_after_a_failed_commit_releases_once() {
    let (published, administrator) = three_final("score_responses_and_solutions").await;
    let request = || {
        published
            .instance
            .with_session(
                Method::POST,
                &format!("/v1/examinations/{}/release", published.examination),
                &administrator,
            )
            .header("Idempotency-Key", "release-january")
            .send_checked()
    };
    let database = &published.instance.database;
    database.fail_commits_writing("entries").await;
    assert_eq!(request().await.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(released(&published).await, 0);
    database.allow_commits_writing("entries").await;

    let repeated = request().await;
    let again = request().await;

    assert_eq!(repeated.status(), StatusCode::OK);
    assert_eq!(repeated.json::<Value>(), again.json::<Value>());
    assert_eq!(released(&published).await, 3);
    assert_eq!(
        review_policy(&published).await,
        ReviewPolicy::ResponsesAndSolutions
    );
    assert_eq!(recorded(&published).await, (1, 1));
}

/// platform/results-release#Release repeated after a withdrawal
#[tokio::test]
async fn a_release_repeated_once_an_entry_it_named_is_withdrawn_answers_as_before() {
    let (published, administrator) = three_final("score").await;
    let named = [published.codes[0].0, published.codes[1].0];
    let release = || {
        published
            .instance
            .with_session(
                Method::POST,
                &format!("/v1/examinations/{}/release", published.examination),
                &administrator,
            )
            .header("Idempotency-Key", "release-january")
            .json(&json!({ "entries": named }))
            .send_checked()
    };
    let first: Value = release().await.json_with(StatusCode::OK);
    let withdrawal = published
        .instance
        .post(
            &format!(
                "/v1/examinations/{}/entries/{}/withdrawal",
                published.examination, named[0]
            ),
            &administrator,
            &json!({ "reason": "Sat for somebody else" }),
        )
        .await;
    assert_eq!(withdrawal.status(), StatusCode::OK);

    let repeated: Value = release().await.json_with(StatusCode::OK);

    assert_eq!(first["released"].as_array().map(Vec::len), Some(2));
    assert_eq!(repeated, first);
}

/// An entry released at its completion, whose essay awaits its mark, is among
/// those a release names as released, as the counts have it.
#[tokio::test]
async fn an_entry_released_before_its_mark_is_named_as_released() {
    let mut members = open_window();
    members["results_released"] = json!("at_completion");
    let published = Published::by_administrator((&essay_package(), 1), &members).await;
    let entry_token = published.enter(published.entry()).await;
    assert_eq!(
        published.admit(published.entry()).await.status(),
        StatusCode::OK
    );
    write_essay_and_end(&published, &entry_token).await;
    read_results(&published, &entry_token).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);

    let answer = published.release(&published.session, None).await;

    assert_eq!(
        answer.json::<Value>(),
        json!({ "released": [published.entry()], "not_released": [] })
    );
}

/// platform/results-release#Entry moved before the release
#[tokio::test]
async fn a_release_and_its_repeat_name_no_withdrawn_entry() {
    let published = three_essays().await;
    published.mark_essays(3).await;
    let withdrawn = published.codes[0].0;
    let withdrawal = published
        .act(&format!("entries/{withdrawn}/withdrawal"))
        .await;
    assert_eq!(withdrawal.status(), StatusCode::OK);
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let release = || {
        published
            .instance
            .with_session(
                Method::POST,
                &format!("/v1/examinations/{}/release", published.examination),
                &administrator,
            )
            .header("Idempotency-Key", "release-january")
            .send_checked()
    };

    let first: Value = release().await.json();
    let repeated: Value = release().await.json();

    assert_eq!(first["released"].as_array().map(Vec::len), Some(2));
    assert_eq!(first["not_released"], json!([]));
    assert_eq!(repeated, first);
}

/// The audit records of releases, and the events.
pub(crate) async fn recorded(published: &Published) -> (i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM audit_records WHERE action = 'results.release'),
                (SELECT count(*) FROM events WHERE type = 'results.released')",
    )
    .fetch_one(&published.instance.database.pool)
    .await
    .expect("the records")
}

/// A release that finds no final result, and one of results released
/// before, change nothing, so neither has a record.
#[tokio::test]
async fn a_release_that_releases_nothing_leaves_no_record() {
    let published = three_essays().await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;

    let nothing = published.release(&administrator, None).await;

    assert_eq!(nothing.status(), StatusCode::OK);
    assert_eq!(nothing.json::<Value>()["released"], json!([]));
    assert_eq!(recorded(&published).await, (0, 0));
    published.mark_essays(3).await;
    let released = published.release(&administrator, None).await;
    let again = published.release(&administrator, None).await;
    assert_eq!(released.json::<Value>(), again.json::<Value>());
    assert_eq!(recorded(&published).await, (1, 1));
}
