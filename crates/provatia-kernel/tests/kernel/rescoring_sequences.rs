//! Rescorings of a delivery with versions of an item and of its test drawn at
//! random beside the ends, the external scores, the reviews, and the readings
//! of its attempts. Whatever is read meanwhile is scored by one answer key and
//! one version of the test, and at the end each result is scored by the last
//! of both, which it names, with the answer and the external score it was
//! given, and every earlier revision is what it was as it was read.

use std::collections::BTreeMap;
use std::time::Duration;

use futures_util::future::{join_all, try_join_all};
use proptest::prelude::*;
use proptest::test_runner::TestCaseError;
use reqwest::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use tokio::runtime::Runtime;
use tokio::sync::Mutex;
use tokio::task::JoinSet;
use tokio::time::sleep;

use crate::attempt_sequences::{EventLog, runner};
use crate::rescoring::{delivered_test, red_planet, revise_item};
use crate::support::documents::ESSAY;
use crate::support::operations::EVERY_SCOPE;
use crate::support::{CandidateAttempt, Checked, Tenant, TenantClient, attempt_uuid, float, poll};

/// How many times [`AT_ONCE`] sequences are run unless the variable
/// `PROPTEST_CASES` says how many.
const RUNS: u32 = 2;

/// The sequences run at once, each on a delivery of its own, as each mostly
/// waits for the kernel to look for a rescoring, once a second.
const AT_ONCE: usize = 12;

/// How long an attempt's row is held: about as long as one of the instances
/// takes to look for a rescoring, and well within the lock timeout.
const HELD: Duration = Duration::from_millis(700);

/// The instances of the kernel that run rescorings, each looking for them at
/// its own times.
const INSTANCES: usize = 3;

/// The correct response of each version of the item `I1`, from the first.
const KEYS: [&str; 3] = ["ChoiceB", "ChoiceA", "ChoiceC"];

/// What each version of the test multiplies the sum of its items' scores by,
/// from the first.
const FACTORS: [u32; 3] = [1, 2, 3];

/// A request, to the attempt of the number given among those started.
#[derive(Debug, Clone, Copy)]
enum Step {
    Start,
    Answer(usize, &'static str),
    End(usize),
    /// An external score of the essay `I2`.
    Score(usize, u8),
    Review(usize),
    Read(usize),
    /// A rescoring with the version of `I1` at this place in [`KEYS`].
    Rescore(usize),
    /// A rescoring with the version of the test at this place in [`FACTORS`].
    RescoreTest(usize),
    /// Something else holds the attempt's row for [`HELD`], while the steps
    /// go on, so that a rescoring stops part-way through the delivery.
    Hold(usize),
}

fn step() -> impl Strategy<Value = Step> {
    let attempt = 0usize..3;
    prop_oneof![
        1 => Just(Step::Start),
        2 => (attempt.clone(), prop::sample::select(&KEYS[..]))
            .prop_map(|(attempt, answer)| Step::Answer(attempt, answer)),
        4 => attempt.clone().prop_map(Step::End),
        3 => (attempt.clone(), 0u8..=5).prop_map(|(attempt, points)| Step::Score(attempt, points)),
        3 => attempt.clone().prop_map(Step::Review),
        2 => attempt.prop_map(Step::Read),
        5 => (0..KEYS.len()).prop_map(Step::Rescore),
        3 => (0..FACTORS.len()).prop_map(Step::RescoreTest),
        3 => (1usize..3).prop_map(Step::Hold),
    ]
}

/// Two attempts, answered and ended or not, and then steps that reach the
/// kernel together, turn after turn. Two writes of one thing are never drawn
/// together, as either may be the last.
fn sequence() -> impl Strategy<Value = Vec<Vec<Step>>> {
    let written = |step: &Step| match step {
        Step::Start => Some((0, 0)),
        Step::Rescore(_) => Some((1, 0)),
        Step::Answer(attempt, _) => Some((2, *attempt)),
        Step::Score(attempt, _) => Some((3, *attempt)),
        Step::RescoreTest(_) => Some((4, 0)),
        Step::End(_) | Step::Review(_) | Step::Read(_) | Step::Hold(_) => None,
    };
    let together = prop::collection::vec(step(), 1..5).prop_map(move |mut steps| {
        let mut writes = Vec::new();
        steps.retain(|step| {
            written(step).is_none_or(|write| {
                let is_first = !writes.contains(&write);
                writes.push(write);
                is_first
            })
        });
        steps
    });
    let begun = |attempt: usize| {
        let answer = prop::option::weighted(0.9, prop::sample::select(&KEYS[..]));
        (answer, prop::bool::weighted(0.8)).prop_map(move |(answer, is_ended)| {
            let answered = answer.map(|answer| Step::Answer(attempt, answer));
            let ended = is_ended.then_some(Step::End(attempt));
            [Some(Step::Start), answered, ended]
                .into_iter()
                .flatten()
                .map(|step| vec![step])
                .collect::<Vec<_>>()
        })
    };
    (begun(0), begun(1), prop::collection::vec(together, 2..10))
        .prop_map(|(first, second, then)| [first, second, then].concat())
}

/// An attempt, with what the kernel has acknowledged of it.
struct Taken<'t> {
    attempt: CandidateAttempt<&'t TenantClient>,
    revision: i64,
    answer: Option<&'static str>,
    points: Option<u8>,
    /// The latest revision of its result read.
    read: i64,
    /// Its result as of each revision the kernel has answered with.
    results: BTreeMap<i64, Value>,
}

