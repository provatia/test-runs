//! Reading the marks of a response a result names, and correcting its score
//! against a kernel, whose result gains a revision and whose answer may be
//! lost.

use provatia_kernel_client::KernelUrl;
use provatia_platform::access::Role;
use provatia_platform::kernel::Kernel;
use provatia_platform::marking::corrections;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use time::OffsetDateTime;

use crate::instance::{Answer, SendChecked, sealing_key};
use crate::support::{Published, essay_package, essays_written_through, read, the_attempt};

/// An examination of one written essay, which two markers mark, of whom
/// the first `markers` have marked 3, with the identifier of the response
/// and an administrator's staff session.
pub(crate) struct Marked {
    pub(crate) published: Published,
    administrator: String,
    response: String,
}

impl Marked {
    async fn new(markers: usize) -> Self {
        Self::through(provatia_kernel_testing::kernel_url().as_str(), markers).await
    }

    /// As [`Self::new`], on an instance that reaches the kernel at
    /// `kernel_url`, as through a proxy.
    pub(crate) async fn through(kernel_url: &str, markers: usize) -> Self {
        let marking = json!({ "markers": 2, "tolerance": 0, "resolution": "higher" });
        let content = (&essay_package()[..], 1);
        let published = essays_written_through(kernel_url, content, &marking).await;
        let administrator = published
            .staff_session("dewi@example.org", &[Role::Administrator])
            .await;
        let mut response = String::new();
        for email_address in &["ani@example.org", "budi@example.org"][..markers] {
            let marker = published
                .staff_session(email_address, &[Role::Marker])
                .await;
            let taken: Value = published.take(&marker).await.json();
            response = text(&taken["id"]);
            let recorded = published
                .mark(&marker, &response, &json!({ "SCORE": 3 }))
                .await;
            assert_eq!(recorded.status(), StatusCode::CREATED);
        }
        Self {
            published,
            administrator,
            response,
        }
    }

    /// The answer to the administrator's correction of `SCORE` to `value`
    /// for `reason`, with the idempotency key `key` if any.
    pub(crate) async fn correct(&self, value: &Value, reason: &str, key: Option<&str>) -> Answer {
        let request = self
            .published
            .instance
            .with_session(
                Method::POST,
                &format!("/v1/responses/{}/corrections", self.response),
                &self.administrator,
            )
            .json(&json!({ "outcome": "SCORE", "value": value, "reason": reason }));
        match key {
            Some(key) => request.header("Idempotency-Key", key),
            None => request,
        }
        .send_checked()
        .await
    }

    /// The answer to a correction to 4 that fails between the kernel's
    /// answer and its own commit.
    async fn correct_failing_to_commit(&self, key: Option<&str>) -> Answer {
        let database = &self.published.instance.database;
        database.fail_commits_writing("audit_records").await;
        let failed = self.correct(&json!(4), UPHELD, key).await;
        database.allow_commits_writing("audit_records").await;
        failed
    }

    /// The marks and the corrections of the response.
    async fn marks(&self) -> Value {
        read(
            &self.published.instance,
            &self.administrator,
            &format!("/v1/responses/{}/marks", self.response),
        )
        .await
    }

    /// The revision of the kernel's result, and the score of the essay.
    pub(crate) async fn result(&self) -> (u32, Option<f64>) {
        let attempt = the_attempt(&self.published).await;
        let kernel = &self.published.kernel;
        let result = kernel.get_result(&attempt).await.expect("the result");
        let essay = kernel
            .get_result_item(&attempt, "ESSAY")
            .await
            .expect("the essay");
        let score = essay
            .outcomes
            .iter()
            .find(|(outcome, _)| outcome.as_str() == "SCORE")
            .and_then(|(_, score)| score.number());
        (result.revision, score)
    }

    /// The staff member each audit record of a correction names, how many
    /// events say that a score is corrected, and how many corrections are
    /// pending.
    pub(crate) async fn recorded(&self) -> (Vec<String>, i64, i64) {
        let pool = &self.published.instance.database.pool;
        let correctors = sqlx::query_scalar(
            "SELECT staff_members.email_address FROM audit_records
             JOIN staff_members ON staff_member_id = actor_id
             WHERE action = 'score.correct'",
        )
        .fetch_all(pool)
        .await
        .expect("the audit records");
        let (events, pending) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM events WHERE type = 'score.corrected'),
                    (SELECT count(*) FROM corrections WHERE pending)",
        )
        .fetch_one(pool)
        .await
        .expect("the events and the corrections");
        (correctors, events, pending)
    }

    /// Settles the pending corrections, as the queue does, once each was
    /// given `minutes` minutes earlier, which no test may wait for.
    pub(crate) async fn settle(&self, minutes: i32) {
        let pool = &self.published.instance.database.pool;
        sqlx::query(
            "UPDATE corrections SET recorded_at = recorded_at - make_interval(mins => $1)
             WHERE pending",
        )
        .bind(minutes)
        .execute(pool)
        .await
        .expect("the corrections given earlier");
        let url = provatia_kernel_testing::kernel_url();
        corrections::settle_each(
            pool,
            &Kernel::new(KernelUrl::new(url).expect("a kernel URL")),
            &sealing_key(),
            self.published.organization().await,
        )
        .await
        .expect("the corrections are settled");
    }
}

