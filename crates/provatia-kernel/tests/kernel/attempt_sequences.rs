//! Sequences of requests to the attempts of a delivery, drawn at random and
//! compared with [`attempt_model`](crate::attempt_model), answer by answer:
//! no answer of a candidate is lost, doubled, or changed, whatever happens
//! and in whatever order.

use std::collections::HashMap;
use std::env;

use proptest::prelude::*;
use proptest::test_runner::{Config, TestCaseError, TestRunner};
use reqwest::StatusCode;
use serde_json::{Value, json};
use tokio::runtime::Runtime;
use tokio::sync::Mutex;

use crate::attempt_model::{
    Action, Answer, Attempt, Delivery, Destination, ITEMS, Intervention, Request, break_save,
};
use crate::breaks::pnp_document;
use crate::support::operations::EVERY_SCOPE;
use crate::support::{
    CANDIDATE, CandidateAttempt, Checked, POLL_DEADLINE, Tenant, TenantClient, poll_within,
};

/// The sequences run unless the variable `PROPTEST_CASES` says how many.
const SEQUENCES: u32 = 60;

/// A step of a sequence, which the state of the model makes a request of, so
/// that a sequence still means something once steps are left out of it.
#[derive(Debug, Clone)]
pub(crate) enum Step {
    Start,
    View,
    /// A save of a choice to an item, based on a revision this far behind
    /// the item's.
    Save(usize, &'static str, i64),
    Submit(usize, i64),
    /// A move, stated from the position the candidate is at, or from another
    /// item.
    Move(Destination, Option<usize>),
    TakeBreak,
    /// A return from the break the candidate is on, or was on last.
    ReturnFromBreak,
    End,
    Intervene(Intervention),
    Close,
    /// The request sent this many requests before, sent again.
    Again(usize),
    /// The same, a save based on the item's current revision, as a page that
    /// was opened again since sends it.
    AgainFromReopenedPage(usize),
    /// Two requests that reach the kernel together.
    AtOnce(Box<[Step; 2]>),
}

fn request() -> impl Strategy<Value = Step> {
    let item = 0..ITEMS.len();
    let choice = prop_oneof![Just("ChoiceA"), Just("ChoiceB"), Just("ChoiceC")];
    let behind = prop_oneof![4 => Just(0), 1 => Just(1), 1 => Just(-1)];
    let destination = prop_oneof![
        3 => Just(Destination::Next),
        1 => Just(Destination::Previous),
        1 => item.clone().prop_map(Destination::Item),
    ];
    let from = prop_oneof![4 => Just(None), 1 => item.clone().prop_map(Some)];
    prop_oneof![
        3 => Just(Step::Start),
        2 => Just(Step::View),
        8 => (item.clone(), choice, behind.clone())
            .prop_map(|(item, choice, behind)| Step::Save(item, choice, behind)),
        3 => (item, behind).prop_map(|(item, behind)| Step::Submit(item, behind)),
        5 => (destination, from).prop_map(|(to, from)| Step::Move(to, from)),
        3 => Just(Step::TakeBreak),
        3 => Just(Step::ReturnFromBreak),
        1 => Just(Step::End),
        2 => Just(Step::Intervene(Intervention::Suspend)),
        2 => Just(Step::Intervene(Intervention::Resume)),
        1 => Just(Step::Intervene(Intervention::GrantTime)),
        1 => Just(Step::Intervene(Intervention::Terminate)),
        1 => Just(Step::Close),
        6 => (1usize..6).prop_map(Step::Again),
        3 => (1usize..6).prop_map(Step::AgainFromReopenedPage),
    ]
}

/// A sequence: whether the test part is linear, and the steps that follow
/// the start and the first item.
fn sequence() -> impl Strategy<Value = (bool, Vec<Step>)> {
    let step = prop_oneof![
        5 => request(),
        1 => [request(), request()].prop_map(|both| Step::AtOnce(Box::new(both))),
    ];
    (any::<bool>(), prop::collection::vec(step, 1..16))
}

/// The kernel's side of one sequence.
pub(crate) struct Sequence<'t> {
    client: &'t TenantClient,
    delivery: String,
    /// The attempts, in the order of their starts.
    attempts: Vec<CandidateAttempt<&'t TenantClient>>,
    /// The deliveries the specs allow after what was answered so far: more
    /// than one where two requests at once may have been applied in either
    /// order.
    allowed: Vec<Delivery>,
    sent: Vec<Request>,
}

