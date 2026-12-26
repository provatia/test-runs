//! Organisation isolation: every staff endpoint that names a resource, as
//! the published description lists them, answers an identifier of another
//! organisation's resource exactly as one that names no resource, and
//! finds the resource for its own organisation; and a list holds the
//! organisation's own resources alone.

use std::collections::HashMap;

use provatia_kernel_testing::IssuedCredential;
use provatia_platform::access::Role;
use provatia_platform::endpoints::DESCRIPTION;
use provatia_platform::id::TestId;
use reqwest::header::CONTENT_TYPE;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::staff_operations::{
    StaffOperation, body, filled, identifier_of_none, staff_operations, with_body,
};
use crate::instance::{Answer, Instance, SendChecked};
use crate::question_files;
use crate::support::{Published, SCOPES, the_attempt, written_and_drawn, written_window};

/// An assembly of a test of the one item `item`.
fn assembly(item: &Value) -> Value {
    json!({
        "title": "Essay",
        "navigation_mode": "linear",
        "parts": [{
            "title": "Essay",
            "sections": [{ "title": "Essay", "items": [{ "item": item }] }],
        }],
    })
}

/// The answer to `operation` with `session`, its path filled from `values`
/// and its body naming `record`.
async fn answer(
    instance: &Instance,
    session: &str,
    operation: &StaffOperation,
    values: &HashMap<String, String>,
    record: &str,
) -> Answer {
    let path = filled(&operation.template, |name| values[name].clone());
    let request = instance.with_session(operation.method.clone(), &path, session);
    let body = body(&operation.method, &operation.template, record);
    with_body(request, &operation.method, body.as_ref())
        .send_checked()
        .await
}

/// Whether `operation` changes nothing: a GET, or a POST that asks for score
/// reports as a document in a language.
fn only_reads(operation: &StaffOperation) -> bool {
    operation.method == Method::GET
        || matches!(
            operation.template.as_str(),
            "/v1/examinations/{examination}/results/reports"
                | "/v1/reports/{report_number}/document"
        )
}

/// What an answer tells of the resource: its status and, for a refusal,
/// its problem code and the fields it names, without the details, which
/// may quote the identifier.
fn outcome(answer: &Answer) -> (StatusCode, Value, Vec<Value>) {
    if answer.status().is_success() {
        return (answer.status(), Value::Null, Vec::new());
    }
    let problem: Value = answer.json();
    let fields = problem["errors"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|error| error["field"].clone())
        .collect();
    (answer.status(), problem["code"].clone(), fields)
}

/// Creates the candidate records `references` in the organisation of
/// `session`, and returns the first's identifier.
async fn create_records(instance: &Instance, session: &str, references: &[&str]) -> String {
    let mut first = None;
    for reference in references {
        let record = instance
            .post(
                "/v1/candidate-records",
                session,
                &json!({ "name": "Ani Wulandari", "reference": reference }),
            )
            .await
            .json_with(StatusCode::CREATED);
        first.get_or_insert_with(|| record["id"].as_str().expect("an identifier").to_owned());
    }
    first.expect("a record")
}

/// Two organisations on one instance. The second holds a resource of every
/// kind an endpoint names: a staff member, a platform credential, a candidate
/// record, an examination, an entry, an attempt with a drawing, the drawing
/// as a response to mark, which its administrator has taken, the essay, an
/// item its examination's test pins, so that no request deletes it, a preview
/// of the essay, a test assembled from it, and a group. The first holds an
/// administrator and three candidate records.
struct TwoOrganizations {
    second: Published,
    /// An administrator's staff session in the second organisation.
    second_session: String,
    /// An administrator's staff session in the first organisation.
    session: String,
    /// A candidate record of the first organisation.
    record: String,
    /// The second organisation's resources, by the parameter that names them.
    theirs: HashMap<String, String>,
    /// Identifiers that name no resource, by the parameter that names them.
    none: HashMap<String, String>,
}

