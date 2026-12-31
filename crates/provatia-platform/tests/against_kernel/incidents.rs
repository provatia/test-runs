//! Incidents, recorded and listed, with the attempt that was open when each
//! occurred, and gone with their entry.

use provatia_platform::access::Role;
use provatia_platform::id::EntryId;
use reqwest::header::LOCATION;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::instance::{Answer, SendChecked};
use crate::support::{Published, every_row, taken_attempt};

/// The answer to recording `incident` of `entry`, as the invigilator.
async fn record(published: &Published, entry: EntryId, incident: &Value) -> Answer {
    published
        .instance
        .post(
            &format!(
                "/v1/examinations/{}/entries/{entry}/incidents",
                published.examination
            ),
            &published.session,
            incident,
        )
        .await
}

/// The incidents the invigilator lists with `query`.
async fn listed(published: &Published, query: &str) -> Value {
    published
        .instance
        .read(
            &format!(
                "/v1/examinations/{}/incidents{query}",
                published.examination
            ),
            &published.session,
        )
        .await
}

/// The text of each incident of `page`, in its order.
fn texts(page: &Value) -> Vec<&str> {
    page["data"]
        .as_array()
        .expect("the incidents")
        .iter()
        .map(|incident| incident["text"].as_str().expect("a text"))
        .collect()
}

/// The time `minutes` before now, as the API writes it.
fn minutes_ago(minutes: i64) -> String {
    before_now(time::Duration::minutes(minutes))
}

/// The time `earlier` before now, as the API writes it.
fn before_now(earlier: time::Duration) -> String {
    (OffsetDateTime::now_utc() - earlier)
        .format(&Rfc3339)
        .expect("a time")
}

/// An examination of `entries` entries, the first admitted an hour ago,
/// which no test may wait for.
async fn one_admitted(entries: usize) -> (Published, String) {
    let published = Published::with_entries(entries).await;
    let entry_token = published.enter(published.entry()).await;
    let admitted = published.admit(published.entry()).await;
    assert_eq!(admitted.status(), StatusCode::OK);
    let (_, attempt) = taken_attempt(&published, &entry_token).await;
    sqlx::query("UPDATE entry_attempts SET admitted_at = admitted_at - interval '1 hour'")
        .execute(&published.instance.database.pool)
        .await
        .expect("the admission an hour ago");
    (published, attempt)
}

