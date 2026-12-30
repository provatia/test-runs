//! What the organisation holds about a candidate, as an archive for the
//! person who asks for a copy.

use std::collections::BTreeMap;
use std::io::{Cursor, Read as _};

use provatia_platform::access::{Role, Scope};
use reqwest::header::CONTENT_TYPE;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use zip::ZipArchive;

use crate::instance::SendChecked as _;
use crate::support::{
    Published, drawing_bytes, end, open_window, taken_attempt, the_attempt, written_and_drawn,
};

/// The files of the archive `session` exports of the candidate record
/// `record`, by their names.
pub(crate) async fn exported(
    published: &Published,
    session: &str,
    record: &str,
) -> BTreeMap<String, Vec<u8>> {
    let path = format!("/v1/candidate-records/{record}/export");
    let answer = published.instance.get(&path, session).await;
    assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
    let mut archive = ZipArchive::new(Cursor::new(answer.body())).expect("an archive");
    (0..archive.len())
        .map(|place| {
            let mut file = archive.by_index(place).expect("a file");
            let mut content = Vec::new();
            file.read_to_end(&mut content).expect("its content");
            (file.name().expect("a name").into_owned(), content)
        })
        .collect()
}

/// The document of the archive `files`.
pub(crate) fn document(files: &BTreeMap<String, Vec<u8>>) -> Value {
    serde_json::from_slice(&files["candidate.json"]).expect("a document")
}

/// Marks the essay and the drawing of the one attempt of `published`, closes
/// the examination, and releases its results as `administrator`.
async fn mark_and_release(published: &Published, administrator: &str) {
    for item in ["ESSAY", "DRAWING"] {
        let taken = published.take_item(administrator, item).await;
        let taken = taken.json_with(StatusCode::CREATED);
        let response = taken["id"].as_str().expect("a response");
        let marked = published
            .mark(administrator, response, &json!({ "SCORE": 4 }))
            .await;
        assert!(marked.status().is_success(), "{}", marked.text());
    }
    published.final_results(1).await;
    let closed = published.close().await;
    assert_eq!(closed.status(), StatusCode::OK, "{}", closed.text());
    let released = published.release(administrator, None).await;
    assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
}

/// Has the organisation hold photos, and stores one of the candidate record
/// `record`, as `administrator`.
async fn store_photo(published: &Published, administrator: &str, record: &str) {
    let instance = &published.instance;
    let held = json!({ "photo_retention_days": 365 });
    instance
        .patch("/v1/organization", administrator, &held)
        .await
        .json_with(StatusCode::OK);
    let photo = format!("/v1/candidate-records/{record}/photo");
    instance
        .with_session(Method::PUT, &photo, administrator)
        .header(CONTENT_TYPE, "image/png")
        .body(drawing_bytes())
        .send_checked()
        .await
        .json_with(StatusCode::OK);
}

/// platform/candidates#Candidate who asks for their data
/// platform/candidates#Results that wait for their release
/// platform/candidates#Questions with a right answer
/// platform/audit#Copy for a candidate
#[tokio::test]
async fn a_copy_holds_what_a_candidate_wrote_and_drew_once_their_results_are_released() {
    let published = written_and_drawn().await;
    let attempt = the_attempt(&published).await;
    let instance = &published.instance;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let entry = &published.entries().await[0];
    let record = entry["candidate_record"].as_str().expect("a record");
    let group = instance
        .post("/v1/groups", &administrator, &json!({ "name": "Year 12" }))
        .await
        .json_with(StatusCode::CREATED);
    let members = format!("/v1/groups/{}/members", group["id"].as_str().expect("one"));
    let named = json!({ "candidate_records": [record] });
    instance
        .post(&members, &administrator, &named)
        .await
        .json_with(StatusCode::OK);
    published
        .another_examination("Resit", &[&entry["candidate_record"]])
        .await;
    store_photo(&published, &administrator, record).await;
    let titles = |copy: &Value| {
        let examinations = copy["examinations"].as_array().expect("the examinations");
        examinations
            .iter()
            .map(|held| {
                let attempts = held["attempts"].as_array().map_or(0, Vec::len);
                json!([held["title"], held["awaiting_release"], attempts])
            })
            .collect::<Vec<_>>()
    };

    let rank = json!({ "outcomes": ["SCORE"], "shown_to_candidates": false });
    let ranked = published.change(&json!({ "rank": rank })).await;
    assert_eq!(ranked.status(), StatusCode::OK, "{}", ranked.text());

    let before = exported(&published, &administrator, record).await;
    mark_and_release(&published, &administrator).await;
    let after = exported(&published, &administrator, record).await;

    let files = before.keys().collect::<Vec<_>>();
    assert_eq!(files, ["candidate.json", "photo.jpg"]);
    assert_eq!(
        titles(&document(&before)),
        [
            json!(["Planets, January", true, 0]),
            json!(["Resit", true, 0])
        ]
    );
    let copy = document(&after);
    assert_eq!(copy["candidate_record"]["name"], entry["name"]);
    assert_eq!(copy["groups"][0]["name"], "Year 12");
    assert_eq!(copy["audit_records"][0]["action"], "candidate.create");
    assert_eq!(
        titles(&copy),
        [
            json!(["Planets, January", false, 1]),
            json!(["Resit", true, 0])
        ]
    );
    let taken = &copy["examinations"][0];
    assert_eq!(taken["rank"]["ranked"], 1, "{taken}");
    let happened = taken["record"]["happenings"].as_array().expect("a record");
    assert!(
        happened.iter().any(|each| each["type"] == "entry.admitted"),
        "{happened:?}"
    );
    let items = taken["attempts"][0]["items"].as_array().expect("its items");
    let essay = items.iter().find(|item| item["key"] == "ESSAY");
    let essay = essay.expect("the essay");
    assert_eq!(essay["comment"], "Check the dust");
    assert!(essay["responses"]["RESPONSE"].is_object(), "{essay}");
    let choice = items.iter().find(|item| item["key"] == "MOONS");
    let choice = choice.expect("the choice");
    assert!(choice["outcomes"]["SCORE"].is_object(), "{choice}");
    for right in ["correct_responses", "correct_labels"] {
        assert!(choice.get(right).is_none(), "{choice}");
    }
    let drawing = items.iter().find(|item| item["key"] == "DRAWING");
    let file = &drawing.expect("the drawing")["responses"]["RESPONSE"]["base"]["file"];
    let drawing = format!(
        "{}-{}.png",
        attempt.as_str(),
        file["id"].as_str().expect("a file")
    );
    assert_eq!(
        after.keys().collect::<Vec<_>>(),
        [drawing.as_str(), "candidate.json", "photo.jpg"]
    );
    assert_eq!(after[&drawing], drawing_bytes());
    assert!(after["photo.jpg"].starts_with(&[0xFF, 0xD8, 0xFF]));

    let recorded: Vec<String> =
        sqlx::query_scalar("SELECT resource FROM audit_records WHERE action = 'candidate.export'")
            .fetch_all(&instance.database.pool)
            .await
            .expect("the audit trail");
    assert_eq!(recorded, [record, record]);
}

