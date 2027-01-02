//! How many resources one request names.

use provatia_platform::access::Role;
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::support::{KERNEL, published_entries};

/// A thousand and one identifiers of the prefix `prefix`, each another.
fn identifiers(prefix: &str) -> Vec<String> {
    (1..=1_001)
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
    let items: Vec<Value> = identifiers("itm")
        .into_iter()
        .map(|item| json!({ "item": item, "version": 1 }))
        .collect();
    let (records, entries) = (identifiers("cnd"), identifiers("ent"));
    let group = format!("/v1/groups/{}/members", identifiers("grp")[0]);
    for (path, member, body) in [
        (
            format!("{examination}/entries"),
            "/candidate_records",
            json!({ "candidate_records": records }),
        ),
        (
            group,
            "/candidate_records",
            json!({ "candidate_records": records }),
        ),
        (
            format!("{examination}/admission"),
            "/entries",
            json!({ "entries": entries }),
        ),
        (
            format!("{examination}/release"),
            "/entries",
            json!({ "entries": entries }),
        ),
        (
            format!("{examination}/hold"),
            "/entries",
            json!({ "entries": entries }),
        ),
        (
            "/v1/exports".to_owned(),
            "/items",
            json!({ "items": items }),
        ),
    ] {
        let refused = instance.post(&path, &session, &body).await;
        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY, "{path}");
        let problem: Value = refused.json();
        assert_eq!(problem["errors"][0]["field"], member, "{problem}");
        let detail = problem["errors"][0]["detail"].as_str().expect("a detail");
        assert!(detail.contains("1 to 1000 "), "{detail}");
    }
}