/// platform/invigilation#Incident recorded by an invigilator
/// platform/invigilation#Time in the future
/// services/api-conventions#Location of what a request created
#[tokio::test]
async fn an_incident_names_its_recorder_and_the_attempt_open_when_it_occurred() {
    let (published, attempt) = one_admitted(2).await;
    let entry = published.entry();
    let occurred_at = minutes_ago(3);

    let recorded = record(
        &published,
        entry,
        &json!({ "text": "Mobile telephone on the desk", "occurred_at": occurred_at }),
    )
    .await;
    let before = record(
        &published,
        entry,
        &json!({ "text": "Late arrival", "occurred_at": minutes_ago(90) }),
    )
    .await;
    let now = record(&published, entry, &json!({ "text": "Nosebleed" })).await;
    let future = record(
        &published,
        entry,
        &json!({ "text": "Nosebleed", "occurred_at": before_now(time::Duration::seconds(-90)) }),
    )
    .await;

    assert_eq!(
        recorded.status(),
        StatusCode::CREATED,
        "{}",
        recorded.text()
    );
    let location = recorded.headers()[LOCATION].to_str().expect("a path");
    let read = published.instance.read(location, &published.session).await;
    let recorded: Value = recorded.json();
    let recorded_id = recorded["id"].as_str().expect("an identifier");
    assert!(read.to_string().contains(recorded_id), "{read}");
    let me = published.instance.read("/v1/me", &published.session).await;
    assert_eq!(recorded["text"], "Mobile telephone on the desk");
    let parsed = |time: &Value| {
        OffsetDateTime::parse(time.as_str().expect("a time"), &Rfc3339).expect("an RFC 3339 time")
    };
    let difference = parsed(&recorded["occurred_at"]) - parsed(&json!(occurred_at));
    assert!(difference.abs() < time::Duration::milliseconds(1));
    assert_eq!(recorded["recorder"], me["id"]);
    assert_eq!(recorded["attempt"], attempt);
    assert_eq!(recorded["entry"], entry.to_string());
    assert_eq!(before.json::<Value>().get("attempt"), None);
    let now: Value = now.json();
    assert_eq!(now["attempt"], attempt);
    assert!(parsed(&now["occurred_at"]) <= parsed(&now["recorded_at"]));
    assert_eq!(future.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(future.json::<Value>()["errors"][0]["field"], "/occurred_at");
    let pool = &published.instance.database.pool;
    let audited: Vec<String> =
        sqlx::query_scalar("SELECT resource FROM audit_records WHERE action = 'incident.record'")
            .fetch_all(pool)
            .await
            .expect("the audit records");
    assert_eq!(audited.len(), 3);
    assert!(audited.iter().any(|resource| resource == recorded_id));
    let events: Vec<Value> = sqlx::query_scalar(
        "SELECT state FROM events WHERE type = 'incident.recorded' ORDER BY sequence",
    )
    .fetch_all(pool)
    .await
    .expect("the events");
    assert_eq!(events.len(), 3);
    assert_eq!(events[0]["entry"], entry.to_string());
    assert!(events.iter().all(|state| state.get("text").is_none()));
}

/// platform/invigilation#Incident flagged by a proctoring service
/// platform/invigilation#Incident named by its candidate
/// platform/invigilation#Clock of a proctoring service ahead
#[tokio::test]
async fn a_proctoring_services_incident_holds_its_severity_and_its_code() {
    let published = Published::with_entries(1).await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let scopes = ["invigilation:read", "invigilation:write"];
    let issued: Value = published
        .instance
        .platform_credential(&administrator, &scopes)
        .await;
    let secret = issued["secret"].as_str().expect("a secret");
    let request = async |incident: &Value| {
        published
            .instance
            .request(
                Method::POST,
                &format!(
                    "/v1/examinations/{}/entries/{}/incidents",
                    published.examination,
                    published.entry()
                ),
            )
            .bearer_auth(secret)
            .header("Idempotency-Key", "flag-1")
            .json(incident)
            .send_checked()
            .await
    };
    let flag = json!({
        "text": "A second person in view",
        "severity": 0.8,
        "code": "second_person",
        "occurred_at": before_now(time::Duration::seconds(-30)),
    });

    let flagged = request(&flag).await;
    let repeated = request(&flag).await;

    assert_eq!(flagged.status(), StatusCode::CREATED, "{}", flagged.text());
    let flagged: Value = flagged.json();
    assert_eq!(flagged["recorder"], issued["platform_credential"]["id"]);
    assert_eq!(flagged["severity"], 0.8);
    assert_eq!(flagged["code"], "second_person");
    assert_eq!(flagged["occurred_at"], flagged["recorded_at"]);
    assert_eq!(repeated.json::<Value>(), flagged);
    let mut named = flagged.clone();
    named["name"] = json!("Candidate 1");
    named["reference"] = json!("2027-0001");
    assert_eq!(listed(&published, "").await["data"], json!([named]));
    let incidents = format!("/v1/examinations/{}/incidents", published.examination);
    let by_the_service = published
        .instance
        .request(Method::GET, &incidents)
        .bearer_auth(secret)
        .send_checked()
        .await
        .json_with(StatusCode::OK);
    assert_eq!(by_the_service["data"], json!([flagged]));
}

#[tokio::test]
async fn an_incident_outside_its_bounds_is_refused_naming_the_member() {
    let published = Published::with_entries(1).await;
    for (incident, field) in [
        (json!({}), "/text"),
        (json!({ "text": "" }), "/text"),
        (json!({ "text": "a".repeat(2_001) }), "/text"),
        (json!({ "text": "a\u{7}" }), "/text"),
        (json!({ "text": "a", "severity": 1.01 }), "/severity"),
        (json!({ "text": "a", "severity": -0.01 }), "/severity"),
        (json!({ "text": "a", "code": "c".repeat(101) }), "/code"),
        (json!({ "text": "a", "code": "c\n" }), "/code"),
        (
            json!({ "text": "a", "occurred_at": "09:37" }),
            "/occurred_at",
        ),
    ] {
        let refused = record(&published, published.entry(), &incident).await;
        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(refused.json::<Value>()["errors"][0]["field"], field);
    }
    let longest = json!({
        "text": "a\n".repeat(1_000), "severity": 1, "code": "c".repeat(100),
    });
    let recorded = record(&published, published.entry(), &longest).await;
    assert_eq!(
        recorded.status(),
        StatusCode::CREATED,
        "{}",
        recorded.text()
    );
}

/// platform/invigilation#Incidents of one entry
/// platform/invigilation#Correcting an incident
#[tokio::test]
async fn incidents_are_listed_by_the_time_they_occurred_a_correction_besides_the_first() {
    let published = Published::with_entries(2).await;
    let (first, second) = (published.codes[0].0, published.codes[1].0);
    for (entry, text, minutes) in [
        (first, "Whispering, corrected: reading aloud", 10),
        (second, "Left the room", 30),
        (first, "Whispering", 11),
        (second, "Came back", 20),
        (second, "Asked for paper", 40),
    ] {
        let incident = json!({ "text": text, "occurred_at": minutes_ago(minutes) });
        let recorded = record(&published, entry, &incident).await;
        assert_eq!(recorded.status(), StatusCode::CREATED);
    }
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;

    let of_first = published
        .instance
        .read(
            &format!(
                "/v1/examinations/{}/incidents?entry={first}",
                published.examination
            ),
            &administrator,
        )
        .await;
    let page = listed(&published, "?limit=3").await;
    let cursor = page["next_cursor"].as_str().expect("a cursor").to_owned();
    let rest = listed(&published, &format!("?limit=3&cursor={cursor}")).await;

    assert_eq!(
        texts(&of_first),
        ["Whispering", "Whispering, corrected: reading aloud"]
    );
    assert_eq!(
        texts(&page),
        ["Asked for paper", "Left the room", "Came back"]
    );
    assert_eq!(
        texts(&rest),
        ["Whispering", "Whispering, corrected: reading aloud"]
    );
    assert_eq!(rest.get("next_cursor"), None);
    let description = provatia_platform::endpoints::DESCRIPTION.parse::<Value>();
    let description = description.expect("the description is JSON");
    for (path, item) in description["paths"].as_object().expect("the paths") {
        if path.contains("/incidents") {
            for method in ["put", "patch", "delete"] {
                assert_eq!(item.get(method), None, "{method} {path}");
            }
        }
    }
}

/// platform/invigilation#Incident reported the next day
#[tokio::test]
async fn an_incident_of_a_closed_examination_is_recorded_and_goes_with_the_examination() {
    let (published, attempt) = one_admitted(1).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    published.completed(1).await;

    let recorded = record(
        &published,
        published.entry(),
        &json!({ "text": "Notes found under the desk", "occurred_at": minutes_ago(20) }),
    )
    .await;

    assert_eq!(
        recorded.status(),
        StatusCode::CREATED,
        "{}",
        recorded.text()
    );
    assert_eq!(recorded.json::<Value>()["attempt"], attempt);
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let deleted = published
        .instance
        .delete(
            &format!("/v1/examinations/{}", published.examination),
            &administrator,
        )
        .await;
    assert_eq!(
        deleted.status(),
        StatusCode::NO_CONTENT,
        "{}",
        deleted.text()
    );
    assert!(!every_row(&published.instance).await.contains("notes found"));
}

/// platform/invigilation#Incident after the end of the attempt
#[tokio::test]
async fn an_incident_after_the_end_of_the_attempt_names_none() {
    let (published, _) = one_admitted(1).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    published.completed(1).await;

    let found = json!({ "text": "Question paper found in the corridor" });
    let recorded = record(&published, published.entry(), &found).await;

    let recorded = recorded.json_with(StatusCode::CREATED);
    assert_eq!(recorded.get("attempt"), None, "{recorded}");
}

/// The erasure of a candidate record removes the incidents of its entries,
/// and a cursor that names one of them is refused, not read as the end.
#[tokio::test]
async fn an_erasure_removes_the_incidents_of_the_candidate() {
    let published = Published::with_entries(2).await;
    for (entry, _) in &published.codes {
        for text in ["Telephone rang", "Telephone rang again"] {
            let recorded = record(&published, *entry, &json!({ "text": text })).await;
            assert_eq!(recorded.status(), StatusCode::CREATED);
        }
    }
    let first = listed(&published, "?limit=1").await;
    let cursor = first["next_cursor"].as_str().expect("a cursor").to_owned();
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let erased = published
        .entries()
        .await
        .into_iter()
        .find(|entry| entry["id"] == published.codes[0].0.to_string())
        .expect("the entry")["candidate_record"]
        .clone();

    let answer = published
        .instance
        .delete(
            &format!(
                "/v1/candidate-records/{}",
                erased.as_str().expect("a record")
            ),
            &administrator,
        )
        .await;

    assert!(answer.status().is_success(), "{}", answer.text());
    let left = listed(&published, "").await;
    let left = left["data"].as_array().expect("the incidents");
    assert_eq!(left.len(), 2);
    assert!(
        left.iter()
            .all(|incident| incident["entry"] == published.codes[1].0.to_string())
    );
    let refused = published
        .instance
        .get(
            &format!(
                "/v1/examinations/{}/incidents?cursor={cursor}",
                published.examination
            ),
            &published.session,
        )
        .await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused.json::<Value>()["errors"][0]["field"], "cursor");
}