impl<'t> Sequence<'t> {
    pub(crate) fn new(client: &'t TenantClient, delivery: String, linear: bool) -> Self {
        Self {
            client,
            delivery,
            attempts: Vec::new(),
            allowed: vec![Delivery::new(linear)],
            sent: Vec::new(),
        }
    }

    /// The request `step` makes, whose save or idempotency key `number`
    /// identifies, or `None` when there is no attempt or earlier request to
    /// make it of.
    fn request(&self, step: &Step, number: usize) -> Option<Request> {
        let model = &self.allowed[0];
        let action = match step {
            Step::Start => return Some(Request::Start(number)),
            Step::Close => return Some(Request::Close),
            Step::Again(before) => {
                let sent = self.sent.len().checked_sub(*before)?;
                return Some(self.sent[sent]);
            }
            Step::AgainFromReopenedPage(before) => {
                let sent = self.sent.len().checked_sub(*before)?;
                let mut request = self.sent[sent];
                if let Request::To(attempt, Action::Save { item, revision, .. }) = &mut request {
                    (*revision, _) = model.attempts[*attempt].seen(*item);
                }
                return Some(request);
            }
            Step::AtOnce(_) => return None,
            _ if model.attempts.is_empty() => return None,
            Step::View => Action::View,
            Step::Save(item, answer, behind) => Action::Save {
                save: number,
                item: *item,
                revision: self.revision(*item, *behind),
                answer,
            },
            Step::Submit(item, behind) => Action::Submit {
                save: number,
                item: *item,
                revision: self.revision(*item, *behind),
            },
            Step::Move(to, from) => Action::Move {
                save: number,
                from: from.unwrap_or(model.attempts.last()?.seen(0).1),
                to: *to,
            },
            Step::TakeBreak => Action::TakeBreak(number),
            Step::ReturnFromBreak => Action::ReturnFrom(model.attempts.last()?.last_break()?),
            Step::End => Action::End,
            Step::Intervene(intervention) => Action::Intervene(*intervention, number),
        };
        Some(Request::To(model.attempts.len() - 1, action))
    }

    /// The revision `behind` the one the latest attempt's `item` is at.
    fn revision(&self, item: usize, behind: i64) -> i64 {
        let attempt = self.allowed[0].attempts.last();
        let (revision, _) = attempt.map_or((0, 0), |attempt| attempt.seen(item));
        (revision - behind).max(0)
    }

    pub(crate) async fn run(&mut self, step: &Step) -> Result<(), TestCaseError> {
        let steps = match step {
            Step::AtOnce(steps) => steps.as_slice(),
            step => std::slice::from_ref(step),
        };
        let mut requests = Vec::new();
        for step in steps {
            requests.extend(self.request(step, self.sent.len() + requests.len()));
        }
        let answers = match requests.as_slice() {
            [] => return Ok(()),
            [first, second] => {
                let (first, second) = tokio::join!(self.send(*first), self.send(*second));
                vec![first, second]
            }
            [only, ..] => vec![self.send(*only).await],
        };
        for answer in &answers {
            self.know(answer);
        }

        let mut allowed: Vec<Delivery> = Vec::new();
        let mut expected = Vec::new();
        for model in &self.allowed {
            for backwards in [false, true] {
                let mut model = model.clone();
                let mut answered: Vec<Option<Answer>> = vec![None; requests.len()];
                for turn in 0..requests.len() {
                    let index = if backwards {
                        requests.len() - 1 - turn
                    } else {
                        turn
                    };
                    answered[index] = Some(model.apply(requests[index]));
                }
                let answered: Vec<Answer> = answered.into_iter().flatten().collect();
                let agrees = answered
                    .iter()
                    .zip(&answers)
                    .all(|(expected, answer)| self.agrees(expected, answer));
                if agrees && !allowed.contains(&model) {
                    allowed.push(model);
                } else if !agrees && !expected.contains(&answered) {
                    expected.push(answered);
                }
            }
        }
        let given: Vec<Value> = answers.iter().map(without_markup).collect();
        prop_assert!(
            !allowed.is_empty(),
            "{requests:?} is answered with {given:#?}, not with one of {expected:#?}"
        );
        self.allowed = allowed;
        self.sent.extend(requests);
        self.observe().await
    }

