//! What an entry states of its own, taken along to another examination by a
//! move, and by an addition that names the examination to take it from.

use provatia_platform::access::Role;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::context::{context_package, two_parts};
use crate::given_scores::give;
use crate::instance::Answer;
use crate::moves::{make_up, move_entry, record_of};
use crate::support::{
    Published, access_codes, examination_of, examination_with_entries, import_package, left,
    open_window, publish, second_stage_package, signed_in,
};

/// Additional time in each part of [`two_parts`], and a value of the context
/// variable that its item declares.
fn stated() -> Value {
    json!({
        "additional_seconds": { "P1": 1800, "P2": 300 },
        "context_values": { "COHORT": { "base": { "string": "C1" } } },
    })
}

/// What an answer names where a test that limits no time takes [`stated`].
fn times_left_out() -> Value {
    json!([
        { "field": "/additional_seconds/P1", "entries": 1 },
        { "field": "/additional_seconds/P2", "entries": 1 },
    ])
}

/// A published examination of [`two_parts`] with one entry, which states
/// [`stated`].
async fn with_stated() -> Published {
    let published = Published::of_package(&two_parts(), 1).await;
    state(&published, &stated()).await;
    published
}

/// Has the entry of `published` state `values`.
async fn state(published: &Published, values: &Value) {
    let path = format!(
        "/v1/examinations/{}/entries/{}",
        published.examination,
        published.entry()
    );
    let changed = published
        .instance
        .patch(&path, &published.session, values)
        .await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
}

/// A draft without entries of the test of `files`, beside the examination of
/// `published`.
async fn draft_of(published: &Published, files: &[(String, Vec<u8>)]) -> String {
    let (instance, session) = (&published.instance, &published.session);
    examination_with_entries(instance, session, (files, 0), &open_window()).await
}

/// The answer to entering the candidate of `published` in `to`, with
/// `members` in the request besides.
async fn enter_in(published: &Published, to: &str, members: &Value) -> Answer {
    let mut request = json!({
        "candidate_records": [published.entries().await[0]["candidate_record"]],
        "take_along_from": published.examination,
    });
    for (name, value) in members.as_object().expect("the members") {
        request[name] = value.clone();
    }
    let path = format!("/v1/examinations/{to}/entries");
    published
        .instance
        .post(&path, &published.session, &request)
        .await
}

/// What `entry` states of its own, as the API gives it.
fn stated_by(entry: &Value) -> Value {
    json!({
        "additional_seconds": entry["additional_seconds"],
        "context_values": entry["context_values"],
    })
}

/// platform/entries#Time and values taken along by a move
/// platform/entries#What is taken along
#[tokio::test]
async fn a_moved_candidate_begins_with_the_time_and_the_values_of_the_entry_they_left() {
    let mut published = with_stated().await;
    let make_up = make_up(&published).await;
    let entry = published.entry().to_string();

    let moved: Value = move_entry(
        &published,
        &published.session,
        (&entry, &make_up),
        "Taken ill, 09:20",
    )
    .await
    .json_with(StatusCode::OK);

    assert_eq!(stated_by(&moved["added"]), stated());
    assert_eq!(moved["left_out"], json!([]));
    let listed = format!("/v1/examinations/{make_up}/entries");
    let listed = published.instance.read(&listed, &published.session).await;
    assert_eq!(stated_by(&listed["data"][0]), stated());

    let opened = publish(&published.instance, &published.session, &make_up).await;
    assert_eq!(opened.status(), StatusCode::OK, "{}", opened.text());
    published.codes = access_codes(&published.instance, &published.session, &make_up).await;
    published.examination = make_up;
    let entry_token = published.enter(published.entry()).await;
    let admitted = published.admit(published.entry()).await;
    assert_eq!(admitted.status(), StatusCode::OK, "{}", admitted.text());
    let access: Value = published.start(&entry_token).await.json();
    let first = provatia_kernel_testing::send_as_candidate(
        access["candidate_session_token"].as_str().expect("a token"),
        Method::GET,
        &[
            "v1",
            "attempts",
            access["attempt"].as_str().expect("an attempt"),
            "item",
        ],
        None,
    )
    .await;
    let seconds = left(&first, "P1");
    assert!((8_940.0..=9_000.0).contains(&seconds), "{first}");
}

/// platform/entries#Test without the time limits of the other
#[tokio::test]
async fn a_move_leaves_out_the_time_that_the_other_test_does_not_limit() {
    let published = with_stated().await;
    let other = draft_of(&published, &context_package()).await;
    let entry = published.entry().to_string();

    let moved: Value = move_entry(
        &published,
        &published.session,
        (&entry, &other),
        "Taken ill, 09:20",
    )
    .await
    .json_with(StatusCode::OK);

    let added = &moved["added"];
    assert_eq!(added["context_values"], stated()["context_values"]);
    assert!(
        added
            .get("additional_seconds")
            .is_none_or(|time| *time == json!({}))
    );
    assert_eq!(moved["left_out"], times_left_out());
}

