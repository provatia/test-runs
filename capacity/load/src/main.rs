//! Sends the load of an examination, as its options on standard input say,
//! and prints how it was answered.
//!
//! - `saves`: one save after another, each on the next of many attempts.
//! - `requests`: each of a file's requests once.
//! - `examination`: candidates who work: each follows its attempt with a
//!   waiting request, saves, and moves on, at a pace of its own.
//! - `journeys`: candidates who arrive: each takes one step after another, and
//!   sends a request again as a browser does.
//!
//! A load has a `rate`, which it keeps whatever the answers take, or a number
//! of `connections`, each of which sends once it is answered. The time of a
//! request counts from the moment it was due.

mod client;
mod journeys;
mod report;

use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use tokio::sync::{Mutex, Semaphore};
use tokio::task::JoinSet;
use tokio::time::{Instant, sleep_until};

use client::{Call, Service};
use report::Report;

#[derive(Deserialize)]
struct Options {
    mode: Mode,
    /// The addresses of the instances of the kernel, and of the platform.
    kernel: Vec<String>,
    #[serde(default)]
    platform: Vec<String>,
    #[serde(default = "one")]
    threads: usize,
    #[serde(default = "thirty")]
    timeout_seconds: f64,
    /// How long the load goes on, where its input does not end it.
    #[serde(default)]
    seconds: f64,
    /// How much of its beginning is left out of the report.
    #[serde(default)]
    warm_seconds: f64,
    rate: Option<f64>,
    connections: Option<usize>,
    /// How often `saves` goes over its attempts, where that ends it.
    rounds: Option<usize>,
    input: PathBuf,
    output: Option<PathBuf>,
    /// What `requests` keeps of each answer, by the pointer to it.
    #[serde(default)]
    keep: Map<String, Value>,
    /// Whether `requests` go to the platform.
    #[serde(default)]
    to_platform: bool,
    /// How often a candidate of `examination` answers a question.
    #[serde(default)]
    every_seconds: f64,
    /// Whether a candidate of `examination` follows its attempt, and moves.
    #[serde(default = "yes")]
    following: bool,
    #[serde(default = "yes")]
    moving: bool,
    /// The items of the test, `I1` to `I<items>`.
    #[serde(default)]
    items: u32,
    #[serde(default)]
    journey: journeys::Journey,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Saves,
    Requests,
    Examination,
    Journeys,
}

const fn one() -> usize {
    1
}
const fn thirty() -> f64 {
    30.0
}
const fn yes() -> bool {
    true
}

/// The most requests in progress at once: beyond it, one that is due is
/// counted as not sent.
const MAX_IN_PROGRESS: usize = 60_000;

#[derive(Deserialize, Serialize, Clone)]
struct Attempt {
    id: String,
    token: String,
    item: String,
    revision: i64,
}

#[derive(Deserialize)]
struct Asked {
    method: String,
    path: String,
    bearer: String,
    body: Option<Value>,
}

fn main() {
    let options: Options =
        serde_json::from_reader(std::io::stdin()).expect("the options can be read");
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(options.threads)
        .enable_all()
        .build()
        .expect("the runtime starts");
    runtime.block_on(run(options));
}

async fn run(options: Options) {
    let timeout = Duration::from_secs_f64(options.timeout_seconds);
    let kernel = Arc::new(Service::new(options.kernel.clone(), timeout));
    let platform = Arc::new(Service::new(options.platform.clone(), timeout));
    let report = Arc::new(Report::new());
    match options.mode {
        Mode::Saves => saves(&options, &kernel, &report).await,
        Mode::Requests => {
            let service = if options.to_platform {
                &platform
            } else {
                &kernel
            };
            requests(&options, service, &report).await;
        }
        Mode::Examination => examination(&options, &kernel, &report).await,
        Mode::Journeys => journeys::run(&options, &platform, &kernel, &report).await,
    }
    let opened = kernel.opened() + platform.opened();
    println!("{}", report.summary(options.warm_seconds, opened));
}

/// The lines of the file `path`, each as JSON.
fn read<T: DeserializeOwned>(path: &PathBuf) -> Vec<T> {
    fs::read_to_string(path)
        .expect("the input can be read")
        .lines()
        .map(|line| serde_json::from_str(line).expect("a line of the input can be read"))
        .collect()
}

fn write<T: Serialize>(path: &PathBuf, lines: impl IntoIterator<Item = T>) {
    let mut file = BufWriter::new(File::create(path).expect("the output can be written"));
    for line in lines {
        serde_json::to_writer(&mut file, &line).expect("the output can be written");
        file.write_all(b"\n").expect("the output can be written");
    }
}