/// A delivery of the item `I1`, of the versions of [`KEYS`], and an essay.
struct Rescored<'t> {
    client: &'t TenantClient,
    item: &'t str,
    delivery: String,
    database: PgPool,
    holds: JoinSet<()>,
    /// The place in [`KEYS`] of the version the delivery delivers.
    current: usize,
    /// The place in [`FACTORS`] of the version of the test that scores it.
    current_test: usize,
    attempts: Vec<Taken<'t>>,
}

impl<'t> Rescored<'t> {
    /// Starts an attempt that has answered the essay and is back at `I1`.
    async fn start(&self) -> Result<Taken<'t>, TestCaseError> {
        let candidate = format!("candidate-{}", self.attempts.len());
        let attempt =
            CandidateAttempt::start_through(self.client, &self.delivery, &candidate).await;
        attempt.item().await;
        attempt.move_to("I1", "I2").await;
        let essay = json!({ "RESPONSE": { "base": { "string": "Iron oxide covers it." } } });
        let saved = attempt.save_responses("I2", "essay", 0, &essay).await;
        prop_assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
        let submitted = attempt.submit("I2", 1).await;
        prop_assert_eq!(submitted.status, StatusCode::OK, "{}", submitted.text());
        attempt.move_to("I2", "I1").await;
        let view = attempt.item().await.json();
        prop_assert_eq!(&view["item"], "I1");
        Ok(Taken {
            attempt,
            revision: view["revision"].as_i64().expect("a revision"),
            answer: None,
            points: None,
            read: 0,
            results: BTreeMap::new(),
        })
    }

    async fn send(&self, step: Step, number: usize) -> Option<Checked> {
        let taken = |attempt: usize| self.attempts.get(attempt);
        let answer = match step {
            Step::Start | Step::Hold(_) => return None,
            Step::Answer(attempt, answer) => {
                let taken = taken(attempt)?;
                taken
                    .attempt
                    .save("I1", &format!("save-{number}"), taken.revision, answer)
                    .await
            }
            Step::End(attempt) => taken(attempt)?.attempt.end().await,
            Step::Score(attempt, points) => {
                let score = json!({
                    "scorer": "rater",
                    "scores": [{ "key": "I2", "outcome": "SCORE", "value": float(points.into()) }],
                });
                let path = format!("/v1/attempts/{}/result/scores", taken(attempt)?.attempt.id);
                self.client.post_json(&path, &score, None).await
            }
            Step::Review(attempt) => {
                let attempt = &taken(attempt)?.attempt;
                let path = format!("/v1/attempts/{}/review", attempt.id);
                attempt.get(&path, &attempt.token).await
            }
            Step::Read(attempt) => {
                let path = format!("/v1/attempts/{}/result", taken(attempt)?.attempt.id);
                self.client.get(&path).await
            }
            Step::Rescore(_) | Step::RescoreTest(_) => {
                let path = format!("/v1/deliveries/{}/rescoring", self.delivery);
                let body = match step {
                    Step::RescoreTest(version) => json!({ "test_version": version + 1 }),
                    Step::Rescore(version) => json!({ "item": self.item, "version": version + 1 }),
                    _ => return None,
                };
                self.client.post_json(&path, &body, None).await
            }
        };
        Some(answer)
    }

    /// Takes `answer`, the kernel's to `step`, as what holds from now on.
    fn take(&mut self, step: Step, answer: &Checked) -> Result<(), TestCaseError> {
        let body = answer.json();
        prop_assert!(!answer.status.is_server_error(), "{step:?}: {body}");
        let is_accepted = answer.status.is_success();
        match step {
            Step::Rescore(version) => {
                prop_assert_eq!(is_accepted, version != self.current, "{:?}: {}", step, body);
                self.current = version;
            }
            Step::RescoreTest(version) => {
                let is_another = version != self.current_test;
                prop_assert_eq!(is_accepted, is_another, "{:?}: {}", step, body);
                self.current_test = version;
            }
            _ if !is_accepted => {}
            Step::Answer(attempt, answer) => {
                self.attempts[attempt].answer = Some(answer);
                self.attempts[attempt].revision = body["revision"].as_i64().expect("a revision");
            }
            Step::Score(attempt, points) => {
                let revision = scored_by_one_of_each(&body)?;
                self.attempts[attempt].points = Some(points);
                self.attempts[attempt].results.insert(revision, body);
            }
            Step::Review(_) => {
                reviewed_key(&body)?;
            }
            Step::Read(attempt) => {
                let revision = scored_by_one_of_each(&body)?;
                let read = &mut self.attempts[attempt].read;
                prop_assert!(
                    *read <= revision,
                    "revision {read} is followed by {revision}"
                );
                *read = revision;
                self.attempts[attempt].results.insert(revision, body);
            }
            Step::Start | Step::End(_) | Step::Hold(_) => {}
        }
        Ok(())
    }

    async fn run(&mut self, sequence: &[Vec<Step>]) -> Result<(), TestCaseError> {
        let mut number = 0;
        for steps in sequence {
            for step in steps {
                match step {
                    Step::Start => {
                        let started = self.start().await?;
                        self.attempts.push(started);
                    }
                    Step::Hold(attempt) => self.hold(*attempt).await,
                    _ => {}
                }
            }
            let first = number;
            number += steps.len();
            let sent = steps
                .iter()
                .enumerate()
                .map(|(place, step)| self.send(*step, first + place));
            let answers = join_all(sent).await;
            for (step, answer) in steps.iter().zip(answers) {
                if let Some(answer) = answer {
                    self.take(*step, &answer)?;
                }
            }
        }
        Ok(())
    }

    /// Holds the row of the attempt of the number `attempt`, if there is one
    /// and no other row is held.
    async fn hold(&mut self, attempt: usize) {
        while self.holds.try_join_next().is_some() {}
        let Some(taken) = self.attempts.get(attempt) else {
            return;
        };
        if !self.holds.is_empty() {
            return;
        }
        let mut transaction = self.database.begin().await.expect("a transaction begins");
        sqlx::query("SELECT FROM attempts WHERE attempt_id = $1 FOR UPDATE")
            .bind(attempt_uuid(&taken.attempt.id))
            .execute(&mut *transaction)
            .await
            .expect("the attempt's row is locked");
        self.holds.spawn(async move {
            sleep(HELD).await;
            transaction.commit().await.expect("the row is released");
        });
    }

    /// Ends every attempt, and checks each result once no rescoring runs.
    async fn finish(&self, log: &mut EventLog) -> Result<(), TestCaseError> {
        for taken in &self.attempts {
            let ended = taken.attempt.end().await;
            prop_assert!(
                ended.status == StatusCode::OK || ended.code() == "attempt_not_in_progress",
                "{}",
                ended.text()
            );
        }
        let path = format!("/v1/deliveries/{}", self.delivery);
        let delivery = poll(
            async || self.client.get(&path).await.json(),
            |delivery| delivery.get("rescoring").is_none(),
        )
        .await;
        prop_assert_eq!(delivery.get("rescoring"), None);
        let key = KEYS[self.current];
        for taken in &self.attempts {
            let id = &taken.attempt.id;
            let path = format!("/v1/attempts/{id}/result");
            let result = self.client.get(&path).await.json();
            let revision = scored_by_one_of_each(&result)?;
            let score = f64::from(u8::from(taken.answer == Some(key)));
            let points = f64::from(taken.points.unwrap_or_default());
            let expected = json!({
                "total": (score + points) * f64::from(FACTORS[self.current_test]),
                "answer": taken.answer,
                "score": score,
                "points": points,
                "status": if taken.points.is_some() { "final" } else { "pending_external_scoring" },
                "versions": [self.current + 1, self.current_test + 1],
            });
            let recorded = json!({
                "total": result["test_outcomes"]["SCORE"]["base"]["float"],
                "answer": result["items"][0]["responses"]["RESPONSE"]["base"]["identifier"],
                "score": result["items"][0]["outcomes"]["SCORE"]["base"]["float"],
                "points": result["items"][1]["outcomes"]["SCORE"]["base"]["float"],
                "status": result["status"],
                "versions": [result["items"][0]["scored_version"], result["scored_test_version"]],
            });
            prop_assert_eq!(recorded, expected, "{:#}", result);
            for (revision, earlier) in &taken.results {
                let path = format!("{path}/revisions/{revision}");
                prop_assert_eq!(&self.client.get(&path).await.json(), earlier);
            }
            prop_assert_eq!(reviewed_key(&taken.attempt.review().await)?, key);

            // One event tells each revision, beside the start and the end.
            let events = usize::try_from(revision).expect("a revision") + 2;
            log.read(self.client, id, events).await;
            prop_assert_eq!(log.of(id).len(), events, "{:?}", log.of(id));
        }
        Ok(())
    }
}

