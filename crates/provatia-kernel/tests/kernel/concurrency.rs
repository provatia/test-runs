//! Interventions at the moment of a candidate's save: each takes effect,
//! and no response acknowledged to the candidate is lost, whichever of the
//! two reaches the attempt first.

use std::sync::atomic::{AtomicBool, Ordering};

use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::support::documents::timed_planets;
use crate::support::{
    Checked, SCOPES, Tenant, TenantClient, attempt_uuid, choice, server_process, waiting_for,
};

/// The interleavings run, each an attempt in which one intervention meets
/// one save.
const INTERLEAVINGS: usize = 1_000;

/// A client's intervention, made at the moment the candidate saves.
#[derive(Debug, Clone, Copy)]
enum Intervention {
    Suspend,
    Resume,
    GrantTime,
    Terminate,
}

impl Intervention {
    /// The interventions, in the order the interleavings take them.
    const ALL: [Self; 4] = [
        Self::Suspend,
        Self::Resume,
        Self::GrantTime,
        Self::Terminate,
    ];

    /// The path of the intervention in `attempt`, and its body.
    fn request(self, attempt: &str) -> (String, Value) {
        let action = match self {
            Self::Suspend => "suspension",
            Self::Resume => "resumption",
            Self::GrantTime => "time",
            Self::Terminate => "termination",
        };
        let body = match self {
            Self::GrantTime => json!({ "unit": "planets", "seconds": 60 }),
            Self::Suspend | Self::Resume | Self::Terminate => json!({}),
        };
        (format!("/v1/attempts/{attempt}/{action}"), body)
    }

    /// The state the attempt is in once the intervention is made.
    fn state(self) -> &'static str {
        match self {
            Self::Suspend => "suspended",
            Self::Resume | Self::GrantTime => "in_progress",
            Self::Terminate => "completed",
        }
    }

    /// The code with which a save the intervention meets may be refused, if
    /// any: a suspended attempt refuses a save that follows a suspension or
    /// precedes a resumption, and a completed attempt refuses one.
    fn refusal(self) -> Option<&'static str> {
        match self {
            Self::Suspend | Self::Resume => Some("attempt_suspended"),
            Self::GrantTime => None,
            Self::Terminate => Some("attempt_not_in_progress"),
        }
    }

    /// The code with which a save is refused that reaches the attempt after
    /// the intervention when `after` holds, and before it otherwise: one
    /// after a suspension or a termination, or before a resumption.
    fn refusal_in_order(self, after: bool) -> Option<&'static str> {
        match (self, after) {
            (Self::Suspend | Self::Terminate, true) | (Self::Resume, false) => self.refusal(),
            _ => None,
        }
    }
}

/// A candidate's request in `attempt` with `token`, sent as `method` to
/// `path`, with `body` when given.
async fn candidate(
    client: &TenantClient,
    token: &str,
    (method, path): (Method, &str),
    body: Option<&Value>,
) -> Checked {
    let mut request = client.api.request(method, path).bearer_auth(token);
    if let Some(body) = body {
        request = request.json(body);
    }
    client.api.send(request).await
}

/// An attempt whose first item is presented, ready for an intervention to
/// meet the candidate's save.
struct Prepared {
    attempt: String,
    token: String,
    /// The responses the item view gave before the save.
    unanswered: Value,
}

impl Prepared {
    /// Starts an attempt of `candidate_name` in `delivery`, presents its
    /// first item, and suspends it when `intervention` resumes it.
    async fn start(
        client: &TenantClient,
        delivery: &str,
        candidate_name: &str,
        intervention: Intervention,
    ) -> Self {
        let (attempt, token) = client.start_attempt(delivery, candidate_name).await;
        let item = format!("/v1/attempts/{attempt}/item");
        let viewed = candidate(client, &token, (Method::GET, &item), None).await;
        assert_eq!(viewed.status, StatusCode::OK, "{}", viewed.text());
        if let Intervention::Resume = intervention {
            let (path, body) = Intervention::Suspend.request(&attempt);
            assert_eq!(
                client.post_json(&path, &body, None).await.status,
                StatusCode::OK
            );
        }
        Self {
            unanswered: viewed.json()["responses"].clone(),
            attempt,
            token,
        }
    }

    /// The candidate's save of a response to the first item.
    async fn save(&self, client: &TenantClient) -> Checked {
        let save = json!({ "save": "save-1", "revision": 0, "responses": choice("ChoiceB") });
        let responses = format!("/v1/attempts/{}/items/I1/responses", self.attempt);
        candidate(client, &self.token, (Method::POST, &responses), Some(&save)).await
    }

    /// The client's `intervention`.
    async fn intervene(&self, client: &TenantClient, intervention: Intervention) -> Checked {
        let (path, body) = intervention.request(&self.attempt);
        client.post_json(&path, &body, None).await
    }
}