impl TwoOrganizations {
    async fn new() -> Self {
        let second = written_and_drawn().await;
        let entries = second.entries().await;
        let second_session = second
            .staff_session("dewi@example.org", &[Role::Administrator])
            .await;
        // The photo of each candidate, which an entry's photo returns.
        second
            .instance
            .patch(
                "/v1/organization",
                &second_session,
                &json!({ "photo_retention_days": 30 }),
            )
            .await;
        for entry in &entries {
            let record = entry["candidate_record"].as_str().expect("a record");
            let stored = second
                .instance
                .with_session(
                    Method::PUT,
                    &format!("/v1/candidate-records/{record}/photo"),
                    &second_session,
                )
                .header(CONTENT_TYPE, "image/png")
                .body(include_bytes!("../../../../content/planets/images/mars.png").to_vec())
                .send_checked()
                .await;
            assert_eq!(stored.status(), StatusCode::OK, "{}", stored.text());
        }
        let taken: Value = second.take_item(&second_session, "DRAWING").await.json();
        let attempt = the_attempt(&second).await;
        let result = second
            .instance
            .read(&format!("/v1/attempts/{attempt}/result"), &second_session)
            .await;
        let drawing = result["items"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|item| item["key"] == "DRAWING")
            .expect("the drawing");
        create_records(
            &second.instance,
            &second.session,
            &["2028-0002", "2028-0003"],
        )
        .await;
        let identifier = |value: &Value| value.as_str().expect("an identifier").to_owned();
        let mut theirs = HashMap::from([
            ("record", identifier(&entries[0]["candidate_record"])),
            ("examination", second.examination.clone()),
            ("entry", second.entry().to_string()),
            ("response", identifier(&taken["id"])),
            ("attempt", attempt.as_str().to_owned()),
            (
                "file",
                identifier(&drawing["responses"]["RESPONSE"]["base"]["file"]["id"]),
            ),
            ("item_key", "ESSAY".to_owned()),
            ("outcome", "THETA".to_owned()),
            ("version", "1".to_owned()),
            ("report_number", report_of(&second).await),
        ]);
        theirs.extend(administered(&second, &second_session).await);
        let theirs: HashMap<String, String> = theirs
            .into_iter()
            .map(|(name, identifier)| (name.to_owned(), identifier))
            .collect();
        let credential = IssuedCredential::for_new_tenant("Southfield", &SCOPES).await;
        let first = second
            .instance
            .database
            .bind_organization("Southfield Examinations Board", &credential.secret)
            .await;
        let session = second
            .instance
            .staff_session(first, "wayan@example.org", &[Role::Administrator])
            .await;
        let record = create_records(
            &second.instance,
            &session,
            &["2027-0001", "2027-0002", "2027-0003"],
        )
        .await;
        Self {
            second,
            second_session,
            session,
            record,
            none: theirs
                .keys()
                .map(|name| (name.clone(), identifier_of_none(name)))
                .collect(),
            theirs,
        }
    }

    /// Fails unless each of `operations`, with the first organisation's
    /// session, answers the second's resources as it answers none.
    async fn assert_answered_as_none(&self, operations: &[StaffOperation]) {
        for operation in operations {
            let instance = &self.second.instance;
            let of_another = answer(
                instance,
                &self.session,
                operation,
                &self.theirs,
                &self.record,
            )
            .await;
            let of_none =
                answer(instance, &self.session, operation, &self.none, &self.record).await;
            assert_eq!(
                outcome(&of_another),
                outcome(&of_none),
                "{} {}",
                operation.method,
                operation.template
            );
        }
    }

    /// Fails unless an entry of the second organisation's candidate record
    /// in a draft of the first is refused as one of no record.
    async fn assert_entry_refused_as_none(&self) {
        let instance = &self.second.instance;
        let window = written_window();
        let draft = instance.post("/v1/examinations", &self.session, &json!({
                "title": "Mars", "test": TestId::generate().to_string(), "test_version": 1,
                "attempt_limit": 1, "opens_at": window["opens_at"], "closes_at": window["closes_at"],
            })).await.json_with(StatusCode::CREATED);
        let path = format!(
            "/v1/examinations/{}/entries",
            draft["id"].as_str().expect("an identifier")
        );
        let entering = async |record: &str| {
            let entered = json!({ "candidate_records": [record] });
            instance.post(&path, &self.session, &entered).await
        };
        assert_eq!(
            outcome(&entering(&self.theirs["record"]).await),
            outcome(&entering(&self.none["record"]).await),
        );
    }

    /// The references of the candidate records the first organisation lists.
    async fn listed_references(&self) -> Vec<String> {
        let listed = self
            .second
            .instance
            .get("/v1/candidate-records", &self.session)
            .await
            .json_with(StatusCode::OK);
        listed["data"]
            .as_array()
            .expect("a page")
            .iter()
            .map(|record| {
                record["reference"]
                    .as_str()
                    .expect("a reference")
                    .to_owned()
            })
            .collect()
    }

