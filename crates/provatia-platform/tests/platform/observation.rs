//! What an observation needs of the request and of the kernel, on an
//! examination published without a kernel.

use provatia_platform::access::Role;
use provatia_service_testing::database_now;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::instance::SendChecked;
use crate::support::{KERNEL, published_entries};

/// A proctoring service reads no name, and an examination without an open
/// attempt is observed while the kernel does not answer.
#[tokio::test]
async fn an_examination_without_an_open_attempt_is_observed_without_the_kernel_and_without_names() {
    let (instance, organization, examination, entries) = published_entries(KERNEL, 2).await;
    let path = format!("/v1/examinations/{examination}/observation");
    let session = instance
        .staff_session(
            organization,
            "dewi@example.org",
            &[Role::Administrator, Role::Invigilator],
        )
        .await;
    let issued: Value = instance
        .platform_credential(&session, &["invigilation:read"])
        .await;

    let by_service = instance
        .request(Method::GET, &path)
        .bearer_auth(issued["secret"].as_str().expect("a secret"))
        .send_checked()
        .await;
    let by_invigilator = instance
        .with_session(Method::GET, &path, &session)
        .send_checked()
        .await;

    assert_eq!(by_service.status(), StatusCode::OK);
    let by_service: Value = by_service.json();
    let observed = by_service["data"].as_array().expect("the entries");
    assert_eq!(observed.len(), entries.len());
    for entry in observed {
        assert_eq!(entry["state"], "absent");
        assert_eq!(entry.get("name"), None);
        assert_eq!(entry.get("reference"), None);
    }
    let by_invigilator: Value = by_invigilator.json();
    assert!(by_invigilator["data"][0]["name"].is_string());
    assert!(by_invigilator["data"][0]["reference"].is_string());
}

/// platform/invigilation#Waiting since
#[tokio::test]
async fn an_entry_is_observed_with_the_time_it_last_began_to_wait_until_it_is_refused() {
    let (instance, organization, examination, entries) = published_entries(KERNEL, 1).await;
    let (entry, code) = &entries[0];
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Invigilator])
        .await;
    let path = format!("/v1/examinations/{examination}");
    let enter = async || {
        let entered = instance
            .request(Method::POST, "/v1/entry")
            .json(&json!({ "access_code": code }))
            .send_checked()
            .await;
        assert_eq!(entered.status(), StatusCode::CREATED);
    };
    let refuse = async || {
        let refused = instance
            .with_session(
                Method::POST,
                &format!("{path}/entries/{entry}/refusal"),
                &session,
            )
            .send_checked()
            .await;
        assert_eq!(refused.status(), StatusCode::OK);
    };
    let observe = async |path: String| -> Value {
        instance
            .with_session(Method::GET, &path, &session)
            .send_checked()
            .await
            .json()
    };

    let pool = &instance.database.pool;
    enter().await;
    refuse().await;
    let before = database_now(pool).await;
    enter().await;
    let waiting = observe(format!("{path}/observation")).await["data"][0].clone();
    let alone = observe(format!("{path}/entries/{entry}/observation")).await;
    refuse().await;
    let refused = observe(format!("{path}/observation")).await["data"][0].clone();
    let after = database_now(pool).await;

    let since = waiting["waiting_began_at"].as_str().expect("a time");
    let since = OffsetDateTime::parse(since, &Rfc3339).expect("a time");
    assert!(before <= since && since <= after);
    assert_eq!(alone, waiting);
    assert_eq!(refused["state"], "absent");
    assert_eq!(refused.get("waiting_began_at"), None);
}

/// platform/invigilation#Candidate found by reference
#[tokio::test]
async fn an_observation_by_the_start_of_a_reference_lists_its_entries_alone() {
    let (instance, organization, examination, entries) = published_entries(KERNEL, 3).await;
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Invigilator])
        .await;
    let observed = |query: &'static str| {
        let request = instance.with_session(
            Method::GET,
            &format!("/v1/examinations/{examination}/observation?{query}"),
            &session,
        );
        async move {
            let answer = request.send_checked().await;
            assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
            let listed: Value = answer.json();
            listed["data"]
                .as_array()
                .expect("the entries")
                .iter()
                .map(|entry| entry["reference"].clone())
                .collect::<Vec<_>>()
        }
    };

    assert_eq!(
        observed("starts_with=2027-0043").await,
        [json!("2027-0043")]
    );
    assert_eq!(observed("starts_with=bUDI").await.len(), entries.len());
    assert_eq!(
        observed("starts_with=2027-0043&standing=waiting").await,
        [] as [Value; 0]
    );
}
