//! The event log of an organisation in which everything happened that has
//! an event type, as a client with `events:read` reads it.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use provatia_platform::access::Role;
use provatia_platform::id::EntryId;
use provatia_platform::records::event_type::EventType;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::SendChecked;
use crate::instance::staff_operations::with_body;
use crate::support::{
    Published, access_codes, end, erasure_completed, essay_package, import_package,
    numbered_package, open_window, signed_in, taken_attempt, within, write_essay_and_end,
};

/// A published examination of the essay package with 3 entries, marked by
/// two markers, and an administrator, who does what follows.
struct Organization {
    published: Published,
    administrator: String,
}

impl Organization {
    async fn new() -> Self {
        let mut members = open_window();
        members["marking"] = json!({ "markers": 2, "tolerance": 0, "resolution": "higher" });
        let published = Published::of_members((&essay_package(), 3), &members).await;
        let administrator = published
            .staff_session("dewi@example.org", &[Role::Administrator])
            .await;
        Self {
            published,
            administrator,
        }
    }

    /// Has the administrator send `method` to `path`, with `body` if any,
    /// which is accepted, and returns the answer.
    async fn act(&self, method: Method, path: &str, body: Option<Value>) -> Value {
        let request =
            self.published
                .instance
                .with_session(method.clone(), path, &self.administrator);
        let answer = with_body(request, &method, body.as_ref())
            .send_checked()
            .await;
        assert!(
            answer.status().is_success(),
            "{method} {path}: {}",
            answer.text()
        );
        if answer.text().is_empty() {
            Value::Null
        } else {
            answer.json()
        }
    }

    /// [`Self::act`] with `POST` on `path` below the examination.
    async fn post(&self, path: &str, body: Option<Value>) -> Value {
        let path = format!("/v1/examinations/{}/{path}", self.published.examination);
        self.act(Method::POST, &path, body).await
    }

    /// The whole log, read a page at a time.
    async fn log(&self) -> Vec<Value> {
        let mut log: Vec<Value> = Vec::new();
        loop {
            let path = match log.last() {
                Some(last) => {
                    let position = last["position"].as_str().expect("a position");
                    format!("/v1/events?limit=10&after={position}")
                }
                None => "/v1/events?limit=10".to_owned(),
            };
            let page = self
                .published
                .instance
                .read(&path, &self.administrator)
                .await;
            let events = page["data"].as_array().expect("a page").clone();
            if events.is_empty() {
                return log;
            }
            log.extend(events);
        }
    }

    /// Waits until the log holds an event of the type `kind`.
    async fn logged(&self, kind: EventType) {
        within(Duration::from_secs(30), || async {
            self.log()
                .await
                .iter()
                .any(|event| event["type"] == kind.name())
        })
        .await;
    }

    /// Changes the records of the candidates and the examination, withdraws
    /// and reinstates the second entry, refuses the third, deletes one of a
    /// draft, and imports and deletes a test.
    async fn change_and_withdraw(&self) {
        let entries = self.published.entries().await;
        let record = entries[1]["candidate_record"].as_str().expect("a record");
        let changed = self
            .published
            .instance
            .patch(
                &format!("/v1/candidate-records/{record}"),
                &self.administrator,
                &json!({ "pnp_document": PNP_DOCUMENT }),
            )
            .await;
        assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
        let changed = self.published.change(&json!({ "title": "Planets" })).await;
        assert_eq!(changed.status(), StatusCode::OK);
        let (withdrawn, refused) = (self.published.codes[1].0, self.published.codes[2].0);
        self.post(&format!("entries/{withdrawn}/withdrawal"), None)
            .await;
        self.post(&format!("entries/{withdrawn}/reinstatement"), None)
            .await;
        self.published.enter(refused).await;
        self.post(&format!("entries/{refused}/refusal"), None).await;
        let imported = import_package(
            &self.published.instance,
            &self.administrator,
            &numbered_package("lonely", 1..=1),
        )
        .await;
        let imported: Value = imported.json();
        let test = imported["content"][0]["id"].as_str().expect("the test");
        self.act(Method::DELETE, &format!("/v1/content/{test}"), None)
            .await;
        self.enter_by_mistake(&entries[1]["candidate_record"]).await;
    }

