//! The result of a completed attempt, the event that announces it, its
//! items in the scorer's view, the files of its responses, and the scores
//! an external scorer supplies.

use axum::body::{Body, to_bytes};
use provatia_kernel_client::{
    AttemptId, Client, EventQuery, EventType, EventWait, FileId, ProblemCode, QtiIdentifier,
    QtiValue, RequestError, ResultQuery, ResultStatus, RoleView, StartAttempt, SuppliedScore,
    SupplyScores,
};
use reqwest::Method;
use serde_json::json;

use crate::support::{candidate, client, deliver_examination, deliver_planets};

#[tokio::test]
async fn a_completed_attempt_has_a_final_result_and_its_event() {
    let client = client();
    let delivery = deliver_planets().await;
    let started = client
        .start_attempt(&delivery, &StartAttempt::of(&candidate("finisher")))
        .await
        .expect("an attempt");
    let attempt = &started.attempt.id;
    match client.get_result(attempt).await {
        Err(RequestError::Problem(problem)) => assert_eq!(problem.code, ProblemCode::NotFound),
        other => panic!("an open attempt has no result, not {other:?}"),
    }
    // Ended as its candidate would, with no responses given.
    provatia_kernel_testing::send_as_candidate(
        &started.candidate_session_token.token,
        Method::POST,
        &["v1", "attempts", attempt.as_str(), "end"],
        None,
    )
    .await;
    let result = client.get_result(attempt).await.expect("a result");
    assert_eq!(result.delivery, delivery);
    assert_eq!(result.test_outcomes["SCORE"].number(), Some(0.0));

    let mut position = None;
    loop {
        let page = client
            .read_events(&EventQuery {
                after: position.as_ref(),
                types: &[EventType::ResultFinalized],
                wait: EventWait::MAX,
            })
            .await
            .expect("a read of the log");
        assert!(
            !page.data.is_empty(),
            "the result.finalized event of {attempt} was not found"
        );
        if page
            .data
            .iter()
            .any(|event| event.state.attempt.as_ref() == Some(attempt))
        {
            break;
        }
        position = Some(page.position);
    }
}

#[tokio::test]
async fn the_results_of_a_delivery_are_listed_a_page_at_a_time() {
    let client = client();
    let delivery = deliver_planets().await;
    let mut completed = Vec::new();
    for number in 0..101 {
        let started = client
            .start_attempt(
                &delivery,
                &StartAttempt::of(&candidate(&format!("listed-{number}"))),
            )
            .await
            .expect("an attempt");
        let attempt = started.attempt.id;
        client
            .terminate_attempt(&attempt, &format!("end-{attempt}"))
            .await
            .expect("the attempt ends");
        completed.push(attempt);
    }

    let first = client
        .list_results(&delivery, &ResultQuery::default())
        .await
        .expect("a page of results");
    let cursor = first.next_cursor.expect("another page");
    let second = client
        .list_results(
            &delivery,
            &ResultQuery {
                cursor: Some(&cursor),
                ..ResultQuery::default()
            },
        )
        .await
        .expect("the page after");

    assert_eq!((first.data.len(), second.data.len()), (100, 1));
    assert_eq!(second.next_cursor, None);
    let listed: Vec<AttemptId> = first
        .data
        .into_iter()
        .chain(second.data)
        .map(|result| {
            assert!(result.items.is_none(), "a list has no items");
            result.attempt
        })
        .collect();
    assert_eq!(listed, completed);
}