    /// Makes `step`, which the kernel may fail to answer with what became of
    /// it: whether it was answered.
    pub(crate) async fn run_interrupted(&mut self, step: &Step) -> Result<bool, TestCaseError> {
        let request = self
            .request(step, self.sent.len())
            .expect("the step makes a request");
        let answer = self.send(request).await;
        let answered = !answer.status.is_server_error();
        if answered {
            self.know(&answer);
        }
        let mut allowed = Vec::new();
        for model in &self.allowed {
            let mut applied = model.clone();
            let expected = applied.apply(request);
            if !answered {
                allowed.extend([model.clone(), applied]);
            } else if self.agrees(&expected, &answer) {
                allowed.push(applied);
            }
        }
        prop_assert!(
            !allowed.is_empty(),
            "{request:?} is answered with {:#?}",
            without_markup(&answer)
        );
        self.allowed = allowed;
        self.sent.push(request);
        Ok(answered)
    }

    async fn send(&self, request: Request) -> Checked {
        let key = |number: usize| format!("key-{}-{number}", self.delivery);
        let (attempt, action) = match request {
            Request::Start(number) => {
                let start = json!({ "candidate": CANDIDATE, "pnp_document": pnp_document(true) });
                return self
                    .client
                    .post_attempt_with(&self.delivery, &start, Some(&key(number)))
                    .await;
            }
            Request::Close => return self.client.close_delivery(&self.delivery, None).await,
            Request::To(attempt, action) => (&self.attempts[attempt], action),
        };
        match action {
            Action::View => attempt.item().await,
            Action::Save {
                save,
                item,
                revision,
                answer,
            } => {
                attempt
                    .save(ITEMS[item], &format!("save-{save}"), revision, answer)
                    .await
            }
            Action::Submit {
                save,
                item,
                revision,
            } => {
                attempt
                    .submit_as(&format!("submission-{save}"), ITEMS[item], revision)
                    .await
            }
            Action::Move { save, from, to } => {
                let (direction, item) = match to {
                    Destination::Next => ("next", None),
                    Destination::Previous => ("previous", None),
                    Destination::Item(item) => ("item", Some(ITEMS[item])),
                };
                attempt
                    .move_as(&format!("move-{save}"), ITEMS[from], direction, item)
                    .await
            }
            Action::TakeBreak(save) => attempt.take_break(&break_save(save)).await,
            Action::ReturnFrom(ended) => attempt.return_from(&break_save(ended)).await,
            Action::End => attempt.end().await,
            Action::Intervene(intervention, number) => {
                let (path, body) = match intervention {
                    Intervention::Suspend => ("suspension", json!({})),
                    Intervention::Resume => ("resumption", json!({})),
                    Intervention::GrantTime => {
                        ("time", json!({ "unit": "planets", "seconds": 60 }))
                    }
                    Intervention::Terminate => ("termination", json!({})),
                };
                let path = format!("/v1/attempts/{}/{path}", attempt.id);
                self.client
                    .post_json(&path, &body, Some(&key(number)))
                    .await
            }
        }
    }

    /// Adds the attempt `answer` returns, if it returns one not seen before.
    fn know(&mut self, answer: &Checked) {
        let body = answer.json();
        let (Some(id), Some(token)) = (
            body["attempt"]["id"].as_str(),
            body["candidate_session_token"]["token"].as_str(),
        ) else {
            return;
        };
        if self.attempts.iter().all(|attempt| attempt.id != id) {
            self.attempts.push(CandidateAttempt {
                tenant: self.client,
                delivery: self.delivery.clone(),
                id: id.to_owned(),
                token: token.to_owned(),
            });
        }
    }

