//! What is read of an examination while a rescoring with a corrected version
//! of its test goes on, and after one that skipped an attempt, from a stand-in
//! kernel: every answer of both its entries is right, which the version it
//! offers gives 2 points, and the corrected one 4.

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use axum::extract::{Path, RawQuery, State};
use axum::routing::get;
use axum::{Json, Router};
use provatia_kernel_testing::answer;
use provatia_platform::access::Role;
use provatia_platform::database::organization_transaction;
use provatia_platform::id::{ExaminationId, OrganizationId, StaffMemberId, TestId};
use provatia_platform::records::Actor;
use provatia_platform::results::ranks;
use provatia_platform::results::rescorings::{self, Replacement};
use provatia_service_testing::{LocalServer, free_address};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use time::OffsetDateTime;
use tokio::net::TcpListener;
use uuid::Uuid;

use crate::instance::results::final_results;
use crate::instance::{Answer, Instance, PlatformDatabase, SendChecked};
use crate::support::{published_on, rank_by_scores};

/// How many of the attempts of [`rank_by_scores`], from the first, the kernel
/// has rescored.
type RescoredAttempts = Arc<AtomicU32>;

/// The page of the kernel's results that `query` asks for.
async fn results(State(rescored): State<RescoredAttempts>, query: RawQuery) -> Json<Value> {
    let is_rescored = |attempt: &str| {
        let (_, number) = attempt.split_at(attempt.len() - 3);
        number.parse::<u32>().expect("a number") < rescored.load(Ordering::SeqCst)
    };
    let score = |attempt: &str| if is_rescored(attempt) { 4.0 } else { 2.0 };
    let Json(mut page) = final_results(query, score);
    for result in page["data"].as_array_mut().expect("the results") {
        result["items"] = json!([]);
        if result["attempt"].as_str().is_some_and(is_rescored) {
            result["scored_test_version"] = json!(2);
        }
    }
    Json(page)
}

/// The kernel's result of `attempt`.
async fn result(rescored: State<RescoredAttempts>, Path(attempt): Path<String>) -> Json<Value> {
    let query = RawQuery(Some(format!("attempts={attempt}")));
    let Json(mut page) = results(rescored, query).await;
    Json(page["data"][0].take())
}

/// The description of the version `version` of the test.
async fn description(Path((_, version)): Path<(String, u32)>) -> Json<Value> {
    let score = json!({
        "identifier": "SCORE", "cardinality": "single", "base_type": "float",
        "view": ["candidate"], "interpretation": "Skor", "maximum": 2 * version,
    });
    Json(answer(
        "ContentDescription",
        json!({ "title": "Mars", "qti_identifier": "mars", "outcomes": [score] }),
    ))
}

/// A closed examination of two released entries, which the kernel scores again.
struct Rescored {
    /// The kernel, once it is served at `address`.
    kernel: Option<LocalServer>,
    address: SocketAddr,
    /// What the kernel has rescored: at first the attempt of the first entry.
    attempts: RescoredAttempts,
    instance: Instance,
    organization: OrganizationId,
    examination: ExaminationId,
    /// The access code of each entry.
    codes: Vec<String>,
    /// A session of an administrator.
    session: String,
}

impl Rescored {
    async fn begun() -> Self {
        let mut begun = Self::without_its_kernel().await;
        begun.serve_the_kernel().await;
        begun
    }

    /// As [`Self::begun`], while the kernel accepts no connection.
    async fn without_its_kernel() -> Self {
        let address = free_address();
        let database = PlatformDatabase::create().await;
        let instance = Instance::on_with_test_clock(database, &format!("http://{address}")).await;
        let (instance, organization, examination, entries) = published_on(instance, 2).await;
        rank_by_scores(&instance.database.pool, &entries, &[4.0, 2.0]).await;
        let session = instance
            .staff_session(organization, "ani@example.org", &[Role::Administrator])
            .await;
        let begun = Self {
            kernel: None,
            address,
            attempts: RescoredAttempts::new(1.into()),
            instance,
            organization,
            examination,
            codes: entries.into_iter().map(|(_, code)| code).collect(),
            session,
        };
        begun
            .change("UPDATE entries SET released_at = now(), released_by = 'assessment_platform'")
            .await;
        begun
            .change(
                "UPDATE examinations SET state = 'closed', closed_at = now(), score_board = true",
            )
            .await;
        begun
    }

    /// Has the kernel accept connections.
    async fn serve_the_kernel(&mut self) {
        let kernel = Router::new()
            .route("/v1/deliveries/{delivery}/results", get(results))
            .route("/v1/attempts/{attempt}/result", get(result))
            .route(
                "/v1/attempts/{attempt}/result/answers",
                get(async || Json(json!({ "answers": [] }))),
            )
            .route(
                "/v1/content/{test}/versions/{version}/description",
                get(description),
            )
            .with_state(Arc::clone(&self.attempts));
        let listener = TcpListener::bind(self.address).await.expect("its address");
        let kernel = LocalServer::serve(listener, std::future::ready(kernel)).await;
        self.kernel = Some(kernel.expect("the kernel is served"));
    }

