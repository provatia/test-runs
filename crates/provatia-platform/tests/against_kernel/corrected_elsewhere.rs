//! What an examination of an earlier version is told that a rescoring of
//! another one corrected: a draft before its publication, and the answer to
//! that.

use provatia_platform::access::Role;
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::annulment::{annulment, ended, faulty, item_of, sat};
use crate::rescoring::Rescored;
use crate::support::{import_package, publish};

/// The draft `examination`, as `session` reads it: the version of its test and
/// the latest, and what of its items is annulled and corrected in the
/// examination of `rescored`.
async fn told(rescored: &Rescored, examination: &str, session: &str) -> Value {
    let path = format!("/v1/examinations/{examination}");
    let read = rescored.published.instance.read(&path, session).await;
    let shared = read["shared_items"].as_array().expect("the examinations");
    let other = json!(rescored.published.examination);
    let other = (shared.iter()).find(|shared| shared["examination"] == other);
    let other = other.expect("the examination rescored");
    json!([
        read["test_version"],
        read["latest_test_version"],
        other["annulled"],
        other["corrected_items"],
    ])
}

/// platform/examinations#Key corrected after last year's examination
/// platform/examinations#Corrected question read by an invigilator
/// platform/examinations#Draft of an earlier version of its test
/// platform/examinations#Examination published with a wrong key
#[tokio::test]
async fn a_draft_names_what_a_rescoring_corrected_elsewhere_until_its_test_holds_it() {
    let last_year = sat(1, &[Some("C")]).await;
    let published = &last_year.published;
    let (instance, administrator) = (&published.instance, last_year.administrator.as_str());
    let record = published.entries().await[0]["candidate_record"].clone();
    let drafts = [
        published.another_examination("This year", &[&record]).await,
        published.another_examination("Make-up", &[&record]).await,
    ];
    let this_year = drafts[0].as_str();
    let item = item_of(&last_year, "faulty").await;
    let nothing = json!([1, 1, 0, []]);
    assert_eq!(told(&last_year, this_year, administrator).await, nothing);

    // Corrected in the item bank, with the test, and in force nowhere yet.
    let imported = import_package(instance, &published.session, &faulty("C")).await;
    let test = imported.json::<Value>()["content"][0].clone();
    assert_eq!(test["version"], 2, "{test}");
    let stored = json!([1, 2, 0, []]);
    assert_eq!(told(&last_year, this_year, administrator).await, stored);

    let rescored = json!({ "test_version": 2, "reason": "Wrong key" });
    let accepted = last_year.rescore_by(&rescored, "corrected").await;
    assert_eq!(accepted.status(), StatusCode::ACCEPTED);
    ended(&last_year, 1).await;

    let corrected = json!([{ "item": item, "version": 2, "title": "Oxide" }]);
    assert_eq!(
        told(&last_year, this_year, administrator).await,
        json!([1, 2, 0, corrected])
    );
    let invigilator = published
        .staff_session("eka@example.org", &[Role::Invigilator])
        .await;
    assert_eq!(
        told(&last_year, this_year, &invigilator).await,
        json!([1, 2, 0, [{ "item": item, "version": 2 }]])
    );
    let opened = publish(instance, administrator, &drafts[1]).await;
    assert_eq!(opened.status(), StatusCode::OK, "{}", opened.text());
    let opened: Value = opened.json();
    assert_eq!(opened["state"], "published");
    let named = opened["corrected_content"].as_array().expect("a list");
    let named: Vec<&Value> = named.iter().map(|content| &content["title"]).collect();
    assert!(named.contains(&&json!("Oxide")), "{opened}");

    let path = format!("/v1/examinations/{this_year}");
    let change = json!({ "test_version": 2 });
    let changed = instance.patch(&path, administrator, &change).await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    assert_eq!(
        told(&last_year, this_year, administrator).await,
        json!([2, 2, 0, []])
    );
    let opened = publish(instance, administrator, this_year).await;
    assert_eq!(opened.json::<Value>()["corrected_content"], json!([]));
}

/// platform/examinations#Question annulled and then corrected
#[tokio::test]
async fn a_draft_names_a_question_annulled_elsewhere_as_corrected_once_a_version_scores_it() {
    let morning = sat(1, &[Some("C")]).await;
    let published = &morning.published;
    let administrator = morning.administrator.as_str();
    let record = published.entries().await[0]["candidate_record"].clone();
    let afternoon = published.another_examination("Afternoon", &[&record]).await;
    let item = item_of(&morning, "faulty").await;

    let accepted = morning.rescore_by(&annulment(&item), "annulled").await;
    assert_eq!(accepted.status(), StatusCode::ACCEPTED);
    ended(&morning, 1).await;
    assert_eq!(
        told(&morning, &afternoon, administrator).await,
        json!([1, 1, 1, []])
    );

    let version = morning.version_in(&faulty("C"), "faulty").await;
    let accepted = morning.rescore(&version, "corrected").await;
    assert_eq!(accepted.status(), StatusCode::ACCEPTED);
    ended(&morning, 2).await;
    let corrected = json!([{ "item": item, "version": 2, "title": "Oxide" }]);
    assert_eq!(
        told(&morning, &afternoon, administrator).await,
        json!([1, 2, 0, corrected])
    );

    // Annulled once more, in the version that corrected it.
    let accepted = morning.rescore_by(&annulment(&item), "again").await;
    assert_eq!(accepted.status(), StatusCode::ACCEPTED);
    ended(&morning, 3).await;
    assert_eq!(
        told(&morning, &afternoon, administrator).await,
        json!([1, 2, 1, []])
    );
}