    /// Enters the candidate record `record` in a draft of the same test, and
    /// takes it off.
    async fn enter_by_mistake(&self, record: &Value) {
        let path = format!("/v1/examinations/{}", self.published.examination);
        let published = self
            .published
            .instance
            .read(&path, &self.administrator)
            .await;
        let mut draft = open_window();
        for name in ["title", "test", "test_version", "attempt_limit"] {
            draft[name] = published[name].clone();
        }
        let draft = self
            .act(Method::POST, "/v1/examinations", Some(draft))
            .await;
        let entries = format!(
            "/v1/examinations/{}/entries",
            draft["id"].as_str().expect("the draft")
        );
        let added = self
            .act(
                Method::POST,
                &entries,
                Some(json!({ "candidate_records": [record] })),
            )
            .await;
        let entry = added["added"][0]["id"].as_str().expect("the entry");
        self.act(Method::DELETE, &format!("{entries}/{entry}"), None)
            .await;
    }

    /// Admits `entry`, intervenes in its attempt, records an incident, and
    /// has its candidate write the essay; returns the entry token and the
    /// candidate session token.
    async fn conduct(&self, entry: EntryId) -> [String; 2] {
        let entry_token = self.published.enter(entry).await;
        let entry = format!("entries/{entry}");
        self.post(&format!("{entry}/admission"), None).await;
        let (token, _) = taken_attempt(&self.published, &entry_token).await;
        self.post(&format!("{entry}/suspension"), None).await;
        self.post(&format!("{entry}/resumption"), None).await;
        self.post(&format!("{entry}/time"), Some(json!({ "seconds": 600 })))
            .await;
        self.post(
            &format!("{entry}/incidents"),
            Some(json!({ "text": INCIDENT })),
        )
        .await;
        write_essay_and_end(&self.published, &entry_token).await;
        self.logged(EventType::ResponseCreated).await;
        [entry_token, token]
    }

    /// Has two markers mark the essay apart, a third adjudicate it, and the
    /// administrator correct its score.
    async fn mark(&self) -> String {
        let [first, second, adjudicated, corrected] = SCORES;
        let mut response = String::new();
        for (email_address, take, score) in [
            ("ani@example.org", "next-response", first),
            ("budi@example.org", "next-response", second),
            ("citra@example.org", "next-adjudication", adjudicated),
        ] {
            let marker = self
                .published
                .staff_session(email_address, &[Role::Marker])
                .await;
            let path = format!(
                "/v1/examinations/{}/items/ESSAY/{take}",
                self.published.examination
            );
            let taken = self
                .published
                .instance
                .post(&path, &marker, None)
                .await
                .json_with(StatusCode::CREATED);
            response = taken["id"].as_str().expect("an identifier").to_owned();
            let recorded = self
                .published
                .mark(&marker, &response, &json!({ "SCORE": score }))
                .await;
            assert_eq!(recorded.status(), StatusCode::CREATED);
        }
        self.logged(EventType::ResultFinalized).await;
        let correction = json!({ "outcome": "SCORE", "value": corrected, "reason": REASON });
        let instance = &self.published.instance;
        let answer = instance
            .correct(&response, &self.administrator, &correction)
            .await;
        assert_eq!(answer.status(), StatusCode::CREATED, "{}", answer.text());
        response
    }