/// platform/candidates#Candidates whom no release reaches
/// platform/candidates#Reason of a withdrawal
#[tokio::test]
async fn a_copy_waits_for_no_release_of_an_absent_candidate_or_of_a_cancelled_result() {
    let mut members = open_window();
    members["candidates_may_cancel"] = json!(true);
    let files = provatia_service_testing::content::files();
    let published = Published::by_administrator((&files, 2), &members).await;
    let entry_token = published.started(published.entry()).await;
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    end(&token, &attempt).await;
    published.completed(1).await;
    let choice = format!("/v1/entry/attempts/{attempt}/choice");
    let cancelled = published
        .instance
        .request(Method::POST, &choice)
        .bearer_auth(&entry_token)
        .json(&json!({ "choice": "cancelled" }))
        .send_checked()
        .await;
    assert_eq!(cancelled.status(), StatusCode::OK, "{}", cancelled.text());
    let closed = published.close().await;
    assert_eq!(closed.status(), StatusCode::OK, "{}", closed.text());
    let reason = "Another person at the door";
    let withdrawal = format!(
        "/v1/examinations/{}/entries/{}/withdrawal",
        published.examination, published.codes[1].0
    );
    let withdrawn = (published.instance)
        .post(
            &withdrawal,
            &published.session,
            &json!({ "reason": reason }),
        )
        .await;
    assert_eq!(withdrawn.status(), StatusCode::OK, "{}", withdrawn.text());

    for entry in published.entries().await {
        let record = entry["candidate_record"].as_str().expect("a record");
        let copy = document(&exported(&published, &published.session, record).await);
        let held = &copy["examinations"][0];
        assert_eq!(held["awaiting_release"], false, "{held}");
        let statuses: Vec<&Value> = (held["attempts"].as_array().expect("the attempts").iter())
            .map(|attempt| &attempt["status"])
            .collect();
        if entry["id"] == published.entry().to_string() {
            assert_eq!(statuses, ["cancelled"]);
        } else {
            assert_eq!(statuses, [""; 0]);
            let happened = held["record"]["happenings"].as_array().expect("a record");
            assert_eq!(happened.last().expect("it")["stated_reason"], reason);
        }
    }
}

/// platform/candidates#Scope for a part alone
#[tokio::test]
async fn a_copy_is_refused_to_a_credential_that_may_not_read_a_part_of_it() {
    let published = Published::with_entries(1).await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let record = published.entries().await[0]["candidate_record"].clone();
    let path = format!(
        "/v1/candidate-records/{}/export",
        record.as_str().expect("a record")
    );
    let but_marks: Vec<&str> = Scope::ALL
        .iter()
        .filter(|scope| **scope != Scope::MarksRead)
        .map(|scope| scope.name())
        .collect();
    let issued = published
        .instance
        .platform_credential(&administrator, &but_marks)
        .await;

    let refused = published
        .instance
        .request(Method::GET, &path)
        .bearer_auth(issued["secret"].as_str().expect("a secret"))
        .send_checked()
        .await
        .json_with(StatusCode::FORBIDDEN);

    assert_eq!(refused["code"], "missing_scope");
    let detail = refused["detail"].as_str().expect("a detail");
    assert!(detail.contains("marks:read"), "{detail}");
}
