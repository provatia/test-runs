//! The record of an entry, from the assessment platform's events and
//! incidents and the kernel's activity trail.

use provatia_kernel_client::AttemptId;
use provatia_platform::access::Role;
use provatia_platform::{expiry, organizations};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::support::{Published, end, taken_attempt, timed_package};

/// Saves the response to `item` of `attempt` as its candidate, who holds
/// `token` and is taken there, which reads the item once more than its
/// arrival does.
async fn answer(token: &str, attempt: &str, item: &str) {
    let view = provatia_kernel_testing::move_to_item(token, attempt, item).await;
    provatia_kernel_testing::send_as_candidate(
        token,
        Method::POST,
        &["v1", "attempts", attempt, "items", item, "responses"],
        Some(json!({
            "save": format!("save-{item}"),
            "revision": view["revision"],
            "responses": { "RESPONSE": { "base": { "identifier": "A" } } },
        })),
    )
    .await;
}

/// The key and the number of each item a response was saved to, in the
/// record `happened`.
fn answered(happened: &[Value]) -> Vec<Value> {
    happened
        .iter()
        .filter(|happening| happening["type"] == "response_saved")
        .map(|happening| json!([happening["item"], happening["number"]]))
        .collect()
}

/// platform/invigilation#Reconstructing a disputed attempt
#[tokio::test]
async fn the_record_of_an_entry_tells_what_happened_in_order_with_who_did_it() {
    let published = Published::of_package(&timed_package(1..=2, 3_000), 1).await;
    let entry = published.entry();
    let instance = &published.instance;
    let rina = instance.read("/v1/me", &published.session).await["id"].clone();
    let other = published
        .staff_session("ani@example.org", &[Role::Invigilator])
        .await;
    let ani = instance.read("/v1/me", &other).await["id"].clone();
    let path = format!("/v1/examinations/{}/entries/{entry}", published.examination);
    let by_ani = async |action: &str, body: &Value| {
        let answer = instance
            .post(&format!("{path}/{action}"), &other, body)
            .await;
        assert!(answer.status().is_success(), "{}", answer.text());
    };
    published.enter(entry).await;
    by_ani("refusal", &json!({})).await;
    let first = published.started(entry).await;
    let (token, attempt) = taken_attempt(&published, &first).await;
    answer(&token, &attempt, "I1").await;
    let suspended = published.act(&format!("entries/{entry}/suspension")).await;
    assert_eq!(suspended.status(), StatusCode::OK);
    by_ani("resumption", &json!({})).await;
    by_ani("time", &json!({ "seconds": 900 })).await;
    by_ani("incidents", &json!({ "text": "The computer failed" })).await;
    let second = published.started(entry).await;
    let (token, _) = taken_attempt(&published, &second).await;
    answer(&token, &attempt, "I2").await;
    end(&token, &attempt).await;

    let record = instance
        .read(&format!("{path}/record"), &published.session)
        .await;

    let happened = record["happenings"].as_array().expect("the record");
    let told: Vec<(&str, &Value)> = happened
        .iter()
        .map(|happening| {
            (
                happening["type"].as_str().expect("a type"),
                &happening["actor"],
            )
        })
        .collect();
    let candidate = json!("candidate");
    assert_eq!(
        told,
        [
            ("entry.waiting", &candidate),
            ("entry.refused", &ani),
            ("entry.waiting", &candidate),
            ("entry.admitted", &rina),
            ("item_viewed", &candidate),
            ("item_viewed", &candidate),
            ("response_saved", &candidate),
            ("suspended", &rina),
            ("resumed", &ani),
            ("time_granted", &ani),
            ("incident.recorded", &ani),
            ("entry.waiting", &candidate),
            ("entry.admitted", &rina),
            ("item_viewed", &candidate),
            ("navigated", &candidate),
            ("item_viewed", &candidate),
            ("item_viewed", &candidate),
            ("response_saved", &candidate),
            ("attempt_completed", &candidate),
        ]
    );
    assert_eq!(answered(happened), [json!(["I1", 1]), json!(["I2", 2])]);
    let times: Vec<OffsetDateTime> = happened
        .iter()
        .map(|happening| {
            let time = happening["occurred_at"].as_str().expect("a time");
            OffsetDateTime::parse(time, &Rfc3339).expect("an RFC 3339 time")
        })
        .collect();
    assert!(times.is_sorted(), "{times:?}");
    let the = |kind: &str| {
        happened
            .iter()
            .find(|happening| happening["type"] == kind)
            .expect("the happening")
    };
    assert_eq!(the("time_granted")["unit"], "timed");
    assert_eq!(the("time_granted")["seconds"], 900);
    assert_eq!(
        the("incident.recorded")["incident"]["text"],
        "The computer failed"
    );
    assert_eq!(the("response_saved")["item"], "I1");
    // The first admission comes before the start, and names no attempt.
    assert_eq!(happened[3]["attempt"], Value::Null, "{}", happened[3]);
    for named in happened[4..].iter().filter(|happening| {
        happening["type"] != "entry.waiting" || happening["attempt"].is_string()
    }) {
        assert_eq!(named["attempt"], attempt, "{named}");
    }
}