/// Checks that `intervention`, answered with `intervened`, took effect in
/// `prepared`, that the save answered with `saved` was recorded, or refused
/// with `refusal` when that is given, and that the attempt holds the
/// response if, and only if, the save was acknowledged.
async fn check(
    client: &TenantClient,
    prepared: &Prepared,
    intervention: Intervention,
    (saved, intervened): (&Checked, &Checked),
    refusal: Option<&str>,
) {
    assert_eq!(
        intervened.status,
        StatusCode::OK,
        "{intervention:?}: {}",
        intervened.text()
    );
    assert_eq!(
        intervened.json()["state"],
        intervention.state(),
        "{intervention:?} takes effect"
    );
    let recorded = saved.status == StatusCode::OK;
    assert_eq!(
        (saved.status, (!recorded).then(|| saved.code())),
        (
            if refusal.is_some() {
                StatusCode::CONFLICT
            } else {
                StatusCode::OK
            },
            refusal.map(Value::from)
        ),
        "{intervention:?}: {}",
        saved.text()
    );

    let attempt = &prepared.attempt;
    let held = match intervention {
        Intervention::Terminate => {
            let result = client.get(&format!("/v1/attempts/{attempt}/result")).await;
            assert_eq!(result.status, StatusCode::OK);
            result.json()["items"][0]["responses"].clone()
        }
        Intervention::Suspend | Intervention::Resume | Intervention::GrantTime => {
            if let Intervention::Suspend = intervention {
                let (path, body) = Intervention::Resume.request(attempt);
                assert_eq!(
                    client.post_json(&path, &body, None).await.status,
                    StatusCode::OK
                );
            }
            let item = format!("/v1/attempts/{attempt}/item");
            let view = candidate(client, &prepared.token, (Method::GET, &item), None).await;
            assert_eq!(view.status, StatusCode::OK, "{}", view.text());
            view.json()["responses"].clone()
        }
    };
    let expected = if recorded {
        choice("ChoiceB")
    } else {
        prepared.unanswered.clone()
    };
    assert_eq!(
        held, expected,
        "{intervention:?}: a save acknowledged is kept, and one refused is not"
    );
}

/// Runs the interleaving `number` in `delivery`: makes the intervention the
/// number selects as the candidate saves a response, in whichever order
/// the two reach the attempt, and checks the outcome that order allows.
async fn interleave(client: &TenantClient, delivery: &str, number: usize) {
    let intervention = Intervention::ALL[number % Intervention::ALL.len()];
    let candidate_name = format!("candidate-{number:04}");
    let prepared = Prepared::start(client, delivery, &candidate_name, intervention).await;
    let (saved, intervened) = tokio::join!(
        prepared.save(client),
        prepared.intervene(client, intervention)
    );
    let refusal = if saved.status == StatusCode::OK {
        None
    } else {
        intervention.refusal()
    };
    check(
        client,
        &prepared,
        intervention,
        (&saved, &intervened),
        refusal,
    )
    .await;
}

/// The answers to the candidate's save and to `intervention` in `prepared`,
/// the save reaching the attempt's record first unless `after` holds: a
/// connection of the test holds the record's lock until the first request
/// waits for it and the second waits behind the first, so that the first
/// takes the lock first once it is released.
async fn in_order(
    tenant: &Tenant,
    prepared: &Prepared,
    intervention: Intervention,
    after: bool,
) -> (Checked, Checked) {
    let database = tenant.database();
    let mut holder = database.begin().await.expect("a transaction begins");
    let holder_pid = server_process(&mut holder).await;
    sqlx::query("SELECT FROM attempts WHERE attempt_id = $1 FOR UPDATE")
        .bind(attempt_uuid(&prepared.attempt))
        .execute(&mut *holder)
        .await
        .expect("the attempt's record is locked");
    let client = &tenant.client;
    let request = async |save: bool| {
        if save {
            prepared.save(client).await
        } else {
            prepared.intervene(client, intervention).await
        }
    };
    let (first_ended, second_ended) = (AtomicBool::new(false), AtomicBool::new(false));
    let (first, second) = tokio::join!(
        async {
            let answer = request(!after).await;
            first_ended.store(true, Ordering::SeqCst);
            answer
        },
        async {
            let first = waiting_for(&database, holder_pid, &first_ended)
                .await
                .expect("the first request waits for the record");
            let (answer, ()) = tokio::join!(
                async {
                    let answer = request(after).await;
                    second_ended.store(true, Ordering::SeqCst);
                    answer
                },
                async {
                    waiting_for(&database, first, &second_ended)
                        .await
                        .expect("the second request waits behind the first");
                    holder
                        .rollback()
                        .await
                        .expect("the record's lock is released");
                },
            );
            answer
        },
    );
    if after {
        (second, first)
    } else {
        (first, second)
    }
}

/// kernel/attempts#Suspension during a save
#[tokio::test]
async fn each_intervention_and_a_save_take_effect_in_either_order() {
    let tenant = Tenant::new(&SCOPES).await;
    let (_, delivery) = tenant
        .client
        .deliver(&timed_planets(r#"<qti-time-limits max-time="1800"/>"#, ""))
        .await;
    for intervention in Intervention::ALL {
        for after in [false, true] {
            let candidate_name = format!("candidate-{intervention:?}-{after}");
            let prepared =
                Prepared::start(&tenant.client, &delivery, &candidate_name, intervention).await;
            let answers = in_order(&tenant, &prepared, intervention, after).await;
            check(
                &tenant.client,
                &prepared,
                intervention,
                (&answers.0, &answers.1),
                intervention.refusal_in_order(after),
            )
            .await;
        }
    }
}

/// kernel/attempts#Suspension during a save
#[tokio::test]
async fn an_intervention_at_the_moment_of_a_save_takes_effect_and_loses_no_acknowledged_response() {
    let tenant = Tenant::new(&SCOPES).await;
    let (_, delivery) = tenant
        .client
        .deliver(&timed_planets(r#"<qti-time-limits max-time="1800"/>"#, ""))
        .await;
    for number in 0..INTERLEAVINGS {
        interleave(&tenant.client, &delivery, number).await;
    }
}