/// Runs `task` for each number from 0, at the rate of `options`, or on its
/// connections, `count` times, or for its seconds where that is `None`.
async fn drive<F, T>(options: &Options, report: &Arc<Report>, count: Option<usize>, task: F)
where
    F: Fn(usize, Instant) -> T + Send + Sync + Clone + 'static,
    T: Future<Output = ()> + Send + 'static,
{
    let begun = report.begun();
    let until = begun + Duration::from_secs_f64(options.seconds);
    let mut tasks = JoinSet::new();
    if let Some(connections) = options.connections {
        let next = Arc::new(AtomicUsize::new(0));
        for _ in 0..connections {
            let (next, task) = (Arc::clone(&next), task.clone());
            tasks.spawn(async move {
                loop {
                    let number = next.fetch_add(1, Ordering::Relaxed);
                    let ended =
                        count.map_or_else(|| Instant::now() >= until, |count| number >= count);
                    if ended {
                        return;
                    }
                    task(number, Instant::now()).await;
                }
            });
        }
    } else {
        let rate = options.rate.expect("a load has a rate or connections");
        let count = count.unwrap_or((rate * options.seconds) as usize);
        let places = Arc::new(Semaphore::new(MAX_IN_PROGRESS));
        for number in 0..count {
            let due = begun + Duration::from_secs_f64(number as f64 / rate);
            sleep_until(due).await;
            let Ok(place) = Arc::clone(&places).try_acquire_owned() else {
                report.leave_out();
                continue;
            };
            let work = task(number, due);
            tasks.spawn(async move {
                work.await;
                drop(place);
            });
            while tasks.try_join_next().is_some() {}
        }
    }
    while tasks.join_next().await.is_some() {}
}

/// The body of a save of the choice after the one saved before.
fn save_of(name: &str, number: u64, revision: i64) -> Value {
    let choice = if number % 2 == 0 {
        "ChoiceA"
    } else {
        "ChoiceB"
    };
    json!({
        "save": format!("{name}-{number}"),
        "revision": revision,
        "responses": { "RESPONSE": { "base": { "identifier": choice } } },
    })
}

/// A name that no other run of this program gives its saves.
fn run_name() -> String {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    since.unwrap_or_default().as_millis().to_string()
}

/// Saves on `attempt`, and keeps the revision the answer gives.
async fn save(
    kernel: &Service,
    report: &Report,
    attempt: &mut Attempt,
    (name, number): (&str, u64),
    due: Instant,
) {
    let path = format!(
        "/v1/attempts/{}/items/{}/responses",
        attempt.id, attempt.item
    );
    let body = save_of(name, number, attempt.revision);
    let answer = kernel
        .send(&Call::post(&path, &attempt.token, Some(&body)))
        .await;
    report.record("save", answer.status, due);
    let read = answer.json();
    let revision = read
        .get("revision")
        .or_else(|| read.get("current_revision"));
    if let Some(revision) = revision.and_then(Value::as_i64) {
        attempt.revision = revision;
    }
}

async fn saves(options: &Options, kernel: &Arc<Service>, report: &Arc<Report>) {
    let attempts: Vec<Attempt> = read(&options.input);
    let attempts: Arc<Vec<Mutex<Attempt>>> =
        Arc::new(attempts.into_iter().map(Mutex::new).collect());
    let name: Arc<str> = run_name().into();
    let task = {
        let (kernel, report, attempts) = (
            Arc::clone(kernel),
            Arc::clone(report),
            Arc::clone(&attempts),
        );
        move |number: usize, due: Instant| {
            let (kernel, report, attempts, name) = (
                Arc::clone(&kernel),
                Arc::clone(&report),
                Arc::clone(&attempts),
                Arc::clone(&name),
            );
            async move {
                let place = number % attempts.len();
                let mut attempt = attempts[place].lock().await;
                // Beside each other, two candidates choose differently.
                let number = (place + number / attempts.len()) as u64;
                save(&kernel, &report, &mut attempt, (&name, number), due).await;
            }
        }
    };
    let count = options.rounds.map(|rounds| rounds * attempts.len());
    drive(options, report, count, task).await;
    if let Some(output) = &options.output {
        let mut left = Vec::with_capacity(attempts.len());
        for attempt in attempts.iter() {
            left.push(attempt.lock().await.clone());
        }
        write(output, left);
    }
}