/// The revision of `result`, once the version that scored `I1` gives its
/// response the score recorded, and the version of the test that scored it
/// gives the scores of its items the total recorded.
fn scored_by_one_of_each(result: &Value) -> Result<i64, TestCaseError> {
    let place = |version: &Value| {
        let version = version.as_u64().expect("a version");
        usize::try_from(version).expect("a small number") - 1
    };
    let score = |of: &Value| of["SCORE"]["base"]["float"].as_f64().expect("a score");
    let items: f64 = [0, 1]
        .map(|item| score(&result["items"][item]["outcomes"]))
        .iter()
        .sum();
    let factor = FACTORS[place(&result["scored_test_version"])];
    prop_assert_eq!(
        &result["test_outcomes"]["SCORE"],
        &float(items * f64::from(factor)),
        "{:#}",
        result
    );
    let item = &result["items"][0];
    let key = KEYS[place(&item["scored_version"])];
    let is_correct = item["responses"]["RESPONSE"]["base"]["identifier"] == key;
    prop_assert_eq!(
        &item["outcomes"]["SCORE"],
        &float(f64::from(u8::from(is_correct))),
        "{:#}",
        result
    );
    Ok(result["revision"].as_i64().expect("a revision"))
}

/// The correct response `review` shows of `I1`, once it gives the response
/// the outcome shown beside it.
fn reviewed_key(review: &Value) -> Result<String, TestCaseError> {
    let item = &review["items"][0];
    let correct = &item["correct_responses"]["RESPONSE"];
    let is_correct = &item["responses"]["RESPONSE"] == correct;
    prop_assert_eq!(
        &item["outcomes"]["SCORE"],
        &float(f64::from(u8::from(is_correct))),
        "{:#}",
        item
    );
    let key = correct["base"]["identifier"].as_str();
    Ok(key.expect("a choice is correct").to_owned())
}