/// The reason of a correction.
pub(crate) const UPHELD: &str = "Appeal 2027-014 upheld";

/// The text `value` holds.
fn text(value: &Value) -> String {
    value.as_str().expect("a text").to_owned()
}

/// What an administrator of `dewi@example.org` leaves of one correction.
pub(crate) fn one_by_dewi() -> (Vec<String>, i64, i64) {
    (vec!["dewi@example.org".to_owned()], 1, 0)
}

/// platform/marking#From a result to its markers
#[tokio::test]
async fn a_result_names_the_response_whose_marks_name_their_markers() {
    let marked = Marked::new(2).await;
    let attempt = the_attempt(&marked.published).await;

    let result = read(
        &marked.published.instance,
        &marked.administrator,
        &format!("/v1/attempts/{attempt}/result"),
    )
    .await;
    let marks = marked.marks().await;

    let items = result["items"].as_array().expect("the items");
    let named: Vec<(&Value, &Value)> = items
        .iter()
        .filter(|item| item.get("response").is_some())
        .map(|item| (&item["key"], &item["response"]))
        .collect();
    assert_eq!(named, [(&json!("ESSAY"), &json!(marked.response))]);
    assert_eq!(marks["state"], "settled");
    let given: Vec<&Value> = marks["marks"].as_array().expect("marks").iter().collect();
    assert_eq!(given.len(), 2);
    for mark in &given {
        assert!(text(&mark["marker"]).starts_with("stf_"), "{mark}");
        assert!(mark["recorded_at"].is_string(), "{mark}");
        assert_eq!(mark["values"], json!({ "SCORE": 3.0 }));
    }
    assert_ne!(given[0]["marker"], given[1]["marker"]);
}

/// platform/marking#Appeal upheld
#[tokio::test]
async fn a_correction_revises_the_result_and_leaves_both_marks_as_they_were() {
    let marked = Marked::new(2).await;
    let me = read(&marked.published.instance, &marked.administrator, "/v1/me").await;
    assert_eq!(marked.result().await, (2, Some(3.0)));

    let corrected = marked.correct(&json!(4), UPHELD, None).await;

    assert_eq!(
        corrected.status(),
        StatusCode::CREATED,
        "{}",
        corrected.text()
    );
    let corrected: Value = corrected.json();
    assert_eq!(corrected["outcome"], "SCORE");
    assert_eq!(corrected["value"], json!(4.0));
    assert_eq!(corrected["reason"], UPHELD);
    assert_eq!(corrected["corrected_by"], me["id"]);
    assert_eq!(marked.result().await, (3, Some(4.0)));
    let marks = marked.marks().await;
    let given: Vec<&Value> = marks["marks"]
        .as_array()
        .expect("marks")
        .iter()
        .map(|mark| &mark["values"]["SCORE"])
        .collect();
    assert_eq!(given, [&json!(3.0), &json!(3.0)]);
    assert_eq!(marks["corrections"], json!([corrected]));
    assert_eq!(marked.recorded().await, one_by_dewi());
}

#[tokio::test]
async fn a_correction_repeated_after_a_failed_commit_revises_the_result_once() {
    for key in [Some("appeal-2027-014"), None] {
        let marked = Marked::new(2).await;

        let failed = marked.correct_failing_to_commit(key).await;
        assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(marked.marks().await["corrections"], json!([]));
        let repeated = marked.correct(&json!(4), UPHELD, key).await;
        let again = marked.correct(&json!(4), UPHELD, key).await;

        assert_eq!(repeated.status(), StatusCode::CREATED, "{key:?}");
        assert_eq!(again.json::<Value>(), repeated.json::<Value>(), "{key:?}");
        assert_eq!(marked.result().await, (3, Some(4.0)), "{key:?}");
        assert_eq!(marked.recorded().await, one_by_dewi(), "{key:?}");
    }
}

/// The kernel took the correction, its commit failed, and it is not
/// repeated: until it is settled, no other correction is taken.
#[tokio::test]
async fn a_correction_whose_commit_was_lost_is_recorded_by_the_queue() {
    let marked = Marked::new(2).await;
    let failed = marked.correct_failing_to_commit(None).await;
    assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);

    let other = marked
        .correct(&json!(5), "Second appeal upheld", None)
        .await;
    marked.settle(0).await;
    let at_work = marked.recorded().await;
    marked.settle(3).await;

    assert_eq!(other.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(other.json::<Value>()["code"], "kernel_unavailable");
    assert_eq!(at_work, (Vec::new(), 0, 1), "its request may be at work");
    assert_eq!(marked.recorded().await, one_by_dewi());
    assert_eq!(
        marked.marks().await["corrections"][0]["reason"],
        json!(UPHELD)
    );
    let next = marked
        .correct(&json!(5), "Second appeal upheld", None)
        .await;
    assert_eq!(next.status(), StatusCode::CREATED);
    assert_eq!(marked.result().await, (4, Some(5.0)));
}

