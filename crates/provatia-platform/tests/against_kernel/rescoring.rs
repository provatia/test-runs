//! An examination rescored with a corrected version of an item: the scores
//! that change, what the examination lists meanwhile, the event at the end,
//! a version the kernel refuses, and a rescoring whose answer is lost.

use std::mem;
use std::time::Duration;

use provatia_kernel_client::RoleView;
use provatia_kernel_testing::recording::{Held, RecordingProxy};
use provatia_platform::access::Role;
use provatia_platform::id::EntryId;
use provatia_platform::results::rescorings;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use uuid::Uuid;

use crate::annulment::{asker, ended};
use crate::cancelled_results::{as_candidate, cancelling, choose, events_of, release_at_close};
use crate::following::attempt_of_no_entry;
use crate::instance::{Answer, SendChecked, wait_for_locks};
use crate::marking::essay_scored_for;
use crate::release_at_completion::{self, answer};
use crate::score_board::{self, board_once, started, with_board};
use crate::score_reports::{all_checked, issued, listed, look_up};
use crate::support::{
    LateFollower, Published, Unserved, answer_deleted, end, essay_package, essay_worth,
    essays_written, essays_written_through, hold_next_page, import_package, marked_by_one,
    open_window, package_of, refuse_the_overtaken, respond, taken_attempt, the_attempt,
    with_document, with_test, within,
};
use crate::two_markers::take_and_mark;

/// The planets package's item, whose right answer is `ChoiceB`.
const RED_PLANET: &str = "items/item-1.xml";

/// The closed examination of the planets test whose two candidates ended
/// their attempts, the first having chosen `ChoiceA` in the red planet
/// item and the second nothing, with an administrator's staff session.
pub(crate) struct Rescored {
    pub(crate) published: Published,
    pub(crate) administrator: String,
}

impl Rescored {
    pub(crate) async fn new() -> Self {
        Self::of(Published::with_entries(2).await).await
    }

    /// The examination `published`, of the planets test with two entries.
    pub(crate) async fn of(published: Published) -> Self {
        let changed = published
            .change(&json!({ "candidates_read": "score" }))
            .await;
        assert_eq!(changed.status(), StatusCode::OK);
        for (position, (entry, _)) in published.codes.iter().enumerate() {
            let entry_token = published.enter(*entry).await;
            assert_eq!(published.admit(*entry).await.status(), StatusCode::OK);
            let (token, attempt) = taken_attempt(&published, &entry_token).await;
            let shown = provatia_kernel_testing::send_as_candidate(
                &token,
                Method::GET,
                &["v1", "attempts", &attempt, "item"],
                None,
            )
            .await;
            if position == 0 {
                provatia_kernel_testing::send_as_candidate(
                    &token,
                    Method::POST,
                    &["v1", "attempts", &attempt, "items", "I1", "responses"],
                    Some(json!({
                        "save": "choice-1",
                        "revision": shown["revision"],
                        "responses": { "RESPONSE": { "base": { "identifier": "ChoiceA" } } },
                    })),
                )
                .await;
            }
            end(&token, &attempt).await;
        }
        published.completed(2).await;
        assert_eq!(published.close().await.status(), StatusCode::OK);
        let administrator = published
            .staff_session("ani@example.org", &[Role::Administrator])
            .await;
        Self {
            published,
            administrator,
        }
    }

    /// The examination of the planets test with two entries and `members`,
    /// which reads nothing more of the kernel's event log until the page goes
    /// on that the proxy holds back; the proxy serves while it is kept.
    async fn untold(members: &Value) -> (Self, RecordingProxy, Held) {
        let proxy = RecordingProxy::start().await;
        let instance = Unserved::new(proxy.url().as_str()).await;
        let content = (&provatia_service_testing::content::files()[..], 2);
        let published =
            Published::as_staff(instance, content, members, &[Role::Administrator]).await;
        let of_none = attempt_of_no_entry(&published).await;
        let rescored = Self::of(published).await;
        let kernel = &rescored.published.kernel;
        let of_none = kernel.get_attempt(&of_none).await.expect("the attempt");
        let page = hold_next_page(&proxy).await;
        // Its erasure ends the read that waits, and the next is held back.
        kernel
            .erase_candidate(&of_none.candidate, "of-no-entry")
            .await
            .expect("the candidate is erased");
        page.arrived().await;
        (rescored, proxy, page)
    }

    /// Rescores the examination with `ChoiceA` as the right answer of the red
    /// planet item, and returns once the kernel has scored every attempt again,
    /// whether or not the assessment platform has read of it.
    pub(crate) async fn correct_in_the_kernel(&self) {
        let corrected = self
            .version_with("ChoiceB</qti-value>", "ChoiceA</qti-value>")
            .await;
        let accepted = self.rescore(&corrected, "red-planet").await;
        assert_eq!(
            accepted.status(),
            StatusCode::ACCEPTED,
            "{}",
            accepted.text()
        );
        let published = &self.published;
        within(Duration::from_secs(30), async || {
            let delivery = published.kernel.get_delivery(&published.delivery).await;
            delivery.expect("the delivery").rescoring.is_none()
        })
        .await;
    }

    /// The version of the red planet item an import stores once `replaced`
    /// in its document is `replacement`, as the item and its number.
    pub(crate) async fn version_with(&self, replaced: &str, replacement: &str) -> (String, i64) {
        let files: Vec<(String, Vec<u8>)> = provatia_service_testing::content::files()
            .into_iter()
            .map(|(path, bytes)| {
                if path != RED_PLANET {
                    return (path, bytes);
                }
                let document = String::from_utf8(bytes).expect("the item is UTF-8");
                assert!(document.contains(replaced), "the item holds {replaced}");
                (path, document.replace(replaced, replacement).into_bytes())
            })
            .collect();
        self.version_in(&files, "red-planet").await
    }

    /// The version of the item with the QTI identifier `identifier` that an
    /// import of the package of `files` stores, as the item and its number.
    pub(crate) async fn version_in(
        &self,
        files: &[(String, Vec<u8>)],
        identifier: &str,
    ) -> (String, i64) {
        let imported =
            import_package(&self.published.instance, &self.published.session, files).await;
        assert_eq!(imported.status(), StatusCode::CREATED);
        let imported: Value = imported.json();
        let item = imported["content"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|content| content["qti_identifier"] == identifier)
            .expect("the item");
        (
            item["id"].as_str().expect("an identifier").to_owned(),
            item["version"].as_i64().expect("a version"),
        )
    }

    /// The version of the red planet item whose response processing repeats
    /// a text of 1,600 bytes 65,536 times, past the bound on the work of one
    /// run.
    async fn stopping_version(&self) -> (String, i64) {
        let text = "a".repeat(1_600);
        self.version_with(
            r#"<qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>"#,
            &format!(
                r#"<qti-response-processing><qti-response-condition><qti-response-if><qti-is-null><qti-repeat number-repeats="65536"><qti-base-value base-type="string">{text}</qti-base-value></qti-repeat></qti-is-null><qti-exit-response/></qti-response-if></qti-response-condition></qti-response-processing>"#
            ),
        )
        .await
    }

    /// The answer to the rescoring with `version`, under the idempotency
    /// key `key`.
    pub(crate) async fn rescore(&self, version: &(String, i64), key: &str) -> Answer {
        self.rescore_by(&by_item(version), key).await
    }

    /// The answer to the rescoring with `replacement`, as a request states
    /// it, under the idempotency key `key`.
    pub(crate) async fn rescore_by(&self, replacement: &Value, key: &str) -> Answer {
        self.published
            .instance
            .with_session(
                Method::POST,
                &format!("/v1/examinations/{}/rescoring", self.published.examination),
                &self.administrator,
            )
            .header("Idempotency-Key", key)
            .json(replacement)
            .send_checked()
            .await
    }

    /// Asks for the rescoring with `replacement`, and fails between the
    /// kernel's answer and its own commit.
    pub(crate) async fn rescore_failing_to_commit(&self, replacement: &Value) {
        let database = &self.published.instance.database;
        database.fail_commits_writing("audit_records").await;
        let failed = self.rescore_by(replacement, "red-planet").await;
        assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
        database.allow_commits_writing("audit_records").await;
        assert_eq!(self.recorded().await, (0, 1));
    }

    /// The examination, as an administrator reads it.
    pub(crate) async fn examination(&self) -> Value {
        self.published
            .instance
            .read(
                &format!("/v1/examinations/{}", self.published.examination),
                &self.administrator,
            )
            .await
    }

    /// The result of each attempt, in order of entry.
    pub(crate) async fn results(&self) -> Vec<Value> {
        let listed = self
            .published
            .instance
            .read(
                &format!("/v1/examinations/{}/results", self.published.examination),
                &self.administrator,
            )
            .await;
        let mut results = Vec::new();
        for entry in listed["data"].as_array().expect("the results") {
            let attempt = entry["attempts"][0]["attempt"]
                .as_str()
                .expect("an attempt");
            let path = format!("/v1/attempts/{attempt}/result");
            let instance = &self.published.instance;
            results.push(instance.read(&path, &self.administrator).await);
        }
        results
    }

