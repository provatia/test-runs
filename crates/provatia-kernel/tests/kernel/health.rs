//! An instance without what it depends on: it does not start until each of
//! its databases has answered it, and its object store has shown that it is
//! the installation's, and candidates go on once the object store is lost.

use provatia_kernel::configuration::{self, DatabaseName};
use provatia_service_testing::{FreezingProxy, http_client, output};
use reqwest::{StatusCode, Url};
use serde_json::json;
use uuid::Uuid;

use crate::support::{
    BACKENDS, Backend, CANDIDATE, CandidateAttempt, Installation, SCOPES, Tenant, TenantClient,
    lock_table_against_changes, poll, test_s3_endpoint,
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

/// A directory under which nothing is mounted is empty, and answers.
///
/// kernel/operations#Directory not mounted
#[tokio::test]
async fn an_instance_ends_where_the_object_store_is_not_that_of_the_first() {
    for backend in BACKENDS {
        let installation = Installation::on_backend(backend).await;
        drop(installation.serve().await);
        let empty = Installation::on_backend(backend).await;

        let mut serve = installation.command(&["serve"]);
        serve.envs(empty.object_store_variables());
        let ended = output(&mut serve).expect("the kernel ends");

        let said = String::from_utf8_lossy(&ended.stderr);
        assert_eq!(ended.status.code(), Some(1), "{said}");
        let named = installation.objects_under("installations/").await;
        let [named] = named.as_slice() else {
            panic!("the first stored one object: {named:?}")
        };
        let (_, url) = &empty.object_store_variables()[0];
        let (_, address) = url.split_once("://").expect("a URL");
        assert!(
            said.contains(&format!("{address}: it lacks {named}, ")),
            "{said}"
        );
        assert_eq!(empty.objects_under("").await, Vec::<String>::new());
    }
}

/// Each stores an object of its own before the identifier of any is recorded.
///
/// kernel/operations#First instances of an installation
#[tokio::test]
async fn first_instances_that_start_at_once_agree_on_the_installations_identifier() {
    for backend in BACKENDS {
        let installation = Installation::on_backend(backend).await;
        let main = installation.pool(&DatabaseName::main());
        let held = lock_table_against_changes(&main, "installation").await;
        let named = async || installation.objects_under("installations/").await.len();
        let recording = async {
            let stored = poll(named, |named| *named == 3).await;
            held.rollback()
                .await
                .expect("an identifier can be recorded");
            stored
        };

        let (_first, _second, _third, stored) = tokio::join!(
            installation.serve(),
            installation.serve(),
            installation.serve(),
            recording
        );

        assert_eq!((stored, named().await), (3, 1), "{backend:?}");
        drop(installation.serve().await);
    }
}

/// The directory is moved away, and an empty one is in its place, as its
/// mount point is.
///
/// kernel/operations#Directory no longer mounted
#[tokio::test]
async fn nothing_is_stored_under_the_mount_point_while_the_directory_is_not_mounted() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let store = async |path: &str| {
        client
            .upload(&root, path, "image/svg+xml", b"<svg/>", None)
            .await
    };
    let mount_point = tenant.installation().object_store_directory();
    let mounted = mount_point.with_extension("mounted");
    std::fs::rename(mount_point, &mounted).expect("the directory is moved away");
    std::fs::create_dir(mount_point).expect("its mount point stays");

    let refused = [
        store("mars.svg").await,
        client
            .import(&provatia_service_testing::content::files())
            .await,
    ];

    let left = std::fs::read_dir(mount_point)
        .expect("the mount point is read")
        .count();
    std::fs::remove_dir_all(mount_point).expect("the mount point is removed");
    std::fs::rename(&mounted, mount_point).expect("the directory is back");
    for answer in refused {
        assert_eq!(
            (answer.status, answer.code()),
            (
                StatusCode::SERVICE_UNAVAILABLE,
                json!("temporarily_unavailable")
            ),
            "{}",
            answer.text()
        );
    }
    assert_eq!(left, 0, "nothing is stored on the disk beneath");
    assert_eq!(store("mars.svg").await.status, StatusCode::CREATED);
}

/// kernel/operations#Object store lost during an attempt
#[tokio::test]
async fn a_candidate_answers_and_ends_while_the_object_store_does_not_answer() {
    let installation = Installation::on_backend(Backend::S3).await;
    let (proxy, endpoint) = FreezingProxy::before(&test_s3_endpoint()).await;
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
