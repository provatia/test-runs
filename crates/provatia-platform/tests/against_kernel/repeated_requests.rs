//! Every request that takes an idempotency key, sent twice with it: the
//! second is answered as the first, and leaves no record of its own.

use std::collections::BTreeSet;

use provatia_platform::access::Role;
use provatia_platform::endpoints::DESCRIPTION;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::cohort_scores::{PU_STD, cohort_package, standardised};
use crate::every_member::{id_of, lost};
use crate::instance::staff_operations::{body, filled, identifier_of_none};
use crate::instance::{Instance, SendChecked};
use crate::rescoring::Rescored;
use crate::support::{
    MISCONDUCT, Published, Unserved, examination_members, import_package, open_window, signed_in,
    timed_package,
};
use crate::tests_from_templates;
use crate::two_markers::essay_of_two_markers;

/// The requests with a file, repeated in the tests of the packages and of the
/// files of questions.
const OF_FILES: [&str; 2] = ["/v1/packages", "/v1/question-files"];

/// The requests that create and change each kind of content, a question
/// before what holds one.
const OF_CONTENT: [(&str, &str); 4] = [
    ("/v1/passages", "/v1/passages/{stimulus}/versions"),
    ("/v1/questions", "/v1/questions/{item}/versions"),
    ("/v1/question-sets", "/v1/question-sets/{section}/versions"),
    ("/v1/tests", "/v1/tests/{test}/versions"),
];

/// The requests on every entry of an examination, whose repeat finds nothing
/// left to do, and says so.
const ON_EVERY_ENTRY: [&str; 5] = [
    "/v1/examinations/{examination}/admission",
    "/v1/examinations/{examination}/suspension",
    "/v1/examinations/{examination}/resumption",
    "/v1/examinations/{examination}/time",
    "/v1/examinations/{examination}/room-change",
];

/// The requests sent twice.
struct Repeated {
    /// The templates of their paths.
    templates: BTreeSet<String>,
    /// How many there are, which numbers the key of the next.
    count: usize,
}

impl Repeated {
    /// The answer to `body` sent to `template`, its parameters `named` in
    /// their order, which the same request sent again has the effect of once.
    async fn twice(
        &mut self,
        (instance, session): (&Instance, &str),
        (template, named): (&str, &[&str]),
        body: Option<Value>,
    ) -> Value {
        let mut named = named.iter();
        let path = filled(template, |_| {
            (*named.next().expect("a parameter's value")).to_owned()
        });
        self.count += 1;
        let key = format!("request-{}", self.count);
        let ask = async || {
            let request = instance
                .with_session(Method::POST, &path, session)
                .header("Idempotency-Key", &key)
                .header("If-Match", "*");
            let answer = match &body {
                Some(body) => request.json(body),
                None => request,
            }
            .send_checked()
            .await;
            assert!(answer.status().is_success(), "{path}: {}", answer.text());
            answer.json::<Value>()
        };
        let first = ask().await;
        let recorded = records(instance).await;
        let second = ask().await;
        if ON_EVERY_ENTRY.contains(&template) {
            let done = match template.rsplit('/').next() {
                Some("admission") => json!({ "admitted": 0, "not_admitted": [] }),
                Some("room-change") => json!({ "changed": 0, "left": 0 }),
                _ => {
                    json!({ "changed": 0, "on_break": 0, "still_suspended": 0, "not_changed": [] })
                }
            };
            assert_eq!(second, done, "{template}");
            assert_ne!(first, done, "{template}");
        } else {
            // A secret is disclosed once, so the second may say less.
            let mut otherwise = lost(&second, &first, "");
            otherwise.retain(|member| {
                let mut later = moving_on(template).iter();
                !later.any(|moved| member.starts_with(moved))
            });
            assert_eq!(otherwise, Vec::<String>::new(), "{template}");
        }
        assert_eq!(records(instance).await, recorded, "{template} acts once");
        self.templates.insert(template.to_owned());
        first
    }
}

/// The members of the answer of `template`, by their pointers, that tell how
/// far what the first request began has come since.
fn moving_on(template: &str) -> &'static [&'static str] {
    match template {
        "/v1/examinations/{examination}/entries/{entry}/termination" => {
            &["/attempt_open", "/state"]
        }
        "/v1/examinations/{examination}/rescoring" => &["/rescoring"],
        "/v1/examinations/{examination}/cohort-scoring" => &["/computing", "/last_computation"],
        _ => &[],
    }
}

/// How many acts the audit trail of `instance` holds.
async fn records(instance: &Instance) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM audit_records")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the records are counted")
}