    /// Has the candidate of `record` take a practice examination of the same
    /// test, which admits them as they enter their code and lets them cancel
    /// a result, and cancel the result at its end.
    async fn cancel_elsewhere(&self, record: &Value) {
        let path = format!("/v1/examinations/{}", self.published.examination);
        let published = self
            .published
            .instance
            .read(&path, &self.administrator)
            .await;
        let mut practice = open_window();
        for name in ["test", "test_version", "attempt_limit", "candidates_read"] {
            practice[name] = published[name].clone();
        }
        practice["title"] = json!("Planets, practice");
        practice["admitted_by"] = json!("automatic");
        practice["candidates_may_cancel"] = json!(true);
        let practice = self
            .act(Method::POST, "/v1/examinations", Some(practice))
            .await;
        let practice = practice["id"].as_str().expect("the examination");
        let path = format!("/v1/examinations/{practice}");
        let records = json!({ "candidate_records": [record] });
        self.act(Method::POST, &format!("{path}/entries"), Some(records))
            .await;
        self.act(Method::POST, &format!("{path}/publication"), None)
            .await;
        let (_, code) = access_codes(&self.published.instance, &self.administrator, practice)
            .await
            .remove(0);
        let entered: Value = self.published.instance.enter(&code).await.json();
        let entry_token = entered["entry_token"].as_str().expect("an entry token");
        let (token, attempt) = taken_attempt(&self.published, entry_token).await;
        end(&token, &attempt).await;
        within(Duration::from_secs(30), || async {
            let entry: Value = self
                .published
                .as_candidate(Method::GET, "/v1/entry", entry_token)
                .await
                .json();
            entry["result_choice"] == "open"
        })
        .await;
        let cancelled = self
            .published
            .instance
            .request(
                Method::POST,
                &format!("/v1/entry/attempts/{attempt}/choice"),
            )
            .bearer_auth(entry_token)
            .json(&json!({ "choice": "cancelled" }))
            .send_checked()
            .await;
        assert_eq!(cancelled.status(), StatusCode::OK, "{}", cancelled.text());
        self.logged(EventType::ResultCancelled).await;
    }

    /// Closes the examination, rescores it, releases its results, erases
    /// its first candidate, and deletes another, a draft.
    async fn end(&self) {
        self.post("close", None).await;
        let package: Vec<(String, Vec<u8>)> = essay_package()
            .into_iter()
            .map(|(path, bytes)| {
                if path != "items/moons.xml" {
                    return (path, bytes);
                }
                let item = String::from_utf8(bytes).expect("the item is UTF-8");
                let item = item.replacen("title=\"", "title=\"Corrected: ", 1);
                (path, item.into_bytes())
            })
            .collect();
        let imported: Value =
            import_package(&self.published.instance, &self.administrator, &package)
                .await
                .json();
        let corrected = imported["content"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|content| content["qti_identifier"] == "examination-moons")
            .expect("the corrected item");
        self.post(
            "rescoring",
            Some(json!({ "item": corrected["id"], "version": corrected["version"] })),
        )
        .await;
        self.logged(EventType::ExaminationRescored).await;
        self.post("release", None).await;
        let entries = self.published.entries().await;
        let records: Vec<&Value> = entries
            .iter()
            .map(|entry| &entry["candidate_record"])
            .collect();
        let draft = self
            .published
            .another_examination("Planets, resit", &records[1..2])
            .await;
        self.act(Method::DELETE, &format!("/v1/examinations/{draft}"), None)
            .await;
        let erased = records[0].as_str().expect("a record");
        self.act(
            Method::DELETE,
            &format!("/v1/candidate-records/{erased}"),
            None,
        )
        .await;
        erasure_completed(&self.published.instance).await;
        self.logged(EventType::CandidateErased).await;
    }
}

/// A PNP document that asks for Indonesian.
const PNP_DOCUMENT: &str = r#"<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"><language-of-interface xml:lang="id"/></access-for-all-pnp>"#;

/// What an invigilator records of the first entry.
const INCIDENT: &str = "A telephone rang on the desk";

/// The marks of the essay, the last its corrected score, each a number no
/// identifier, time, or count of an event is written with.
const SCORES: [f64; 4] = [2.125, 4.375, 3.625, 3.875];

/// Why the score of the essay is corrected.
const REASON: &str = "The appeal named the oxide";

