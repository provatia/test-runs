//! Two requests that reach an attempt at one moment, whichever of them is
//! first. An intervention at the moment of the candidate's save takes effect,
//! and no response acknowledged to the candidate is lost; a start at the
//! moment the open attempt ends or is erased returns an open one.

use std::sync::atomic::{AtomicBool, Ordering};

use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::{Postgres, Transaction};

use crate::support::documents::timed_planets;
use crate::support::operations::EVERY_SCOPE;
use crate::support::{
    Checked, SCOPES, Tenant, TenantClient, attempt_uuid, choice, server_process, waiting_for,
};

/// A client's intervention, made at the moment the candidate saves.
#[derive(Debug, Clone, Copy)]
enum Intervention {
    Suspend,
    Resume,
    GrantTime,
    Terminate,
}

impl Intervention {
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

    /// The code with which a save is refused that reaches the attempt after
    /// the intervention when `after` holds, and before it otherwise: one
    /// after a suspension or a termination, or before a resumption.
    fn refusal(self, after: bool) -> Option<&'static str> {
        match (self, after) {
            (Self::Suspend, true) | (Self::Resume, false) => Some("attempt_suspended"),
            (Self::Terminate, true) => Some("attempt_not_in_progress"),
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

/// The answers to `first` and to `second`, and whether `second` waited for
/// `first`: `holder`, a transaction of the test, holds a lock that `first`
/// waits for, and releases it once `second` waits behind `first` or is
/// answered.
async fn one_behind_the_other(
    tenant: &Tenant,
    mut holder: Transaction<'_, Postgres>,
    first: impl Future<Output = Checked>,
    second: impl Future<Output = Checked>,
) -> (Checked, Checked, bool) {
    let database = tenant.database();
    let holder_pid = server_process(&mut holder).await;
    let (first_ended, second_ended) = (AtomicBool::new(false), AtomicBool::new(false));
    let (first, (second, waited)) = tokio::join!(
        async {
            let answer = first.await;
            first_ended.store(true, Ordering::SeqCst);
            answer
        },
        async {
            let first = waiting_for(&database, holder_pid, &first_ended)
                .await
                .expect("the first request waits for the lock");
            tokio::join!(
                async {
                    let answer = second.await;
                    second_ended.store(true, Ordering::SeqCst);
                    answer
                },
                async {
                    let waiting = waiting_for(&database, first, &second_ended).await;
                    holder.rollback().await.expect("the lock is released");
                    waiting.is_some()
                },
            )
        },
    );
    (first, second, waited)
}

/// A transaction of the test that holds the lock of `attempt`'s record.
async fn holding_record(tenant: &Tenant, attempt: &str) -> Transaction<'static, Postgres> {
    let mut holder = tenant
        .database()
        .begin()
        .await
        .expect("a transaction begins");
    sqlx::query("SELECT FROM attempts WHERE attempt_id = $1 FOR UPDATE")
        .bind(attempt_uuid(attempt))
        .execute(&mut *holder)
        .await
        .expect("the attempt's record is locked");
    holder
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
            let holder = holding_record(&tenant, &prepared.attempt).await;
            let save = prepared.save(&tenant.client);
            let intervene = prepared.intervene(&tenant.client, intervention);
            let (saved, intervened, waited) = if after {
                let (intervened, saved, waited) =
                    one_behind_the_other(&tenant, holder, intervene, save).await;
                (saved, intervened, waited)
            } else {
                one_behind_the_other(&tenant, holder, save, intervene).await
            };
            assert!(waited, "{intervention:?}: the second request waits");
            check(
                &tenant.client,
                &prepared,
                intervention,
                (&saved, &intervened),
                intervention.refusal(after),
            )
            .await;
        }
    }
}

/// kernel/attempts#Second attempt by the same candidate
/// kernel/attempts#Erasure request
#[tokio::test]
async fn a_start_beside_an_end_or_an_erasure_returns_an_open_attempt() {
    let tenant = Tenant::new(&EVERY_SCOPE).await;
    let client = &tenant.client;
    let (_, delivery) = client.deliver_planets().await;
    for (erases, after) in [(false, false), (false, true), (true, false), (true, true)] {
        let case = format!("erases-{erases}-after-{after}");
        let (open, _) = client.start_attempt(&delivery, &case).await;
        let (path, body) = if erases {
            ("/v1/erasures".to_owned(), json!({ "candidate": case }))
        } else {
            Intervention::Terminate.request(&open)
        };
        let end = client.post_json(&path, &body, None);
        let start = json!({ "candidate": case });
        let start = client.post_attempt_with(&delivery, &start, Some(&case));
        let (started, ended) = if after {
            let holder = holding_record(&tenant, &open).await;
            let (ended, started, _) = one_behind_the_other(&tenant, holder, end, start).await;
            (started, ended)
        } else {
            // A start claims its key once it has found the open attempt.
            let mut holder = tenant
                .database()
                .begin()
                .await
                .expect("a transaction begins");
            sqlx::query("LOCK TABLE idempotency_keys IN SHARE MODE")
                .execute(&mut *holder)
                .await
                .expect("the keys are locked");
            let (started, ended, _) = one_behind_the_other(&tenant, holder, start, end).await;
            (started, ended)
        };
        assert!(ended.status.is_success(), "{case}: {}", ended.text());
        let returned = &started.json()["attempt"];
        let status = if returned["id"] == open.as_str() {
            StatusCode::OK
        } else {
            StatusCode::CREATED
        };
        assert_eq!(
            (started.status, &returned["state"]),
            (status, &json!("in_progress")),
            "{case}: {}",
            started.text()
        );
    }
}