/// The body `template` is sent with.
fn body_of(template: &str) -> Option<Value> {
    body(&Method::POST, template, &identifier_of_none("record"))
}

/// The body the creation or the change `template` of content is sent with,
/// which holds the question `question` where its kind holds one.
fn content(template: &str, question: Option<&String>) -> Value {
    let mut stated = body_of(template).expect("a body");
    for place in ["/items/0/item", "/parts/0/sections/0/items/0/item"] {
        if let Some(item) = stated.pointer_mut(place) {
            *item = json!(question.expect("a question before what holds it"));
        }
    }
    stated
}

/// Creates and changes each kind of content.
async fn ask_of_content(repeated: &mut Repeated, by: (&Instance, &str)) {
    let mut created: Vec<String> = Vec::new();
    for (collection, versions) in OF_CONTENT {
        let [first, change] = [collection, versions].map(|of| Some(content(of, created.get(1))));
        let stored = repeated.twice(by, (collection, &[]), first).await;
        let id = id_of(&stored).to_owned();
        repeated.twice(by, (versions, &[&id]), change).await;
        created.push(id);
    }
    let anthropology = "upper-secondary-anthropology";
    let made = "/v1/test-templates/{template}/tests";
    let stated = tests_from_templates::filled(anthropology, &created[1]);
    repeated
        .twice(by, (made, &[anthropology]), Some(stated))
        .await;
}

/// Exchanges a question of an imported test.
async fn ask_of_an_exchange(repeated: &mut Repeated, by @ (instance, session): (&Instance, &str)) {
    let imported = import_package(instance, session, &timed_package(1..=2, 60)).await;
    let imported: Value = imported.json();
    let content = imported["content"].as_array().expect("the content");
    let of = |kind: &str| content.iter().find(|content| content["kind"] == kind);
    let test = id_of(of("test").expect("a test"));
    let exchange = "/v1/tests/{test}/question-exchanges";
    let mut stated = body_of(exchange).expect("a body");
    stated["questions"][0]["item"] = of("item").expect("an item")["id"].clone();
    repeated.twice(by, (exchange, &[test]), Some(stated)).await;
}

/// Creates a candidate record, a group, a staff member, and a platform
/// credential, and acts on the last two.
async fn ask_of_people(repeated: &mut Repeated, by: (&Instance, &str)) {
    for collection in ["/v1/candidate-records", "/v1/groups"] {
        repeated
            .twice(by, (collection, &[]), body_of(collection))
            .await;
    }
    let members = "/v1/staff-members";
    let invited = repeated.twice(by, (members, &[]), body_of(members)).await;
    let member = id_of(&invited["staff_member"]);
    for act in [
        "/v1/staff-members/{staff_member}/deactivation",
        "/v1/staff-members/{staff_member}/activation",
        "/v1/staff-members/{staff_member}/reset",
    ] {
        repeated.twice(by, (act, &[member]), None).await;
    }
    let credentials = "/v1/platform-credentials";
    let issued = repeated
        .twice(by, (credentials, &[]), body_of(credentials))
        .await;
    let revocation = "/v1/platform-credentials/{credential}/revocation";
    repeated
        .twice(
            by,
            (revocation, &[id_of(&issued["platform_credential"])]),
            None,
        )
        .await;
}

/// Creates an examination of `test` with the candidate `record`, whom it moves
/// to another room, tells an incident of that room, publishes it, and
/// releases its start code; gives its identifier.
async fn ask_of_a_draft(
    repeated: &mut Repeated,
    by: (&Instance, &str),
    (test, record): (&Value, &Value),
) -> String {
    let mut members = examination_members(test, &open_window());
    members["title"] = json!("Resit");
    members["start_code_minutes"] = json!(15);
    let created = repeated
        .twice(by, ("/v1/examinations", &[]), Some(members))
        .await;
    let examination = id_of(&created);
    for (act, body) in [
        (
            "entries",
            Some(json!({ "candidate_records": [record], "room": "Lab 2" })),
        ),
        (
            "room-change",
            Some(json!({ "from": "Lab 2", "to": [{ "room": "Lab 3", "entries": 1 }] })),
        ),
        (
            "incidents",
            Some(json!({ "text": "Power cut", "room": "Lab 3" })),
        ),
        ("publication", None),
        ("start-code", None),
    ] {
        let path = format!("/v1/examinations/{{examination}}/{act}");
        repeated.twice(by, (&path, &[examination]), body).await;
    }
    examination.to_owned()
}