    /// Fails unless each of `operations` finds the second organisation's
    /// resources for its own administrator, as a handler that acts for no
    /// organisation, finding nothing, would not. Each comes before those that
    /// take away what it acts on:
    ///
    /// 1. what only reads, a score report among it, which the withdrawal of
    ///    its entry withdraws;
    /// 2. the other changes;
    /// 3. the close of the examination;
    /// 4. the erasure of the candidate record, with its entry, and the deletion
    ///    of the group;
    /// 5. the end of the staff session itself.
    ///
    /// The attempt has no outcome a CAT engine sets: `left_out_outcomes` gives
    /// one of its own organisation's.
    async fn assert_found_by_their_own(&self, operations: &[StaffOperation]) {
        let mut operations: Vec<&StaffOperation> = operations
            .iter()
            .filter(|operation| !operation.template.contains("{outcome}"))
            .collect();
        operations.sort_by_key(|operation| {
            (
                operation.template == "/v1/me/staff-sessions/{staff_session}",
                operation.method == Method::DELETE
                    && ["/v1/candidate-records/{record}", "/v1/groups/{group}"]
                        .contains(&operation.template.as_str()),
                operation.template.ends_with("/close"),
                !only_reads(operation),
            )
        });
        for operation in operations {
            let found = answer(
                &self.second.instance,
                &self.second_session,
                operation,
                &self.theirs,
                &self.theirs["record"],
            )
            .await;
            assert_ne!(
                outcome(&found).1,
                json!("not_found"),
                "{} {}",
                operation.method,
                operation.template
            );
        }
    }
}

/// The number of a score report of the attempt of `second`, issued as the queue
/// would once its essay and its drawing had their marks.
async fn report_of(second: &Published) -> String {
    let database = &second.instance.database;
    let examination = second.examination.parse().expect("an examination");
    let organization = second.organization().await;
    database.issue_reports(organization, examination).await;
    sqlx::query_scalar("SELECT report_number FROM score_reports")
        .fetch_one(&database.pool)
        .await
        .expect("the report")
}

/// The identifiers of what the second organisation's administrator, whose
/// staff session in `second` is `session`, finds or creates there:
/// themselves, that session, the essay, a preview of it and a test assembled
/// from it, a group, a passage, a question set, a file of a question, and a
/// platform credential, by the parameter that names each.
async fn administered(second: &Published, session: &str) -> Vec<(&'static str, String)> {
    let identifier = |value: &Value| value.as_str().expect("an identifier").to_owned();
    let instance = &second.instance;
    let dewi = instance
        .get("/v1/me", session)
        .await
        .json_with(StatusCode::OK);
    let sessions = instance
        .get("/v1/me/staff-sessions", session)
        .await
        .json_with(StatusCode::OK);
    let items = instance
        .get("/v1/content?kind=item&title=essay", session)
        .await
        .json_with(StatusCode::OK);
    let group = instance
        .post("/v1/groups", session, &json!({ "name": "Year 12" }))
        .await
        .json_with(StatusCode::CREATED);
    let preview = instance
        .post(
            "/v1/previews",
            session,
            &json!({ "item": items["data"][0]["id"], "version": 1 }),
        )
        .await
        .json_with(StatusCode::CREATED);
    let test = instance
        .post("/v1/tests", session, &assembly(&items["data"][0]["id"]))
        .await
        .json_with(StatusCode::CREATED);
    let passage = json!({ "title": "Mars", "language": "en", "text": "<p>Mars is red.</p>" });
    let passage = instance
        .post("/v1/passages", session, &passage)
        .await
        .json_with(StatusCode::CREATED);
    let set = json!({ "title": "Ratios", "items": [{ "item": items["data"][0]["id"] }] });
    let set = instance
        .post("/v1/question-sets", session, &set)
        .await
        .json_with(StatusCode::CREATED);
    let (root, path) = question_files::place(
        &question_files::store(instance, session, "", question_files::MARS, "isolation").await,
    );
    let credential = instance
        .platform_credential(session, &["examinations:read"])
        .await;
    vec![
        ("staff_member", identifier(&dewi["id"])),
        ("staff_session", identifier(&sessions["data"][0]["id"])),
        ("content", identifier(&items["data"][0]["id"])),
        ("item", identifier(&items["data"][0]["id"])),
        ("preview", identifier(&preview["id"])),
        ("test", identifier(&test["id"])),
        ("group", identifier(&group["id"])),
        ("stimulus", identifier(&passage["id"])),
        ("section", identifier(&set["id"])),
        ("root", root),
        ("path", path),
        (
            "credential",
            identifier(&credential["platform_credential"]["id"]),
        ),
    ]
}

/// platform/organisations#Examination of another organisation
/// platform/organisations#Listing across organisations
#[tokio::test]
async fn every_staff_endpoint_answers_another_organizations_resource_as_none() {
    let organizations = TwoOrganizations::new().await;
    let description = serde_json::from_str(&DESCRIPTION).expect("the description is JSON");
    let mut operations = staff_operations(&description);
    // The templates are the same for every organisation.
    operations.retain(|operation| {
        operation.template.contains('{') && !operation.template.contains("{template}")
    });
    assert!(!operations.is_empty(), "the description names resources");

    organizations.assert_answered_as_none(&operations).await;
    organizations.assert_entry_refused_as_none().await;
    assert_eq!(
        organizations.listed_references().await,
        ["2027-0001", "2027-0002", "2027-0003"]
    );
    organizations.assert_found_by_their_own(&operations).await;
}