/// What no event holds of `published`: the names and references of
/// `candidates`, the access codes, `tokens`, the marks, and the texts that
/// the staff wrote.
fn hidden(published: &Published, candidates: &[Value], tokens: [String; 2]) -> Vec<String> {
    let mut hidden = vec![
        "Budi Santoso".to_owned(),
        "2027-0042".to_owned(),
        "access-for-all-pnp".to_owned(),
        "Iron oxide in its dust".to_owned(),
        INCIDENT.to_owned(),
        REASON.to_owned(),
    ];
    for candidate in candidates {
        for member in ["name", "reference"] {
            hidden.push(candidate[member].as_str().expect("a text").to_owned());
        }
    }
    for (_, code) in &published.codes {
        hidden.extend([code.clone(), code.replace('-', "")]);
    }
    hidden.extend(tokens);
    hidden.extend(SCORES.map(|score| score.to_string()));
    hidden
}

/// Fails if an event of `log` holds one of `hidden`.
fn assert_hides(log: &[Value], hidden: &[String]) {
    for event in log {
        let written = event.to_string();
        for text in hidden {
            assert!(!holds(&written, text), "an event holds {text}: {written}");
        }
    }
}

/// Whether `written` holds `text`, where a number counts only whole, so
/// that a score of 2.125 is not found in a time of 10:02.125918.
fn holds(written: &str, text: &str) -> bool {
    if text.parse::<f64>().is_err() {
        return written.contains(text);
    }
    written.match_indices(text).any(|(at, _)| {
        !continues(written[..at].chars().rev()) && !continues(written[at + text.len()..].chars())
    })
}

/// Whether the characters `beside` a number, nearest first, continue it: a
/// digit, or a point with a digit beyond.
fn continues(mut beside: impl Iterator<Item = char>) -> bool {
    match beside.next() {
        Some('.') => beside.next().is_some_and(|c| c.is_ascii_digit()),
        next => next.is_some_and(|c| c.is_ascii_digit()),
    }
}

