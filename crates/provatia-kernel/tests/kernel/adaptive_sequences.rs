//! Attempts at an adaptive section whose engine fails at random: it refuses
//! a call, answers it with what the kernel cannot take, or does what the
//! call asks and loses the answer, while the candidate and a client go on.
//! The candidate is presented each item once, the engine is told the results
//! of each stage in the same words each time, the one an attempt was
//! terminated after included, and no call and no session it could end is left
//! behind.

use std::sync::atomic::{AtomicU32, Ordering};

use futures_util::future::{join_all, try_join_all};
use proptest::prelude::*;
use proptest::test_runner::TestCaseError;
use provatia_test_cat_engine::{Injection, Operation, Received, SectionSettings, TestCatEngine};
use reqwest::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::OffsetDateTime;
use tokio::runtime::Runtime;

use crate::attempt_sequences::runner;
use crate::support::adaptive::{
    CAT_ENGINE_VARIABLES, adaptive_delivery, adaptive_section, two_stages,
};
use crate::support::{
    CandidateAttempt, SCOPES, Tenant, TenantClient, attempt_uuid, choice, delivery_uuid, float,
    intervene, poll,
};

/// How many times [`AT_ONCE`] attempts are run unless the variable
/// `PROPTEST_CASES` says how many.
const RUNS: u32 = 2;

/// The attempts run at once, as each mostly waits for the kernel to look for
/// a call that is due, once a second.
const AT_ONCE: usize = 16;

/// The instances of the kernel that look for calls, each at its own times.
const INSTANCES: usize = 3;

/// The items of each stage of the section, after which the engine gives one
/// of none, which ends the section and the test.
const STAGES: [&[&str]; 3] = [&["Q1"], &["Q2", "Q3"], &["Q4"]];

/// The status of an answer that is lost, which no other fault has.
const LOST: StatusCode = StatusCode::BAD_GATEWAY;

/// How a call fails.
#[derive(Debug, Clone, Copy)]
enum Fault {
    /// The engine does nothing of it.
    Refused,
    /// The engine does it, and the answer is lost.
    Lost,
    /// The answer names an item outside the pool, which only a last report
    /// takes, with the outcomes of any other answer.
    OutsidePool,
}

impl Fault {
    fn injection(self) -> Injection {
        match self {
            Self::Refused => Injection::Status(StatusCode::SERVICE_UNAVAILABLE),
            Self::Lost => Injection::Lost(LOST),
            Self::OutsidePool => {
                let outcomes = two_stages(&["Q9"]).outcomes;
                Injection::Answer(json!({
                    "nextItems": { "itemIdentifiers": ["Q9"] },
                    "assessmentResult": { "testResult": { "outcomeVariables": outcomes } },
                }))
            }
        }
    }
}

/// What happens while the attempt waits for a stage, which may come before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Meanwhile {
    Nothing,
    /// The move that led to the wait is sent again.
    MoveAgain,
    SuspendAndResume,
    /// The attempt is suspended until the engine has answered.
    SuspendUntilAnswered,
    Terminate,
    /// The attempt is terminated once the engine has the call, before its
    /// answer comes.
    TerminateAsAnswered,
}

impl Meanwhile {
    fn ends(self) -> bool {
        matches!(self, Self::Terminate | Self::TerminateAsAnswered)
    }
}

/// The wait for a stage: how the call for it fails, time after time, until
/// it succeeds, and what happens meanwhile.
type Wait = (Vec<Fault>, Meanwhile);

fn wait() -> impl Strategy<Value = Wait> {
    let fault = prop_oneof![
        1 => Just(Fault::Refused),
        2 => Just(Fault::Lost),
        1 => Just(Fault::OutsidePool),
    ];
    let meanwhile = prop_oneof![
        4 => Just(Meanwhile::Nothing),
        3 => Just(Meanwhile::MoveAgain),
        3 => Just(Meanwhile::SuspendAndResume),
        3 => Just(Meanwhile::SuspendUntilAnswered),
        1 => Just(Meanwhile::Terminate),
        3 => Just(Meanwhile::TerminateAsAnswered),
    ];
    (prop::collection::vec(fault, 0..3), meanwhile)
}

