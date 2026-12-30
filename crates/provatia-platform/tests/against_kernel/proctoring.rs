//! A proctoring service as a client of the assessment platform's API: it
//! holds a platform credential with four scopes and no staff session, and
//! conducts an examination by the flow of the
//! [1EdTech Proctoring Services Specification 1.0](https://www.imsglobal.org/spec/proctoring/v1p0),
//! whose sections the test names beside the request each step becomes.

use provatia_platform::access::Role;
use provatia_platform::id::EntryId;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::{Answer, SendChecked};
use crate::support::{MISCONDUCT, Published, taken_attempt, timed_package};

/// The scopes the service needs.
const SCOPES: [&str; 4] = [
    "examinations:read",
    "admission:write",
    "invigilation:read",
    "invigilation:write",
];

/// The proctoring service, for one examination.
struct ProctoringService<'a> {
    published: &'a Published,
    secret: String,
}

impl<'a> ProctoringService<'a> {
    /// The service with the platform credential an administrator issues it,
    /// and the credential's identifier.
    async fn issued(published: &'a Published) -> (Self, Value) {
        let administrator = published
            .staff_session("dewi@example.org", &[Role::Administrator])
            .await;
        let issued: Value = published
            .instance
            .platform_credential(&administrator, &SCOPES)
            .await;
        let secret = issued["secret"].as_str().expect("a secret").to_owned();
        (
            Self { published, secret },
            issued["platform_credential"]["id"].clone(),
        )
    }

    /// The answer to a request of the service to `path`, with `body` if any.
    async fn send(&self, method: Method, path: &str, body: Option<Value>) -> Answer {
        let request = self
            .published
            .instance
            .request(method, path)
            .bearer_auth(&self.secret);
        match body {
            Some(body) => request.json(&body),
            None => request,
        }
        .send_checked()
        .await
    }

    /// What the service reads at `path` below the examination.
    async fn read(&self, path: &str) -> Value {
        let path = format!("/v1/examinations/{}/{path}", self.published.examination);
        let answer = self.send(Method::GET, &path, None).await;
        assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
        answer.json()
    }

    /// Has the service take `action` on `entry`, with `body` if any.
    async fn act(&self, entry: EntryId, action: &str, body: Option<Value>) -> Value {
        let path = format!(
            "/v1/examinations/{}/entries/{entry}/{action}",
            self.published.examination
        );
        let answer = self.send(Method::POST, &path, body).await;
        assert!(answer.status().is_success(), "{}", answer.text());
        answer.json()
    }

    /// The one entry of the examination as the service observes it.
    async fn observed(&self) -> Value {
        self.read("observation").await["data"][0].clone()
    }
}

/// The seconds left in the test of `entry`'s attempt.
fn left(entry: &Value) -> f64 {
    entry["attempt"]["remaining_times"][0]["seconds"]
        .as_f64()
        .expect("the seconds left")
}

/// platform/audit#Time granted by a platform credential
/// platform/access#Platform credential for a proctoring service
#[tokio::test]
async fn a_proctoring_service_conducts_an_examination_with_its_platform_credential() {
    let published = Published::of_package(&timed_package(1..=1, 3_000), 1).await;
    let (service, credential) = ProctoringService::issued(&published).await;
    let refused = service
        .send(Method::GET, "/v1/candidate-records", None)
        .await;
    assert_eq!(refused.status(), StatusCode::FORBIDDEN);
    assert!(refused.text().contains("candidates:read"));

    // Section 3, steps 1 and 2: the candidate's accepted code makes the
    // entry wait.
    let entry_token = published.enter(published.entry()).await;
    let waiting = service.read("entries?state=waiting").await;
    assert_eq!(waiting["data"][0]["id"], published.entry().to_string());
    assert_eq!(waiting["data"][0].get("name"), None);
    let entry = published.entry();

    // Step 3, once the environment is secured: the service admits it.
    let admitted = service.act(entry, "admission", None).await;
    assert_eq!(admitted["state"], "admitted");
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    assert_eq!(
        published.entries().await[0]["attempt_count"],
        1,
        "the attempt_number"
    );
    let state = ["v1", "attempts", &attempt, "item"];
    provatia_kernel_testing::send_as_candidate(&token, Method::GET, &state, None).await;
    assert_eq!(service.observed().await["attempt"]["state"], "in_progress");

    // Section 5.1.4: pause, resume, and update with extra_time.
    service.act(entry, "suspension", None).await;
    let paused = service.observed().await;
    assert_eq!(paused["attempt"]["state"], "suspended");
    assert_ne!(
        provatia_kernel_testing::candidate_status(&token, &state).await,
        StatusCode::OK,
        "the candidate reads no item meanwhile"
    );
    service.act(entry, "resumption", None).await;
    assert_eq!(
        provatia_kernel_testing::candidate_status(&token, &state).await,
        StatusCode::OK
    );
    service
        .act(entry, "time", Some(json!({ "seconds": 600 })))
        .await;
    let extended = service.observed().await;
    assert_eq!(extended["attempt"]["state"], "in_progress");
    let gained = left(&extended) - left(&paused);
    assert!((540.0..=600.0).contains(&gained), "{gained} seconds");

    // Sections 5.1.4 to 5.1.10: flag, with its time, severity, code, and
    // message.
    let flagged = service
        .act(
            entry,
            "incidents",
            Some(json!({
                "text": "A second person in view",
                "severity": 0.8,
                "code": "second_person",
            })),
        )
        .await;
    let incidents = service.read(&format!("incidents?entry={entry}")).await;
    assert_eq!(incidents["data"], json!([flagged]));
    assert_eq!(flagged["recorder"], credential);
    assert_eq!(flagged["attempt"], attempt);

    // Section 5.1.4: terminate.
    let terminated = service
        .act(entry, "termination", Some(json!({ "reason": MISCONDUCT })))
        .await;
    assert_eq!(terminated["id"], entry.to_string());
    assert_eq!(terminated["attempt"], attempt);
    published.completed(1).await;
    let completed = service.observed().await;
    assert_eq!(completed["state"], "completed");
    assert_eq!(completed.get("attempt"), None);
    let record = service.read(&format!("entries/{entry}/record")).await;
    let by_service: Vec<&Value> = record["happenings"]
        .as_array()
        .expect("the record")
        .iter()
        .filter(|happening| happening["actor"] == credential)
        .map(|happening| &happening["type"])
        .collect();
    assert_eq!(
        by_service,
        [
            "entry.admitted",
            "suspended",
            "resumed",
            "time_granted",
            "incident.recorded",
            "terminated",
        ]
    );
    assert_eq!(
        audited(&published, &credential).await,
        [
            "attempt.grant_time",
            "attempt.resume",
            "attempt.suspend",
            "attempt.terminate",
            "entry.admit",
            "incident.record",
        ]
    );
}

/// The action of each audit record of what `credential` did, sorted.
async fn audited(published: &Published, credential: &Value) -> Vec<String> {
    let administrator = published
        .staff_session("sari@example.org", &[Role::Administrator])
        .await;
    let trail = published
        .instance
        .read("/v1/audit-records", &administrator)
        .await;
    let mut actions: Vec<String> = trail["data"]
        .as_array()
        .expect("the records")
        .iter()
        .filter(|record| record["actor"] == *credential && record["action"] != "access.refused")
        .map(|record| record["action"].as_str().expect("an action").to_owned())
        .collect();
    actions.sort();
    actions
}