/// Both use the one credential of the assessment platform.
///
/// platform/invigilation#Act of another client of the kernel
#[tokio::test]
async fn the_record_of_an_entry_names_nobody_for_what_another_client_of_the_kernel_did() {
    let published = Published::of_package(&timed_package(1..=1, 3_000), 1).await;
    let entry = published.entry();
    let entry_token = published.started(entry).await;
    let (_, attempt) = taken_attempt(&published, &entry_token).await;
    let attempt = AttemptId::from(attempt);
    let (kernel, instance) = (&published.kernel, &published.instance);
    let suspended = kernel
        .suspend_attempt(&attempt, None, None, "elsewhere-1")
        .await;
    suspended.expect("another client suspends the attempt");
    let resumed = kernel
        .resume_attempt(&attempt, false, None, "elsewhere-2")
        .await;
    resumed.expect("another client resumes it");
    for act in ["suspension", "resumption"] {
        let done = published.act(&format!("entries/{entry}/{act}")).await;
        assert_eq!(done.status(), StatusCode::OK, "{}", done.text());
    }

    let path = format!(
        "/v1/examinations/{}/entries/{entry}/record",
        published.examination
    );
    let record = instance.read(&path, &published.session).await;

    let by: Vec<&Value> = (record["happenings"].as_array().expect("the record").iter())
        .filter(|happening| {
            ["suspended", "resumed"]
                .map(Value::from)
                .contains(&happening["type"])
        })
        .map(|happening| &happening["actor"])
        .collect();
    let staff = &instance.read("/v1/me", &published.session).await["id"];
    let nobody = &json!("assessment_platform");
    assert_eq!(by, [nobody, nobody, staff, staff]);
}

/// platform/invigilation#Record after the events are deleted
///
/// An entry of no attempt has its record without the kernel's.
#[tokio::test]
async fn an_entry_never_admitted_has_a_record_without_an_attempt_after_its_events_are_deleted() {
    let published = Published::with_entries(1).await;
    let entry = published.entry();
    published.enter(entry).await;
    let pool = &published.instance.database.pool;
    // Events older than 90 days, which no test may wait for.
    sqlx::query("UPDATE events SET occurred_at = occurred_at - interval '91 days'")
        .execute(pool)
        .await
        .expect("the events are made old");
    let organizations = organizations::list(pool).await.expect("the organisations");
    expiry::delete_expired(pool, organizations[0].id)
        .await
        .expect("the expired records are deleted");
    let events: i64 = sqlx::query_scalar("SELECT count(*) FROM events")
        .fetch_one(pool)
        .await
        .expect("the events left");
    assert_eq!(events, 0);

    let record = published
        .instance
        .read(
            &format!(
                "/v1/examinations/{}/entries/{entry}/record",
                published.examination
            ),
            &published.session,
        )
        .await;

    assert_eq!(record["entry"], entry.to_string());
    let happened = record["happenings"].as_array().expect("the record");
    assert_eq!(happened.len(), 1);
    assert_eq!(happened[0]["type"], "entry.waiting");
    assert_eq!(happened[0].get("attempt"), None);
}
