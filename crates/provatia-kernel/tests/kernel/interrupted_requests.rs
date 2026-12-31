//! Requests whose connection to PostgreSQL is lost at each write of their
//! transaction, the commit and its answer included: the attempt has all of
//! what the request does or none of it, and the request sent again leaves it
//! as one that was never interrupted.

use proptest::test_runner::TestCaseError;
use provatia_kernel::configuration;
use provatia_service_testing::{Cut, CuttingProxy, LocalServer, wait_for_locks};
use reqwest::{Method, StatusCode};
use serde_json::json;

use crate::attempt_model::{Destination, Intervention};
use crate::attempt_sequences::{EventLog, Sequence, Step, import};
use crate::files::upload_package;
use crate::support::documents::{ESSAY, essays};
use crate::support::operations::EVERY_SCOPE;
use crate::support::{
    CANDIDATE, CandidateAttempt, Installation, TenantClient, choice, float, lock_table,
};

/// What opens a transaction that acts for a tenant.
const TENANT_TRANSACTION: &str = "SET LOCAL ROLE provatia_tenant";

/// What tells the write of the candidates it heard, which the kernel makes
/// every 20 seconds beside the requests (`src/attempts/silences.rs`).
const HEARD: &str = "WITH noted AS";

/// A kernel that reaches its database through a proxy, and a client of it.
struct Interrupted {
    client: TenantClient,
    _kernel: LocalServer,
    proxy: CuttingProxy,
    installation: Installation,
}

impl Interrupted {
    async fn new() -> Self {
        let installation = Installation::new().await;
        let direct = installation.database().url();
        let (proxy, url) = CuttingProxy::before(direct, TENANT_TRANSACTION, Some(HEARD)).await;
        let kernel = installation
            .serve_with(&[(configuration::DATABASE_URL, &url)])
            .await;
        Self {
            client: TenantClient::new(kernel.url(), installation.credential(&EVERY_SCOPE)).await,
            _kernel: kernel,
            proxy,
            installation,
        }
    }
}

/// Has `cut` lose the connection before each write of a request, until it
/// says that the request made fewer, and once it has committed.
async fn at_each_write(mut cut: impl AsyncFnMut(Cut) -> bool) {
    let mut write = 1;
    while cut(Cut::Before(write)).await {
        write += 1;
    }
    assert!(write > 2, "the request writes and commits");
    assert!(cut(Cut::AfterCommit).await, "the request commits");
}

/// Interrupts each of `commands`, a step and those before it, at each of its
/// writes, sends it again, and compares the attempt with the model.
async fn interrupt_each(commands: &[(&[Step], Step)]) {
    let interrupted = Interrupted::new().await;
    let client = &interrupted.client;
    // In a linear part a move submits the item it leaves.
    let test = import(client, true).await;
    let test_id = test["id"].as_str().expect("the import holds a test");
    let mut log = EventLog::default();
    for (before, command) in commands {
        at_each_write(async |cut| {
            let delivery = client
                .deliver_test_with(test_id, &json!({ "test_version": test["version"] }))
                .await;
            let mut sequence = Sequence::new(client, delivery, true);
            let mut interrupt = async || {
                for step in *before {
                    sequence.run(step).await?;
                }
                interrupted.proxy.cut(cut);
                let answered = sequence.run_interrupted(command).await?;
                let interrupted = interrupted.proxy.stop();
                assert_ne!(
                    answered, interrupted,
                    "{command:?} is answered unless it is cut"
                );
                sequence.run(&Step::Again(1)).await?;
                sequence.finish(&mut log).await?;
                Ok::<bool, TestCaseError>(interrupted)
            };
            interrupt()
                .await
                .unwrap_or_else(|failure| panic!("{command:?} cut {cut:?}: {failure}"))
        })
        .await;
    }
}

const ANSWERED: [Step; 3] = [Step::Start, Step::View, Step::Save(0, "ChoiceB", 0)];

const SUSPENDED: [Step; 4] = [
    Step::Start,
    Step::View,
    Step::Save(0, "ChoiceB", 0),
    Step::Intervene(Intervention::Suspend),
];

const ON_BREAK: [Step; 4] = [
    Step::Start,
    Step::View,
    Step::Save(0, "ChoiceB", 0),
    Step::TakeBreak,
];

/// kernel/candidate-session#Acknowledgement lost
/// kernel/breaks#Break asked for twice
#[tokio::test]
async fn a_candidates_request_interrupted_at_any_write_is_done_whole_or_not_and_can_be_repeated() {
    interrupt_each(&[
        (&ANSWERED[..2], Step::Save(0, "ChoiceB", 0)),
        (&ANSWERED, Step::Submit(0, 0)),
        (&ANSWERED, Step::Move(Destination::Next, None)),
        (&ANSWERED, Step::TakeBreak),
        (&ON_BREAK, Step::ReturnFromBreak),
        (&ANSWERED, Step::End),
    ])
    .await;
}

/// services/api-conventions#Repeated attempt start
/// services/api-conventions#Repeated suspension
#[tokio::test]
async fn a_clients_request_interrupted_at_any_write_is_done_whole_or_not_and_can_be_repeated() {
    interrupt_each(&[
        (&[], Step::Start),
        (&ANSWERED, Step::Intervene(Intervention::Suspend)),
        (&SUSPENDED, Step::Intervene(Intervention::Resume)),
        (&ANSWERED, Step::Intervene(Intervention::GrantTime)),
        (&SUSPENDED, Step::Intervene(Intervention::Terminate)),
        (&ANSWERED, Step::Close),
    ])
    .await;
}

