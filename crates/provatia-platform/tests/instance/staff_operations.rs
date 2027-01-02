//! The staff operations of the API as its description lists them, each with
//! a path and a body a test sends it with.

use provatia_platform::id::{
    AttemptId, CandidateRecordId, EntryId, ExaminationId, FileId, GroupId, ItemId,
    PlatformCredentialId, PreviewId, ResponseToMarkId, RootId, SectionId, StaffMemberId,
    StaffSessionId, StimulusId, TestId,
};
use reqwest::header::CONTENT_TYPE;
use reqwest::{Method, RequestBuilder};
use serde_json::{Value, json};

/// A staff operation of the description.
#[derive(Debug, Clone)]
pub(crate) struct StaffOperation {
    /// Its method.
    pub(crate) method: Method,
    /// Its path, with the parameters by name.
    pub(crate) template: String,
    /// The description of its 403 response, empty when it has none.
    pub(crate) refusal: String,
}

/// Each staff operation of `description`, the API's, in the order of the
/// paths and the methods.
pub(crate) fn staff_operations(description: &Value) -> Vec<StaffOperation> {
    let mut operations = Vec::new();
    for (template, item) in description["paths"]
        .as_object()
        .expect("the description has paths")
    {
        for (method, operation) in item.as_object().expect("a path item") {
            let staff = operation["security"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|requirement| requirement.get("staff_session").is_some());
            if staff {
                operations.push(StaffOperation {
                    method: Method::from_bytes(method.to_uppercase().as_bytes()).expect("a method"),
                    template: template.clone(),
                    refusal: operation["responses"]["403"]["description"]
                        .as_str()
                        .unwrap_or_default()
                        .to_owned(),
                });
            }
        }
    }
    operations
}