/// A correction that never reached the kernel changed nothing, so it is not
/// carried out later.
#[tokio::test]
async fn a_pending_correction_the_kernel_did_not_take_is_dropped() {
    let marked = Marked::new(2).await;
    // A request lost on its way to the kernel, which no request can stage.
    sqlx::query(
        "INSERT INTO corrections (organization_id, correction_id, response_id, corrector,
                                  corrector_id, outcome, value, reason, pending, recorded_at)
         SELECT organization_id, gen_random_uuid(), response_id, 'staff_member',
                gen_random_uuid(), 'SCORE', '{\"base\": {\"float\": 5}}', 'Appeal upheld', true,
                $1
         FROM responses",
    )
    .bind(OffsetDateTime::now_utc())
    .execute(&marked.published.instance.database.pool)
    .await
    .expect("a correction whose request was lost");

    marked.settle(3).await;

    assert_eq!(marked.recorded().await, (Vec::new(), 0, 0));
    assert_eq!(marked.result().await, (2, Some(3.0)));
    let corrected = marked.correct(&json!(4), UPHELD, None).await;
    assert_eq!(corrected.status(), StatusCode::CREATED);
}

/// The screen of a result shows what markers gave each response in the one
/// answer.
#[tokio::test]
async fn a_result_holds_the_marks_of_its_responses_for_who_reads_marks() {
    let marked = Marked::new(2).await;
    assert_eq!(
        marked.correct(&json!(4), UPHELD, None).await.status(),
        StatusCode::CREATED
    );
    let published = &marked.published;
    let attempt = the_attempt(published).await;
    let credential: Value = published
        .instance
        .platform_credential(&marked.administrator, &["results:read"])
        .await;
    let path = format!("/v1/attempts/{attempt}/result");

    let result = read(&published.instance, &marked.administrator, &path).await;
    let without_marks: Value = published
        .instance
        .request(Method::GET, &path)
        .bearer_auth(credential["secret"].as_str().expect("a secret"))
        .send_checked()
        .await
        .json();

    let marks = format!("/v1/responses/{}/marks", marked.response);
    let given = read(&published.instance, &marked.administrator, &marks).await;
    assert_eq!(given["marks"].as_array().map(Vec::len), Some(2));
    assert_eq!(given["corrections"].as_array().map(Vec::len), Some(1));
    let essay = |result: &Value| {
        let items = result["items"].as_array().expect("the items");
        let essay = items.iter().find(|item| item["key"] == "ESSAY");
        essay.expect("the essay").clone()
    };
    assert_eq!(essay(&result)["marks"], given);
    assert_eq!(essay(&without_marks)["response"], marked.response);
    assert_eq!(essay(&without_marks).get("marks"), None);
}

#[tokio::test]
async fn a_correction_is_refused_naming_what_is_wrong_and_changes_nothing() {
    let marked = Marked::new(2).await;
    let long = "r".repeat(2_001);
    for (outcome, value, reason, field) in [
        ("SCORE", json!(4), long.as_str(), "/reason"),
        ("BONUS", json!(4), UPHELD, "/outcome"),
        ("SCORE", json!(7), UPHELD, "/value"),
        ("SCORE", json!("4"), UPHELD, "/value"),
        ("SCORE", json!(3), UPHELD, "/value"),
        ("SCORE", json!(4), "", "/reason"),
    ] {
        let refused = marked
            .published
            .instance
            .with_session(
                Method::POST,
                &format!("/v1/responses/{}/corrections", marked.response),
                &marked.administrator,
            )
            .json(&json!({ "outcome": outcome, "value": value, "reason": reason }))
            .send_checked()
            .await;

        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let problem: Value = refused.json();
        assert_eq!(problem["errors"][0]["field"], field, "{problem}");
    }
    assert_eq!(marked.result().await, (2, Some(3.0)));
    assert_eq!(marked.recorded().await, (Vec::new(), 0, 0));
    let awaiting_second = Marked::new(1).await;
    let before = awaiting_second.result().await;
    let unsettled = awaiting_second.correct(&json!(4), UPHELD, None).await;
    assert_eq!(unsettled.status(), StatusCode::CONFLICT);
    assert_eq!(unsettled.json::<Value>()["code"], "response_not_settled");
    assert_eq!(awaiting_second.result().await, before);
    assert_eq!(awaiting_second.recorded().await, (Vec::new(), 0, 0));
}
