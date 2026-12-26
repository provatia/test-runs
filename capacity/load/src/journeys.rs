//! Candidates who arrive: each takes the steps of the journey one after
//! another, and sends a request that found no taker again after the pause of
//! `packages/kernel-client/src/request-times.ts`.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use tokio::time::{Instant, sleep, sleep_until};

use crate::client::{Answer, Call, Service};
use crate::report::Report;
use crate::{Options, random, read, write};

#[derive(Deserialize, Default)]
pub(crate) struct Journey {
    steps: Vec<Step>,
    /// The time over which the candidates arrive, evenly.
    within_seconds: f64,
    /// When a candidate gives up.
    give_up_seconds: f64,
    start_code: Option<String>,
}

#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Step {
    /// Enters the access code.
    Enter,
    /// Waits until the entry is admitted.
    Follow,
    /// Starts the attempt.
    Start,
    /// Takes the open attempt, as a page loaded again does.
    Take,
    Item,
    State,
    End,
    /// Reads the released result.
    Result,
}

/// What a candidate holds.
#[derive(Deserialize, Serialize, Clone, Default)]
struct Candidate {
    access_code: Option<String>,
    entry_token: Option<String>,
    id: Option<String>,
    token: Option<String>,
    item: Option<String>,
    revision: Option<i64>,
}

pub(crate) async fn run(
    options: &Options,
    platform: &Arc<Service>,
    kernel: &Arc<Service>,
    report: &Arc<Report>,
) {
    let candidates: Vec<Candidate> = read(&options.input);
    let count = candidates.len();
    let journey = &options.journey;
    let steps: Arc<[Step]> = journey.steps.clone().into();
    let start_code: Option<Arc<str>> = journey.start_code.as_deref().map(Into::into);
    let chance = Arc::new(AtomicU64::new(7));
    // As many requests in progress as a proxy lets through.
    let places = Arc::new(Semaphore::new(
        options.connections.unwrap_or(crate::MAX_IN_PROGRESS),
    ));
    let arrived: Arc<Mutex<Vec<Candidate>>> = Arc::default();
    let given_up = Arc::new(AtomicU64::new(0));
    let mut tasks = JoinSet::new();
    for (number, candidate) in candidates.into_iter().enumerate() {
        let due = report.begun()
            + Duration::from_secs_f64(journey.within_seconds * number as f64 / count as f64);
        let way = Way {
            platform: Arc::clone(platform),
            kernel: Arc::clone(kernel),
            report: Arc::clone(report),
            places: Arc::clone(&places),
            chance: Arc::clone(&chance),
            until: due + Duration::from_secs_f64(journey.give_up_seconds),
        };
        let (steps, start_code) = (Arc::clone(&steps), start_code.clone());
        let (arrived, given_up) = (Arc::clone(&arrived), Arc::clone(&given_up));
        tasks.spawn(async move {
            sleep_until(due).await;
            let mut candidate = candidate;
            for step in steps.iter() {
                if !way.take(*step, &mut candidate, start_code.as_deref()).await {
                    given_up.fetch_add(1, Ordering::Relaxed);
                    return;
                }
            }
            way.report.record("journey", 200, due);
            arrived.lock().expect("no holder panics").push(candidate);
        });
    }
    while tasks.join_next().await.is_some() {}
    eprintln!("{} gave up", given_up.load(Ordering::Relaxed));
    if let Some(output) = &options.output {
        write(output, arrived.lock().expect("no holder panics").iter());
    }
}

struct Way {
    platform: Arc<Service>,
    kernel: Arc<Service>,
    report: Arc<Report>,
    places: Arc<Semaphore>,
    chance: Arc<AtomicU64>,
    until: Instant,
}

impl Way {
    /// Takes `step`, and returns whether the candidate goes on.
    async fn take(&self, step: Step, candidate: &mut Candidate, start_code: Option<&str>) -> bool {
        let entry = candidate.entry_token.clone().unwrap_or_default();
        let token = candidate.token.clone().unwrap_or_default();
        let attempt = format!(
            "/v1/attempts/{}",
            candidate.id.as_deref().unwrap_or_default()
        );
        match step {
            Step::Enter => {
                let body = json!({ "access_code": candidate.access_code });
                let call = Call {
                    method: "POST",
                    path: "/v1/entry",
                    bearer: None,
                    body: Some(&body),
                };
                let Some(read) = self.ask("enter", &self.platform, &call).await else {
                    return false;
                };
                candidate.entry_token = text(&read, "entry_token");
                candidate.entry_token.is_some()
            }
            Step::Follow => loop {
                let call = Call::get("/v1/entry?seen=waiting&wait=55", &entry);
                let Some(read) = self.ask("follow", &self.platform, &call).await else {
                    return false;
                };
                match read["state"].as_str() {
                    Some("waiting") => {}
                    state => return state == Some("admitted"),
                }
            },
            Step::Start | Step::Take => {
                let body = start_code.map(|code| json!({ "start_code": code }));
                let (of, path, body) = if step == Step::Start {
                    ("start", "/v1/entry/attempts", body)
                } else {
                    ("take", "/v1/entry/candidate-session-tokens", None)
                };
                let call = Call::post(path, &entry, body.as_ref());
                let Some(read) = self.ask(of, &self.platform, &call).await else {
                    return false;
                };
                candidate.id = text(&read, "attempt");
                candidate.token = text(&read, "candidate_session_token");
                candidate.token.is_some()
            }
            Step::Item => {
                let path = format!("{attempt}/item");
                let Some(read) = self
                    .ask("item", &self.kernel, &Call::get(&path, &token))
                    .await
                else {
                    return false;
                };
                candidate.item = text(&read, "item");
                candidate.revision = read["revision"].as_i64();
                true
            }
            Step::State => {
                let path = format!("{attempt}/state");
                self.ask("state", &self.kernel, &Call::get(&path, &token))
                    .await
                    .is_some()
            }
            Step::Result => {
                let call = Call::get("/v1/entry/results", &entry);
                self.ask("result", &self.platform, &call).await.is_some()
            }
            Step::End => {
                let path = format!("{attempt}/end");
                self.ask("end", &self.kernel, &Call::post(&path, &token, None))
                    .await
                    .is_some()
            }
        }
    }

    /// The answer to `call` once it is a success, or `None` for a refusal, or
    /// once the candidate gives up.
    async fn ask(&self, of: &'static str, service: &Service, call: &Call<'_>) -> Option<Value> {
        let mut failures = 0;
        loop {
            let due = Instant::now();
            let place = self.places.acquire().await.ok()?;
            let answer = service.send(call).await;
            drop(place);
            self.report.record(of, answer.status, due);
            if (200..300).contains(&answer.status) {
                return Some(answer.json());
            }
            if !is_temporary(&answer) {
                return None;
            }
            failures += 1;
            let ceiling = f64::min(2_f64.powi(failures - 1), 30.0);
            let pause = answer.retry_after.min(60.0) + ceiling * (1.0 - random(&self.chance) / 2.0);
            if Instant::now() + Duration::from_secs_f64(pause) > self.until {
                return None;
            }
            sleep(Duration::from_secs_f64(pause)).await;
        }
    }
}

const fn is_temporary(answer: &Answer) -> bool {
    matches!(answer.status, 0 | 429 | 500..)
}

fn text(read: &Value, member: &str) -> Option<String> {
    read[member].as_str().map(str::to_owned)
}