/// An attempt: the wait before each stage and the one that ends the section,
/// the answer to each item, and how the calls that end its session fail.
#[derive(Debug, Clone)]
struct Drawn {
    waits: [Wait; 4],
    answers: [Option<&'static str>; 4],
    endings: Vec<Fault>,
}

fn drawn() -> impl Strategy<Value = Drawn> {
    let answer = || prop::option::weighted(0.8, prop_oneof![Just("ChoiceA"), Just("ChoiceB")]);
    let ending = prop_oneof![1 => Just(Fault::Refused), 2 => Just(Fault::Lost)];
    (
        [wait(), wait(), wait(), wait()],
        [answer(), answer(), answer(), answer()],
        prop::collection::vec(ending, 0..3),
    )
        .prop_map(|(waits, answers, endings)| Drawn {
            waits,
            answers,
            endings,
        })
}

/// A delivery of the section, on an engine that the test makes fail.
struct Adaptive<'t> {
    client: &'t TenantClient,
    database: PgPool,
    engine: TestCatEngine,
    delivery: String,
    candidates: AtomicU32,
}

impl<'t> Adaptive<'t> {
    async fn new(tenant: &'t Tenant) -> Self {
        let engine = TestCatEngine::start().await;
        let pool = STAGES.concat();
        let mut section = adaptive_section("S1", engine.url().as_str(), &pool);
        section.settings = Some(SectionSettings {
            stages: STAGES
                .iter()
                .map(|stage| stage.iter().map(|item| (*item).to_owned()).collect())
                .collect(),
            ..two_stages(&pool)
        });
        let delivery = adaptive_delivery(&tenant.client, &[&engine], &[section]).await;
        Self {
            database: tenant.database(),
            client: &tenant.client,
            engine,
            delivery,
            candidates: AtomicU32::new(0),
        }
    }

    /// Makes the delivery's calls due at once, as the time of their waits
    /// passing would.
    async fn make_due(&self) {
        sqlx::query(
            "UPDATE cat_engine_calls SET due_at = $2 WHERE delivery_id = $1 AND due_at > $2",
        )
        .bind(delivery_uuid(&self.delivery))
        .bind(OffsetDateTime::now_utc())
        .execute(&self.database)
        .await
        .expect("the calls are made due");
    }

    /// The state of `attempt` once `ready` holds for it, each call being made
    /// again without its wait.
    async fn once(
        &self,
        attempt: &CandidateAttempt<&TenantClient>,
        ready: impl Fn(&Value) -> bool,
    ) -> Value {
        poll(
            async || {
                self.make_due().await;
                attempt.follow(None, 0).await
            },
            ready,
        )
        .await
    }

    /// How many calls of the delivery are left, of `attempt` or of any, once
    /// none is.
    async fn calls_left(&self, attempt: Option<&str>) -> i64 {
        poll(
            async || {
                self.make_due().await;
                sqlx::query_scalar(
                    "SELECT count(*) FROM cat_engine_calls
                     WHERE delivery_id = $2 AND ($1::uuid IS NULL OR attempt_id = $1)",
                )
                .bind(attempt.map(attempt_uuid))
                .bind(delivery_uuid(&self.delivery))
                .fetch_one(&self.database)
                .await
                .expect("the calls are counted")
            },
            |left| *left == 0,
        )
        .await
    }

    /// Does `meanwhile` while `attempt` waits for a stage, `moved` being the
    /// item left for it, and `asked` how often the engine had been asked for
    /// one before.
    async fn do_meanwhile(
        &self,
        attempt: &CandidateAttempt<&TenantClient>,
        meanwhile: Meanwhile,
        (moved, asked): (Option<&str>, usize),
    ) -> Result<(), TestCaseError> {
        let intervene = async |action: &str| {
            let answer = intervene(self.client, &attempt.id, action, None).await;
            prop_assert_eq!(answer.status, StatusCode::OK, "{}", answer.text());
            Ok(())
        };
        match (meanwhile, moved) {
            (Meanwhile::MoveAgain, Some(item)) => {
                let again = move_on(attempt, item).await?;
                prop_assert!(
                    matches!(again, StatusCode::OK | StatusCode::CONFLICT),
                    "the move sent again is answered with {again}"
                );
            }
            (Meanwhile::Nothing | Meanwhile::MoveAgain, _) => {}
            (Meanwhile::SuspendAndResume, _) => {
                intervene("suspension").await?;
                intervene("resumption").await?;
            }
            (Meanwhile::SuspendUntilAnswered, _) => {
                intervene("suspension").await?;
                prop_assert_eq!(self.calls_left(Some(&attempt.id)).await, 0);
                let state = attempt.follow(None, 0).await;
                prop_assert_eq!(&state["state"], "suspended", "{}", state);
                intervene("resumption").await?;
            }
            (Meanwhile::Terminate, _) => intervene("termination").await?,
            (Meanwhile::TerminateAsAnswered, _) => {
                let operation = asked_after(moved);
                let received = self.engine.received_until(operation, asked + 1).await;
                prop_assert!(received.len() > asked, "the engine is not asked");
                intervene("termination").await?;
                self.engine.hold_no_more(operation);
                self.engine.release(operation);
            }
        }
        Ok(())
    }

