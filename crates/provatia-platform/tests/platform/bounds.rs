//! How many resources one request names.

use provatia_platform::access::Role;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::SendChecked;
use crate::support::{KERNEL, published_entries};

/// `count` identifiers of the prefix `prefix`, each another.
fn identifiers(prefix: &str, count: usize) -> Vec<String> {
    (1..=count)
        .map(|number| format!("{prefix}_{number:026}"))
        .collect()
}

/// platform/api-conventions#A thousand and one named
#[tokio::test]
async fn a_request_that_names_more_than_its_bound_is_refused_naming_the_member() {
    let (instance, organization, examination, _) = published_entries(KERNEL, 1).await;
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    let examination = format!("/v1/examinations/{examination}");
    let items: Vec<Value> = identifiers("itm", 101)
        .into_iter()
        .map(|item| json!({ "item": item, "version": 1 }))
        .collect();
    let (records, entries) = (identifiers("cnd", 1_001), identifiers("ent", 1_001));
    let group = format!("/v1/groups/{}/members", identifiers("grp", 1)[0]);
    for (path, member, body, bound) in [
        (
            format!("{examination}/entries"),
            "/candidate_records",
            json!({ "candidate_records": records }),
            "1000",
        ),
        (
            group,
            "/candidate_records",
            json!({ "candidate_records": records }),
            "1000",
        ),
        (
            format!("{examination}/admission"),
            "/entries",
            json!({ "entries": entries }),
            "1000",
        ),
        (
            format!("{examination}/release"),
            "/entries",
            json!({ "entries": entries }),
            "1000",
        ),
        (
            "/v1/exports".to_owned(),
            "/items",
            json!({ "items": items }),
            "100",
        ),
    ] {
        let refused = instance
            .with_session(Method::POST, &path, &session)
            .json(&body)
            .send_checked()
            .await;
        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY, "{path}");
        let problem: Value = refused.json();
        assert_eq!(problem["errors"][0]["field"], member, "{problem}");
        let detail = problem["errors"][0]["detail"].as_str().expect("a detail");
        assert!(detail.contains(&format!("1 to {bound} ")), "{detail}");
    }
}