    /// The rank of each entry, in order.
    pub(crate) async fn ranks(&self) -> Vec<Value> {
        let path = format!("/v1/examinations/{}/results", self.published.examination);
        let listed = self.published.instance.read(&path, &self.administrator);
        let listed = listed.await;
        let entries = listed["data"].as_array().expect("the results");
        entries
            .iter()
            .map(|entry| entry["rank"]["rank"].clone())
            .collect()
    }

    /// The `SCORE` of each attempt, in order of entry, with the number of
    /// its result's revisions.
    pub(crate) async fn scores(&self) -> Vec<(f64, usize)> {
        let results = self.results().await;
        let scores = results.iter().map(|result| {
            let score = &result["outcomes"][0]["value"]["base"]["float"];
            (
                score.as_f64().expect("a SCORE"),
                result["revisions"].as_array().map_or(0, Vec::len),
            )
        });
        scores.collect()
    }

    /// The audit records of rescorings, and the rescorings not settled.
    pub(crate) async fn recorded(&self) -> (i64, i64) {
        sqlx::query_as(
            "SELECT (SELECT count(*) FROM audit_records
                     WHERE action = 'examination.rescore' AND actor = 'staff_member'),
                    (SELECT count(*) FROM rescorings WHERE number IS NULL)",
        )
        .fetch_one(&self.published.instance.database.pool)
        .await
        .expect("the records")
    }

    /// Who is recorded for the act `action` and when, once for each time; and
    /// who first asked for each rescoring and when.
    pub(crate) async fn recorded_and_asked(
        &self,
        action: &str,
    ) -> [Vec<(Uuid, OffsetDateTime)>; 2] {
        let pool = &self.published.instance.database.pool;
        let recorded = sqlx::query_as(
            "SELECT DISTINCT actor_id, recorded_at FROM audit_records WHERE action = $1
             ORDER BY recorded_at",
        );
        let recorded = recorded.bind(action).fetch_all(pool).await;
        let asked = sqlx::query_as(
            "SELECT actor_id, date_trunc('milliseconds', asked_at) FROM rescorings ORDER BY asked_at",
        );
        let asked = asked.fetch_all(pool).await;
        [
            recorded.expect("the audit trail"),
            asked.expect("the rescorings"),
        ]
    }

    /// Makes each rescoring left unsettled one asked for long enough ago
    /// for the queue to settle it, which no test may wait for.
    async fn make_due(&self) {
        sqlx::query("UPDATE rescorings SET last_asked_at = last_asked_at - interval '5 minutes'")
            .execute(&self.published.instance.database.pool)
            .await
            .expect("the rescorings asked for earlier");
    }

    /// Settles the rescorings left unsettled, as the queue does once they
    /// are due.
    pub(crate) async fn settle(&self) {
        self.make_due().await;
        self.settle_due().await;
    }

    /// Settles the rescorings that are due.
    async fn settle_due(&self) {
        rescorings::settle_each(&self.published.tenant().await)
            .await
            .expect("the rescorings are settled");
    }
}

/// The states of the `examination.rescored` events of `published`, whose actor
/// is the assessment platform.
pub(crate) async fn rescored_events(published: &Published) -> Vec<Value> {
    sqlx::query_scalar(
        "SELECT state::jsonb FROM events
         WHERE type = 'examination.rescored' AND actor = 'assessment_platform'",
    )
    .fetch_all(&published.instance.database.pool)
    .await
    .expect("the events")
}

/// The version `version` of the item `item` as a request to rescore states it.
fn by_item((item, version): &(String, i64)) -> Value {
    json!({ "item": item, "version": version, "reason": "Wrong key" })
}

/// The package of a test of one adaptive item, whose answer `B` earns
/// `worth` less half a point for each try before it that was wrong.
fn penalised(worth: u32) -> Vec<(String, Vec<u8>)> {
    let item = format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="penalised" title="Planets" adaptive="true" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-outcome-declaration identifier="PENALTY" cardinality="single" base-type="float"/>
  <qti-item-body>
    <qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
      <qti-simple-choice identifier="A">Venus</qti-simple-choice>
      <qti-simple-choice identifier="B">Mars</qti-simple-choice>
    </qti-choice-interaction>
  </qti-item-body>
  <qti-response-processing>
    <qti-response-condition>
      <qti-response-if>
        <qti-match><qti-variable identifier="RESPONSE"/><qti-base-value base-type="identifier">B</qti-base-value></qti-match>
        <qti-set-outcome-value identifier="SCORE"><qti-subtract><qti-base-value base-type="float">{worth}</qti-base-value><qti-variable identifier="PENALTY"/></qti-subtract></qti-set-outcome-value>
        <qti-set-outcome-value identifier="completionStatus"><qti-base-value base-type="identifier">completed</qti-base-value></qti-set-outcome-value>
      </qti-response-if>
      <qti-response-else>
        <qti-set-outcome-value identifier="PENALTY"><qti-sum><qti-variable identifier="PENALTY"/><qti-base-value base-type="float">0.5</qti-base-value></qti-sum></qti-set-outcome-value>
      </qti-response-else>
    </qti-response-condition>
  </qti-response-processing>
</qti-assessment-item>"#
    );
    package_of("planets", &[("items/penalised.xml".to_owned(), item)])
}

/// Has the candidate of `entry` try the one item of `published` with each of
/// `choices`, and end the attempt; their entry token, and the attempt.
async fn try_with(published: &Published, entry: EntryId, choices: &[&str]) -> (String, String) {
    let entry_token = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    let (token, attempt) = taken_attempt(published, &entry_token).await;
    for choice in choices {
        let response = json!({ "base": { "identifier": choice } });
        respond(&token, &attempt, "I1", &response).await;
        let item = provatia_kernel_testing::move_to_item(&token, &attempt, "I1").await;
        provatia_kernel_testing::send_as_candidate(
            &token,
            Method::POST,
            &["v1", "attempts", &attempt, "items", "I1", "submission"],
            Some(json!({ "save": Uuid::now_v7(), "revision": item["revision"] })),
        )
        .await;
    }
    end(&token, &attempt).await;
    (entry_token, attempt)
}

/// An examination of [`penalised`] worth 1 point, closed, and its entries:
/// one whose candidate answered wrong and then right, one whose candidate
/// answered right at once, and one as the first that cancelled its result.
async fn tried() -> (Rescored, [EntryId; 3]) {
    let mut members = open_window();
    members["candidates_read"] = json!("score");
    members["candidates_may_cancel"] = json!(true);
    let published = Published::by_administrator((&penalised(1), 3), &members).await;
    let entries = [0, 1, 2].map(|position| published.codes[position].0);
    let [twice, once, cancelled] = entries;
    try_with(&published, twice, &["A", "B"]).await;
    try_with(&published, once, &["B"]).await;
    let (token, attempt) = try_with(&published, cancelled, &["A", "B"]).await;
    published.completed(3).await;
    let cancel = published.choose(&token, &attempt, "cancelled").await;
    assert_eq!(cancel.status(), StatusCode::OK, "{}", cancel.text());
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let administrator = published.session.clone();
    let rescored = Rescored {
        published,
        administrator,
    };
    (rescored, entries)
}

/// Rescores the examination of `published` with a version of its essay
/// whose greatest score is `maximum`, as [`rescore_with`] does.
pub(crate) async fn rescore_essay(published: &Published, administrator: &str, maximum: u32) {
    let files = essay_worth(maximum);
    // The test counts the points of its items.
    rescore_with(published, administrator, &files, "examination-mars").await;
}

/// Checks that nothing in `changes`, what a rescoring changed, has changed
/// again since.
pub(crate) fn stand_as_listed(changes: &Value) {
    for change in changes["data"].as_array().expect("the changes") {
        assert_eq!(change["changed_since"], false, "{change}");
    }
}

/// Rescores the examination of `published` with the version of the item, or
/// of the test, with the QTI identifier `identifier` that an import of the
/// package of `files` stores, and waits until the examination reports that it
/// has ended.
pub(crate) async fn rescore_with(
    published: &Published,
    administrator: &str,
    files: &[(String, Vec<u8>)],
    identifier: &str,
) {
    let request = replacement(published, files, identifier).await;
    rescore(published, administrator, &request).await;
}

/// The request that rescores with the content that `files` hold under the
/// QTI identifier `identifier`, once it is imported.
pub(crate) async fn replacement(
    published: &Published,
    files: &[(String, Vec<u8>)],
    identifier: &str,
) -> Value {
    let imported: Value = import_package(&published.instance, &published.session, files)
        .await
        .json();
    let content = imported["content"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|content| content["qti_identifier"] == identifier)
        .expect("the content");
    let version = &content["version"];
    if content["kind"] == "test" {
        json!({ "test_version": version, "reason": "Wrong table" })
    } else {
        json!({ "item": content["id"], "version": version, "reason": "Wrong key" })
    }
}

/// Rescores the examination of `published` as `request` says, and waits until
/// it reports that the rescoring has ended.
pub(crate) async fn rescore(published: &Published, administrator: &str, request: &Value) {
    let rescored = published
        .instance
        .post(
            &format!("/v1/examinations/{}/rescoring", published.examination),
            administrator,
            request,
        )
        .await;
    assert_eq!(
        rescored.status(),
        StatusCode::ACCEPTED,
        "{}",
        rescored.text()
    );
    let path = format!("/v1/examinations/{}", published.examination);
    within(Duration::from_secs(30), || async {
        let examination = published.instance.read(&path, administrator).await;
        examination.get("rescoring").is_none()
    })
    .await;
}