/// Conducts an examination of five entries, and prepares a second one.
async fn ask_of_an_examination(repeated: &mut Repeated) {
    let kernel_url = provatia_kernel_testing::kernel_url();
    let published = Published::as_staff(
        Unserved::new(kernel_url.as_str()).await,
        (&timed_package(1..=1, 3_000), 5),
        &open_window(),
        &Role::ALL,
    )
    .await;
    let by = (&published.instance, published.session.as_str());
    let this = published.examination.as_str();
    let entries = published.entries().await;
    let [ill, turned_away, admitted, waiting, _] = entries.as_slice() else {
        panic!("five entries: {entries:?}")
    };

    let held = published.read().await;
    let test = json!({ "id": held["test"], "version": held["test_version"] });
    let resit = ask_of_a_draft(repeated, by, (&test, &waiting["candidate_record"])).await;

    let every = |act: &str| format!("/v1/examinations/{{examination}}/{act}");
    let of_entry = |act: &str| format!("/v1/examinations/{{examination}}/entries/{{entry}}/{act}");
    let ill = id_of(ill);
    for (act, body) in [
        ("incidents", Some(json!({ "text": "Nosebleed" }))),
        ("access-code", None),
        ("withdrawal", None),
        ("reinstatement", None),
        (
            "move",
            Some(json!({
                "examination": resit, "reason": "Taken ill", "attempt": null, "attempt_open": false,
            })),
        ),
    ] {
        repeated
            .twice(by, (&of_entry(act), &[this, ill]), body)
            .await;
    }

    let entry_of = |entry: &Value| {
        let (entry, _) = published
            .codes
            .iter()
            .find(|(coded, _)| coded.to_string() == id_of(entry))
            .expect("the entry has a code");
        *entry
    };
    published.enter(entry_of(turned_away)).await;
    repeated
        .twice(
            by,
            (&of_entry("refusal"), &[this, id_of(turned_away)]),
            None,
        )
        .await;
    let first = published.enter(entry_of(admitted)).await;
    let one = &[this, id_of(admitted)];
    repeated
        .twice(by, (&of_entry("admission"), one), None)
        .await;
    let second = published.enter(entry_of(waiting)).await;
    repeated
        .twice(by, (&every("admission"), &[this]), None)
        .await;
    for token in [&first, &second] {
        let started = published.start(token).await;
        assert_eq!(started.status(), StatusCode::OK, "{}", started.text());
    }
    for act in ["suspension", "resumption", "time"] {
        let time = (act == "time").then(|| json!({ "seconds": 60 }));
        repeated
            .twice(by, (&of_entry(act), one), time.clone())
            .await;
        repeated.twice(by, (&every(act), &[this]), time).await;
    }
    repeated
        .twice(
            by,
            (&of_entry("termination"), one),
            Some(json!({ "reason": MISCONDUCT })),
        )
        .await;
    ask_of_a_key(repeated, by, this).await;
    repeated.twice(by, (&every("close"), &[this]), None).await;
    published.completed(2).await;
    let looked_into = json!({ "entries": [one[1]], "reason": "Being looked into" });
    repeated
        .twice(by, (&every("hold"), &[this]), Some(looked_into))
        .await;
    let cleared = json!({ "reason": "The telephone was not theirs" });
    repeated
        .twice(by, (&of_entry("termination-lifting"), one), Some(cleared))
        .await;
    for act in ["report/signatures", "release"] {
        repeated.twice(by, (&every(act), &[this]), None).await;
    }
}

/// Says that a key is right which the count of the answers, written here in its
/// place, puts in doubt.
async fn ask_of_a_key(repeated: &mut Repeated, by: (&Instance, &str), examination: &str) {
    let template = "/v1/examinations/{examination}/key-confirmation";
    let named = body_of(template).expect("a key");
    let question = json!({ "item": named["item"], "version": named["version"], "title": "Mars" });
    let doubted = json!([{
        "opened": 30, "right": 0, "key_doubted": true, "corrected": false, "question": question,
    }]);
    sqlx::query(
        "INSERT INTO right_answers (organization_id, examination_id, to_check, doubted)
         SELECT organization_id, examination_id, $1, 1 FROM examinations
         WHERE state = 'published'",
    )
    .bind(doubted)
    .execute(&by.0.database.pool)
    .await
    .expect("the count is kept");
    repeated
        .twice(by, (template, &[examination]), Some(named))
        .await;
}