    /// Whether `answer` is what the model `expected`.
    fn agrees(&self, expected: &Answer, answer: &Checked) -> bool {
        let body = answer.json();
        let accepted = matches!(answer.status, StatusCode::OK | StatusCode::CREATED);
        let returned = expected.attempt.is_none_or(|attempt| {
            self.attempts
                .get(attempt)
                .is_some_and(|attempt| body["attempt"]["id"] == attempt.id.as_str())
        });
        accepted != expected.refused && returned && holds(&body, &expected.body)
    }

    /// Reads the latest attempt as a client observes it, and keeps the
    /// deliveries that agree.
    async fn observe(&mut self) -> Result<(), TestCaseError> {
        let Some(attempt) = self.attempts.last() else {
            return Ok(());
        };
        let observed = self
            .client
            .get(&format!("/v1/attempts/{}", attempt.id))
            .await;
        let observed = observed.json();
        let expected: Vec<Value> = self
            .allowed
            .iter()
            .filter_map(|model| model.attempts.last())
            .map(Attempt::observed)
            .collect();
        let known = self.attempts.len();
        self.allowed.retain(|model| {
            model.attempts.len() == known
                && model
                    .attempts
                    .last()
                    .is_some_and(|attempt| holds(&observed, &attempt.observed()))
        });
        prop_assert!(
            !self.allowed.is_empty(),
            "the attempt is {observed:#}, not one of {expected:#?}"
        );
        Ok(())
    }

    /// Completes the attempt still open, and checks the trail, the result,
    /// and the published events of every attempt, `log` being the events
    /// read of the attempts so far.
    pub(crate) async fn finish(&mut self, log: &mut EventLog) -> Result<(), TestCaseError> {
        if self.allowed[0]
            .attempts
            .last()
            .is_some_and(|attempt| !attempt.completed())
        {
            self.run(&Step::Intervene(Intervention::Terminate)).await?;
        }
        let mut records = Vec::new();
        let closed = self.allowed[0].events().len();
        log.read(self.client, &self.delivery, closed).await;
        for attempt in &self.attempts {
            let result = self
                .client
                .get(&format!("/v1/attempts/{}/result", attempt.id))
                .await
                .json();
            let entries = self.allowed[0].attempts[records.len()].events().len();
            log.read(self.client, &attempt.id, entries).await;
            records.push((attempt.trail(100).await, result, log.of(&attempt.id)));
        }
        let agrees =
            |model: &Delivery| {
                model.events() == log.of(&self.delivery)
                    && model.attempts.len() == records.len()
                    && model.attempts.iter().zip(&records).all(
                        |(attempt, (trail, result, events))| {
                            holds(&json!(trail), &json!(attempt.trail()))
                                && holds(result, &attempt.result())
                                && events == attempt.events()
                        },
                    )
            };
        let expected: Vec<_> = self
            .allowed
            .iter()
            .flat_map(|model| &model.attempts)
            .map(|attempt| (attempt.trail(), attempt.result(), attempt.events()))
            .collect();
        prop_assert!(
            self.allowed.iter().any(agrees),
            "the records are {records:#?}, not one of {expected:#?}"
        );
        Ok(())
    }
}

/// Whether `actual` has every member of `expected`, one of `null` standing
/// for a member left out, and lists the same entries.
fn holds(actual: &Value, expected: &Value) -> bool {
    match (actual, expected) {
        (Value::Object(actual), Value::Object(expected)) => expected
            .iter()
            .all(|(name, value)| holds(actual.get(name).unwrap_or(&Value::Null), value)),
        (Value::Array(actual), Value::Array(expected)) => {
            actual.len() == expected.len()
                && actual
                    .iter()
                    .zip(expected)
                    .all(|(actual, expected)| holds(actual, expected))
        }
        _ => actual == expected,
    }
}

/// The body of `answer`, for a message to print.
fn without_markup(answer: &Checked) -> Value {
    let mut body = answer.json();
    if let Some(members) = body.as_object_mut() {
        members.remove("markup");
    }
    body
}

/// The tenant's event log, read on from where the last reading ended, as a
/// client that follows it does.
#[derive(Default)]
pub(crate) struct EventLog {
    after: Option<String>,
    /// The types of the events of each delivery, and of each attempt and its
    /// result.
    types: HashMap<String, Vec<String>>,
}