#[test]
fn a_score_is_found_where_it_stands_whole_and_not_inside_a_time() {
    assert!(holds(r#"{"score":2.125}"#, "2.125"));
    assert!(holds("a score of 2.125.", "2.125"));
    assert!(!holds(
        r#"{"occurred_at":"2026-12-17T23:19:02.125918Z"}"#,
        "2.125"
    ));
    assert!(!holds(r#"{"score":12.1250}"#, "2.125"));
    assert!(holds("Budi Santoso, 2027-0042", "2027-0042"));
}

/// platform/events#Candidate record created
/// platform/events#Response settled
/// platform/events#Admission by an invigilator
/// platform/events#Attempt started
/// platform/events#Last mark of an attempt
#[tokio::test]
async fn everything_that_happens_leaves_an_event_of_its_type_that_holds_no_secret_and_no_name() {
    let organization = Organization::new().await;
    organization
        .act(
            Method::POST,
            "/v1/candidate-records",
            Some(json!({ "name": "Budi Santoso", "reference": "2027-0042" })),
        )
        .await;
    let entry = organization.published.entry();
    let candidates = organization.published.entries().await;
    organization.change_and_withdraw().await;
    let tokens = organization.conduct(entry).await;
    let response = organization.mark().await;
    organization
        .cancel_elsewhere(&candidates[2]["candidate_record"])
        .await;
    organization.end().await;

    let log = organization.log().await;

    assert_hides(&log, &hidden(&organization.published, &candidates, tokens));
    let mut by_type: BTreeMap<&str, Vec<&Value>> = BTreeMap::new();
    for event in &log {
        let kind = event["type"].as_str().expect("a type");
        by_type.entry(kind).or_default().push(event);
    }
    let every: BTreeSet<&str> = EventType::ALL.into_iter().map(EventType::name).collect();
    let recorded: BTreeSet<&str> = by_type.keys().copied().collect();
    let missing: Vec<&&str> = every.difference(&recorded).collect();
    assert_eq!(missing, [] as [&&str; 0], "types nothing records");

    assert_eq!(by_type["candidate.created"].len(), 4);
    let [settled] = by_type["response.settled"][..] else {
        panic!("one response is settled: {:?}", by_type["response.settled"]);
    };
    assert_eq!(settled["resource"], response);
    assert_eq!(
        settled["state"],
        json!({ "examination": organization.published.examination, "state": "settled" })
    );

    // Those of the examination, and not of the practice taken beside it.
    let of_examination = |kind: &str| -> Vec<&Value> {
        by_type[kind]
            .iter()
            .copied()
            .filter(|event| event["state"]["examination"] == organization.published.examination)
            .collect()
    };
    let [admitted] = of_examination("entry.admitted")[..] else {
        panic!("one admission: {:?}", by_type["entry.admitted"]);
    };
    let administrator = organization
        .published
        .instance
        .read("/v1/me", &organization.administrator)
        .await;
    assert_eq!(admitted["actor"], administrator["id"]);
    assert_eq!(admitted["resource"], entry.to_string());
    assert_eq!(admitted["state"]["state"], "admitted");
    assert_eq!(admitted["state"].get("attempt"), None, "{admitted}");
    // The candidate's start is repeated as they take the attempt again.
    let [started] = of_examination("attempt.started")[..] else {
        panic!("one start: {:?}", by_type["attempt.started"]);
    };
    assert_eq!(started["actor"], "candidate");
    assert_eq!(started["resource"], entry.to_string());
    let attempt = &started["state"]["attempt"];
    assert!(attempt.is_string(), "{started}");

    let [finalized] = of_examination("result.finalized")[..] else {
        panic!("one final result: {:?}", by_type["result.finalized"]);
    };
    assert_eq!(finalized["actor"], "assessment_platform");
    assert_eq!(finalized["resource"], *attempt);
    assert_eq!(
        finalized["state"],
        json!({
            "examination": organization.published.examination,
            "entry": entry.to_string(),
            "attempt": attempt,
        })
    );
}

/// platform/events#Package imported
#[tokio::test]
async fn an_import_leaves_an_event_of_each_content_object_naming_its_author() {
    let (instance, session, _) = signed_in(&[Role::Author, Role::Administrator]).await;
    let imported = import_package(&instance, &session, &numbered_package("trio", 1..=3)).await;
    assert_eq!(imported.status(), StatusCode::CREATED);
    let imported: Value = imported.json();
    let author = instance.read("/v1/me", &session).await;

    // The log shows an event once every transaction begun before its own
    // has ended, those of other databases of the server included.
    let log = async || instance.read("/v1/events", &session).await;
    within(Duration::from_secs(30), || async {
        log().await["data"]
            .as_array()
            .is_some_and(|log| log.len() == 4)
    })
    .await;
    let log = log().await;
    let events = log["data"].as_array().expect("the events");
    assert!(
        events
            .iter()
            .all(|event| event["type"] == "content.versioned" && event["actor"] == author["id"]),
        "{log}"
    );
    let held = |kind: &str| -> Vec<(Value, Value)> {
        let mut held: Vec<(Value, Value)> = events
            .iter()
            .filter(|event| event["state"]["kind"] == kind)
            .map(|event| (event["resource"].clone(), event["state"].clone()))
            .collect();
        held.sort_by_key(|(resource, _)| resource.to_string());
        held
    };
    let mut items: Vec<(Value, Value)> = imported["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|content| content["kind"] == "item")
        .map(|content| {
            let state = json!({
                "kind": "item",
                "qti_identifier": content["qti_identifier"],
                "version": 1,
            });
            (content["id"].clone(), state)
        })
        .collect();
    items.sort_by_key(|(resource, _)| resource.to_string());
    assert_eq!(items.len(), 3);
    assert_eq!(held("item"), items);
    assert_eq!(held("test").len(), 1);
}