async fn requests(options: &Options, service: &Arc<Service>, report: &Arc<Report>) {
    let asked: Arc<Vec<Asked>> = Arc::new(read(&options.input));
    let kept: Arc<std::sync::Mutex<Vec<Map<String, Value>>>> = Arc::default();
    let keep = Arc::new(options.keep.clone());
    let count = asked.len();
    let task = {
        let (service, report, kept) = (Arc::clone(service), Arc::clone(report), Arc::clone(&kept));
        move |number: usize, due: Instant| {
            let (service, report, kept, keep, asked) = (
                Arc::clone(&service),
                Arc::clone(&report),
                Arc::clone(&kept),
                Arc::clone(&keep),
                Arc::clone(&asked),
            );
            async move {
                let Asked {
                    method,
                    path,
                    bearer,
                    body,
                } = &asked[number];
                let call = Call {
                    method,
                    path,
                    bearer: Some(bearer),
                    body: body.as_ref(),
                };
                let answer = service.send(&call).await;
                report.record("request", answer.status, due);
                if (200..300).contains(&answer.status) && !keep.is_empty() {
                    let read = answer.json();
                    let of = keep.iter().map(|(name, pointer)| {
                        let pointer = pointer.as_str().unwrap_or_default();
                        (
                            name.clone(),
                            read.pointer(pointer).cloned().unwrap_or(Value::Null),
                        )
                    });
                    let line = of.chain([("number".to_owned(), json!(number))]).collect();
                    kept.lock().expect("no holder panics").push(line);
                }
            }
        }
    };
    drive(options, report, Some(count), task).await;
    if let Some(output) = &options.output {
        write(output, kept.lock().expect("no holder panics").iter());
    }
}

/// A number from 0 up to 1, of a sequence that `state` keeps.
pub(crate) fn random(state: &AtomicU64) -> f64 {
    // SplitMix64.
    let mut mixed = state.fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::Relaxed);
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((mixed ^ (mixed >> 31)) >> 11) as f64 / (1_u64 << 53) as f64
}

async fn examination(options: &Options, kernel: &Arc<Service>, report: &Arc<Report>) {
    let attempts: Vec<Attempt> = read(&options.input);
    let until = report.begun() + Duration::from_secs_f64(options.seconds);
    let name: Arc<str> = run_name().into();
    let ended = Arc::new(AtomicBool::new(false));
    let chance = AtomicU64::new(1);
    let mut working = JoinSet::new();
    let mut following = JoinSet::new();
    for attempt in attempts {
        let joins =
            report.begun() + Duration::from_secs_f64(options.every_seconds * random(&chance));
        if options.following {
            let (kernel, report, ended) =
                (Arc::clone(kernel), Arc::clone(report), Arc::clone(&ended));
            let attempt = attempt.clone();
            following.spawn(async move {
                sleep_until(joins).await;
                follow(&kernel, &report, &attempt, &ended).await;
            });
        }
        let (kernel, report, name) = (Arc::clone(kernel), Arc::clone(report), Arc::clone(&name));
        let (half, items, moving) = (options.every_seconds / 2.0, options.items, options.moving);
        working.spawn(async move {
            work(
                &kernel,
                &report,
                attempt,
                (&name, items, moving),
                (joins, until, half),
            )
            .await
        });
    }
    let mut left = Vec::new();
    while let Some(attempt) = working.join_next().await {
        left.extend(attempt);
    }
    ended.store(true, Ordering::Relaxed);
    following.abort_all();
    if let Some(output) = &options.output {
        write(output, left);
    }
}

/// Keeps a waiting request for the state of `attempt` open, as its browser
/// does.
async fn follow(kernel: &Service, report: &Report, attempt: &Attempt, ended: &AtomicBool) {
    let mut seen = None;
    while !ended.load(Ordering::Relaxed) {
        let path = match seen {
            None => format!("/v1/attempts/{}/state", attempt.id),
            Some(seen) => format!("/v1/attempts/{}/state?seen={seen}&wait=55", attempt.id),
        };
        let sent = Instant::now();
        let answer = kernel.send(&Call::get(&path, &attempt.token)).await;
        report.record("follow", answer.status, sent);
        match answer.json().get("version").and_then(Value::as_i64) {
            Some(version) => seen = Some(version),
            None => tokio::time::sleep(Duration::from_secs(1)).await,
        }
    }
}

/// Saves on the item on screen, and moves on half a pace later, from `joins`
/// to `until`; after the last item, on to the first.
async fn work(
    kernel: &Service,
    report: &Report,
    mut attempt: Attempt,
    (name, items, moving): (&str, u32, bool),
    (joins, until, half): (Instant, Instant, f64),
) -> Attempt {
    for number in 0_u32.. {
        let due = joins + Duration::from_secs_f64(half * f64::from(number));
        if due >= until {
            break;
        }
        sleep_until(due).await;
        if number % 2 == 0 {
            save(
                kernel,
                report,
                &mut attempt,
                (name, u64::from(number / 2)),
                due,
            )
            .await;
        } else if moving {
            let path = format!("/v1/attempts/{}/moves", attempt.id);
            let mut body = json!({
                "save": format!("{name}-m{number}"), "from": attempt.item, "move": "next",
            });
            if attempt.item == format!("I{items}") {
                body["move"] = json!("item");
                body["item"] = json!("I1");
            }
            let answer = kernel
                .send(&Call::post(&path, &attempt.token, Some(&body)))
                .await;
            report.record("move", answer.status, due);
            let read = answer.json();
            if let Some((item, revision)) = read["item"].as_str().zip(read["revision"].as_i64()) {
                item.clone_into(&mut attempt.item);
                attempt.revision = revision;
            }
        }
    }
    attempt
}