/// Rescores the examination of `published`, whose kernel `proxy` stands for,
/// with the test that `files` hold, and returns once the kernel has, with the
/// read of its event log that the proxy holds back: what the platform knows of
/// the rescoring until that is released is that it was asked for.
pub(crate) async fn rescored_unread(
    proxy: &RecordingProxy,
    published: &Published,
    files: &[(String, Vec<u8>)],
) -> Held {
    let administrator = published
        .staff_session("eka@example.org", &[Role::Administrator])
        .await;
    let request = replacement(published, files, "examination-mars").await;
    let page = hold_next_page(proxy).await;
    // Ends the read that waits, so that the next is held back.
    attempt_of_no_entry(published).await;
    page.arrived().await;
    let path = format!("/v1/examinations/{}/rescoring", published.examination);
    let asked = published.instance.post(&path, &administrator, &request);
    let asked = asked.await;
    assert_eq!(asked.status(), StatusCode::ACCEPTED, "{}", asked.text());
    let attempt = the_attempt(published).await;
    let result = published.kernel.get_result_scores(&attempt).await;
    let delivery = result.expect("the result").delivery;
    within(Duration::from_secs(30), || async {
        let held = published.kernel.get_delivery(&delivery).await;
        held.expect("the delivery").rescoring.is_none()
    })
    .await;
    page
}

/// The score of the only essay, as the kernel holds it.
async fn essay_score(published: &Published) -> Option<f64> {
    let essay = published
        .kernel
        .get_result_item(&the_attempt(published).await, "ESSAY", RoleView::Scorer)
        .await
        .expect("the essay");
    essay
        .outcomes
        .iter()
        .find(|(outcome, _)| outcome.as_str() == "SCORE")
        .and_then(|(_, score)| score.number())
}

/// Two instances read the kernel's event of the end, of which nothing but the
/// position each read it after says that it is applied.
///
/// platform/rescoring#Wrong answer key
/// platform/rescoring#Replacements listed
/// platform/rescoring#Examination never rescored
/// platform/rescoring#Rescoring ended
/// platform/events#Corrected key that decides one of two results
/// platform/operations#Event read twice
#[tokio::test]
async fn a_corrected_answer_key_changes_each_score_it_decides_and_ends_with_one_event() {
    let rescored = Rescored::new().await;
    let second_instance = LateFollower::start(&rescored.published.instance).await;
    let released = rescored
        .published
        .release(&rescored.administrator, None)
        .await;
    assert_eq!(released.status(), StatusCode::OK);
    let before = rescored.examination().await;
    assert_eq!(before["replacements"], json!([]));
    assert!(before.get("rescoring").is_none(), "{before}");
    assert_eq!(rescored.scores().await, [(0.0, 1), (0.0, 1)]);
    let corrected = rescored
        .version_with("ChoiceB</qti-value>", "ChoiceA</qti-value>")
        .await;

    let accepted = rescored.rescore(&corrected, "red-planet").await;

    assert_eq!(accepted.status(), StatusCode::ACCEPTED);
    let replacements = json!([{
        "item": corrected.0,
        "title": "Red planet",
        "qti_identifier": "red-planet",
        "version": corrected.1,
    }]);
    assert_eq!(accepted.json::<Value>()["replacements"], replacements);
    within(Duration::from_secs(30), async || {
        // The events are read before the progress, so that one recorded
        // while attempts remain is seen.
        let ended = rescored_events(&rescored.published).await;
        let progress = rescored.examination().await["rescoring"].clone();
        if progress["attempts_remaining"]
            .as_u64()
            .is_some_and(|left| left > 0)
        {
            assert_eq!(ended, Vec::<Value>::new(), "{progress}");
        }
        !ended.is_empty()
    })
    .await;
    let [ended] = &rescored_events(&rescored.published).await[..] else {
        panic!("one event says that the rescoring has ended");
    };
    assert_eq!(ended["state"], "closed");
    assert_eq!(ended["replacements"], replacements);
    let after = rescored.examination().await;
    assert_eq!(after["replacements"], replacements);
    assert!(after.get("rescoring").is_none(), "{after}");
    assert_eq!(
        rescored.scores().await,
        [(1.0, 2), (0.0, 2)],
        "each result names the key that scored it"
    );
    let (_, token) = rescored
        .published
        .entered(rescored.published.codes[0].0)
        .await;
    let read: Value = rescored
        .published
        .as_candidate(Method::GET, "/v1/entry/results", &token)
        .await
        .json();
    assert_eq!(
        read["results"][0]["outcomes"][0]["value"],
        json!({ "base": { "float": 1.0 } })
    );
    assert_eq!(rescored.recorded().await, (1, 0));
    second_instance.read().await;
    assert_eq!(rescored_events(&rescored.published).await.len(), 1);
    assert_eq!(
        rescored.published.told_of_results().await,
        [
            json!(["result.finalized", 1, 1]),
            json!(["result.finalized", 2, 1]),
            json!(["result.revised", 1, 2]),
        ]
    );
}

/// platform/rescoring#Item tried more than once
/// platform/rescoring#Item scored again by a later rescoring
/// platform/rescoring#Results with a score left counted and found
#[tokio::test]
async fn a_score_that_a_rescoring_left_is_named_counted_and_found_until_a_later_one_replaces_it() {
    let (rescored, [twice, once, cancelled]) = tried().await;
    let examination = format!("/v1/examinations/{}", rescored.published.examination);
    let get = async |path: &str| {
        rescored
            .published
            .instance
            .read(path, &rescored.administrator)
            .await
    };
    // The entries a list holds, each with whether its attempt says that a
    // score was left, its one item's score, and what the item says.
    let results = async |filter: &str| {
        let mut results = Vec::new();
        let listed = get(&format!("{examination}/results{filter}")).await;
        for entry in listed["data"].as_array().expect("the results") {
            let attempt = &entry["attempts"][0];
            let path = attempt["attempt"].as_str().expect("an attempt");
            let result = get(&format!("/v1/attempts/{path}/result")).await;
            let item = &result["items"][0];
            results.push(json!([
                entry["entry"],
                attempt["not_rescored"],
                item["outcomes"]["SCORE"]["base"]["float"],
                item["not_rescored"],
            ]));
        }
        results
    };
    let counted = async || get(&format!("{examination}/release")).await["not_rescored"].clone();
    let rescore = async |files: Vec<(String, Vec<u8>)>, key: &str, ended: usize| {
        let version = rescored.version_in(&files, "penalised").await;
        let accepted = rescored.rescore(&version, key).await;
        assert_eq!(
            accepted.status(),
            StatusCode::ACCEPTED,
            "{}",
            accepted.text()
        );
        within(Duration::from_secs(30), async || {
            rescored_events(&rescored.published).await.len() == ended
        })
        .await;
        version.1
    };
    assert_eq!(
        results("").await,
        [
            json!([twice, false, 0.5, null]),
            json!([once, false, 1.0, null]),
            json!([cancelled, false, 0.5, null]),
        ]
    );
    assert_eq!(counted().await, 0);

    let version = rescore(penalised(2), "worth-2", 1).await;

    let left = json!({ "version": version, "reason": "tried_more_than_once" });
    let [kept, scored, not_counted] = [
        json!([twice, true, 0.5, left]),
        json!([once, false, 2.0, null]),
        json!([cancelled, true, 0.5, left]),
    ];
    assert_eq!(
        results("").await,
        [kept.clone(), scored.clone(), not_counted.clone()]
    );
    assert_eq!(results("?not_rescored=true").await, [kept]);
    assert_eq!(results("?not_rescored=false").await, [scored, not_counted]);
    assert_eq!(counted().await, 1);
    let refused = rescored
        .published
        .instance
        .get(
            &format!("{examination}/results?not_rescored=some"),
            &rescored.administrator,
        )
        .await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        refused.json::<Value>()["errors"][0]["field"],
        "not_rescored"
    );

    let last_try_alone = penalised(3)
        .into_iter()
        .map(|(path, bytes)| {
            let document = String::from_utf8(bytes).expect("the file is UTF-8");
            let plain = document.replace(r#"adaptive="true""#, r#"adaptive="false""#);
            (path, plain.into_bytes())
        })
        .collect();
    rescore(last_try_alone, "worth-3", 2).await;

    assert_eq!(
        results("").await,
        [
            json!([twice, false, 3.0, null]),
            json!([once, false, 3.0, null]),
            json!([cancelled, false, 3.0, null]),
        ]
    );
    assert_eq!(results("?not_rescored=true").await, [] as [Value; 0]);
    assert_eq!(counted().await, 0);
}

