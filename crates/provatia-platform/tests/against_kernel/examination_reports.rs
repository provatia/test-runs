//! The report of a closed examination against a kernel: its attendance list and
//! what happened, and the signatures of the staff.

use provatia_platform::access::Role;
use reqwest::header::IF_MATCH;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::{Answer, SendChecked, wait_for_locks};
use crate::moves::{make_up, move_entry};
use crate::support::Published;

/// Records the incident `text` of `entry` of `published`.
async fn record_incident(published: &Published, entry: &str, text: &str) {
    published
        .instance
        .post(
            &format!(
                "/v1/examinations/{}/entries/{entry}/incidents",
                published.examination
            ),
            &published.session,
            &json!({ "text": text }),
        )
        .await
        .json_with(StatusCode::CREATED);
}

/// The answer to the signature of the report of `published` with `session`.
pub(crate) async fn sign(published: &Published, session: &str) -> Answer {
    published
        .instance
        .sign_report(&published.examination, session, None)
        .await
}

/// platform/invigilation#Report before the close
/// platform/invigilation#Report signed by the invigilator and the coordinator
/// platform/invigilation#Second signature of one staff member
/// platform/invigilation#Signed again after a change
/// platform/invigilation#Incident recorded after the signatures
/// platform/invigilation#Examination of 40 candidates
/// platform/invigilation#Attendance list
/// platform/invigilation#Signing the report
/// platform/invigilation#Signatures of the report
/// platform/invigilation#Report of an examination
/// platform/results-release#Entry moved before the release
#[tokio::test]
async fn a_closed_examination_s_report_lists_its_entries_and_events_and_holds_each_signature() {
    let published = Published::with_entries(3).await;
    let entries = published.entries().await;
    let ids: Vec<&str> = entries
        .iter()
        .map(|entry| entry["id"].as_str().expect("an entry"))
        .collect();
    for id in &ids[..2] {
        published.started(id.parse().expect("an entry")).await;
    }
    let make_up = make_up(&published).await;
    let moved = move_entry(
        &published,
        &published.session,
        (ids[1], &make_up),
        "Taken ill",
    )
    .await;
    assert_eq!(moved.status(), StatusCode::OK, "{}", moved.text());
    let before = published
        .instance
        .get(
            &format!("/v1/examinations/{}/report", published.examination),
            &published.session,
        )
        .await;
    assert_eq!(before.status(), StatusCode::CONFLICT);
    assert_eq!(before.json::<Value>()["code"], "examination_not_closed");
    record_incident(&published, ids[0], "Fire alarm at 09:10").await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    published.completed(1).await;
    let coordinator = published
        .staff_session("dewi@example.org", &[Role::Coordinator])
        .await;

    let first = sign(&published, &published.session).await;
    sign(&published, &coordinator).await;
    let again: Value = sign(&published, &published.session).await.json();

    assert_eq!(first.status(), StatusCode::OK, "{}", first.text());
    let attendance = again["attendance"].as_array().expect("an attendance list");
    assert_eq!(attendance.len(), 3);
    let states: Vec<&Value> = attendance
        .iter()
        .map(|attended| &attended["state"])
        .collect();
    assert!(states.contains(&&json!("completed")) && states.contains(&&json!("absent")));
    let moved = attendance
        .iter()
        .find(|attended| attended["entry"] == ids[1])
        .expect("the moved entry");
    assert_eq!(moved["state"], "withdrawn");
    assert_eq!(moved["moved_to"]["title"], "TKA susulan");
    assert!(moved["name"].is_string() && moved["attempts"][0]["started_at"].is_string());
    let kinds: Vec<&str> = again["happenings"]
        .as_array()
        .expect("happenings")
        .iter()
        .filter_map(|happening| happening["type"].as_str())
        .collect();
    assert!(kinds.contains(&"entry.moved") && kinds.contains(&"incident.recorded"));
    assert!(!kinds.contains(&"attempt.terminated"), "{kinds:?}");
    let signatures = again["signatures"].as_array().expect("signatures");
    assert_eq!(signatures.len(), 2, "{signatures:?}");
    assert!(
        signatures
            .iter()
            .all(|signature| signature["current"] == true)
    );

    record_incident(&published, ids[2], "A phone found under a desk").await;
    let changed: Value = published
        .instance
        .read(
            &format!("/v1/examinations/{}/report", published.examination),
            &published.session,
        )
        .await;
    assert!(
        changed["signatures"]
            .as_array()
            .expect("signatures")
            .iter()
            .all(|signature| signature["current"] == false)
    );
    let signed_again: Value = sign(&published, &published.session).await.json();
    let currents: Vec<&Value> = signed_again["signatures"]
        .as_array()
        .expect("signatures")
        .iter()
        .map(|signature| &signature["current"])
        .collect();
    assert_eq!(currents, [&json!(false), &json!(false), &json!(true)]);

    let administrator = published
        .staff_session("rina.halim@example.org", &[Role::Administrator])
        .await;
    let released = published.release(&administrator, None).await;
    assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
    assert!(!released.text().contains(ids[1]));
}