    /// Changes what the database holds by `statement`.
    async fn change(&self, statement: &'static str) {
        sqlx::query(statement)
            .execute(&self.instance.database.pool)
            .await
            .expect("a change of the examination");
    }

    /// What each candidate reads of their results.
    async fn read_by_candidates(&self) -> Vec<Value> {
        let mut read = Vec::new();
        for code in &self.codes {
            let entered: Value = self.instance.enter(code).await.json();
            let token = entered["entry_token"].as_str().expect("an entry token");
            let results = self.instance.request(Method::GET, "/v1/entry/results");
            let results = results.bearer_auth(token).send_checked().await;
            read.push(results.json_with(StatusCode::OK));
        }
        read
    }

    /// The attempt of each entry as staff read it in the list of the results.
    async fn listed(&self) -> Vec<Value> {
        let path = format!("/v1/examinations/{}/results", self.examination);
        let listed = self.instance.read(&path, &self.session).await;
        let mut entries = listed["data"].as_array().expect("the entries").clone();
        entries.sort_by_key(|entry| entry["reference"].to_string());
        entries
            .iter_mut()
            .map(|entry| entry["attempts"][0].take())
            .collect()
    }

    /// Asks for the rescoring, which the kernel accepts.
    async fn ask(&self) {
        let pool = &self.instance.database.pool;
        let mut transaction = organization_transaction(pool, self.organization)
            .await
            .expect("a transaction of the organisation");
        let test = TestId::from(Uuid::from_u128(2));
        rescorings::insert(
            &mut transaction,
            self.organization,
            self.examination,
            (Replacement::Test { test, version: 2 }, "Wrong table"),
            Actor::StaffMember(StaffMemberId::generate()),
            "corrected",
        )
        .await
        .expect("the rescoring is asked for");
        transaction.commit().await.expect("the rescoring is stored");
        self.change("UPDATE rescorings SET number = 1").await;
    }

    /// Ends the rescoring, as the follower of the kernel's event log does.
    async fn end(&self) {
        self.change("UPDATE examinations SET scored_test_version = 2, rescorings_ended = 1")
            .await;
    }

    /// The answer to the administrator, who asks for the rescoring under the
    /// idempotency key `key`.
    async fn rescore(&self, key: &str) -> Answer {
        let path = format!("/v1/examinations/{}/rescoring", self.examination);
        self.instance
            .with_session(Method::POST, &path, &self.session)
            .header("idempotency-key", key)
            .json(&json!({ "test_version": 2, "reason": "Wrong table" }))
            .send_checked()
            .await
    }

    /// Computes the ranks, as a minute from now.
    async fn rank(&self) {
        let pool = &self.instance.database.pool;
        let mut transaction = organization_transaction(pool, self.organization)
            .await
            .expect("a transaction of the organisation");
        ranks::make_due(&mut transaction, &[self.examination])
            .await
            .expect("the ranks are due");
        transaction.commit().await.expect("the ranks are due");
        let now = OffsetDateTime::now_utc() + time::Duration::MINUTE;
        ranks::compute_due(pool, self.organization, now)
            .await
            .expect("the ranks are computed");
    }

    /// The rank of each entry as staff read it in the list of the results.
    async fn ranks(&self) -> Vec<Value> {
        let path = format!("/v1/examinations/{}/results", self.examination);
        let listed = self.instance.read(&path, &self.session).await;
        let entries = listed["data"].as_array().expect("the entries");
        entries
            .iter()
            .map(|entry| entry["rank"]["rank"].clone())
            .collect()
    }

    /// The board, 5 seconds after it was last read.
    async fn board(&self) -> Value {
        self.instance.advance(Duration::from_secs(5)).await;
        let path = format!("/v1/score-boards/{}", self.examination);
        let board = self.instance.request(Method::GET, &path);
        board.send_checked().await.json_with(StatusCode::OK)
    }
}

/// The value and the maximum of the only outcome of `result`.
fn score(result: &Value) -> [f64; 2] {
    let outcomes = result["outcomes"].as_array().expect("the outcomes");
    let [outcome] = &outcomes[..] else {
        panic!("one outcome is declared: {result}");
    };
    [&outcome["value"]["base"]["float"], &outcome["maximum"]]
        .map(|number| number.as_f64().expect("a number"))
}

