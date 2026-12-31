//! Kernel instances that serve the same database and object store, each
//! able to serve any request of any attempt.

use reqwest::StatusCode;
use serde_json::Value;

use crate::support::{CandidateAttempt, Installation, SCOPES, TenantClient};

/// The candidates of each run.
const CANDIDATES: usize = 3;

/// The choice each candidate responds to the items of the planets test with,
/// by item, so that the result differs between items.
const ANSWERS: [(&str, &str); 3] = [("I1", "ChoiceB"), ("I2", "ChoiceA"), ("I3", "ChoiceC")];

/// The candidate's requests of an attempt of [`run_attempt`], in order.
#[derive(Clone, Copy)]
enum Step {
    /// Retrieve the current item.
    Item,
    /// Answer an item with a choice.
    Answer(&'static str, &'static str),
    /// Move on from an item.
    Next(&'static str),
    /// End the attempt.
    End,
}

/// Runs an attempt of `delivery` for `candidate` through `client`, its
/// candidate's requests sent in turn to the instances `instances` serve,
/// one after the other: it retrieves each item, answers it, moves on, and
/// ends the attempt. Returns the attempt's result.
async fn run_attempt(
    client: &TenantClient,
    instances: &[TenantClient],
    delivery: &str,
    candidate: &str,
) -> Value {
    let attempt = CandidateAttempt::start_through(client, delivery, candidate).await;
    let mut steps = Vec::new();
    for (index, (item, answer)) in ANSWERS.iter().enumerate() {
        steps.extend([Step::Item, Step::Answer(item, answer)]);
        if index + 1 < ANSWERS.len() {
            steps.push(Step::Next(item));
        }
    }
    steps.push(Step::End);
    for (turn, step) in steps.into_iter().enumerate() {
        let attempt = attempt.through(&instances[turn % instances.len()]);
        let answer = match step {
            Step::Item => attempt.item().await,
            Step::Answer(item, answer) => {
                attempt.save(item, &format!("save-{item}"), 0, answer).await
            }
            Step::Next(item) => attempt.move_from(item, "next").await,
            Step::End => attempt.end().await,
        };
        assert_eq!(
            answer.status,
            StatusCode::OK,
            "turn {turn}: {}",
            answer.text()
        );
    }
    let result = client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await;
    assert_eq!(result.status, StatusCode::OK, "{}", result.text());
    result.json()
}

/// What a result records of its attempt: the result without the
/// identifiers of its attempt and itself, the entity tag, which names it, its
/// times, and each item's duration, which the clock decides.
fn recorded(result: &Value) -> Value {
    let mut result = result.clone();
    let members = result.as_object_mut().expect("a result is an object");
    for member in [
        "id",
        "attempt",
        "candidate",
        "revised_at",
        "completed_at",
        "etag",
    ] {
        members.remove(member);
    }
    for item in members
        .get_mut("items")
        .and_then(Value::as_array_mut)
        .expect("a result lists its items")
    {
        item.as_object_mut()
            .expect("an item of a result is an object")
            .remove("duration");
    }
    result
}

/// kernel/operations#Attempt served by two instances
#[tokio::test(flavor = "multi_thread")]
async fn attempts_served_by_two_instances_in_turn_record_what_one_instance_records() {
    let installation = Installation::new().await;
    let (first, second) = (installation.serve().await, installation.serve().await);
    let credential = installation.credential(&SCOPES);
    let client = TenantClient::new(first.url(), credential.clone()).await;
    let (_, delivery) = client.deliver_planets().await;
    let one = [TenantClient::new(first.url(), credential.clone()).await];
    let two = [
        TenantClient::new(first.url(), credential.clone()).await,
        TenantClient::new(second.url(), credential).await,
    ];

    let mut alone = Vec::with_capacity(CANDIDATES);
    let mut in_turn = Vec::with_capacity(CANDIDATES);
    for number in 0..CANDIDATES {
        let candidate = format!("candidate-{number}");
        alone.push(recorded(
            &run_attempt(&client, &one, &delivery, &candidate).await,
        ));
        in_turn.push(recorded(
            &run_attempt(&client, &two, &delivery, &candidate).await,
        ));
    }
    assert_eq!(in_turn, alone);
}