/// The planets package with an essay as its second item, whose test shows its
/// solutions and gives as its score `factor` times the sum of its items'.
fn files_multiplying_by(factor: u32) -> Vec<(String, Vec<u8>)> {
    let edits = [
        (
            "<qti-assessment-section ",
            r#"<qti-item-session-control show-solution="true"/><qti-assessment-section "#
                .to_owned(),
        ),
        (
            "<qti-sum>",
            format!(
                r#"<qti-product><qti-base-value base-type="float">{factor}</qti-base-value><qti-sum>"#
            ),
        ),
        ("</qti-sum>", "</qti-sum></qti-product>".to_owned()),
    ];
    provatia_service_testing::content::files()
        .into_iter()
        .map(|(name, bytes)| match name.as_str() {
            "items/item-2.xml" => (name, ESSAY.as_bytes().to_vec()),
            "test.xml" => {
                let test = String::from_utf8(bytes).expect("the test is UTF-8");
                let edited = edits.iter().fold(test, |test, (replaced, replacement)| {
                    assert!(test.contains(replaced), "the test holds {replaced}");
                    test.replace(replaced, replacement)
                });
                (name, edited.into_bytes())
            }
            _ => (name, bytes),
        })
        .collect()
}

/// kernel/results#Attempt open during rescoring
/// kernel/results#Rescoring replaced by a later one
#[test]
fn every_result_is_scored_by_the_last_versions_whatever_a_rescoring_runs_beside() {
    let runtime = Runtime::new().expect("the runtime starts");
    let (first, item, test) = runtime.block_on(async {
        let files = files_multiplying_by(FACTORS[0]);
        let first = CandidateAttempt::start_of(Tenant::new(&EVERY_SCOPE).await, &files).await;
        let client = &first.tenant.client;
        let delivered = delivered_test(&first, client).await;
        let [test, root] = ["id", "root"].map(|member| delivered[member].as_str().expect("text"));
        // Each version of the test pins the first of the item, so that the
        // scoring and the key are drawn apart.
        for factor in &FACTORS[1..] {
            let files = files_multiplying_by(*factor);
            let mut files = files.iter();
            let (path, document) = files
                .find(|(path, _)| path == "test.xml")
                .expect("the test's file");
            let document = str::from_utf8(document).expect("the test is UTF-8");
            let stored = client
                .create_version(test, root, path, document, None)
                .await;
            assert_eq!(stored.status, StatusCode::CREATED, "{}", stored.text());
        }
        let mut item = String::new();
        for key in &KEYS[1..] {
            (item, _) = revise_item(&first, client, "items/item-1.xml", &red_planet(key)).await;
        }
        let test = test.to_owned();
        (first, item, test)
    });
    let client = &first.tenant.client;
    let _instances = runtime.block_on(join_all((1..INSTANCES).map(|_| first.tenant.serve_again())));
    let database = first.tenant.database();
    let log = Mutex::new(EventLog::default());
    let check = async |sequence: &Vec<Vec<Step>>| {
        let members = json!({ "review_policy": "responses_and_solutions" });
        let mut rescored = Rescored {
            client,
            item: &item,
            delivery: client.deliver_test_with(&test, &members).await,
            database: database.clone(),
            holds: JoinSet::new(),
            current: 0,
            current_test: 0,
            attempts: Vec::new(),
        };
        rescored.run(sequence).await?;
        rescored.finish(&mut *log.lock().await).await
    };
    let sequences = prop::collection::vec(sequence(), AT_ONCE / 2..=AT_ONCE);
    let checked = runner(RUNS).run(&sequences, |sequences| {
        runtime.block_on(try_join_all(sequences.iter().map(check)))?;
        Ok(())
    });
    if let Err(failure) = checked {
        panic!("{failure}");
    }
}