/// platform/rescoring#Results read while a rescoring goes on
/// platform/rescoring#Result of an attempt that a rescoring skipped
#[tokio::test]
async fn a_score_is_read_once_its_rescoring_ends_beside_the_maximum_of_the_version_that_gave_it() {
    let rescored = Rescored::begun().await;
    // Each result, as its candidate, a list, and its own page give it.
    let read = async || {
        let of_candidates = rescored.read_by_candidates().await;
        let of_candidates: Vec<Value> = of_candidates
            .into_iter()
            .map(|mut read| read["results"][0].take())
            .collect();
        let listed = rescored.listed().await;
        let mut alone = Vec::new();
        for attempt in &listed {
            let attempt = attempt["attempt"].as_str().expect("an attempt");
            let path = format!("/v1/attempts/{attempt}/result");
            alone.push(rescored.instance.read(&path, &rescored.session).await);
        }
        [of_candidates, listed, alone]
    };

    rescored.ask().await;
    for result in read().await.iter().flatten() {
        assert_eq!(result["status"], "awaiting_rescoring", "{result}");
        assert!(result["outcomes"][0].get("value").is_none(), "{result}");
    }

    rescored.end().await;
    let [of_candidates, listed, alone] = read().await;
    for results in [of_candidates, listed, alone] {
        let scores: Vec<_> = results.iter().map(score).collect();
        assert_eq!(scores, [[4.0, 4.0], [2.0, 2.0]], "{results:?}");
    }
}

/// platform/score-board#Board read while a rescoring goes on
/// platform/score-board#Board of an attempt that a rescoring skipped
#[tokio::test]
async fn a_board_shows_no_value_during_a_rescoring_and_no_maximum_where_two_versions_gave_them() {
    let rescored = Rescored::begun().await;
    let rows = |scores: [f64; 2]| {
        let [one, two] = scores.map(|score| json!([{ "base": { "float": score } }]));
        json!([{ "number": 1, "values": one }, { "number": 2, "values": two }])
    };

    rescored.ask().await;
    let board = rescored.board().await;
    assert_eq!(board["awaiting_score"], 2, "{board}");
    assert_eq!(
        board["rows"],
        json!([{ "number": 1, "values": [null] }, { "number": 2, "values": [null] }])
    );

    rescored.end().await;
    let board = rescored.board().await;
    assert_eq!(
        board["outcomes"],
        json!([{ "identifier": "SCORE", "label": "Skor" }])
    );
    assert_eq!(board["rows"], rows([2.0, 4.0]));

    rescored.attempts.store(2, Ordering::SeqCst);
    let board = rescored.board().await;
    assert_eq!(
        board["outcomes"],
        json!([{ "identifier": "SCORE", "label": "Skor", "maximum": 4.0 }])
    );
    assert_eq!(board["rows"], rows([4.0, 4.0]));
}

/// platform/ranks#Ranks read while a rescoring goes on
/// platform/ranks#Rank read by a candidate while a rescoring goes on
/// platform/ranks#Result read before the ranks are computed
#[tokio::test]
async fn no_rank_is_returned_while_a_rescoring_goes_on_and_a_candidate_reads_that_it_is_to_come() {
    let rescored = Rescored::begun().await;
    rescored
        .change("UPDATE examinations SET rank = rank || '{\"shown_to_candidates\": true}'")
        .await;
    let to_come = async || {
        rescored
            .read_by_candidates()
            .await
            .iter()
            .all(|read| (&read["rank"], &read["rank_to_come"]) == (&Value::Null, &json!(true)))
    };
    assert!(to_come().await, "before any rank is computed");

    rescored.ask().await;
    rescored.rank().await;
    assert_eq!(rescored.ranks().await, [Value::Null, Value::Null]);
    assert!(to_come().await, "while the rescoring goes on");

    rescored.attempts.store(2, Ordering::SeqCst);
    rescored
        .change("UPDATE entry_attempts SET numeric_outcomes = '{\"SCORE\": 4}'")
        .await;
    rescored.end().await;
    rescored.rank().await;
    assert_eq!(rescored.ranks().await, [json!(1), json!(1)]);
    for read in rescored.read_by_candidates().await {
        assert_eq!(
            (&read["rank"]["rank"], &read["rank_to_come"]),
            (&json!(1), &json!(false))
        );
    }
}

/// platform/api-conventions#Kernel that accepts no connection
#[tokio::test]
async fn each_entry_keeps_its_rank_when_a_rescoring_never_reaches_the_kernel() {
    let mut rescored = Rescored::without_its_kernel().await;
    rescored.rank().await;

    let refused = rescored.rescore("corrected").await;
    rescored.serve_the_kernel().await;

    let refusal = refused.json_with(StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(refusal["code"], "kernel_unavailable");
    assert_eq!(rescored.ranks().await, [json!(1), json!(2)]);
}

/// The kernel is served without its rescorings, whose answer therefore does
/// not say what came of the request, and is gone when that is repeated.
#[tokio::test]
async fn no_entry_has_a_rank_once_a_rescoring_may_have_reached_the_kernel() {
    let mut rescored = Rescored::begun().await;
    rescored.rank().await;

    let failed = rescored.rescore("corrected").await;
    rescored.kernel = None;
    let repeated = rescored.rescore("corrected").await;
    rescored.serve_the_kernel().await;

    for refused in [failed, repeated] {
        assert_eq!(refused.status(), StatusCode::SERVICE_UNAVAILABLE);
    }
    assert_eq!(rescored.ranks().await, [Value::Null, Value::Null]);
}