/// kernel/candidate-session#Acknowledgement lost
#[tokio::test]
async fn an_uploaded_file_is_kept_when_the_answer_to_its_commit_is_lost() {
    let interrupted = Interrupted::new().await;
    let client = &interrupted.client;
    let (_, delivery) = client.deliver(&upload_package(None)).await;
    let attempt = CandidateAttempt::start_through(client, &delivery, CANDIDATE).await;
    attempt.view().await;
    let database = interrupted.installation.pool();
    let (save, named) = (("upload-1", 0), ("mars.txt", "text/plain"));
    let upload = attempt
        .begin_upload(&database, "I1", save, named, b"Mars is ")
        .await;
    interrupted.proxy.cut(Cut::AfterCommit);
    let answer = upload.finish(b"red.").await;
    assert!(answer.starts_with("HTTP/1.1 5"), "{answer}");
    assert!(interrupted.proxy.stop(), "the upload commits");

    let again = attempt
        .upload("I1", save, named, b"Mars is red.".to_vec())
        .await;
    assert_eq!(again.status, StatusCode::OK, "{}", again.text());
    let file = again.json()["responses"]["RESPONSE"]["base"]["file"]["id"]
        .as_str()
        .expect("the file has an identifier")
        .to_owned();
    let path = format!("/v1/attempts/{}/files/{file}", attempt.id);
    let kept = attempt.get(&path, &attempt.token).await;
    assert_eq!(
        (kept.status, kept.body()),
        (StatusCode::OK, &b"Mars is red."[..])
    );
}

/// kernel/results#Last missing external score
#[tokio::test]
async fn a_score_interrupted_at_any_write_finalises_its_result_once() {
    let interrupted = Interrupted::new().await;
    let client = &interrupted.client;
    let (_, delivery) = client.deliver(&essays(ESSAY, 1)).await;
    let mut log = EventLog::default();
    let mut candidate = 0;
    at_each_write(async |cut| {
        candidate += 1;
        let attempt =
            CandidateAttempt::start_through(client, &delivery, &format!("candidate-{candidate}"))
                .await;
        attempt.write_essays(&[20]).await;
        let ended = attempt.end().await;
        assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
        let result = format!("/v1/attempts/{}/result", attempt.id);
        let awaiting = client.get(&result).await.json();
        let supply = async || {
            let score =
                json!({ "scorer": "rater", "scores": [{ "key": "I1", "outcome": "SCORE", "value": float(4.0) }] });
            let key = format!("score-{candidate}");
            client
                .post_json(&format!("{result}/scores"), &score, Some(&key))
                .await
        };

        interrupted.proxy.cut(cut);
        let answered = supply().await.status == StatusCode::OK;
        let is_cut = interrupted.proxy.stop();
        assert_ne!(answered, is_cut, "the score is answered unless it is cut");
        let held = client.get(&result).await.json();
        assert!(
            held == awaiting || (held["revision"] == 2 && held["status"] == "final"),
            "cut {cut:?}, the result has all of the score or none: {held}"
        );

        let again = supply().await;
        assert_eq!(again.status, StatusCode::OK, "{}", again.text());
        let scored = client.get(&result).await.json();
        assert_eq!(
            (
                &scored["revision"],
                &scored["items"][0]["outcomes"]["SCORE"]
            ),
            (&json!(2), &float(4.0)),
            "cut {cut:?}, the score is recorded once"
        );
        log.read(client, &attempt.id, 4).await;
        assert_eq!(
            log.of(&attempt.id),
            [
                "attempt.started",
                "attempt.completed",
                "result.created",
                "result.finalized"
            ],
            "cut {cut:?}, each event is published once"
        );
        is_cut
    })
    .await;
}

/// kernel/attempts#Candidate ends the attempt
#[tokio::test]
async fn an_attempt_whose_kernel_is_killed_as_it_ends_is_ended_whole_by_another() {
    let installation = Installation::new().await;
    let credential = installation.credential(&EVERY_SCOPE);
    let killed = installation.spawn(&[]).await;
    let client = TenantClient::new(&killed.url, credential.clone()).await;
    let (_, delivery) = client.deliver_planets().await;
    let attempt = CandidateAttempt::start_through(&client, &delivery, CANDIDATE).await;
    attempt.view().await;
    let saved = attempt.save("I1", "save-1", 0, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());

    // The events are the last rows the end writes.
    let database = installation.pool();
    let held = lock_table(&database, "events").await;
    let ending = attempt
        .tenant
        .api
        .request(Method::POST, &format!("/v1/attempts/{}/end", attempt.id));
    let (ended, ()) = tokio::join!(
        ending.bearer_auth(&attempt.token).json(&json!({})).send(),
        async {
            wait_for_locks(&database, 1).await;
            drop(killed);
        }
    );
    assert!(ended.is_err(), "no answer comes");
    held.rollback().await.expect("the table is released");

    let kernel = installation.spawn(&[]).await;
    let client = TenantClient::new(&kernel.url, credential).await;
    let attempt = attempt.through(&client);
    let view = attempt.view().await;
    assert_eq!(
        (&view["state"], &view["responses"]),
        (&json!("in_progress"), &choice("ChoiceB")),
        "nothing of the end is recorded, and the answer is kept"
    );
    let ended = attempt.end().await;
    assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
    let result = client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await;
    assert_eq!(result.json()["test_outcomes"]["SCORE"], float(1.0));
    let mut log = EventLog::default();
    log.read(&client, &attempt.id, 4).await;
    assert_eq!(
        log.of(&attempt.id),
        [
            "attempt.started",
            "attempt.completed",
            "result.created",
            "result.finalized"
        ]
    );
}