/// An attempt of the examination package's test, completed after its
/// candidate answered the essay and uploaded `image`, the planets
/// package's picture of Mars, to the drawing item.
async fn written_attempt(client: &Client, image: Vec<u8>) -> AttemptId {
    let delivery = deliver_examination(client).await;
    let started = client
        .start_attempt(&delivery, &StartAttempt::of(&candidate("writer")))
        .await
        .expect("an attempt");
    let (token, attempt) = (&started.candidate_session_token.token, started.attempt.id);
    let essay = provatia_kernel_testing::move_to_item(token, attempt.as_str(), "ESSAY").await;
    provatia_kernel_testing::send_as_candidate(
        token,
        Method::POST,
        &[
            "v1",
            "attempts",
            attempt.as_str(),
            "items",
            "ESSAY",
            "responses",
        ],
        Some(json!({
            "save": "essay-1",
            "revision": essay["revision"],
            "responses": { "RESPONSE": { "base": { "string": "Iron oxide in its dust" } } },
        })),
    )
    .await;
    let drawing = provatia_kernel_testing::move_to_item(token, attempt.as_str(), "DRAWING").await;
    provatia_kernel_testing::upload_as_candidate(
        token,
        attempt.as_str(),
        ("DRAWING", &drawing["revision"], "RESPONSE"),
        ("orbits.png", "image/png", image),
    )
    .await;
    provatia_kernel_testing::send_as_candidate(
        token,
        Method::POST,
        &["v1", "attempts", attempt.as_str(), "end"],
        None,
    )
    .await;
    attempt
}

#[tokio::test]
async fn an_essay_and_an_upload_are_read_by_their_scorer_and_scored() {
    let client = client();
    let image = provatia_service_testing::content::file("images/mars.png");
    let attempt = &written_attempt(&client, image.clone()).await;

    let essay = client
        .get_result_item(attempt, "ESSAY", RoleView::Scorer)
        .await
        .expect("the essay in the scorer's view");
    assert!(
        essay.markup.contains("Give 5 for rust, or iron oxide"),
        "{}",
        essay.markup
    );
    assert_eq!(
        essay.responses[&QtiIdentifier::from("RESPONSE".to_owned())],
        QtiValue(json!({ "base": { "string": "Iron oxide in its dust" } }))
    );
    let recorded = client
        .get_result_scores(attempt)
        .await
        .expect("the result without its responses");
    let recorded = recorded.items.iter().find(|item| item.key == "ESSAY");
    let awaiting = &recorded.expect("the essay in the result").awaiting_scores;
    assert_eq!(*awaiting, [QtiIdentifier::from("SCORE".to_owned())]);
    assert_eq!(*awaiting, essay.awaiting_scores);

    let drawing = client
        .get_result_item(attempt, "DRAWING", RoleView::Scorer)
        .await
        .expect("the upload in the scorer's view");
    let file =
        drawing.responses[&QtiIdentifier::from("RESPONSE".to_owned())].0["base"]["file"]["id"]
            .as_str()
            .expect("the uploaded file's identifier");
    let download = client
        .get_file(&FileId::from(file.to_owned()))
        .await
        .expect("the uploaded file");
    assert_eq!(download.media_type, "image/png");
    let content = to_bytes(Body::new(download.body), usize::MAX).await;
    assert_eq!(content.expect("its bytes"), image);

    let [first, corrected, upload] =
        [3.0, 4.0, 5.0].map(|points: f64| QtiValue(json!({ "base": { "float": points } })));
    let score = |key: &str, value| SuppliedScore {
        key: Some(key.to_owned()),
        outcome: "SCORE".to_owned().into(),
        value,
    };
    let supply = async |scores: Vec<SuppliedScore>, key: &str| {
        let supplied = SupplyScores {
            scorer: "marker-1".to_owned(),
            explanation: None,
            scores,
        };
        client
            .supply_external_scores(attempt, &supplied, candidate(key).as_str())
            .await
            .expect("the kernel takes the scores")
    };
    let pending = supply(vec![score("ESSAY", first)], "essay").await;
    assert_eq!(pending.status, ResultStatus::PendingExternalScoring);
    let both = vec![score("ESSAY", corrected), score("DRAWING", upload)];
    let last = supply(both, "both").await;
    assert_eq!((last.status, last.revision), (ResultStatus::Final, 3));
    assert_eq!(last.test_outcomes["SCORE"].number(), Some(9.0));
}
