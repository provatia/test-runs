//! The removal of the name of a staff member who left: what they did still
//! names them, by the same identifier, and nothing else holds their name.

use provatia_platform::access::Role;
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::instance::Instance;
use crate::support::{rows_of_each_table, three_essays};

/// The name of the staff member who left.
const NAME: &str = "Sari Utami";
/// Their email address.
const ADDRESS: &str = "sari@example.org";

/// The tables of the database that hold `text` in a row.
async fn tables_holding(instance: &Instance, text: &str) -> Vec<String> {
    let text = text.to_lowercase();
    let mut holding: Vec<String> = rows_of_each_table(instance)
        .await
        .into_iter()
        .filter(|(_, rows)| rows.contains(&text))
        .map(|(table, _)| table)
        .collect();
    holding.sort();
    holding
}

/// platform/staff#Name of a marker who left
/// platform/invigilation#Signer who left
#[tokio::test]
async fn what_a_former_staff_member_did_names_them_and_only_their_signature_holds_their_name() {
    let published = three_essays().await;
    let instance = &published.instance;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let session = published
        .staff_session(ADDRESS, &[Role::Marker, Role::Invigilator])
        .await;
    let sari = instance.read("/v1/me", &session).await["id"]
        .as_str()
        .expect("an identifier")
        .to_owned();
    let member = format!("/v1/staff-members/{sari}");
    let named = instance
        .patch(&member, &administrator, &json!({ "display_name": NAME }))
        .await;
    assert_eq!(named.status(), StatusCode::OK, "{}", named.text());
    let post = async |session: &str, path: &str| {
        instance
            .post(path, session, None)
            .await
            .json_with(StatusCode::OK)
    };

    let examination = format!("/v1/examinations/{}", published.examination);
    let (entry, _) = published.codes[3];
    published.started(entry).await;
    post(
        &session,
        &format!("{examination}/entries/{entry}/suspension"),
    )
    .await;
    let taken: Value = published.take(&session).await.json();
    let response = taken["id"].as_str().expect("a response");
    let marked = published
        .mark(&session, response, &json!({ "SCORE": 4 }))
        .await;
    assert_eq!(marked.status(), StatusCode::CREATED, "{}", marked.text());
    assert_eq!(published.close().await.status(), StatusCode::OK);
    published.completed(4).await;
    instance
        .sign_report(&published.examination, &session, None)
        .await
        .json_with(StatusCode::OK);
    post(&administrator, &format!("{member}/deactivation")).await;

    let did = async || {
        let mut told = Vec::new();
        for path in [
            format!("/v1/audit-records?actor={sari}"),
            format!("/v1/responses/{response}/marks"),
            format!("{examination}/entries/{entry}/record"),
            format!("{examination}/report"),
        ] {
            told.push(instance.read(&path, &administrator).await);
        }
        told
    };
    let before = did().await;
    for told in &before {
        assert!(told.to_string().contains(&sari), "{told}");
    }
    assert_eq!(before[3]["signatures"][0]["name"], NAME);
    // The search finds what is there.
    assert_eq!(
        tables_holding(instance, NAME).await,
        ["report_signatures", "staff_members"]
    );
    assert_eq!(tables_holding(instance, ADDRESS).await, ["staff_members"]);

    let removed = instance
        .delete(&format!("{member}/name"), &administrator)
        .await
        .json_with(StatusCode::OK);

    assert_eq!(removed["id"], sari);
    assert_eq!(removed["display_name"], Value::Null);
    assert_eq!(removed["email_address"], Value::Null);
    let mut without_name = before;
    without_name[3]["staff"]
        .as_array_mut()
        .expect("those who did something")
        .retain(|named| named["name"] != NAME);
    assert_eq!(did().await, without_name);
    assert_eq!(tables_holding(instance, NAME).await, ["report_signatures"]);
    assert_eq!(tables_holding(instance, ADDRESS).await, [""; 0]);

    let deleted = instance.delete(&examination, &administrator).await;
    assert_eq!(deleted.status(), StatusCode::NO_CONTENT);
    assert_eq!(tables_holding(instance, NAME).await, [""; 0]);
}