/// platform/rescoring#Item the version shows otherwise
#[tokio::test]
async fn a_score_left_since_the_version_shows_another_number_is_named_with_the_reason() {
    let printing = |value: &str| {
        let item = format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="moons" title="Moons" adaptive="false" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier">
    <qti-correct-response><qti-value>A</qti-value></qti-correct-response>
  </qti-response-declaration>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-template-declaration identifier="MOONS" cardinality="single" base-type="integer"/>
  <qti-template-processing>
    <qti-set-template-value identifier="MOONS">{value}</qti-set-template-value>
  </qti-template-processing>
  <qti-item-body>
    <p>A planet has <qti-printed-variable identifier="MOONS"/> moons.</p>
    <qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
      <qti-simple-choice identifier="A">Venus</qti-simple-choice>
      <qti-simple-choice identifier="B">Mars</qti-simple-choice>
    </qti-choice-interaction>
  </qti-item-body>
  <qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>
</qti-assessment-item>"#
        );
        package_of("planets", &[("items/moons.xml".to_owned(), item)])
    };
    let drawn = printing(r#"<qti-random-integer min="1" max="9"/>"#);
    let published = Published::by_administrator((&drawn, 1), &open_window()).await;
    let (_, attempt) = try_with(&published, published.codes[0].0, &["A"]).await;
    published.completed(1).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let administrator = published.session.clone();
    let rescored = Rescored {
        published,
        administrator,
    };
    let other = printing(r#"<qti-base-value base-type="integer">10</qti-base-value>"#);
    let version = rescored.version_in(&other, "moons").await;

    let accepted = rescored.rescore(&version, "moons").await;

    assert_eq!(
        accepted.status(),
        StatusCode::ACCEPTED,
        "{}",
        accepted.text()
    );
    within(Duration::from_secs(30), async || {
        !rescored_events(&rescored.published).await.is_empty()
    })
    .await;
    let result = rescored
        .published
        .instance
        .read(
            &format!("/v1/attempts/{attempt}/result"),
            &rescored.administrator,
        )
        .await;
    let item = &result["items"][0];
    assert_eq!(
        (&item["outcomes"]["SCORE"], &item["not_rescored"]),
        (
            &json!({ "base": { "float": 1.0 } }),
            &json!({ "version": version.1, "reason": "shown_otherwise" })
        )
    );
}

/// The points of the question on moons, as outcome processing reads them.
const MOONS_OF_ITEM: &str = r#"<qti-variable identifier="MOONS.SCORE"/>"#;

/// The package of `files`, whose test gives its candidates `points`, an
/// expression, as those of the question on moons.
fn with_moons(files: &[(String, Vec<u8>)], points: &str) -> Vec<(String, Vec<u8>)> {
    let score = r#"<qti-outcome-declaration identifier="SCORE""#;
    let processing = "<qti-outcome-processing>";
    let declared = r#"<qti-outcome-declaration identifier="MOONS_SCORE" view="candidate" cardinality="single" base-type="float"/>"#;
    let set = format!(
        r#"<qti-set-outcome-value identifier="MOONS_SCORE">{points}</qti-set-outcome-value>"#
    );
    with_test(files, |test| {
        test.replacen(score, &format!("{declared}{score}"), 1)
            .replacen(processing, &format!("{processing}{set}"), 1)
    })
}

/// platform/rescoring#Result that awaits its mark
#[tokio::test]
async fn a_score_that_changed_beside_an_unmarked_essay_is_listed() {
    let package = with_moons(&essay_package(), MOONS_OF_ITEM);
    let published = essays_written(1, &package, &json!({ "markers": 1 })).await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;

    let given = r#"<qti-base-value base-type="float">1</qti-base-value>"#;
    let given = with_moons(&essay_package(), given);
    rescore_with(&published, &administrator, &given, "examination-mars").await;

    let path = format!(
        "/v1/examinations/{}/rescoring/changes",
        published.examination
    );
    let changes = published.instance.read(&path, &administrator).await;
    stand_as_listed(&changes);
    let points = |points: f64| json!({ "base": { "float": points } });
    assert_eq!(
        changes["data"][0]["scores"],
        json!([{
            "identifier": "MOONS_SCORE",
            "label": "MOONS_SCORE",
            "before": points(0.0),
            "after": points(1.0),
        }]),
        "{changes}"
    );
}

/// platform/rescoring#Mark outside the range of the new version
#[tokio::test]
async fn a_score_that_rests_on_no_mark_let_go_is_not_said_to_be_gone() {
    let marking = json!({ "markers": 1 });
    let package = with_moons(&essay_package(), MOONS_OF_ITEM);
    let published = essays_written(1, &package, &marking).await;
    let marker = published
        .staff_session("ani@example.org", &[Role::Marker])
        .await;
    take_and_mark(&published, &marker, &json!(5)).await;
    published.final_results(1).await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;

    let narrower = with_moons(&essay_worth(4), MOONS_OF_ITEM);
    rescore_with(&published, &administrator, &narrower, "examination-mars").await;

    let path = format!(
        "/v1/examinations/{}/rescoring/changes",
        published.examination
    );
    let changes = published.instance.read(&path, &administrator).await;
    stand_as_listed(&changes);
    let points = |points: f64| json!({ "base": { "float": points } });
    assert_eq!(
        changes["data"][0]["scores"],
        json!([
            { "identifier": "SCORE", "before": points(5.0) },
            {
                "identifier": "MOONS_SCORE",
                "label": "MOONS_SCORE",
                "before": points(0.0),
                "after": points(0.0),
            },
        ]),
        "{changes}"
    );
}

/// platform/rescoring#Mark on its way as a rescoring is asked for
/// platform/rescoring#Adjudication that lasts through a rescoring
#[tokio::test]
async fn a_result_whose_mark_awaits_an_adjudication_is_compared_by_the_mark_it_has() {
    let proxy = RecordingProxy::start().await;
    let package = with_moons(&essay_package(), MOONS_OF_ITEM);
    let marking = json!({ "markers": 2, "tolerance": 1, "resolution": "higher" });
    let published = essays_written_through(proxy.url().as_str(), (&package, 2), &marking).await;
    let ani = published
        .staff_session("ani@example.org", &[Role::Marker])
        .await;
    let budi = published
        .staff_session("budi@example.org", &[Role::Marker])
        .await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let mut responses = Vec::new();
    for marker in [&ani, &ani, &budi, &budi] {
        let given: Value = take_and_mark(&published, marker, &json!(4)).await.json();
        responses.push(given["response"].as_str().expect("a response").to_owned());
    }
    published.final_results(2).await;
    let given = r#"<qti-base-value base-type="float">1</qti-base-value>"#;
    let given = with_moons(&essay_package(), given);
    let request = replacement(&published, &given, "examination-mars").await;
    let reopen = async |response: &str| {
        let mark = json!({ "SCORE": 1 });
        let changed = published.change_mark(&ani, response, &mark).await;
        assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    };

    let path = format!("/v1/examinations/{}", published.examination);
    reopen(&responses[0]).await;
    let end = hold_next_page(&proxy).await;
    tokio::join!(rescore(&published, &administrator, &request), async {
        within(Duration::from_secs(30), || async {
            let examination = published.instance.read(&path, &administrator).await;
            examination.get("rescoring").is_some()
        })
        .await;
        reopen(&responses[1]).await;
        end.release();
    });

    let awaiting: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM responses WHERE scored AND state = 'awaiting_adjudication'",
    )
    .fetch_one(&published.instance.database.pool)
    .await
    .expect("the responses");
    assert_eq!(awaiting, 2);
    let changes = published
        .instance
        .read(&format!("{path}/rescoring/changes"), &administrator)
        .await;
    stand_as_listed(&changes);
    let points = |points: f64| json!({ "base": { "float": points } });
    let scores = json!([
        { "identifier": "SCORE", "before": points(4.0), "after": points(4.0) },
        {
            "identifier": "MOONS_SCORE",
            "label": "MOONS_SCORE",
            "before": points(0.0),
            "after": points(1.0),
        },
    ]);
    let listed = changes["data"].as_array().expect("the changes");
    let listed: Vec<&Value> = listed.iter().map(|change| &change["scores"]).collect();
    assert_eq!(listed, [&scores, &scores], "{changes}");
}

