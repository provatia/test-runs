//! The results of an entry whose candidate kept that of a first attempt, which
//! released it, and cancelled that of a second, from a stand-in kernel: what
//! the candidate reads of them, the files staff download, how a release counts
//! the entry, and its rank.

use axum::extract::{Path, RawQuery};
use axum::routing::{get, post};
use axum::{Json, Router};
use provatia_kernel_testing::answer;
use provatia_platform::access::Role;
use provatia_platform::id::{ExaminationId, OrganizationId};
use provatia_service_testing::LocalServer;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::results::{final_results, kernel_with_results};
use crate::instance::{Answer, Instance, SendChecked};
use crate::kernel::enter;
use crate::support::{published_entries, rank_by_scores};

/// The first attempt, which [`rank_by_scores`] makes.
const KEPT: &str = "att_01m92pkxv0e2gsdxbq5m1vj000";

/// The second.
const CANCELLED: &str = "att_01m92pkxv0e2gsdxbq5m1vj001";

/// The file that the candidate uploaded in `attempt`.
fn file_of(attempt: &str) -> String {
    attempt.replace("att_", "fil_")
}

/// The kernel's result of `attempt`, whose only response is its file.
async fn result(Path(attempt): Path<String>) -> Json<Value> {
    let query = RawQuery(Some(format!("attempts={attempt}")));
    let Json(mut page) = final_results(query, |_| 4.0);
    let mut result = page["data"][0].take();
    result["items"] = json!([{
        "key": "DRAWING", "item": "itm_01m92px12tetsrnqd61a3davm3",
        "responses": { "RESPONSE": { "base": { "file": { "id": file_of(&attempt) } } } },
    }]);
    Json(answer("AttemptResult", result))
}

/// A kernel that holds a final result of each attempt it is asked for, and
/// gives each file as its identifier.
fn kernel() -> Router {
    let results = async |query: RawQuery| final_results(query, |_| 4.0);
    kernel_with_results(get(results))
        .route("/v1/attempts/{attempt}/result", get(result))
        .route(
            "/v1/attempts/{attempt}/candidate-session-tokens",
            post(async || Json(json!({ "token": "cst_1" }))),
        )
        .route(
            "/v1/files/{file}",
            get(async |Path(file): Path<String>| file),
        )
}

/// The examination of the entry, open still.
struct Sat {
    _kernel: LocalServer,
    instance: Instance,
    organization: OrganizationId,
    examination: ExaminationId,
    /// The candidate's entry token.
    token: String,
}

impl Sat {
    /// The examination, whose attempts are stored as the kernel would have
    /// told of them, which this suite runs without.
    async fn twice() -> Self {
        let kernel = LocalServer::start(std::future::ready(kernel())).await;
        let (instance, organization, examination, entries) =
            published_entries(kernel.url().as_str(), 1).await;
        rank_by_scores(&instance.database.pool, &entries, &[4.0]).await;
        let mut sat = Self {
            _kernel: kernel,
            instance,
            organization,
            examination,
            token: String::new(),
        };
        for statement in [
            "UPDATE examinations
             SET results_released = 'at_completion', candidates_may_cancel = true, attempt_limit = 2,
                 candidates_read = 'score_responses_and_solutions', solutions_shown = 'at_close'",
            "UPDATE entry_attempts SET chosen = 'kept'",
            "INSERT INTO entry_attempts
                 (organization_id, attempt_id, entry_id, started_at, completed_at, finalized_at,
                  result_revision, numeric_outcomes, outcomes_digest, chosen)
             SELECT organization_id, 'att_01m92pkxv0e2gsdxbq5m1vj001', entry_id, now(), now(), now(),
                    1, numeric_outcomes, outcomes_digest, 'cancelled' FROM entry_attempts",
            "UPDATE entries SET attempt_id = 'att_01m92pkxv0e2gsdxbq5m1vj001', released_at = now(),
                                released_by = 'assessment_platform'",
        ] {
            sat.change(statement).await;
        }
        sat.token = enter(&sat.instance, &entries[0].1).await;
        sat
    }

    /// Changes what the database holds by `statement`.
    async fn change(&self, statement: &'static str) {
        sqlx::query(statement)
            .execute(&self.instance.database.pool)
            .await
            .expect("a change of the examination");
    }

    /// The answer to the candidate's request to `path`.
    async fn as_candidate(&self, method: Method, path: &str) -> Answer {
        let request = self.instance.request(method, path);
        request.bearer_auth(&self.token).send_checked().await
    }

    /// The results as the candidate reads them.
    async fn results(&self) -> Value {
        let results = self.as_candidate(Method::GET, "/v1/entry/results").await;
        results.json_with(StatusCode::OK)
    }

    /// The session of an administrator.
    async fn administrator(&self) -> String {
        self.instance
            .staff_session(self.organization, "ani@example.org", &[Role::Administrator])
            .await
    }
}

/// platform/results-release#Second result cancelled
#[tokio::test]
async fn a_candidate_neither_reads_nor_reviews_the_result_they_cancelled_after_one_they_kept() {
    let sat = Sat::twice().await;

    let read = sat.results().await;

    let results = read["results"].as_array().expect("the results");
    let attempts: Vec<&Value> = results.iter().map(|result| &result["attempt"]).collect();
    assert_eq!(attempts, [KEPT]);
    let review = async |attempt: &str| {
        let path = format!("/v1/entry/attempts/{attempt}/candidate-session-tokens");
        sat.as_candidate(Method::POST, &path).await.status()
    };
    assert_eq!(review(KEPT).await, StatusCode::OK);
    assert_eq!(review(CANCELLED).await, StatusCode::NOT_FOUND);
}

