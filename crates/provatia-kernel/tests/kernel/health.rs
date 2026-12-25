//! An instance without what it depends on: it does not start until each of
//! its databases and its object store has answered it, and candidates go on
//! once the object store is lost.

use provatia_kernel::configuration::{self, DatabaseName};
use provatia_service_testing::{FreezingProxy, http_client, output};
use reqwest::{StatusCode, Url};
use uuid::Uuid;

use crate::support::{
    Backend, CANDIDATE, CandidateAttempt, Installation, SCOPES, TenantClient, test_s3_endpoint,
};

/// kernel/operations#Bucket missing
/// kernel/operations#Database missing
#[tokio::test]
async fn an_instance_ends_with_the_reason_unless_its_bucket_and_database_exist() {
    let installation = Installation::on_backend(Backend::S3).await;
    let absent = format!("provatia-test-{}", Uuid::now_v7().simple());
    let mut database =
        Url::parse(installation.database(&DatabaseName::main()).url()).expect("the database's URL");
    database.set_path(&absent);
    for (variable, value, reason) in [
        (
            configuration::OBJECT_STORE_URL,
            format!("s3://{absent}"),
            format!(
                "cannot open the object store at {}/{absent}",
                test_s3_endpoint()
            ),
        ),
        (
            configuration::DATABASE_URL,
            database.to_string(),
            format!("database \"{absent}\" does not exist"),
        ),
    ] {
        let mut serve = installation.command(&["serve"]);
        let ended = output(serve.env(variable, value)).expect("the kernel runs");
        let said = String::from_utf8_lossy(&ended.stderr);
        assert_eq!(ended.status.code(), Some(1), "{said}");
        assert!(said.contains(&reason), "{reason}: {said}");
    }
}

/// kernel/operations#Object store lost during an attempt
#[tokio::test]
async fn a_candidate_answers_and_ends_while_the_object_store_does_not_answer() {
    let installation = Installation::on_backend(Backend::S3).await;
    let service = Url::parse(&test_s3_endpoint()).expect("the service's URL");
    let host = service.host_str().expect("a host").to_owned();
    let port = service.port_or_known_default().expect("a port");
    let proxy = FreezingProxy::start((host, port)).await;
    let endpoint = format!("http://{}", proxy.address());
    let server = installation
        .serve_with(&[(configuration::S3_ENDPOINT, &endpoint)])
        .await;
    let tenant = installation.create_tenant(&DatabaseName::main());
    let credential = installation.issue_credential(&tenant, &SCOPES);
    let client = TenantClient::new(server.url(), credential).await;
    let (_, delivery) = client.deliver_planets().await;
    let attempt = CandidateAttempt::start_through(&client, &delivery, CANDIDATE).await;
    attempt.view().await;

    proxy.freeze();

    let saved = attempt.save("I1", "save-1", 0, "ChoiceB").await;
    let submitted = attempt.submit("I1", 1).await;
    // An item the candidate had not reached.
    let next = attempt.item().await;
    let ended = attempt.end().await;
    let ready = http_client()
        .get(server.url().join("health/ready").expect("a path"))
        .send()
        .await
        .expect("the kernel answers");
    for (what, answer) in [
        ("the save", saved),
        ("the submission", submitted),
        ("the next item", next),
        ("the end", ended),
    ] {
        assert_eq!(answer.status, StatusCode::OK, "{what}: {}", answer.text());
    }
    assert_eq!(ready.status(), StatusCode::OK);
}