impl EventLog {
    /// The types of the events read of `resource`, a delivery or an attempt.
    pub(crate) fn of(&self, resource: &str) -> Vec<String> {
        self.types.get(resource).cloned().unwrap_or_default()
    }

    /// Reads on until `count` events of `resource` are read, and to the log's
    /// end.
    pub(crate) async fn read(&mut self, client: &TenantClient, resource: &str, count: usize) {
        poll_within(
            POLL_DEADLINE,
            async || {
                while self.read_page(client).await {}
                self.of(resource).len()
            },
            |read| *read >= count,
        )
        .await;
    }

    /// Reads the next page, and returns whether it held an event.
    async fn read_page(&mut self, client: &TenantClient) -> bool {
        let after = self
            .after
            .as_ref()
            .map_or_else(String::new, |after| format!("?after={after}"));
        let page = client.get(&format!("/v1/events{after}")).await;
        assert_eq!(page.status, StatusCode::OK, "{}", page.text());
        let page = page.json();
        let events = page["data"].as_array().expect("a page of events");
        for event in events {
            let resource = match event["resource"]["type"].as_str() {
                Some("result") => &event["state"]["attempt"],
                _ => &event["resource"]["id"],
            };
            if let (Some(resource), Some(kind)) = (resource.as_str(), event["type"].as_str()) {
                self.types
                    .entry(resource.to_owned())
                    .or_default()
                    .push(kind.to_owned());
            }
            self.after = event["position"].as_str().map(str::to_owned);
        }
        !events.is_empty()
    }
}

/// The deliveries' test: the planets test with a maximum time, its part
/// `linear` or not.
pub(crate) async fn import(client: &TenantClient, linear: bool) -> Value {
    let mode = if linear { "linear" } else { "nonlinear" };
    let files = provatia_service_testing::content::edited(
        "test.xml",
        r#"<qti-test-part identifier="P1" navigation-mode="nonlinear""#,
        &format!(
            r#"<qti-time-limits max-time="7200"/><qti-test-part identifier="P1" navigation-mode="{mode}""#
        ),
    );
    let import = client.import(&files).await;
    assert_eq!(import.status, StatusCode::CREATED, "{}", import.text());
    import.json()["tests"][0].clone()
}

/// What runs a property over `cases` sequences, or as many as the variable
/// `PROPTEST_CASES` says.
pub(crate) fn runner(cases: u32) -> TestRunner {
    let mut config = Config {
        // The message prints the sequence, which a file would only repeat.
        failure_persistence: None,
        max_shrink_iters: 2_000,
        // In milliseconds: a case that waits for a worker takes seconds.
        max_shrink_time: 120_000,
        ..Config::default()
    };
    if env::var_os("PROPTEST_CASES").is_none() {
        config.cases = cases;
    }
    TestRunner::new(config)
}

/// kernel/candidate-session#Acknowledgement lost
/// kernel/candidate-session#Two browser tabs
/// kernel/attempts#Two starts at once
#[test]
fn every_sequence_of_requests_is_answered_and_recorded_as_the_specs_say() {
    let runtime = Runtime::new().expect("the runtime starts");
    let tenant = runtime.block_on(Tenant::new(&EVERY_SCOPE));
    let client = &tenant.client;
    let tests =
        runtime.block_on(async { [import(client, false).await, import(client, true).await] });
    let log = Mutex::new(EventLog::default());
    let checked = runner(SEQUENCES).run(&sequence(), |(linear, steps)| {
        runtime.block_on(async {
            let test = &tests[usize::from(linear)];
            let id = test["id"].as_str().expect("the import holds a test");
            let members = json!({ "test_version": test["version"] });
            let delivery = client.deliver_test_with(id, &members).await;
            let mut sequence = Sequence::new(client, delivery, linear);
            for step in [Step::Start, Step::View].iter().chain(&steps) {
                sequence.run(step).await?;
            }
            sequence.finish(&mut *log.lock().await).await
        })
    });
    if let Err(failure) = checked {
        panic!("{failure}");
    }
}