/// platform/entries#Absent entered with the score of the earlier stage
#[tokio::test]
async fn an_addition_takes_the_score_from_elsewhere_along_and_a_repeat_changes_nothing() {
    let published = Published::by_administrator((&second_stage_package(), 1), &open_window()).await;
    let entry = format!(
        "/v1/examinations/{}/entries/{}",
        published.examination,
        published.entry()
    );
    let given = give(
        &published.instance,
        &published.session,
        (&entry, "SKD"),
        json!({ "value": 398 }),
    )
    .await;
    assert!(given.status().is_success(), "{}", given.text());
    let make_up = make_up(&published).await;

    let entered: Value = enter_in(&published, &make_up, &json!({}))
        .await
        .json_with(StatusCode::OK);
    let again: Value = enter_in(&published, &make_up, &json!({}))
        .await
        .json_with(StatusCode::OK);

    assert_eq!(entered["added"][0]["outcomes"], json!({ "SKD": 398.0 }));
    assert_eq!(entered["left_out"], json!([]));
    assert_eq!(again["added"], json!([]));
}

/// platform/entries#Score taken along by a move
#[tokio::test]
async fn a_score_taken_along_stands_in_the_record_with_who_gave_it_when_why_and_where() {
    let published = Published::by_administrator((&second_stage_package(), 1), &open_window()).await;
    let examination = &*published.examination;
    let entry = published.entry().to_string();
    let path = format!("/v1/examinations/{examination}/entries/{entry}");
    for score in [
        json!({ "value": 350 }),
        json!({ "value": 398, "reason": "Objection 14 upheld" }),
    ] {
        let given = give(
            &published.instance,
            &published.session,
            (&path, "SKD"),
            score,
        )
        .await;
        assert_eq!(given.status(), StatusCode::OK, "{}", given.text());
    }
    let scores_in = async |examination: &str, entry: &Value| {
        let entry = entry["id"].as_str().expect("an entry");
        let mut record = record_of(&published, examination, entry).await;
        record.retain(|happening| happening["type"] == "entry.score_given");
        record
    };
    let given = scores_in(examination, &json!({ "id": entry })).await;
    assert_eq!(given.len(), 2, "{given:?}");
    let first = format!("/v1/examinations/{examination}");
    let first = published.instance.read(&first, &published.session).await;
    let mut taken = given[1].clone();
    taken["taken_along_from"] = first["title"].clone();
    let same_test = make_up(&published).await;
    let without_score = draft_of(&published, &context_package()).await;
    let target = make_up(&published).await;

    let entered = async |to: &str| -> Value {
        let entered = enter_in(&published, to, &json!({})).await;
        entered.json_with(StatusCode::OK)["added"][0].clone()
    };
    let entered = [entered(&same_test).await, entered(&without_score).await];
    let to = (&*entry, &*target);
    let moved: Value = move_entry(&published, &published.session, to, "Taken ill, 09:20")
        .await
        .json_with(StatusCode::OK);

    assert_eq!(scores_in(&same_test, &entered[0]).await, [taken.clone()]);
    assert_eq!(
        scores_in(&without_score, &entered[1]).await,
        [] as [Value; 0]
    );
    assert_eq!(scores_in(&target, &moved["added"]).await, [taken]);
}

/// platform/entries#Told before anybody is entered
#[tokio::test]
async fn a_preview_names_what_the_other_test_does_not_take_and_enters_nobody() {
    let published = with_stated().await;
    let other = draft_of(&published, &context_package()).await;
    let preview = json!({ "preview": true });

    let told: Value = enter_in(&published, &other, &preview)
        .await
        .json_with(StatusCode::OK);

    assert_eq!(told["left_out"], times_left_out());
    let listed = format!("/v1/examinations/{other}/entries");
    let listed = published.instance.read(&listed, &published.session).await;
    assert_eq!(listed["data"], json!([]));
}

/// platform/entries#Earlier examination a draft whose test was changed
#[tokio::test]
async fn an_addition_leaves_out_the_time_that_the_changed_test_of_a_draft_does_not_limit() {
    let (instance, session, credential) = signed_in(&[Role::Author, Role::Invigilator]).await;
    let draft =
        examination_with_entries(&instance, &session, (&two_parts(), 1), &open_window()).await;
    let listed = format!("/v1/examinations/{draft}/entries");
    let listed = instance.read(&listed, &session).await;
    let entry = &listed["data"][0];
    let path = format!(
        "/v1/examinations/{draft}/entries/{}",
        entry["id"].as_str().expect("an entry")
    );
    let changed = instance.patch(&path, &session, &stated()).await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    let second: Value = import_package(&instance, &session, &context_package())
        .await
        .json();
    let test = &second["content"][0];
    assert_eq!(test["version"], 2, "{second}");
    let path = format!("/v1/examinations/{draft}");
    let changed = instance
        .patch(&path, &session, &json!({ "test_version": 2 }))
        .await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    let other = examination_of(&instance, &session, (test, 0), &open_window()).await;
    let answer = publish(&instance, &session, &other).await;

    let entered: Value = instance
        .post(
            &format!("/v1/examinations/{other}/entries"),
            &session,
            &json!({ "candidate_records": [entry["candidate_record"]], "take_along_from": draft }),
        )
        .await
        .json_with(StatusCode::OK);

    assert_eq!(entered["left_out"], times_left_out());
    let mut published =
        Published::conducted((instance, session, credential), other.clone(), &answer).await;
    published.codes = access_codes(&published.instance, &published.session, &other).await;
    published.started(published.entry()).await;
}
