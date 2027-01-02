//! The OpenAPI description: generated from the handlers, served without a
//! credential, and committed as `docs/platform-api/openapi.json`.

use std::collections::BTreeSet;

use provatia_service_testing::http_client;
use reqwest::{Method, StatusCode};
use serde_json::Value;

use crate::instance::{Instance, SendChecked};
use crate::support::{KERNEL, description};
use provatia_platform::endpoints::DESCRIPTION;

/// The description committed in the repository.
const COMMITTED: &str = include_str!("../../../../docs/platform-api/openapi.json");

#[test]
fn the_committed_description_is_generated_from_the_handlers() {
    assert!(
        COMMITTED == format!("{}\n", *DESCRIPTION),
        "docs/platform-api/openapi.json differs from the description the handlers generate; \
         regenerate it with: cargo run --package provatia-platform -- openapi > docs/platform-api/openapi.json"
    );
}

#[test]
fn every_503_describes_its_wait_and_every_401_its_challenge() {
    let committed: Value =
        serde_json::from_str(COMMITTED).expect("the committed description is JSON");
    let operations: Vec<(&String, &Value)> = committed["paths"]
        .as_object()
        .expect("the description's paths")
        .iter()
        .flat_map(|(path, item)| {
            let methods = item.as_object().expect("a path item");
            methods.values().map(move |operation| (path, operation))
        })
        .collect();
    for (path, operation) in operations {
        let described = |status: &str, name: &str| {
            let answer = &operation["responses"][status];
            answer.is_null() || answer["headers"].get(name).is_some()
        };
        assert!(described("503", "Retry-After"), "{path}: {operation}");
        assert!(described("401", "WWW-Authenticate"), "{path}: {operation}");
    }
}

/// services/api-conventions#Description retrieved
#[tokio::test]
async fn the_description_is_served_without_a_credential_and_names_every_endpoint() {
    let instance = Instance::start(KERNEL).await;
    let served = http_client()
        .get(instance.url().join("/v1/openapi.json").expect("a path"))
        .send_checked()
        .await;
    assert_eq!(served.status(), StatusCode::OK);
    let description: Value = served.json();
    assert_eq!(
        description,
        serde_json::from_str::<Value>(&DESCRIPTION).expect("the description is JSON")
    );

    let paths = description["paths"]
        .as_object()
        .expect("the description's paths");
    for (path, item) in paths {
        for method in item.as_object().expect("a path item").keys() {
            let method = Method::from_bytes(method.to_uppercase().as_bytes()).expect("a method");
            let answer = http_client()
                .request(method.clone(), instance.url().join(path).expect("a path"))
                .send_checked()
                .await;
            let status = answer.status();
            let body = answer.text();
            assert!(
                status != StatusCode::METHOD_NOT_ALLOWED
                    && !body.contains("no endpoint of the API"),
                "{method} {path} is described and not served: {status} {body}"
            );
        }
    }
}

/// Under a tag it does not list, an operation stands in a group of its own.
#[test]
fn every_operation_stands_under_one_tag_that_the_description_lists() {
    let committed: Value =
        serde_json::from_str(COMMITTED).expect("the committed description is JSON");
    let listed: Vec<&Value> = committed["tags"]
        .as_array()
        .expect("the description's tags")
        .iter()
        .map(|tag| &tag["name"])
        .collect();
    let astray: Vec<&Value> = committed["paths"]
        .as_object()
        .expect("the description's paths")
        .values()
        .flat_map(|item| item.as_object().expect("the operations of a path").values())
        .filter(
            |operation| match operation["tags"].as_array().map(Vec::as_slice) {
                Some([tag]) => !listed.contains(&tag),
                _ => true,
            },
        )
        .map(|operation| &operation["operationId"])
        .collect();
    assert!(astray.is_empty(), "{astray:?}");
}

/// platform/api-conventions#Operations that take a key
#[test]
fn every_operation_that_creates_or_acts_takes_an_idempotency_key_but_those_named() {
    let description = description();
    let takes_key = |operation: &Value| {
        operation["parameters"].as_array().is_some_and(|all| {
            all.iter()
                .any(|parameter| parameter["name"] == "Idempotency-Key")
        })
    };
    let without: Vec<&str> = description["paths"]
        .as_object()
        .expect("the description's paths")
        .iter()
        .filter(|(_, item)| item.get("post").is_some_and(|post| !takes_key(post)))
        .map(|(path, _)| path.as_str())
        .filter(|path| !path.starts_with("/v1/entry") && !path.starts_with("/v1/sign-"))
        .collect();
    assert_eq!(
        without,
        [
            "/v1/candidate-records/import",
            "/v1/examinations/{examination}/entries/import",
            "/v1/examinations/{examination}/results/reports",
            "/v1/exports",
            "/v1/groups/{group}/members",
            "/v1/me/confirmation",
            "/v1/me/password",
            "/v1/me/staff-sessions/end-others",
            "/v1/previews",
            "/v1/previews/{preview}/end",
            "/v1/reports/{report_number}/document",
            "/v1/staff-members/import",
        ]
    );
}

