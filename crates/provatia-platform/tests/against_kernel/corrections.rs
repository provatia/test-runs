//! Reading the marks of a response a result names, and correcting its score
//! against a kernel, whose result gains a revision, at once or once the queue
//! has sent it the correction.

use provatia_kernel_client::RoleView;
use provatia_kernel_testing::recording::RecordingProxy;
use provatia_platform::access::Role;
use reqwest::header::LOCATION;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::{Answer, SendChecked};
use crate::marking_races::unheard;
use crate::rescoring::rescore_essay;
use crate::support::{Published, essay_package, essays_written_through, the_attempt};
use crate::two_markers::send_due;

/// An examination of one written essay, which two markers mark, of whom
/// the first `markers` have marked 3, with the identifier of the response
/// and an administrator's staff session.
struct Marked {
    published: Published,
    administrator: String,
    response: String,
}

impl Marked {
    async fn new(markers: usize) -> Self {
        Self::through(provatia_kernel_testing::kernel_url().as_str(), markers).await
    }

    /// As [`Self::new`], on an instance that reaches the kernel at
    /// `kernel_url`, as through a proxy.
    async fn through(kernel_url: &str, markers: usize) -> Self {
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
    /// for `reason`.
    async fn correct(&self, value: &Value, reason: &str) -> Answer {
        let correction = json!({ "outcome": "SCORE", "value": value, "reason": reason });
        self.published
            .instance
            .correct(&self.response, &self.administrator, &correction)
            .await
    }

    /// The marks and the corrections of the response.
    async fn marks(&self) -> Value {
        self.published
            .instance
            .read(
                &format!("/v1/responses/{}/marks", self.response),
                &self.administrator,
            )
            .await
    }

    /// The revision of the kernel's result, and the score of the essay.
    async fn result(&self) -> (u32, Option<f64>) {
        let attempt = the_attempt(&self.published).await;
        let kernel = &self.published.kernel;
        let result = kernel.get_result(&attempt).await.expect("the result");
        let essay = kernel
            .get_result_item(&attempt, "ESSAY", RoleView::Scorer)
            .await
            .expect("the essay");
        let score = essay
            .outcomes
            .iter()
            .find(|(outcome, _)| outcome.as_str() == "SCORE")
            .and_then(|(_, score)| score.number());
        (result.revision, score)
    }

    /// The staff member each audit record of a correction names, and how many
    /// events say that a score is corrected.
    async fn recorded(&self) -> (Vec<String>, i64) {
        let pool = &self.published.instance.database.pool;
        let correctors = sqlx::query_scalar(
            "SELECT staff_members.email_address FROM audit_records
             JOIN staff_members ON staff_member_id = actor_id
             WHERE action = 'score.correct'",
        )
        .fetch_all(pool)
        .await
        .expect("the audit records");
        let events =
            sqlx::query_scalar("SELECT count(*) FROM events WHERE type = 'score.corrected'")
                .fetch_one(pool)
                .await
                .expect("the events");
        (correctors, events)
    }
}

/// The reason of a correction.
const UPHELD: &str = "Appeal 2027-014 upheld";

/// The text `value` holds.
fn text(value: &Value) -> String {
    value.as_str().expect("a text").to_owned()
}

/// What an administrator of `dewi@example.org` leaves of one correction.
fn one_by_dewi() -> (Vec<String>, i64) {
    (vec!["dewi@example.org".to_owned()], 1)
}

/// platform/marking#From a result to its markers
#[tokio::test]
async fn a_result_names_the_response_whose_marks_name_their_markers() {
    let marked = Marked::new(2).await;
    let attempt = the_attempt(&marked.published).await;

    let result = marked
        .published
        .instance
        .read(
            &format!("/v1/attempts/{attempt}/result"),
            &marked.administrator,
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
        assert!(text(&mark["marked_by"]).starts_with("stf_"), "{mark}");
        assert!(mark["marked_at"].is_string(), "{mark}");
        assert_eq!(mark["values"], json!({ "SCORE": 3.0 }));
    }
    assert_ne!(given[0]["marked_by"], given[1]["marked_by"]);
}

/// platform/marking#Appeal upheld
/// services/api-conventions#Location of what a request created
#[tokio::test]
async fn a_correction_revises_the_result_and_leaves_both_marks_as_they_were() {
    let marked = Marked::new(2).await;
    let me = marked
        .published
        .instance
        .read("/v1/me", &marked.administrator)
        .await;
    assert_eq!(marked.result().await, (2, Some(3.0)));

    let corrected = marked.correct(&json!(4), UPHELD).await;

    assert_eq!(
        corrected.status(),
        StatusCode::CREATED,
        "{}",
        corrected.text()
    );
    let marks_at = format!("/v1/responses/{}/marks", marked.response);
    assert_eq!(corrected.headers()[LOCATION], marks_at);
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

/// platform/results#Two people correct one score
#[tokio::test]
async fn a_correction_made_on_marks_that_a_colleague_corrected_since_is_refused() {
    let marked = Marked::new(2).await;
    let instance = &marked.published.instance;
    let colleague = marked
        .published
        .staff_session("citra@example.org", &[Role::Administrator])
        .await;
    let me = instance.read("/v1/me", &colleague).await;
    let marks = format!("/v1/responses/{}/marks", marked.response);
    let read = instance.tag_of(&marks, &marked.administrator).await;
    assert_eq!(read, instance.tag_of(&marks, &colleague).await);
    let corrections = format!("/v1/responses/{}/corrections", marked.response);
    let correct = async |session: &str, tag: Option<&str>, value: u8, reason: &str| {
        let correction = json!({ "outcome": "SCORE", "value": value, "reason": reason });
        let request = (Method::POST, corrections.as_str());
        instance
            .replace_score(request, session, tag, &correction)
            .await
    };

    let first = correct(&colleague, read.as_deref(), 4, UPHELD).await;
    let second = correct(&marked.administrator, read.as_deref(), 5, "Added up").await;
    let without = correct(&marked.administrator, None, 5, "Added up").await;

    assert_eq!(first.status(), StatusCode::CREATED, "{}", first.text());
    assert_eq!(second.status(), StatusCode::PRECONDITION_FAILED);
    assert_eq!(second.json::<Value>()["code"], "precondition_failed");
    assert_eq!(without.status(), StatusCode::PRECONDITION_REQUIRED);
    assert_eq!(without.json::<Value>()["code"], "precondition_required");
    assert_eq!(marked.result().await, (3, Some(4.0)));
    let given = marked.marks().await["corrections"].clone();
    assert_eq!(given.as_array().map(Vec::len), Some(1), "{given}");
    assert_eq!(given[0]["corrected_by"], me["id"]);
    assert_eq!(given[0]["reason"], UPHELD);
    let once_read = marked.correct(&json!(5), "Added up").await;
    assert_eq!(
        once_read.status(),
        StatusCode::CREATED,
        "{}",
        once_read.text()
    );
    assert_eq!(marked.result().await, (4, Some(5.0)));
}

/// platform/marking#Kernel gone once a correction is recorded
#[tokio::test]
async fn a_correction_the_kernel_does_not_get_is_sent_by_the_queue() {
    let proxy = RecordingProxy::start().await;
    let marked = Marked::through(proxy.url().as_str(), 2).await;

    let corrected = unheard(&proxy, marked.correct(&json!(4), UPHELD)).await;
    let before = marked.result().await;
    let other = marked.correct(&json!(5), "Second appeal upheld").await;
    send_due(&marked.published).await;

    assert_eq!(
        corrected.status(),
        StatusCode::CREATED,
        "{}",
        corrected.text()
    );
    assert_eq!(before, (2, Some(3.0)));
    assert_eq!(other.status(), StatusCode::CONFLICT);
    assert_eq!(other.json::<Value>()["code"], "response_not_settled");
    assert_eq!(marked.result().await, (3, Some(4.0)));
    assert_eq!(marked.recorded().await, one_by_dewi());
    let next = marked.correct(&json!(5), "Second appeal upheld").await;
    assert_eq!(next.status(), StatusCode::CREATED);
    assert_eq!(marked.result().await, (4, Some(5.0)));
}

/// platform/marking#Correction that a rescoring has put outside the range
#[tokio::test]
async fn a_correction_the_kernel_refuses_is_kept_with_why_and_leaves_the_score() {
    let proxy = RecordingProxy::start().await;
    let marked = Marked::through(proxy.url().as_str(), 2).await;
    let corrected = unheard(&proxy, marked.correct(&json!(5), UPHELD)).await;
    assert_eq!(corrected.status(), StatusCode::CREATED);

    rescore_essay(&marked.published, &marked.administrator, 4).await;
    send_due(&marked.published).await;

    let marks = marked.marks().await;
    assert_eq!(marks["state"], "settled", "{marks}");
    assert_eq!(marks["corrections"][0]["value"], json!(5.0));
    assert_eq!(
        marks["corrections"][0]["refused"],
        "5 exceeds the declared maximum 4"
    );
    assert_eq!(marked.result().await.1, Some(3.0));
    let (correctors, events) = marked.recorded().await;
    assert_eq!((correctors.len(), events), (1, 0));
    let next = marked.correct(&json!(4), UPHELD).await;
    assert_eq!(next.status(), StatusCode::CREATED, "{}", next.text());
    assert_eq!(marked.result().await.1, Some(4.0));
}

/// platform/marking#Correction of an essay that a rescoring left out
#[tokio::test]
async fn a_score_that_a_rescoring_left_out_is_corrected_within_the_range_that_gave_it() {
    let marked = Marked::new(2).await;
    let upheld = marked.correct(&json!(5), UPHELD).await;
    assert_eq!(upheld.status(), StatusCode::CREATED);
    rescore_essay(&marked.published, &marked.administrator, 4).await;

    let corrected = marked.correct(&json!(4.5), UPHELD).await;

    assert_eq!(
        corrected.status(),
        StatusCode::CREATED,
        "{}",
        corrected.text()
    );
    assert_eq!(marked.result().await.1, Some(4.5));
}

/// The screen of a result shows what markers gave each response in the one
/// answer.
#[tokio::test]
async fn a_result_holds_the_marks_of_its_responses_for_who_reads_marks() {
    let marked = Marked::new(2).await;
    assert_eq!(
        marked.correct(&json!(4), UPHELD).await.status(),
        StatusCode::CREATED
    );
    let published = &marked.published;
    let attempt = the_attempt(published).await;
    let credential: Value = published
        .instance
        .platform_credential(&marked.administrator, &["results:read"])
        .await;
    let path = format!("/v1/attempts/{attempt}/result");

    let result = published.instance.read(&path, &marked.administrator).await;
    let without_marks: Value = published
        .instance
        .request(Method::GET, &path)
        .bearer_auth(credential["secret"].as_str().expect("a secret"))
        .send_checked()
        .await
        .json();

    let marks = format!("/v1/responses/{}/marks", marked.response);
    let given = published.instance.read(&marks, &marked.administrator).await;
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
        let correction = json!({ "outcome": outcome, "value": value, "reason": reason });
        let refused = marked
            .published
            .instance
            .correct(&marked.response, &marked.administrator, &correction)
            .await;

        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let problem: Value = refused.json();
        assert_eq!(problem["errors"][0]["field"], field, "{problem}");
    }
    assert_eq!(marked.result().await, (2, Some(3.0)));
    assert_eq!(marked.recorded().await, (Vec::new(), 0));
    let awaiting_second = Marked::new(1).await;
    let before = awaiting_second.result().await;
    let unsettled = awaiting_second.correct(&json!(4), UPHELD).await;
    assert_eq!(unsettled.status(), StatusCode::CONFLICT);
    assert_eq!(unsettled.json::<Value>()["code"], "response_not_settled");
    assert_eq!(awaiting_second.result().await, before);
    assert_eq!(awaiting_second.recorded().await, (Vec::new(), 0));
}