/// platform/results-release#First release at completion with solutions
#[tokio::test]
async fn a_candidate_reads_that_the_solutions_are_shown_from_the_close_on() {
    let sat = Sat::twice().await;
    assert_eq!(sat.results().await["solutions_readable"], false);

    sat.change("UPDATE examinations SET state = 'closed', closed_at = now()")
        .await;

    assert_eq!(sat.results().await["solutions_readable"], true);
}

/// The kernel gives an organisation each file of its candidates.
///
/// platform/results#File of another attempt
#[tokio::test]
async fn a_file_is_given_as_one_of_the_attempt_that_holds_it_alone() {
    let sat = Sat::twice().await;
    let session = sat.administrator().await;
    let download = async |file: &str| {
        let path = format!("/v1/attempts/{KEPT}/files/{file}");
        sat.instance.get(&path, &session).await
    };

    let held = download(&file_of(KEPT)).await;
    let of_another = download(&file_of(CANCELLED)).await;

    assert_eq!(held.status(), StatusCode::OK, "{}", held.text());
    assert_eq!(held.text(), file_of(KEPT));
    assert_eq!(of_another.status(), StatusCode::NOT_FOUND);
}

/// platform/results-release#Counted with a result released before its mark
#[tokio::test]
async fn an_entry_released_before_its_result_is_final_is_counted_as_released() {
    let sat = Sat::twice().await;
    sat.change(
        "UPDATE entry_attempts SET finalized_at = NULL, awaiting_outcomes = '{SCORE}'
         WHERE chosen = 'kept'",
    )
    .await;

    let path = format!("/v1/examinations/{}/release", sat.examination);
    let counted = sat.instance.read(&path, &sat.administrator().await).await;

    let counts = ["releasable", "not_final", "released"].map(|name| &counted[name]);
    assert_eq!(counts, [0, 0, 1], "{counted}");
}

/// platform/results-release#Counted while the kernel does not answer
#[tokio::test]
async fn a_release_is_counted_without_what_was_corrected_while_the_kernel_does_not_answer() {
    let sat = Sat::twice().await;
    sat.change("UPDATE entries SET released_at = NULL, released_by = NULL")
        .await;
    sat.change("UPDATE examinations SET state = 'closed'").await;

    let path = format!("/v1/examinations/{}/release", sat.examination);
    let counted = sat.instance.read(&path, &sat.administrator().await).await;

    assert_eq!(counted["releasable"], 1, "{counted}");
    assert!(counted.get("corrected_content").is_none(), "{counted}");
}

/// platform/results-release#Counted with an incident
#[tokio::test]
async fn an_entry_of_which_an_incident_is_recorded_is_named_among_those_to_release() {
    let sat = Sat::twice().await;
    sat.change("UPDATE entries SET released_at = NULL, released_by = NULL")
        .await;
    let session = sat.administrator().await;
    let examination = format!("/v1/examinations/{}", sat.examination);
    let counts = async || {
        let path = format!("{examination}/release");
        let mut counted = sat.instance.read(&path, &session).await;
        ["releasable_entries", "releasable_with_incidents"].map(|name| counted[name].take())
    };
    let [entries, noted] = counts().await;
    assert_eq!(noted, json!([]));

    let entry = entries[0].as_str().expect("an entry to release");
    let recorded = sat
        .instance
        .post(
            &format!("{examination}/entries/{entry}/incidents"),
            &session,
            &json!({ "text": "Had a telephone under the desk." }),
        )
        .await;
    assert_eq!(
        recorded.status(),
        StatusCode::CREATED,
        "{}",
        recorded.text()
    );

    assert_eq!(counts().await, [json!([entry]), json!([entry])]);
}

/// The second attempt is under way as the ranks are computed, which an export
/// has done at once, and is completed after.
///
/// platform/ranks#Second attempt completed before the next computation
#[tokio::test]
async fn an_entry_has_no_rank_once_an_attempt_after_the_ranked_one_is_completed() {
    let sat = Sat::twice().await;
    for statement in [
        "UPDATE entry_attempts
         SET completed_at = NULL, finalized_at = NULL, result_revision = NULL,
             numeric_outcomes = NULL, outcomes_digest = NULL, chosen = NULL
         WHERE chosen = 'cancelled'",
        "INSERT INTO rankings (organization_id, examination_id, ranked, due_at)
         SELECT organization_id, examination_id, 0, now() FROM examinations",
    ] {
        sat.change(statement).await;
    }
    let session = sat.administrator().await;
    let path = format!("/v1/examinations/{}/results", sat.examination);
    let export = sat.instance.get(&format!("{path}/export"), &session).await;
    assert_eq!(export.status(), StatusCode::OK, "{}", export.text());
    let rank = async || sat.instance.read(&path, &session).await["data"][0]["rank"].take();
    let ranked = rank().await;
    assert_eq!(ranked["attempt"], KEPT, "{ranked}");

    sat.change("UPDATE entry_attempts SET completed_at = now() WHERE completed_at IS NULL")
        .await;

    assert_eq!(rank().await, Value::Null);
}