    async fn run(&self, drawn: &Drawn) -> Result<(), TestCaseError> {
        // An attempt that failed leaves the engine and its calls as they were
        // then.
        for operation in [
            Operation::CreateSession,
            Operation::SubmitResults,
            Operation::EndSession,
        ] {
            self.engine.clear(operation);
        }
        prop_assert_eq!(self.calls_left(None).await, 0, "a call is left");
        let before = self.engine.running_sessions();
        let received = self.engine.received().len();
        let faults = |faults: &[Fault]| faults.iter().map(|fault| fault.injection()).collect();
        let endings: Vec<Injection> = faults(&drawn.endings);
        self.engine.inject(Operation::EndSession, endings);

        let candidate = self.candidates.fetch_add(1, Ordering::Relaxed);
        let mut attempt = None;
        let mut presented = Vec::new();
        for (stage, (fails, meanwhile)) in drawn.waits.iter().enumerate() {
            let left = presented.last().copied();
            let operation = asked_after(left);
            let injections: Vec<Injection> = faults(fails);
            self.engine.inject(operation, injections);
            if *meanwhile == Meanwhile::TerminateAsAnswered && stage < STAGES.len() {
                self.engine.hold(operation);
            }
            let asked = self.engine.received_for(operation).len();
            let waiting = match (attempt.take(), left) {
                (Some(attempt), Some(item)) => {
                    // The move arrives twice at once, and moves on once.
                    let (first, second) =
                        tokio::join!(move_on(&attempt, item), move_on(&attempt, item));
                    let answers = [first?, second?];
                    prop_assert!(answers.contains(&StatusCode::OK), "{answers:?}");
                    attempt
                }
                _ => {
                    CandidateAttempt::start_through(
                        self.client,
                        &self.delivery,
                        &format!("candidate-{candidate}"),
                    )
                    .await
                }
            };
            // The last answer completes the attempt, which no client can
            // then suspend.
            let is_last = stage == STAGES.len();
            if !is_last {
                self.do_meanwhile(&waiting, *meanwhile, (left, asked))
                    .await?;
            }
            let state = self
                .once(&waiting, |state| {
                    state["state"] == "completed"
                        || state["position"]
                            .as_str()
                            .is_some_and(|item| Some(item) != left)
                })
                .await;
            let ends = is_last || meanwhile.ends();
            let expected = if ends { "completed" } else { "in_progress" };
            prop_assert_eq!(&state["state"], expected, "{}", state);
            if !ends {
                for (place, item) in STAGES[stage].iter().enumerate() {
                    let view = waiting.item().await.json();
                    prop_assert_eq!(&view["item"], item);
                    if let Some(answer) = drawn.answers[presented.len()] {
                        let saved = waiting.save(item, &format!("save-{item}"), 0, answer).await;
                        prop_assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
                    }
                    presented.push(*item);
                    if place + 1 < STAGES[stage].len() {
                        prop_assert_eq!(move_on(&waiting, item).await?, StatusCode::OK);
                    }
                }
            }
            attempt = Some(waiting);
            if ends {
                break;
            }
        }
        let attempt = attempt.expect("the attempt is started");
        prop_assert_eq!(self.calls_left(None).await, 0, "a call is left");
        let received = &self.engine.received()[received..];
        self.check(&attempt, (drawn, &presented), received).await?;
        self.check_sessions(&before, received).await
    }

    /// Checks that none of the engine sessions of an attempt is left running
    /// but those the kernel cannot know of, `before` being the sessions that
    /// ran before it, and `received` the calls the engine received during it.
    async fn check_sessions(
        &self,
        before: &[String],
        received: &[Received],
    ) -> Result<(), TestCaseError> {
        // The kernel never learns of a session whose creation it was not
        // answered, and so cannot end it.
        let unknown = received
            .iter()
            .filter(|call| call.operation == Operation::CreateSession && call.status == LOST)
            .count();
        // One created for an attempt terminated meanwhile is ended once its
        // answer comes, which no call shows until then.
        let left = poll(
            async || {
                self.make_due().await;
                let running = self.engine.running_sessions();
                running
                    .iter()
                    .filter(|session| !before.contains(session))
                    .count()
            },
            |left| *left == unknown,
        )
        .await;
        prop_assert_eq!(left, unknown, "a session is left on the engine");
        prop_assert_eq!(self.calls_left(None).await, 0, "an ending is left");
        Ok(())
    }