/// `template` with each parameter replaced by what `value` gives for its
/// name.
pub(crate) fn filled(template: &str, mut value: impl FnMut(&str) -> String) -> String {
    template
        .split('/')
        .map(|segment| {
            segment
                .strip_prefix('{')
                .and_then(|name| name.strip_suffix('}'))
                .map_or_else(|| segment.to_owned(), &mut value)
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// An identifier of the type of the path parameter `name` that names no
/// resource.
pub(crate) fn identifier_of_none(name: &str) -> String {
    match name {
        "record" => CandidateRecordId::generate().to_string(),
        "examination" => ExaminationId::generate().to_string(),
        "entry" => EntryId::generate().to_string(),
        "response" => ResponseToMarkId::generate().to_string(),
        "attempt" => AttemptId::generate().to_string(),
        "file" => FileId::generate().to_string(),
        "staff_member" => StaffMemberId::generate().to_string(),
        "staff_session" => StaffSessionId::generate().to_string(),
        "credential" => PlatformCredentialId::generate().to_string(),
        "item_key" => "ESSAY".to_owned(),
        "outcome" => "THETA".to_owned(),
        "content" => "itm_01m92q79rwft48nwwxbdjt2j29".to_owned(),
        "item" => ItemId::generate().to_string(),
        "section" => SectionId::generate().to_string(),
        "stimulus" => StimulusId::generate().to_string(),
        "root" => RootId::generate().to_string(),
        "path" => "images/mars.png".to_owned(),
        "version" => "1".to_owned(),
        "preview" => PreviewId::generate().to_string(),
        "test" => TestId::generate().to_string(),
        "template" => "driving-licence".to_owned(),
        "group" => GroupId::generate().to_string(),
        "report_number" => "7K3M9QX2T4HW8RNC".to_owned(),
        _ => panic!("no identifier for the parameter {name}"),
    }
}

/// The JSON body the operation `method` `template` is sent with: one its
/// handler reads without refusal, since a handler reads its body before it
/// checks the scope, and which names `record` where it names a candidate
/// record. `None` for an operation that takes none, or a package, which is
/// checked after the scope.
pub(crate) fn body(method: &Method, template: &str, record: &str) -> Option<Value> {
    match (method.as_str(), template) {
        ("POST", "/v1/candidate-records") => {
            Some(json!({ "name": "Budi Santoso", "reference": "2027-0042" }))
        }
        ("POST", "/v1/examinations") => Some(json!({
            "title": "Mars",
            "test": TestId::generate().to_string(),
            "test_version": 1,
            "opens_at": "2027-01-11T08:00:00Z",
            "closes_at": "2027-01-11T10:00:00Z",
            "attempt_limit": 1,
        })),
        ("POST", "/v1/examinations/{examination}/entries" | "/v1/groups/{group}/members") => {
            Some(json!({ "candidate_records": [record] }))
        }
        (
            "POST",
            "/v1/examinations/{examination}/time"
            | "/v1/examinations/{examination}/entries/{entry}/time",
        ) => Some(json!({ "seconds": 600 })),
        (
            "POST",
            "/v1/reports/{report_number}/document"
            | "/v1/examinations/{examination}/results/reports",
        ) => Some(json!({ "language": "en", "time_zone": "Asia/Jakarta" })),
        ("POST", "/v1/examinations/{examination}/room-change") => {
            Some(json!({ "from": "Lab 2", "to": [{ "room": "Lab 3", "entries": 1 }] }))
        }
        ("POST", "/v1/examinations/{examination}/entries/{entry}/move") => Some(json!({
            "examination": "exm_01m9tjss3kekb9a7qh5bhk1t0n",
            "reason": "Taken ill",
            "attempt": null,
            "attempt_open": false,
        })),
        (
            "POST",
            "/v1/examinations/{examination}/entries/{entry}/withdrawal"
            | "/v1/examinations/{examination}/entries/{entry}/reinstatement"
            | "/v1/examinations/{examination}/entries/{entry}/termination"
            | "/v1/examinations/{examination}/entries/{entry}/termination-lifting",
        ) => Some(json!({ "reason": "Taken ill" })),
        (
            "POST",
            "/v1/examinations/{examination}/entries/{entry}/incidents"
            | "/v1/examinations/{examination}/incidents",
        ) => Some(json!({ "text": "Nosebleed" })),
        ("POST", "/v1/examinations/{examination}/entries/{entry}/access-code") => {
            Some(json!({ "include_open_attempt": true }))
        }
        ("PATCH", "/v1/me") => Some(json!({ "locale": "id" })),
        ("PATCH", "/v1/organization") => Some(json!({ "photo_retention_days": 365 })),
        ("PATCH", "/v1/candidate-records/{record}") => Some(json!({ "pnp_document": null })),
        (
            "POST",
            "/v1/examinations/{examination}/publication"
            | "/v1/examinations/{examination}/admission"
            | "/v1/examinations/{examination}/release"
            | "/v1/examinations/{examination}/report/signatures"
            | "/v1/examinations/{examination}/resumption"
            | "/v1/examinations/{examination}/suspension",
        ) => Some(json!({})),
        ("PATCH", "/v1/examinations/{examination}") => Some(json!({ "title": "Mars, resit" })),
        ("POST", "/v1/examinations/{examination}/entries/import") => {
            Some(json!({ "candidates": [{ "reference": "P001", "name": "Ani Wijaya" }] }))
        }
        ("PATCH", "/v1/examinations/{examination}/entries/{entry}") => {
            Some(json!({ "context_values": null }))
        }
        ("POST", "/v1/groups") | ("PATCH", "/v1/groups/{group}") => {
            Some(json!({ "name": "Year 12" }))
        }
        (
            "PUT",
            "/v1/attempts/{attempt}/result/outcomes/{outcome}"
            | "/v1/examinations/{examination}/entries/{entry}/outcomes/{outcome}",
        ) => Some(json!({ "value": 1.5 })),
        ("POST", "/v1/me/confirmation") => {
            Some(json!({ "password": "not the password set", "code": "000000" }))
        }
        ("POST", "/v1/me/password") => Some(json!({
            "current_password": "not the password set",
            "password": "tujuh belas huruf baru",
            "code": "000000",
        })),
        ("POST", "/v1/staff-members") => Some(json!({
            "email_address": format!("{}@example.org", StaffMemberId::generate()),
            "display_name": "Ani Wijaya",
            "roles": ["marker"],
        })),
        ("PATCH", "/v1/staff-members/{staff_member}") => {
            Some(json!({ "display_name": "Ani Wijaya" }))
        }
        ("POST", "/v1/platform-credentials") => Some(json!({
            "name": "Proctoring",
            "scopes": ["examinations:read"],
        })),
        _ => marking_body(method, template).or_else(|| content_body(method, template)),
    }
}

/// As [`body`], of an operation on marks and scores.
fn marking_body(method: &Method, template: &str) -> Option<Value> {
    Some(match (method.as_str(), template) {
        ("PUT", "/v1/examinations/{examination}/markers") => {
            json!({ "markers": [identifier_of_none("staff_member")] })
        }
        ("POST", "/v1/responses/{response}/corrections") => json!({
            "outcome": "SCORE", "value": 4, "reason": "Appeal 2027-014 upheld",
        }),
        ("POST", "/v1/responses/{response}/marks")
        | ("PUT", "/v1/responses/{response}/own-mark") => json!({ "values": { "SCORE": 3 } }),
        ("POST", "/v1/examinations/{examination}/key-confirmation") => {
            json!({ "item": "itm_01m92pkxq2ebc9va3d6mefk9v4", "version": 2 })
        }
        ("POST", "/v1/examinations/{examination}/hold") => {
            json!({ "entries": [identifier_of_none("entry")], "reason": "Being looked into" })
        }
        ("POST", "/v1/examinations/{examination}/rescoring") => json!({
            "item": "itm_01m92pkxq2ebc9va3d6mefk9v4", "version": 2, "reason": "Wrong key",
        }),
        ("POST", "/v1/examinations/{examination}/cohort-scoring") => {
            json!({ "reason": "Two candidates were withdrawn" })
        }
        _ => return None,
    })
}

/// As [`body`], of an operation of the item bank.
fn content_body(method: &Method, template: &str) -> Option<Value> {
    let question = json!({
        "kind": "one_answer",
        "language": "en",
        "text": "<p>Which planet is known as the red planet?</p>",
        "options": [{ "id": "A", "text": "Venus" }, { "id": "B", "text": "Mars" }],
        "right": "B",
    });
    let passage = json!({ "title": "Mars", "language": "en", "text": "<p>Mars is red.</p>" });
    match (method.as_str(), template) {
        ("POST", "/v1/previews" | "/v1/exports") => Some(json!({
            "test": "tst_01m92px12yf8qvgv88322cfnjs", "test_version": 1,
        })),
        ("POST", "/v1/questions") => Some(question),
        ("POST", "/v1/question-sets" | "/v1/question-sets/{section}/versions") => Some(json!({
            "title": "Ratios",
            "items": [{ "item": "itm_01m92pkxq2ebc9va3d6mefk9v4" }],
        })),
        ("POST", "/v1/passages") => Some(passage),
        ("POST", "/v1/passages/{stimulus}/versions") => {
            let mut changed = passage;
            changed["version"] = json!(1);
            Some(changed)
        }
        ("POST", "/v1/questions/{item}/versions") => {
            let mut changed = question;
            changed["version"] = json!(1);
            Some(changed)
        }
        ("POST", "/v1/tests" | "/v1/tests/{test}/versions") => Some(json!({
            "title": "Algebra 1",
            "navigation_mode": "linear",
            "parts": [{
                "title": "Algebra",
                "sections": [{
                    "title": "Equations",
                    "items": [{ "item": "itm_01m92pkxq2ebc9va3d6mefk9v4" }],
                }],
            }],
        })),
        ("POST", "/v1/tests/{test}/question-exchanges") => Some(json!({
            "version": 1,
            "questions": [{ "place": "I1", "item": "itm_01m92pkxq2ebc9va3d6mefk9v4" }],
        })),
        ("POST", "/v1/test-templates/{template}/tests") => Some(json!({
            "title": "Tryout",
            "sections": [{
                "qti_identifier": "ANT",
                "questions": [{ "item": "itm_01m92pkxq2ebc9va3d6mefk9v4" }],
            }],
        })),
        ("PATCH", "/v1/content/{content}") => Some(json!({ "topic": "Planets" })),
        _ => None,
    }
}

/// `request`, of `method`, with `body` in the media type the API reads it
/// in.
pub(crate) fn with_body(
    request: RequestBuilder,
    method: &Method,
    body: Option<&Value>,
) -> RequestBuilder {
    match body {
        Some(body) if *method == Method::PATCH => request
            .header(CONTENT_TYPE, "application/merge-patch+json")
            .body(body.to_string()),
        Some(body) => request.json(body),
        None => request,
    }
}