/// Whether each signature of the report of `published` still holds what was
/// signed, as `read`, the report, says it.
fn standing(read: &Value) -> Vec<bool> {
    (read["signatures"].as_array().expect("signatures").iter())
        .map(|signature| signature["current"] == true)
        .collect()
}

/// platform/invigilation#Incident recorded before the signature
#[tokio::test]
async fn a_report_is_signed_as_it_was_read_and_not_as_it_became_since() {
    let published = Published::with_entries(1).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let (instance, session) = (&published.instance, &published.session);
    let report = format!("/v1/examinations/{}/report", published.examination);
    let read = instance.tag_of(&report, session).await.expect("a tag");
    record_incident(&published, &published.entry().to_string(), "A phone found").await;

    let refused = instance
        .with_session(Method::POST, &format!("{report}/signatures"), session)
        .header(IF_MATCH, read)
        .send_checked()
        .await;

    assert_eq!(refused.status(), StatusCode::PRECONDITION_FAILED);
    assert_eq!(refused.json::<Value>()["code"], "precondition_failed");
    let unsigned = instance.read(&report, session).await;
    assert_eq!(unsigned["signatures"], json!([]));
    let signed: Value = sign(&published, session).await.json();
    assert_eq!(standing(&signed), [true]);
    let happened = signed["happenings"].as_array().expect("happenings");
    let last = happened.last().expect("the incident");
    assert_eq!(last["incident"]["text"], "A phone found");
}

/// The type and the actor of each of `happened`, but for what `entry` did not
/// go through, where one is given.
fn told<'a>(happened: &'a Value, entry: Option<&str>) -> Vec<(&'a str, &'a str)> {
    (happened["happenings"]
        .as_array()
        .expect("happenings")
        .iter())
    .filter(|happening| entry.is_none_or(|entry| happening["entry"] == entry))
    .map(|happening| (&happening["type"], &happening["actor"]))
    .filter_map(|(kind, actor)| kind.as_str().zip(actor.as_str()))
    .collect()
}

/// platform/invigilation#Closed while candidates write
#[tokio::test]
async fn a_close_on_request_is_told_by_who_asked_for_it_and_for_each_attempt_it_ended() {
    let published = Published::with_entries(3).await;
    let entries = published.entries().await;
    let [removed, writing, absent] =
        [0, 1, 2].map(|place| entries[place]["id"].as_str().expect("an entry").to_owned());
    for entry in [&removed, &writing] {
        published.started(entry.parse().expect("an entry")).await;
    }
    let ended = published
        .act(&format!("entries/{removed}/termination"))
        .await;
    assert_eq!(ended.status(), StatusCode::OK, "{}", ended.text());
    let instance = &published.instance;
    let administrator = published
        .staff_session("rina.halim@example.org", &[Role::Administrator])
        .await;
    let who = async |session: &str| -> (String, String) {
        let me = instance.read("/v1/me", session).await;
        let of = |member: &str| me[member].as_str().expect("a text").to_owned();
        (of("id"), of("display_name"))
    };
    let (invigilator, _) = who(&published.session).await;
    let (closer, name) = who(&administrator).await;
    let path = format!("/v1/examinations/{}", published.examination);

    let answer = instance
        .post(&format!("{path}/close"), &administrator, None)
        .await;

    assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
    published.completed(2).await;
    // An invigilator lists no staff member, and reads the name here.
    let report = instance
        .read(&format!("{path}/report"), &published.session)
        .await;
    let close = ("examination.closed", closer.as_str());
    let termination = ("attempt.terminated", invigilator.as_str());
    assert_eq!(told(&report, Some(&removed)), [termination]);
    assert_eq!(told(&report, Some(&writing)), [close]);
    assert_eq!(told(&report, Some(&absent)), []);
    let all = told(&report, None);
    assert_eq!(
        all.iter().filter(|told| **told == close).count(),
        2,
        "{all:?}"
    );
    let staff = report["staff"].as_array().expect("the staff");
    assert!(
        staff.contains(&json!({ "id": closer, "name": name })),
        "{staff:?}"
    );

    for (entry, end) in [
        (&removed, ("terminated", invigilator.as_str())),
        (&writing, close),
    ] {
        let record = instance
            .read(
                &format!("{path}/entries/{entry}/record"),
                &published.session,
            )
            .await;
        let ends: Vec<_> = told(&record, None)
            .into_iter()
            .filter(|(kind, _)| ["terminated", "examination.closed"].contains(kind))
            .collect();
        assert_eq!(ends, [end], "{record}");
    }
}