    /// Checks the result and the trail of `attempt`, drawn as `drawn` and
    /// completed after the items `presented`, and what `received`, the calls
    /// the engine received during it, told the engine.
    async fn check(
        &self,
        attempt: &CandidateAttempt<&TenantClient>,
        (drawn, presented): (&Drawn, &[&str]),
        received: &[Received],
    ) -> Result<(), TestCaseError> {
        let result = self
            .client
            .get(&format!("/v1/attempts/{}/result", attempt.id))
            .await
            .json();
        let answer = |place: usize| {
            drawn.answers[place].map_or_else(|| json!({ "RESPONSE": { "base": null } }), choice)
        };
        let expected: Vec<(Value, Value)> = presented
            .iter()
            .enumerate()
            .map(|(place, item)| (json!(item), answer(place)))
            .collect();
        let recorded: Vec<(Value, Value)> = result["items"]
            .as_array()
            .expect("the result lists its items")
            .iter()
            .map(|item| (item["key"].clone(), item["responses"].clone()))
            .collect();
        prop_assert_eq!(recorded, expected);
        prop_assert_eq!(&result["sections_cut_short"], &json!([]));

        // A call sent again says what it said the first time, so that the
        // engine takes no answer twice.
        let mut told: Vec<&Value> = received
            .iter()
            .filter(|call| call.operation == Operation::SubmitResults)
            .map(|call| &call.body)
            .collect();
        told.dedup();
        let begun = STAGES.iter().filter(|stage| presented.contains(&stage[0]));
        let begun = begun.count();
        prop_assert_eq!(told.len(), begun, "{:#?}", told);
        let (status, theta) = if begun == 0 {
            ("pending_external_scoring", 0.0)
        } else {
            ("final", 0.4)
        };
        prop_assert_eq!(&result["status"], status);
        prop_assert_eq!(&result["test_outcomes"]["THETA"], &float(theta));
        for (stage, results) in STAGES.iter().zip(&told) {
            let items: Vec<&str> = results["assessmentResult"]["itemResult"]
                .as_array()
                .expect("the results hold item results")
                .iter()
                .filter_map(|item| item["identifier"].as_str())
                .collect();
            prop_assert_eq!(items, *stage);
        }

        let is_whole = presented.len() == drawn.answers.len();
        let trail = attempt.trail(100).await;
        let entries = |kind: &str| trail.iter().filter(|entry| entry["kind"] == kind).count();
        let calls = received
            .iter()
            .filter(|call| {
                matches!(
                    call.operation,
                    Operation::CreateSession | Operation::SubmitResults
                )
            })
            .count();
        let stages = entries("adaptive_stage_received");
        prop_assert_eq!(entries("attempt_completed"), 1);
        if is_whole {
            prop_assert_eq!(stages, STAGES.len() + 1);
            prop_assert_eq!(entries("cat_engine_failure"), calls - stages);
        }
        Ok(())
    }
}

/// The call for a stage made once the candidate has left the item `left`, or
/// for the first.
fn asked_after(left: Option<&str>) -> Operation {
    match left {
        None => Operation::CreateSession,
        Some(_) => Operation::SubmitResults,
    }
}

/// Moves on from `item`, as the page that shows it does, which sends the move
/// again with the same identifier.
async fn move_on(
    attempt: &CandidateAttempt<&TenantClient>,
    item: &str,
) -> Result<StatusCode, TestCaseError> {
    let answer = attempt
        .move_as(&format!("move-{item}"), item, "next", None)
        .await;
    prop_assert!(!answer.status.is_server_error(), "{}", answer.text());
    Ok(answer.status)
}

/// kernel/adaptive-delivery#Retries during an outage
#[test]
fn an_adaptive_attempt_loses_and_doubles_nothing_however_its_calls_fail() {
    let runtime = Runtime::new().expect("the runtime starts");
    let tenant = runtime.block_on(Tenant::with_variables(&SCOPES, &CAT_ENGINE_VARIABLES));
    let (_instances, adaptive) = runtime.block_on(async {
        let instances = join_all(
            (1..INSTANCES).map(|_| tenant.installation().serve_with(&CAT_ENGINE_VARIABLES)),
        )
        .await;
        let adaptive = join_all((0..AT_ONCE).map(|_| Adaptive::new(&tenant))).await;
        (instances, adaptive)
    });
    let attempts = prop::collection::vec(drawn(), AT_ONCE / 2..=AT_ONCE);
    let checked = runner(RUNS).run(&attempts, |drawn| {
        let runs = adaptive.iter().zip(&drawn);
        runtime.block_on(try_join_all(
            runs.map(|(adaptive, drawn)| adaptive.run(drawn)),
        ))?;
        Ok(())
    });
    if let Err(failure) = checked {
        panic!("{failure}");
    }
}
