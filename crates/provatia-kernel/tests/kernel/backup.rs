//! The backup of an installation, restored as `docs/operating.md#backup`
//! describes.

use provatia_kernel::configuration::DatabaseName;
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::support::{
    CandidateAttempt, Installation, TenantClient, choice, eu2, image_source, poll, without_grants,
};

/// The types and positions of the events of `client` that the query `after`
/// asks for, once the last is of a result that is final, as an attempt that
/// ended records it last. That of an outage, which a slow restoration is, is
/// left out.
async fn events(client: &TenantClient, after: &str) -> Vec<(Value, Value)> {
    let path = format!("/v1/events?{after}");
    poll(
        async || {
            let page = client.get(&path).await;
            assert_eq!(page.status, StatusCode::OK, "{}", page.text());
            let events = page.json()["data"].as_array().expect("a page").clone();
            events
                .iter()
                .filter(|event| event["type"] != "outage.ended")
                .map(|event| (event["type"].clone(), event["position"].clone()))
                .collect()
        },
        |events: &Vec<(Value, Value)>| {
            events
                .last()
                .is_some_and(|(kind, _)| kind == "result.finalized")
        },
    )
    .await
}

/// kernel/operations#Backup restored on another server
#[tokio::test]
async fn a_restored_backup_serves_the_attempts_it_holds() {
    let installation = Installation::with_databases(&[DatabaseName::main(), eu2()]).await;
    let server = installation.serve().await;
    let tenant = installation.create_tenant(&eu2());
    let credential = installation.issue_credential(
        &tenant,
        &[
            "content:write",
            "deliveries:write",
            "attempts:write",
            "results:read",
            "events:read",
        ],
    );
    let client = TenantClient::new(server.url(), credential.clone()).await;
    let (_, delivery) = client.deliver_planets().await;
    let open = CandidateAttempt::start_through(&client, &delivery, "candidate-open").await;
    let view = open.view().await;
    let saved = open.save("I1", "save-1", 0, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    let ended = CandidateAttempt::start_through(&client, &delivery, "candidate-ended").await;
    assert_eq!(ended.end().await.status, StatusCode::OK);
    let result = format!("/v1/attempts/{}/result", ended.id);
    let recorded = client.get(&result).await.json();
    let before = events(&client, "limit=100").await;
    let (_, read) = before.last().expect("events were recorded");

    let restored = installation.restored().await;
    let server = restored.serve().await;
    let client = TenantClient::new(server.url(), credential).await;

    assert_eq!(client.get(&result).await.json(), recorded);
    assert_eq!(events(&client, "limit=100").await, before);
    let open = open.through(&client);
    let restored_view = open.view().await;
    assert_eq!(
        without_grants(&restored_view["markup"]),
        without_grants(&view["markup"])
    );
    assert_eq!(restored_view["responses"], choice("ChoiceB"));
    let image = client.api.load(image_source(
        view["markup"].as_str().expect("the view has markup"),
    ));
    assert_eq!(image.await.status, StatusCode::OK);
    let ended = open.end().await;
    assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
    let read = read.as_str().expect("an event has a position");
    let later = events(&client, &format!("after={read}")).await;
    assert_eq!(
        later.into_iter().map(|(kind, _)| kind).collect::<Vec<_>>(),
        [
            json!("attempt.completed"),
            json!("result.created"),
            json!("result.finalized")
        ]
    );
}