/// platform/invigilation#Candidate renamed after the signature
#[tokio::test]
async fn a_signature_holds_no_longer_once_a_candidate_of_the_report_has_another_name() {
    let published = Published::with_entries(1).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let (instance, session) = (&published.instance, &published.session);
    let signed: Value = sign(&published, session).await.json();
    assert_eq!(standing(&signed), [true]);
    let records = instance.read("/v1/candidate-records", session).await;
    let record = records["data"][0]["id"].as_str().expect("a record");

    let named = instance
        .patch(
            &format!("/v1/candidate-records/{record}"),
            session,
            &json!({ "name": "Ani Wijaya Kusuma" }),
        )
        .await;

    assert_eq!(named.status(), StatusCode::OK, "{}", named.text());
    let report = format!("/v1/examinations/{}/report", published.examination);
    let changed = instance.read(&report, session).await;
    assert_eq!(changed["attendance"][0]["name"], "Ani Wijaya Kusuma");
    assert_eq!(standing(&changed), [false]);
    let again: Value = sign(&published, session).await.json();
    assert_eq!(standing(&again), [false, true]);
}

/// platform/invigilation#Signature by a platform credential
/// platform/invigilation#Report read by a proctoring service
#[tokio::test]
async fn a_platform_credential_reads_the_report_without_names_and_signs_none() {
    let published = Published::with_entries(1).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let administrator = published
        .staff_session("rina.halim@example.org", &[Role::Administrator])
        .await;
    let issued = published
        .instance
        .platform_credential(&administrator, &["invigilation:read", "invigilation:write"])
        .await;
    let credential = issued["secret"].as_str().expect("a secret");
    let by_credential = published
        .instance
        .request(
            Method::POST,
            &format!(
                "/v1/examinations/{}/report/signatures",
                published.examination
            ),
        )
        .bearer_auth(credential)
        .send_checked()
        .await;
    assert_eq!(by_credential.status(), StatusCode::FORBIDDEN);
    assert_eq!(
        by_credential.json::<Value>()["code"],
        "staff_member_required"
    );
    sign(&published, &published.session).await;
    let read_by_credential: Value = published
        .instance
        .request(
            Method::GET,
            &format!("/v1/examinations/{}/report", published.examination),
        )
        .bearer_auth(credential)
        .send_checked()
        .await
        .json();
    let unnamed = &read_by_credential["attendance"][0];
    assert!(unnamed.get("name").is_none() && unnamed.get("reference").is_none());
    assert!(unnamed["number"].is_number());
    assert_eq!(standing(&read_by_credential), [true]);
}

/// platform/invigilation#Second signature of one staff member
#[tokio::test]
async fn two_signatures_of_one_staff_member_at_once_leave_one() {
    let published = Published::with_entries(1).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let pool = &published.instance.database.pool;
    // Both read the report before either writes its signature.
    let mut writing = pool.begin().await.expect("a transaction");
    sqlx::query("LOCK TABLE report_signatures IN SHARE MODE")
        .execute(&mut *writing)
        .await
        .expect("the lock");
    let release = async {
        wait_for_locks(pool, 2).await;
        writing.commit().await.expect("the lock released");
    };

    let (first, second, ()) = tokio::join!(
        sign(&published, &published.session),
        sign(&published, &published.session),
        release
    );

    assert_eq!(first.status(), StatusCode::OK);
    assert_eq!(second.status(), StatusCode::OK);
    let signatures: i64 = sqlx::query_scalar("SELECT count(*) FROM report_signatures")
        .fetch_one(pool)
        .await
        .expect("the signatures");
    assert_eq!(signatures, 1);
}