/// The operations that change or delete something that stands and take no
/// `If-Match`, by why they need none. A person's own, under `/v1/entry`,
/// `/v1/me`, and `/v1/sign-`, stand in no group, and neither do those that
/// create something beside what stands, which answer with 201.
const TAKEN_ON_WHAT_IS_THERE: [(&str, &[&str]); 3] = [
    (
        "an act of the moment, which the state of what it meets allows or refuses",
        &[
            "activate_staff_member",
            "admit_entry",
            "close_examination",
            "compute_cohort_scores",
            "deactivate_staff_member",
            "end_preview",
            "grant_time",
            "grant_time_to_examination",
            "hold_results",
            "lift_termination",
            "refuse_entry",
            "reinstate_entry",
            "release_start_code",
            "replace_access_code",
            "reset_staff_member",
            "resume_attempt",
            "resume_examination",
            "return_response",
            "suspend_attempt",
            "suspend_examination",
            "terminate_attempt",
            "withdraw_entry",
        ],
    ),
    (
        "the request names all that it changes, whatever a colleague changed of it",
        &[
            "add_entries",
            "add_group_members",
            "admit_every_waiting_entry",
            "confirm_key",
            "delete_group",
            "erase_candidate_record",
            "import_staff_members",
            "move_entry",
            "release_results",
            "remove_group_member",
            "remove_photo",
            "remove_staff_member_name",
            "rescore_examination",
            "revoke_platform_credential",
            "store_photo",
        ],
    ),
    (
        "it gives out a file, and changes nothing",
        &[
            "download_score_report",
            "download_score_reports",
            "export_content",
        ],
    ),
];

/// platform/api-conventions#Operations made on what was read
#[test]
fn every_operation_that_changes_what_stands_takes_if_match_but_those_named() {
    let description = description();
    let own = ["/v1/entry", "/v1/me", "/v1/sign-"];
    let paths = description["paths"].as_object().expect("the paths");
    let without: BTreeSet<&str> = paths
        .iter()
        .filter(|(path, _)| !own.iter().any(|own| path.starts_with(own)))
        .flat_map(|(_, item)| item.as_object().expect("the operations of a path"))
        .filter(|(method, operation)| {
            let parameters = operation["parameters"].as_array().into_iter().flatten();
            *method != "get"
                && operation["responses"].get("201").is_none()
                && !parameters.into_iter().any(|one| one["name"] == "If-Match")
        })
        .filter_map(|(_, operation)| operation["operationId"].as_str())
        .collect();
    let named = TAKEN_ON_WHAT_IS_THERE.iter();
    let named: BTreeSet<&str> = named.flat_map(|(_, all)| all.iter().copied()).collect();
    assert_eq!(without, named);
}

/// A member a response omits is declared optional and not `null`, and one
/// it gives as `null` is declared required, so that a client compares
/// with what it receives.
#[test]
fn no_member_of_a_response_is_both_optional_and_nullable() {
    let description = description();
    let mut walked = BTreeSet::new();
    let mut both = BTreeSet::new();
    for item in description["paths"]
        .as_object()
        .expect("the paths")
        .values()
    {
        for operation in item.as_object().expect("a path item").values() {
            optional_and_nullable(
                &description,
                &operation["responses"],
                &mut walked,
                &mut both,
            );
        }
    }
    assert_eq!(both, BTreeSet::<String>::new());
}

/// Adds to `both` each member of `schema`, and of the schemas it refers to
/// that are not in `walked`, that is optional and may be `null`.
fn optional_and_nullable(
    description: &Value,
    schema: &Value,
    walked: &mut BTreeSet<String>,
    both: &mut BTreeSet<String>,
) {
    match schema {
        Value::Object(members) => {
            if let Some(name) = members
                .get("$ref")
                .and_then(Value::as_str)
                .and_then(|reference| reference.strip_prefix("#/components/schemas/"))
                && walked.insert(name.to_owned())
            {
                let referred = &description["components"]["schemas"][name];
                optional_and_nullable(description, referred, walked, both);
            }
            let required = members.get("required").and_then(Value::as_array);
            let properties = members.get("properties").and_then(Value::as_object);
            for (name, property) in properties.into_iter().flatten() {
                let is_required = required.is_some_and(|all| all.iter().any(|one| one == name));
                if !is_required && is_nullable(property) {
                    both.insert(format!("{name}: {property}"));
                }
            }
            for value in members.values() {
                optional_and_nullable(description, value, walked, both);
            }
        }
        Value::Array(values) => {
            for value in values {
                optional_and_nullable(description, value, walked, both);
            }
        }
        _ => {}
    }
}

/// Whether `property` may be `null`.
fn is_nullable(property: &Value) -> bool {
    let typed = property["type"]
        .as_array()
        .is_some_and(|types| types.iter().any(|one| one == "null"));
    let alternative = ["oneOf", "anyOf"].iter().any(|key| {
        property[key]
            .as_array()
            .is_some_and(|all| all.iter().any(|one| one["type"] == "null"))
    });
    typed || alternative
}

/// A path parameter that names a resource refers to the schema of its
/// identifier, which gives its prefix; the others are an item's key, a
/// version's number, a content object's identifier, of one of four kinds,
/// a score report's number, which is printed without a prefix, the
/// identifier the test gives an outcome, the path of a file in its root, and
/// the signed address of a configuration of Safe Exam Browser.
#[test]
fn every_path_parameter_that_names_a_resource_is_a_typed_identifier() {
    let description = description();
    let mut untyped = BTreeSet::new();
    for (path, item) in description["paths"].as_object().expect("the paths") {
        for operation in item.as_object().expect("a path item").values() {
            let parameters = operation["parameters"].as_array().into_iter().flatten();
            for parameter in parameters.filter(|parameter| parameter["in"] == "path") {
                let name = parameter["name"].as_str().expect("a name");
                let typed = parameter["schema"]["$ref"]
                    .as_str()
                    .is_some_and(|reference| reference.ends_with("Id"));
                if !typed
                    && ![
                        "item_key",
                        "version",
                        "content",
                        "report_number",
                        "outcome",
                        "path",
                        "address",
                    ]
                    .contains(&name)
                {
                    untyped.insert(format!("{{{name}}} of {path}"));
                }
            }
        }
    }
    assert_eq!(untyped, BTreeSet::<String>::new());
}