/// Marks an essay twice, decides between the marks, and corrects the score.
async fn ask_of_marking(repeated: &mut Repeated) {
    let (published, [first, second]) =
        essay_of_two_markers(("SCORE", "float"), 1.0, "higher").await;
    let instance = &published.instance;
    let third = published
        .staff_session("citra@example.org", &Role::ALL)
        .await;
    let item = &[published.examination.as_str(), "ESSAY"];
    let take = "/v1/examinations/{examination}/items/{item_key}/next-response";
    let decide = "/v1/examinations/{examination}/items/{item_key}/next-adjudication";
    let mut response = String::new();
    for (session, template, score) in [(&first, take, 2), (&second, take, 5), (&third, decide, 4)] {
        let by = (instance, session.as_str());
        let taken = repeated.twice(by, (template, item), None).await;
        response = id_of(&taken).to_owned();
        let values = json!({ "values": { "SCORE": score } });
        let mark = "/v1/responses/{response}/marks";
        repeated.twice(by, (mark, &[&response]), Some(values)).await;
    }
    let correction = "/v1/responses/{response}/corrections";
    repeated
        .twice(
            (instance, &third),
            (correction, &[&response]),
            Some(json!({ "outcome": "SCORE", "value": 3, "reason": "Appeal upheld" })),
        )
        .await;
}

/// Scores two closed examinations again: one with a corrected item, and one
/// by its cohort.
async fn ask_of_scoring(repeated: &mut Repeated) {
    let rescored = Rescored::new().await;
    let (item, version) = rescored
        .version_with("ChoiceB</qti-value>", "ChoiceA</qti-value>")
        .await;
    repeated
        .twice(
            (&rescored.published.instance, &rescored.administrator),
            (
                "/v1/examinations/{examination}/rescoring",
                &[&rescored.published.examination],
            ),
            Some(json!({ "item": item, "version": version, "reason": "Wrong key" })),
        )
        .await;

    let mut members = open_window();
    members["cohort_scores"] = json!([standardised(500.0)]);
    let published = Published::by_administrator((&cohort_package(PU_STD), 1), &members).await;
    let closed = published.close().await;
    assert_eq!(closed.status(), StatusCode::OK, "{}", closed.text());
    let by = (&published.instance, published.session.as_str());
    repeated
        .twice(
            by,
            (
                "/v1/examinations/{examination}/cohort-scoring",
                &[&published.examination],
            ),
            None,
        )
        .await;
}

/// services/api-conventions#Repeated admission
/// platform/questions#Creation repeated
#[tokio::test]
async fn every_request_with_an_idempotency_key_acts_once_and_is_answered_alike() {
    let mut repeated = Repeated {
        templates: BTreeSet::from(OF_FILES.map(str::to_owned)),
        count: 0,
    };
    let (instance, session, _) = signed_in(&Role::ALL).await;
    ask_of_content(&mut repeated, (&instance, &session)).await;
    ask_of_an_exchange(&mut repeated, (&instance, &session)).await;
    ask_of_people(&mut repeated, (&instance, &session)).await;
    ask_of_an_examination(&mut repeated).await;
    ask_of_marking(&mut repeated).await;
    ask_of_scoring(&mut repeated).await;

    let description: Value = serde_json::from_str(&DESCRIPTION).expect("the description");
    let taking: BTreeSet<String> = description["paths"]
        .as_object()
        .expect("the paths")
        .iter()
        .filter(|(_, item)| {
            let parameters = item["post"]["parameters"].as_array();
            parameters
                .into_iter()
                .flatten()
                .any(|parameter| parameter["name"] == "Idempotency-Key")
        })
        .map(|(template, _)| template.clone())
        .collect();
    assert_eq!(repeated.templates, taking, "every request that takes a key");
}

#[tokio::test]
async fn a_creation_repeated_once_its_content_is_deleted_creates_no_other() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let create = async |collection: &str, stated: &Value| {
        instance
            .with_session(Method::POST, collection, &session)
            .header("Idempotency-Key", collection.trim_start_matches("/v1/"))
            .json(stated)
            .send_checked()
            .await
    };
    let mut created: Vec<(&str, Value, String)> = Vec::new();
    for (collection, _) in OF_CONTENT {
        let stated = content(collection, created.get(1).map(|(.., id)| id));
        let answer = create(collection, &stated).await;
        assert_eq!(answer.status(), StatusCode::CREATED, "{}", answer.text());
        let id = id_of(&answer.json()).to_owned();
        created.push((collection, stated, id));
    }
    for (collection, stated, id) in created.iter().rev() {
        let path = format!("/v1/content/{id}");
        let deleted = instance.with_session(Method::DELETE, &path, &session);
        let deleted = deleted.send_checked().await;
        assert_eq!(deleted.status(), StatusCode::NO_CONTENT, "{collection}");

        let repeated = create(collection, stated).await;

        assert_eq!(repeated.status(), StatusCode::NOT_FOUND, "{collection}");
    }
}