/// platform/rescoring#One of two marks let go
#[tokio::test]
async fn a_score_that_rests_on_the_mark_left_of_two_is_not_said_to_be_gone() {
    let package = essay_scored_for(&["STYLE".to_owned()]);
    let published = essays_written(1, &package, &json!({ "markers": 1 })).await;
    let marker = published
        .staff_session("ani@example.org", &[Role::Marker])
        .await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let taken: Value = published.take(&marker).await.json();
    let response = taken["id"].as_str().expect("a response");
    let marks = json!({ "SCORE": 4, "STYLE": 5 });
    let given = published.mark(&marker, response, &marks).await;
    assert_eq!(given.status(), StatusCode::CREATED, "{}", given.text());
    published.final_results(1).await;

    let given = r#"<qti-base-value base-type="float">1</qti-base-value>"#;
    let narrower = with_document(&package, "items/essay.xml", |essay| {
        essay.replacen(r#"normal-maximum="5""#, r#"normal-maximum="4""#, 1)
    });
    let narrower = with_moons(&narrower, given);
    rescore_with(&published, &administrator, &narrower, "examination-mars").await;

    let path = format!(
        "/v1/examinations/{}/rescoring/changes",
        published.examination
    );
    let changes = published.instance.read(&path, &administrator).await;
    stand_as_listed(&changes);
    let points = |points: f64| json!({ "base": { "float": points } });
    assert_eq!(
        changes["data"][0]["scores"],
        json!([
            { "identifier": "SCORE", "before": points(4.0), "after": points(4.0) },
            { "identifier": "MOONS_SCORE", "label": "MOONS_SCORE", "after": points(1.0) },
        ]),
        "{changes}"
    );
}

/// platform/rescoring#Final result that awaits its score again
#[tokio::test]
async fn a_result_whose_rescoring_stops_has_no_rank_and_no_release_until_a_later_one_scores_it() {
    let rescored = Rescored::new().await;
    let published = &rescored.published;
    published.final_results(2).await;
    let rank = json!({ "rank": { "outcomes": ["SCORE"], "shown_to_candidates": false } });
    let changed = published.change(&rank).await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    let answered = published.codes[0].0;
    // Where the result of the candidate who answered stands, and its rank.
    let standing = async |ended: usize| {
        within(Duration::from_secs(30), async || {
            rescored_events(&rescored.published).await.len() == ended
        })
        .await;
        published.compute_ranks().await;
        let listed = published
            .instance
            .read(
                &format!("/v1/examinations/{}/results", published.examination),
                &rescored.administrator,
            )
            .await;
        let entry = listed["data"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|entry| entry["entry"] == json!(answered))
            .expect("the entry");
        (
            entry["attempts"][0]["status"].clone(),
            entry["rank"]["rank"].clone(),
        )
    };
    assert_eq!(standing(0).await, (json!("final"), json!(1)));

    let stopping = rescored.stopping_version().await;
    let accepted = rescored.rescore(&stopping, "stopping").await;

    assert_eq!(accepted.status(), StatusCode::ACCEPTED);
    assert_eq!(standing(1).await, (json!("awaiting_marking"), Value::Null));
    let refused = published
        .release(&rescored.administrator, Some(&[answered]))
        .await;
    assert_eq!(refused.status(), StatusCode::CONFLICT, "{}", refused.text());
    assert_eq!(refused.json::<Value>()["code"], "result_not_final");

    let ending = rescored
        .version_with("ChoiceB</qti-value>", "ChoiceA</qti-value>")
        .await;
    let accepted = rescored.rescore(&ending, "ending").await;
    assert_eq!(accepted.status(), StatusCode::ACCEPTED);
    assert_eq!(standing(2).await, (json!("final"), json!(1)));
    let released = published
        .release(&rescored.administrator, Some(&[answered]))
        .await;
    assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
}

/// platform/score-board#Result that awaits its score again
#[tokio::test]
async fn a_board_counts_a_result_whose_rescoring_stops_among_those_that_await_a_mark() {
    let files = provatia_service_testing::content::files();
    let published = Published::by_administrator((&files, 1), &with_board()).await;
    let rescored = Rescored {
        administrator: published.session.clone(),
        published,
    };
    let published = &rescored.published;
    let (token, attempt) = started(published, 0).await;
    answer(&token, &attempt, "I1", "ChoiceB").await;
    end(&token, &attempt).await;
    let shows = async |awaiting: u64, value: Value| {
        board_once(&published.instance, &published.examination, |read| {
            read["awaiting_score"] == awaiting && read["rows"][0]["values"][0] == value
        })
        .await;
    };
    shows(0, json!({ "base": { "float": 1.0 } })).await;

    let stopping = rescored.stopping_version().await;
    let accepted = rescored.rescore(&stopping, "stopping").await;

    assert_eq!(accepted.status(), StatusCode::ACCEPTED);
    within(Duration::from_secs(30), async || {
        !rescored_events(published).await.is_empty()
    })
    .await;
    shows(1, Value::Null).await;
}

/// The first entry, whose choice the corrected key makes right, is released
/// before the rescoring, and the second not.
///
/// platform/rescoring#Results read while a rescoring goes on
/// platform/rescoring#Release while a rescoring goes on
#[tokio::test]
async fn no_result_counts_until_what_a_rescoring_changed_is_taken_in() {
    let mut members = open_window();
    members["rank"] = json!({ "outcomes": ["SCORE"], "shown_to_candidates": true });
    let (rescored, _proxy, page) = Rescored::untold(&members).await;
    let (published, administrator) = (&rescored.published, &rescored.administrator);
    published.final_results(2).await;
    let [first, second] = [0, 1].map(|position| published.codes[position].0);
    let released = published.release(administrator, Some(&[first])).await;
    assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
    published.compute_ranks().await;
    let (_, token) = published.entered(first).await;
    let read = async || {
        let (_, read) = as_candidate(published, "/v1/entry/results", &token).await;
        read
    };
    let before = read().await;
    assert_eq!(before["rank"]["rank"], 1, "{before}");

    rescored.correct_in_the_kernel().await;

    let meanwhile = read().await;
    let mut results = rescored.results().await;
    results.push(meanwhile["results"][0].clone());
    for result in &results {
        assert_eq!(result["status"], "awaiting_rescoring", "{result}");
        assert!(result["outcomes"][0].get("value").is_none(), "{result}");
        for item in result["items"].as_array().into_iter().flatten() {
            assert_eq!(item["outcomes"], json!({}), "{result}");
        }
    }
    assert_eq!(rescored.ranks().await, [Value::Null, Value::Null]);
    assert!(meanwhile.get("rank").is_none(), "{meanwhile}");
    assert_eq!(meanwhile["rank_to_come"], true);
    let path = format!("/v1/examinations/{}/release", published.examination);
    let counts = published.instance.read(&path, administrator).await;
    assert_eq!(
        json!([
            counts["releasable"],
            counts["not_final"],
            counts["released"]
        ]),
        json!([0, 1, 1])
    );
    let of_all = published.release(administrator, None).await;
    assert_eq!(
        of_all.json_with(StatusCode::OK),
        json!({
            "released": [first],
            "not_released": [{ "entry": second, "reason": "result_not_final" }],
        })
    );
    let named = published.release(administrator, Some(&[second])).await;
    assert_eq!(named.status(), StatusCode::CONFLICT, "{}", named.text());
    assert_eq!(named.json::<Value>()["code"], "result_not_final");

    page.release();
    within(Duration::from_secs(30), async || {
        !rescored_events(published).await.is_empty()
    })
    .await;

    assert_eq!(rescored.scores().await, [(1.0, 2), (0.0, 2)]);
    let after = read().await;
    assert_eq!(after["results"][0]["status"], "final", "{after}");
    let named = published.release(administrator, Some(&[second])).await;
    assert_eq!(named.status(), StatusCode::OK, "{}", named.text());
}

/// The candidate's answer is right by the wrong key alone. The second entry's
/// attempt ends the read of the event log that waits, so that the next is held
/// back.
///
/// platform/results-release#Choice while a rescoring goes on
/// platform/results-release#Close while a rescoring goes on
#[tokio::test]
async fn a_result_kept_at_the_close_during_a_rescoring_has_a_score_and_a_report_once_that_ends() {
    let mut members = cancelling("at_completion");
    members["admitted_by"] = json!("automatic");
    members["score_reports"] = json!(true);
    let proxy = RecordingProxy::start().await;
    let instance = Unserved::new(proxy.url().as_str()).await;
    let content = (&provatia_service_testing::content::files()[..], 2);
    let published = Published::as_staff(instance, content, &members, &[Role::Administrator]).await;
    let (entry_token, attempt) = score_board::ended(&published, 0, true).await;
    let (token, of_other) = started(&published, 1).await;
    let page = hold_next_page(&proxy).await;
    end(&token, &of_other).await;
    page.arrived().await;
    let rescored = Rescored {
        administrator: published.session.clone(),
        published,
    };
    let published = &rescored.published;

    rescored.correct_in_the_kernel().await;

    let (status, offered) = as_candidate(published, "/v1/entry/choice", &entry_token).await;
    assert_eq!(status, StatusCode::OK, "{offered}");
    assert_eq!(offered["status"], "awaiting_rescoring", "{offered}");
    let (status, refused) = choose(published, &entry_token, &attempt, "cancelled").await;
    assert_eq!(
        (status, &refused["code"]),
        (StatusCode::CONFLICT, &json!("rescoring_in_progress"))
    );
    assert_eq!(published.close().await.status(), StatusCode::OK);
    release_at_close(published).await;
    let read = async || {
        let (status, read) = as_candidate(published, "/v1/entry/results", &entry_token).await;
        assert_eq!(status, StatusCode::OK, "{read}");
        read["results"][0].clone()
    };
    let meanwhile = read().await;
    assert_eq!(meanwhile["status"], "awaiting_rescoring", "{meanwhile}");
    assert!(
        meanwhile["outcomes"][0].get("value").is_none(),
        "{meanwhile}"
    );
    assert_eq!(meanwhile["report_absence"], "pending", "{meanwhile}");
    let reports = listed(published, &rescored.administrator).await;
    assert!(
        reports.iter().all(|(_, reports)| *reports == json!([])),
        "{reports:?}"
    );

    page.release();
    let number = issued(published, &rescored.administrator, published.codes[0].0).await;

    let (_, looked_up) = look_up(published, &number).await;
    let score = &looked_up["outcomes"][0]["value"]["base"]["float"];
    assert_eq!(score, 0.0, "{looked_up}");
    all_checked(published).await;
    let after = read().await;
    assert_eq!(after["status"], "final", "{after}");
    assert_eq!(after["report_number"], number, "{after}");
}

/// The planets examination whose candidate, who may cancel their result, ended
/// the attempt with an answer that the corrected key alone makes right, with
/// the entry token and the attempt, and the kernel at `kernel_url`.
pub(crate) async fn wrong_by_the_key(kernel_url: &str) -> (Rescored, String, String) {
    let content = (&provatia_service_testing::content::files()[..], 1);
    let (members, roles) = (cancelling("at_completion"), [Role::Administrator]);
    let instance = Unserved::new(kernel_url).await;
    let published = Published::as_staff(instance, content, &members, &roles).await;
    let (entry_token, token, attempt) = release_at_completion::started(&published, 0).await;
    answer(&token, &attempt, "I1", "ChoiceA").await;
    end(&token, &attempt).await;
    published.completed(1).await;
    let administrator = published.session.clone();
    let rescored = Rescored {
        published,
        administrator,
    };
    (rescored, entry_token, attempt)
}

/// A rescoring that takes the point of the cancelled result again says so.
///
/// platform/results-release#Score corrected since it was read
/// platform/rescoring#Cancelled result
#[tokio::test]
async fn a_result_is_cancelled_on_the_score_its_candidate_read_and_on_no_earlier_one() {
    let kernel_url = provatia_kernel_testing::kernel_url();
    let (rescored, entry_token, attempt) = wrong_by_the_key(kernel_url.as_str()).await;
    let published = &rescored.published;
    let read = async || {
        let read = published
            .as_candidate(Method::GET, "/v1/entry/choice", &entry_token)
            .await;
        let score = read.json::<Value>()["outcomes"][0]["value"]["base"]["float"].clone();
        (read.tag().expect("a tag").to_owned(), score)
    };
    let (by_the_wrong_key, score) = read().await;
    assert_eq!(score, 0.0);

    rescored.correct_in_the_kernel().await;
    within(Duration::from_secs(30), async || {
        !rescored_events(published).await.is_empty()
    })
    .await;

    let of = (entry_token.as_str(), attempt.as_str());
    for (tag, status, code) in [
        (Some(&*by_the_wrong_key), 412, "precondition_failed"),
        (None, 428, "precondition_required"),
    ] {
        let refused = published.choose_tagged(of, tag, "cancelled").await;
        assert_eq!(refused.status(), status, "{}", refused.text());
        assert_eq!(refused.json::<Value>()["code"], code);
    }
    let (corrected, score) = read().await;
    assert_eq!(score, 1.0);
    let cancelled = published.choose_tagged(of, Some(&corrected), "cancelled");
    cancelled.await.json_with(StatusCode::OK);

    let wrong_again = rescored.version_with("ChoiceB</qti-value>", "ChoiceC</qti-value>");
    let accepted = rescored.rescore(&wrong_again.await, "wrong-again").await;
    accepted.json_with(StatusCode::ACCEPTED);
    within(Duration::from_secs(30), async || {
        rescored_events(published).await.len() == 2
    })
    .await;

    let path = format!(
        "/v1/examinations/{}/rescoring/changes",
        published.examination
    );
    let changes = published.instance.read(&path, &rescored.administrator);
    let changes = changes.await["data"].clone();
    let [change] = changes.as_array().expect("the changes").as_slice() else {
        panic!("one result changed: {changes}");
    };
    assert_eq!(change["cancelled"], true, "{change}");
    let score = &change["scores"][0];
    let values = [&score["before"], &score["after"]].map(|value| &value["base"]["float"]);
    assert_eq!(values, [&json!(1.0), &json!(0.0)], "{change}");
}

/// The first correction gives the point, and the second takes it again.
///
/// platform/results-release#Cancelled on a score that a wrong key gave
/// platform/results-release#Cancelled again
/// platform/events#Result cancelled by its candidate
/// platform/events#Cancelled result kept after all
#[tokio::test]
async fn a_result_cancelled_on_a_score_that_is_corrected_after_the_close_is_kept_after_all() {
    let kernel_url = provatia_kernel_testing::kernel_url();
    let (rescored, entry_token, attempt) = wrong_by_the_key(kernel_url.as_str()).await;
    let published = &rescored.published;
    published.final_results(1).await;
    let (status, cancelled) = choose(published, &entry_token, &attempt, "cancelled").await;
    assert_eq!(status, StatusCode::OK, "{cancelled}");
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let has_ended = async |rescorings: usize| {
        within(Duration::from_secs(30), async || {
            rescored_events(published).await.len() == rescorings
        })
        .await;
    };
    // What stands once the access code is entered: the choice, its score, and
    // the entry token.
    let offered = async || {
        let (entry, token) = published.entered(published.codes[0].0).await;
        assert_eq!(entry["results_readable"], false, "{entry}");
        let (_, offered) = as_candidate(published, "/v1/entry/choice", &token).await;
        let score = offered["outcomes"][0]["value"]["base"]["float"].clone();
        (entry["result_choice"].clone(), score, token)
    };
    let (stands, none, _) = offered().await;
    assert_eq!((stands, none), (json!("cancelled"), Value::Null));

    rescored.correct_in_the_kernel().await;
    has_ended(1).await;

    let (stands, score, token) = offered().await;
    assert_eq!((stands, score), (json!("reopened"), json!(1.0)));
    let path = format!("/v1/attempts/{attempt}/result");
    let read = published
        .instance
        .read(&path, &rescored.administrator)
        .await;
    assert_eq!(read["cancellable"], false, "{read}");
    let (status, again) = choose(published, &token, &attempt, "cancelled").await;
    assert_eq!(status, StatusCode::OK, "{again}");
    assert_eq!(offered().await.0, "cancelled");
    let told = events_of(published, &rescored.administrator, "result.cancelled").await;
    assert_eq!(told.len(), 1, "{told:?}");
    let (status, refused) = choose(published, &token, &attempt, "kept").await;
    assert_eq!(
        (status, &refused["code"]),
        (StatusCode::CONFLICT, &json!("result_chosen"))
    );

    let wrong_again = rescored.version_with("ChoiceB</qti-value>", "ChoiceC</qti-value>");
    let accepted = rescored.rescore(&wrong_again.await, "wrong-again").await;
    accepted.json_with(StatusCode::ACCEPTED);
    has_ended(2).await;
    let (stands, score, token) = offered().await;
    assert_eq!((stands, score), (json!("reopened"), json!(0.0)));
    let (status, kept) = choose(published, &token, &attempt, "kept").await;
    assert_eq!(status, StatusCode::OK, "{kept}");

    let (entry, token) = published.entered(published.codes[0].0).await;
    assert_eq!(
        (&entry["result_choice"], &entry["results_readable"]),
        (&json!("kept"), &json!(true))
    );
    let (_, read) = as_candidate(published, "/v1/entry/results", &token).await;
    assert_eq!(read["results"][0]["attempt"], attempt, "{read}");
    published.compute_ranks().await;
    let path = format!("/v1/examinations/{}/results", published.examination);
    let listed = published
        .instance
        .read(&path, &rescored.administrator)
        .await;
    assert_eq!(listed["data"][0]["rank"]["rank"], 1, "{listed}");
    // Final as the attempt ended, and again as it was kept.
    within(Duration::from_secs(30), async || {
        published.told_of_results().await.len() == 2
    })
    .await;
    let told = published.told_of_results().await;
    assert!(
        told.iter().all(|event| event[0] == "result.finalized"),
        "{told:?}"
    );
}

/// The kernel takes the review policy of the first release only once the
/// rescoring has ended.
///
/// platform/results-release#Score corrected since it was read
#[tokio::test]
async fn a_result_is_not_kept_on_a_score_that_a_rescoring_corrects_meanwhile() {
    let proxy = RecordingProxy::start().await;
    let (rescored, entry_token, attempt) = wrong_by_the_key(proxy.url().as_str()).await;
    let published = &rescored.published;
    let opened = proxy.hold_change(published.delivery.as_str());

    let (refused, ()) = tokio::join!(published.choose(&entry_token, &attempt, "kept"), async {
        opened.arrived().await;
        rescored.correct_in_the_kernel().await;
        within(Duration::from_secs(30), async || {
            !rescored_events(published).await.is_empty()
        })
        .await;
        opened.release();
    });

    assert_eq!(refused.status(), StatusCode::PRECONDITION_FAILED);
    let (_, entry) = as_candidate(published, "/v1/entry", &entry_token).await;
    assert_eq!(entry["result_choice"], "open", "{entry}");
}

/// The follower reads what happened from the event log, or, once the kernel
/// has deleted its events, from the kernel's resources.
///
/// platform/rescoring#Delivery deleted while a rescoring goes on
#[tokio::test]
async fn a_rescoring_ends_with_the_delivery_that_another_client_deletes() {
    for events_deleted in [false, true] {
        let (rescored, _proxy, page) = Rescored::untold(&open_window()).await;
        let published = &rescored.published;
        published.final_results(2).await;
        rescored.correct_in_the_kernel().await;
        let kernel = &published.kernel;
        let deleted = kernel.delete_delivery(&published.delivery).await;
        deleted.expect("the delivery is deleted");
        let counts = format!("/v1/examinations/{}/release", published.examination);
        let releasable = async || {
            let counts = published
                .instance
                .read(&counts, &rescored.administrator)
                .await;
            counts["releasable"].clone()
        };
        assert_eq!(releasable().await, 0);

        if events_deleted {
            answer_deleted(&page, kernel).await;
        } else {
            page.release();
        }

        within(Duration::from_secs(30), async || releasable().await == 2).await;
    }
}

/// platform/rescoring#Replacement the kernel refuses
#[tokio::test]
async fn a_version_that_declares_another_response_is_refused_and_changes_no_result() {
    let rescored = Rescored::new().await;
    let other = rescored
        .version_with(
            r#"identifier="RESPONSE" cardinality="single""#,
            r#"identifier="RESPONSE" cardinality="multiple""#,
        )
        .await;

    let refused = rescored.rescore(&other, "other-response").await;

    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let problem: Value = refused.json();
    assert_eq!(problem["code"], "invalid_request");
    assert_eq!(problem["errors"][0]["field"], "/version");
    assert_eq!(rescored.examination().await["replacements"], json!([]));
    assert_eq!(rescored.scores().await, [(0.0, 1), (0.0, 1)]);
    assert_eq!(rescored.recorded().await, (0, 0));
}

#[tokio::test]
async fn a_rescoring_repeated_after_a_failed_commit_rescores_once() {
    let rescored = Rescored::new().await;
    let corrected = rescored
        .version_with("ChoiceB</qti-value>", "ChoiceA</qti-value>")
        .await;
    rescored
        .rescore_failing_to_commit(&by_item(&corrected))
        .await;

    let repeated = rescored.rescore(&corrected, "red-planet").await;

    assert_eq!(repeated.status(), StatusCode::ACCEPTED);
    assert_eq!(rescored.recorded().await, (1, 0));
    within(Duration::from_secs(30), async || {
        !rescored_events(&rescored.published).await.is_empty()
    })
    .await;
    assert_eq!(rescored.scores().await, [(1.0, 2), (0.0, 2)]);
}

/// Stores a rescoring with `version` that somebody asked for 10 seconds ago and
/// that was lost on its way to the kernel, which no request can stage.
async fn insert_never_received(rescored: &Rescored, version: &(String, i64)) {
    sqlx::query(
        "INSERT INTO rescorings
           (organization_id, rescoring_id, examination_id, content_id, version, reason, actor,
            actor_id, kernel_key, asked_at)
         SELECT organization_id, gen_random_uuid(), examination_id, $1, $2, 'Wrong key',
                'staff_member', gen_random_uuid(), 'never received',
                now() - interval '10 seconds'
         FROM examinations",
    )
    .bind(&version.0)
    .bind(i32::try_from(version.1).expect("a version"))
    .execute(&rescored.published.instance.database.pool)
    .await
    .expect("a rescoring the kernel was not asked for");
}

/// Somebody else asked for the same before, and the kernel never received it.
///
/// platform/rescoring#Rescored by one of two whose answers are lost
#[tokio::test]
async fn a_rescoring_whose_answer_is_lost_is_recorded_for_who_asked_when_the_kernel_made_it() {
    let rescored = Rescored::new().await;
    let corrected = rescored
        .version_with("ChoiceB</qti-value>", "ChoiceA</qti-value>")
        .await;
    rescored
        .rescore_failing_to_commit(&by_item(&corrected))
        .await;
    insert_never_received(&rescored, &corrected).await;
    let pool = &rescored.published.instance.database.pool;
    let asked: Uuid =
        sqlx::query_scalar("SELECT actor_id FROM rescorings ORDER BY asked_at DESC LIMIT 1")
            .fetch_one(pool)
            .await
            .expect("who asked");

    rescored.settle().await;

    assert_eq!(rescored.recorded().await, (1, 0));
    let recorded: Uuid = sqlx::query_scalar(
        "SELECT actor_id FROM audit_records WHERE action = 'examination.rescore'",
    )
    .fetch_one(pool)
    .await
    .expect("who is recorded");
    assert_eq!(recorded, asked);
    assert_eq!(
        rescored.examination().await["replacements"][0]["version"],
        corrected.1
    );
}

/// The kernel lists the version of a rescoring it never received, once for
/// an earlier one that is recorded.
///
/// platform/rescoring#Rescoring the kernel never received
/// platform/ranks#Ranks after a rescoring the kernel never received
#[tokio::test]
async fn a_rescoring_the_kernel_never_received_is_not_recorded_and_gives_the_ranks_back() {
    let rescored = Rescored::new().await;
    let rank = json!({ "rank": { "outcomes": ["SCORE"], "shown_to_candidates": false } });
    let ranked = rescored.published.change(&rank).await;
    assert_eq!(ranked.status(), StatusCode::OK, "{}", ranked.text());
    let corrected = rescored
        .version_with("ChoiceB</qti-value>", "ChoiceA</qti-value>")
        .await;
    let accepted = rescored.rescore(&corrected, "red-planet").await;
    assert_eq!(accepted.status(), StatusCode::ACCEPTED);
    within(Duration::from_secs(30), async || {
        rescored.ranks().await == [1, 2]
    })
    .await;
    insert_never_received(&rescored, &corrected).await;
    assert_eq!(rescored.ranks().await, [Value::Null, Value::Null]);

    rescored.settle().await;

    assert_eq!(rescored.recorded().await, (1, 0));
    assert_eq!(rescored.ranks().await, [1, 2]);
}

/// The kernel lists another version in the place of the one whose answer
/// was lost, since a second rescoring followed.
///
/// platform/rescoring#Answer of the kernel lost
/// platform/audit#Two rescorings, the answer to the first lost
#[tokio::test]
async fn a_rescoring_whose_answer_is_lost_is_recorded_once_another_has_replaced_it() {
    let mut rescored = Rescored::new().await;
    let corrected = rescored
        .version_with("ChoiceB</qti-value>", "ChoiceA</qti-value>")
        .await;
    rescored
        .rescore_failing_to_commit(&by_item(&corrected))
        .await;
    let following = rescored
        .version_with("ChoiceB</qti-value>", "ChoiceC</qti-value>")
        .await;
    rescored.administrator = rescored
        .published
        .staff_session("budi@example.org", &[Role::Administrator])
        .await;
    let accepted = rescored.rescore(&following, "red-planet-again").await;
    assert_eq!(accepted.status(), StatusCode::ACCEPTED);
    assert_eq!(rescored.recorded().await, (1, 1));

    rescored.settle().await;

    assert_eq!(rescored.recorded().await, (2, 0));
    let [recorded, asked] = rescored.recorded_and_asked("examination.rescore").await;
    assert_eq!(recorded, asked);
    assert_ne!(asked[0].0, asked[1].0);
}

/// A client gave up waiting for the first request, and repeated it.
#[tokio::test]
async fn a_rescoring_is_recorded_though_the_request_it_repeats_is_refused() {
    let proxy = RecordingProxy::start().await;
    let files = provatia_service_testing::content::files();
    let published = Published::through(proxy.url().as_str(), &files, 2).await;
    let rescored = Rescored::of(published).await;
    let corrected = rescored
        .version_with("ChoiceB</qti-value>", "ChoiceA</qti-value>")
        .await;

    refuse_the_overtaken(&proxy, "/rescoring", async || {
        rescored.rescore(&corrected, "red-planet").await
    })
    .await;

    assert_eq!(rescored.recorded().await, (1, 0));
}

/// The follower reads the end of the first, with which `ChoiceA` was right and
/// gave its candidate a point, only once the second, with which `ChoiceC` is,
/// has been asked for.
///
/// platform/rescoring#Second rescoring before the first has ended
/// platform/rescoring#Two versions of a question at the same moment
#[tokio::test]
async fn two_rescorings_that_end_as_one_are_named_as_accepted_with_who_asked_for_each() {
    let (mut rescored, _proxy, page) = Rescored::untold(&open_window()).await;
    let first = rescored
        .version_with("ChoiceB</qti-value>", "ChoiceA</qti-value>")
        .await;
    let second = rescored
        .version_with("ChoiceB</qti-value>", "ChoiceC</qti-value>")
        .await;

    let one = rescored.rescore(&first, "red-planet").await;
    assert_eq!(one.status(), StatusCode::ACCEPTED, "{}", one.text());
    let rina = asker(&rescored).await;
    rescored.administrator = rescored
        .published
        .staff_session("citra@example.org", &[Role::Administrator])
        .await;
    let citra = asker(&rescored).await;
    let other = rescored.rescore(&second, "red-planet-again").await;
    assert_eq!(other.status(), StatusCode::ACCEPTED, "{}", other.text());
    // What was asked for first may reach the kernel last.
    sqlx::query("UPDATE rescorings SET asked_at = asked_at - interval '1 minute' WHERE number = 2")
        .execute(&rescored.published.instance.database.pool)
        .await
        .expect("an earlier time of the second");
    page.release();

    within(Duration::from_secs(30), async || {
        let examination = rescored.examination().await;
        examination.get("rescoring").is_none()
    })
    .await;
    let last = &rescored.examination().await["last_rescoring"];
    let with = &last["rescored_with"];
    assert_eq!(
        json!([with[0]["version"], with[1]["version"], with[2]]),
        json!([first.1, second.1, null])
    );
    assert_eq!(
        json!([with[0]["asked_by"], with[1]["asked_by"]]),
        json!([rina, citra])
    );
    assert_eq!(
        last["scores_changed"], 0,
        "the point that the first gave is gone again with the second"
    );
}

/// The first candidate, who chose `ChoiceA`, gains the point with the first
/// correction and loses it with the second.
///
/// platform/results#Answer key corrected twice after the release
#[tokio::test]
async fn each_revision_names_the_version_that_made_it_and_who_asked_for_it_and_why() {
    let mut rescored = Rescored::new().await;
    let released = rescored
        .published
        .release(&rescored.administrator, None)
        .await;
    assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
    let mut named = vec![json!([])];
    let corrections = [
        ("budi@example.org", "ChoiceA</qti-value>", "A is right"),
        (
            "citra@example.org",
            "ChoiceC</qti-value>",
            "C is, and not A",
        ),
    ];
    for (place, (email, key, why)) in corrections.into_iter().enumerate() {
        let (item, version) = rescored.version_with("ChoiceB</qti-value>", key).await;
        rescored.administrator = rescored
            .published
            .staff_session(email, &[Role::Administrator])
            .await;
        let asked = json!({ "item": item, "version": version, "reason": why });
        let accepted = rescored
            .rescore_by(&asked, &format!("correction-{place}"))
            .await;
        assert_eq!(
            accepted.status(),
            StatusCode::ACCEPTED,
            "{}",
            accepted.text()
        );
        ended(&rescored, place + 1).await;
        let instance = &rescored.published.instance;
        let member = instance.read("/v1/me", &rescored.administrator).await;
        named.push(json!([{
            "asked_by": member["id"],
            "reason": why,
            "versions": [{
                "id": item,
                "kind": "item",
                "title": "Red planet",
                "version": version,
                "replaced_version": version - 1,
            }],
            "pass_marks": [],
        }]));
    }

    let result = rescored.results().await.remove(0);
    let revisions = result["revisions"].as_array().expect("the revisions");
    let mut rescorings = Vec::new();
    let mut scores = Vec::new();
    for revision in revisions {
        let mut held = revision["rescorings"].clone();
        for rescoring in held.as_array_mut().expect("the rescorings") {
            let asked_at = rescoring["asked_at"].take();
            assert!(asked_at.is_string(), "{revision}");
            let members = rescoring.as_object_mut().expect("a rescoring");
            members.remove("asked_at");
        }
        rescorings.push(held);
        scores.push(revision["changed"][0]["after"]["base"]["float"].clone());
    }
    assert_eq!(rescorings, named, "{result}");
    assert_eq!(scores, [json!(null), json!(1.0), json!(0.0)], "{result}");
}

/// platform/results#Rescoring repeated after another
#[tokio::test]
async fn a_rescoring_repeated_after_another_keeps_its_place_and_its_time() {
    let mut rescored = Rescored::new().await;
    let first = rescored
        .version_with("ChoiceB</qti-value>", "ChoiceA</qti-value>")
        .await;
    let second = rescored
        .version_with("ChoiceB</qti-value>", "ChoiceC</qti-value>")
        .await;
    rescored.rescore_failing_to_commit(&by_item(&first)).await;
    let published = &rescored.published;
    within(Duration::from_secs(30), async || {
        let delivery = published.kernel.get_delivery(&published.delivery).await;
        delivery.expect("the delivery").rescoring.is_none()
    })
    .await;
    let dewi = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let asked_first = asker(&rescored).await;
    let first_administrator = mem::replace(&mut rescored.administrator, dewi);
    let asked_then = asker(&rescored).await;

    let accepted = rescored.rescore(&second, "another").await;
    rescored.administrator = first_administrator;
    let repeated = rescored.rescore(&first, "red-planet").await;

    for answer in [accepted, repeated] {
        assert_eq!(answer.status(), StatusCode::ACCEPTED, "{}", answer.text());
    }
    // Until the rescoring has ended, the result gives no score.
    within(Duration::from_secs(30), async || {
        let result = &rescored.results().await[0];
        result["revisions"].as_array().map_or(0, Vec::len) == 3
    })
    .await;
    let result = rescored.results().await.remove(0);
    let taken_in = |place: usize| &result["revisions"][place]["rescorings"];
    for (place, version, asked_by) in [(1, &first, &asked_first), (2, &second, &asked_then)] {
        let named = taken_in(place).as_array().expect("the rescorings");
        assert_eq!(named.len(), 1, "{result}");
        assert_eq!(named[0]["asked_by"], *asked_by, "{result}");
        assert_eq!(named[0]["versions"][0]["version"], version.1, "{result}");
    }
    let asked_at = |place| {
        let time = taken_in(place)[0]["asked_at"].as_str().expect("a time");
        OffsetDateTime::parse(time, &Rfc3339).expect("RFC 3339")
    };
    assert!(asked_at(1) < asked_at(2), "{result}");
}

/// The greatest score of an essay is corrected from 5 to 10 while a marker
/// holds it: the marker is shown the corrected range and gives 8. Once the next
/// correction makes it 20, they give 12, and an administrator 15.
#[tokio::test]
async fn a_score_is_checked_against_the_version_a_rescoring_put_in_place() {
    let (published, marker) = marked_by_one(1).await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let taken: Value = published.take(&marker).await.json();
    assert_eq!(taken["outcomes"][0]["maximum"], json!(5.0));
    let response = taken["id"].as_str().expect("an identifier");
    let path = format!("/v1/responses/{response}");

    rescore_essay(&published, &administrator, 10).await;
    let shown = published.instance.read(&path, &marker).await;
    let recorded = published
        .mark(&marker, response, &json!({ "SCORE": 8 }))
        .await;

    assert_eq!(shown["outcomes"][0]["maximum"], json!(10.0));
    assert_eq!(
        recorded.status(),
        StatusCode::CREATED,
        "{}",
        recorded.text()
    );
    assert_eq!(essay_score(&published).await, Some(8.0));

    rescore_essay(&published, &administrator, 20).await;
    published.take(&marker).await;
    let twelve = json!({ "SCORE": 12 });
    published.mark(&marker, response, &twelve).await;
    assert_eq!(essay_score(&published).await, Some(12.0));
    let correction = json!({ "outcome": "SCORE", "value": 15, "reason": "Appeal 2027-014 upheld" });
    let corrected = published
        .instance
        .correct(response, &administrator, &correction)
        .await;

    assert_eq!(
        corrected.status(),
        StatusCode::CREATED,
        "{}",
        corrected.text()
    );
    assert_eq!(essay_score(&published).await, Some(15.0));
}

/// The queue reads a rescoring left unsettled, and before it records it a
/// repeat of the request does, which the queue then leaves alone.
#[tokio::test]
async fn a_rescoring_recorded_while_the_queue_settles_it_is_recorded_once() {
    let rescored = Rescored::new().await;
    let corrected = rescored
        .version_with("ChoiceB</qti-value>", "ChoiceA</qti-value>")
        .await;
    rescored
        .rescore_failing_to_commit(&by_item(&corrected))
        .await;
    rescored.make_due().await;
    let pool = &rescored.published.instance.database.pool;
    let mut repeat = pool.begin().await.expect("a transaction");
    // A repeat recording it while the queue settles, which no request can be
    // timed to.
    sqlx::query("UPDATE rescorings SET number = 1")
        .execute(&mut *repeat)
        .await
        .expect("the rescoring recorded by the repeat");
    let recording = async {
        wait_for_locks(pool, 1).await;
        repeat.commit().await.expect("the repeat commits");
    };

    tokio::join!(rescored.settle_due(), recording);

    assert_eq!(rescored.recorded().await, (0, 0));
}

/// The second of two requests with one idempotency key sent at once reads
/// the keys before the first stores its own, as if it were not there, and
/// finds the rescoring recorded.
#[tokio::test]
async fn a_rescoring_whose_key_the_second_request_does_not_see_is_recorded_once() {
    let rescored = Rescored::new().await;
    let corrected = rescored
        .version_with("ChoiceB</qti-value>", "ChoiceA</qti-value>")
        .await;
    let first = rescored.rescore(&corrected, "red-planet").await;
    assert_eq!(first.status(), StatusCode::ACCEPTED);
    // The second request reads the keys before the first stores its own,
    // which no two requests can be timed to.
    sqlx::query("DELETE FROM idempotency_keys WHERE key = 'red-planet'")
        .execute(&rescored.published.instance.database.pool)
        .await
        .expect("the key unread by the second");

    let second = rescored.rescore(&corrected, "red-planet").await;

    assert_eq!(second.status(), StatusCode::ACCEPTED, "{}", second.text());
    assert_eq!(rescored.recorded().await, (1, 0));
    rescored.settle().await;
    assert_eq!(rescored.recorded().await, (1, 0));
}

#[tokio::test]
async fn a_version_with_a_vendor_defined_interaction_is_refused() {
    let rescored = Rescored::new().await;
    let item =
        String::from_utf8(provatia_service_testing::content::file(RED_PLANET)).expect("UTF-8");
    let (_, rest) = item
        .split_once("<qti-choice-interaction")
        .expect("a choice");
    let (choice, _) = rest
        .split_once("</qti-choice-interaction>")
        .expect("its end");
    let vendor = rescored
        .version_with(
            &format!("<qti-choice-interaction{choice}</qti-choice-interaction>"),
            r#"<qti-custom-interaction response-identifier="RESPONSE" xmlns:v="urn:example:vendor"><v:canvas width="400"/></qti-custom-interaction>"#,
        )
        .await;

    let refused = rescored.rescore(&vendor, "vendor").await;

    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused.json::<Value>()["code"], "content_not_deliverable");
    assert_eq!(rescored.recorded().await, (0, 0));
}
