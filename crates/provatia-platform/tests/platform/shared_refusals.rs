//! The refusals every endpoint shares, each asked of every endpoint of the
//! description that takes what is refused: a path, a media type, and a body
//! that cannot be read, a database that does not answer, and a failure of
//! the platform.

use std::time::Duration;

use futures_util::{StreamExt, stream};
use provatia_platform::access::Role;
use provatia_platform::configuration;
use provatia_platform::id::{EntryId, ExaminationId};
use provatia_service_testing::{FreezingProxy, http_client};
use reqwest::header::{CONTENT_TYPE, COOKIE, HeaderMap, HeaderValue, ORIGIN};
use reqwest::{Method, RequestBuilder, StatusCode, Url};
use serde_json::{Value, json};

use crate::examinations::invalid_fields;
use crate::instance::staff_operations::{body, filled, identifier_of_none, with_body};
use crate::instance::{Answer, Instance, PUBLIC_URL, SendChecked, Served};
use crate::support::{KERNEL, description, published_entries, signed_in};

/// The operation that reads nothing but the description built into the
/// platform.
const DESCRIPTION: &str = "/v1/openapi.json";

/// The operation whose path holds a sealed address: any other address is
/// unknown to it before it reads the database, one that is not UTF-8 too.
const SEALED_ADDRESS: &str = "/v1/safe-exam-browser-configurations/{address}";

/// The operation that serves a file of content, to which a stylesheet may
/// refer with a query.
const QUESTION_FILE: &str = "/v1/question-files/{root}/{path}";

/// An operation of the description.
pub(crate) struct Operation {
    pub(crate) method: Method,
    pub(crate) template: String,
    /// The secret it takes, by the name of its security scheme.
    pub(crate) secret: Option<String>,
    /// The media type of the body it takes.
    pub(crate) media_type: Option<String>,
    /// The parameters of its query.
    pub(crate) query: Vec<String>,
    /// The descriptions of its refusals.
    refusals: String,
}

impl Operation {
    /// Whether it promises the problem `code`.
    pub(crate) fn promises(&self, code: &str) -> bool {
        self.refusals.contains(&format!("`{code}`"))
    }
}

/// Every operation of the description but [`DESCRIPTION`].
pub(crate) fn operations() -> Vec<Operation> {
    let description = description();
    let mut operations = Vec::new();
    for (template, item) in description["paths"].as_object().expect("the paths") {
        if template == DESCRIPTION {
            continue;
        }
        for (method, operation) in item.as_object().expect("a path item") {
            let first = |value: &Value| {
                let (name, _) = value.as_object()?.iter().next()?;
                Some(name.clone())
            };
            operations.push(Operation {
                method: Method::from_bytes(method.to_uppercase().as_bytes()).expect("a method"),
                template: template.clone(),
                secret: first(&operation["security"][0]),
                media_type: first(&operation["requestBody"]["content"]),
                query: operation["parameters"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|parameter| parameter["in"] == "query")
                    .map(|parameter| parameter["name"].as_str().expect("a name").to_owned())
                    .collect(),
                refusals: operation["responses"]
                    .as_object()
                    .expect("the responses")
                    .values()
                    .filter_map(|response| response["description"].as_str())
                    .collect(),
            });
        }
    }
    operations
}

/// A secret of each kind the endpoints take, which the instance accepts.
pub(crate) struct Secrets {
    pub(crate) session: String,
    pub(crate) entry_token: String,
    link: String,
    /// The address at which the configuration of Safe Exam Browser is
    /// served.
    address: String,
}

impl Secrets {
    /// An instance whose only organisation has an examination with an entry
    /// and an administrator, and a secret of each kind.
    async fn new() -> (Instance, Self) {
        let (instance, secrets, _, _) = Self::with_entry(KERNEL).await;
        (instance, secrets)
    }

    /// As [`Self::new`], with the kernel at `kernel`, and with the
    /// examination and its entry.
    pub(crate) async fn with_entry(kernel: &str) -> (Instance, Self, ExaminationId, EntryId) {
        let (instance, organization, examination, entries) = published_entries(kernel, 1).await;
        let session = instance
            .staff_session(organization, "rina@example.org", &Role::ALL)
            .await;
        let link = instance
            .invite(organization, "budi@example.org", &[Role::Marker])
            .await;
        let enter = async || {
            let answer = instance
                .request(Method::POST, "/v1/entry")
                .json(&json!({ "access_code": entries[0].1 }));
            answer.send_checked().await.json::<Value>()
        };
        let needs_the_browser = async |needed: bool| {
            sqlx::query(
                "UPDATE examinations SET safe_exam_browser = $1,
                     browser_exam_keys = CASE WHEN $1 THEN ARRAY[repeat('0', 64)] ELSE '{}' END",
            )
            .bind(needed)
            .execute(&instance.database.pool)
            .await
            .expect("the examination is changed");
        };
        needs_the_browser(true).await;
        let refused = enter().await;
        let address = refused["configuration"].as_str().expect("an address");
        let (_, address) = address.rsplit_once('/').expect("a path");
        needs_the_browser(false).await;
        let entered = enter().await;
        let entry_token = entered["entry_token"].as_str().expect("a token").to_owned();
        let secrets = Self {
            session,
            entry_token,
            link,
            address: address.to_owned(),
        };
        (instance, secrets, examination, entries[0].0)
    }

    /// A request of `operation` to the platform at `url`, with the secret it
    /// takes and each parameter of its path as `parameter` gives it, but the
    /// sealed address, which is the one that the examination has.
    pub(crate) fn request(
        &self,
        url: &Url,
        operation: &Operation,
        mut parameter: impl FnMut(&str) -> String,
    ) -> RequestBuilder {
        let path = filled(&operation.template, |name| match name {
            "address" => self.address.clone(),
            _ => parameter(name),
        });
        let request = http_client()
            .request(
                operation.method.clone(),
                url.join(&path).expect("a path of the API"),
            )
            .timeout(Duration::from_secs(90));
        match operation.secret.as_deref() {
            Some("staff_session") => request
                .header(ORIGIN, PUBLIC_URL.trim_end_matches('/'))
                .header(
                    COOKIE,
                    format!("__Host-provatia-staff-session={}", self.session),
                ),
            Some("entry_token") => request.bearer_auth(&self.entry_token),
            Some("sign_in_link") => request.bearer_auth(&self.link),
            Some(other) => panic!("no secret for the scheme {other}"),
            None => request,
        }
    }
}

/// An identifier for the path parameter `name` that names no resource.
pub(crate) fn none(name: &str) -> String {
    match name {
        "report_number" => "0123456789ABCDEF".to_owned(),
        "organization" => "org_01m92q79rwft48nwwxbdjt2j29".to_owned(),
        _ => identifier_of_none(name),
    }
}

/// The body `operation` is sent with, which its handler reads without
/// refusal.
pub(crate) fn body_of(operation: &Operation) -> Option<Value> {
    match operation.template.as_str() {
        "/v1/entry" if operation.method == Method::POST => {
            Some(json!({ "access_code": "0000-0000-0000" }))
        }
        "/v1/sign-in" => Some(json!({
            "email_address": "rina@example.org", "password": "not the password set", "code": "000000",
        })),
        "/v1/sign-in-link/password" => Some(json!({ "password": "tujuh belas huruf baru" })),
        "/v1/sign-in-link/enrollment/confirmation" => Some(json!({ "code": "000000" })),
        "/v1/entry/reports/{report_number}/document" => {
            Some(json!({ "language": "en", "time_zone": "Asia/Jakarta" }))
        }
        "/v1/entry/attempts/{attempt}/choice" => Some(json!({ "choice": "kept" })),
        template => body(&operation.method, template, &identifier_of_none("record")),
    }
}

/// What `answer`, of `operation`, is instead of the problem `code` with
/// `status`.
pub(crate) fn departure(
    answer: &Answer,
    status: StatusCode,
    code: &str,
    operation: &Operation,
) -> Option<String> {
    let as_expected = answer.status() == status && answer.json::<Value>()["code"] == code;
    (!as_expected).then(|| {
        format!(
            "{} {} answers {}, not {code}: {}",
            operation.method,
            operation.template,
            answer.status(),
            answer.text()
        )
    })
}

/// The requests sent at once: fewer than the 128 connections macOS lets
/// wait to be accepted, over which it resets one.
const AT_ONCE: usize = 64;

/// Asks the platform at `url` for every operation, [`AT_ONCE`] together, and
/// fails unless each is refused with `status` and `code`.
async fn all_refuse(url: &Url, secrets: &Secrets, status: StatusCode, code: &str) {
    let operations = operations();
    let requests = operations.iter().map(|operation| async move {
        let request = secrets.request(url, operation, none);
        let body = body_of(operation);
        let answer = with_body(request, &operation.method, body.as_ref())
            .send_checked()
            .await;
        (operation, answer)
    });
    let answers: Vec<_> = stream::iter(requests)
        .buffer_unordered(AT_ONCE)
        .collect()
        .await;
    let departures: Vec<String> = answers
        .iter()
        .filter_map(|(operation, answer)| departure(answer, status, code, operation))
        .collect();
    assert!(departures.is_empty(), "{departures:#?}");
}

#[tokio::test]
async fn every_endpoint_refuses_a_path_that_is_not_utf_8() {
    let (instance, secrets) = Secrets::new().await;
    let mut departures = Vec::new();
    for operation in &operations() {
        if !operation.template.contains('{') || operation.template == SEALED_ADDRESS {
            continue;
        }
        let body = body_of(operation);
        let request = secrets.request(instance.url(), operation, |_| "%FF".to_owned());
        let answer = with_body(request, &operation.method, body.as_ref())
            .send_checked()
            .await;
        departures.extend(departure(
            &answer,
            StatusCode::BAD_REQUEST,
            "malformed_request",
            operation,
        ));
    }
    assert!(departures.is_empty(), "{departures:#?}");
}

/// services/api-conventions#Misspelt filter
/// services/api-conventions#File of content with a query
#[tokio::test]
async fn every_endpoint_but_that_of_a_file_refuses_a_parameter_it_does_not_take() {
    let (instance, secrets) = Secrets::new().await;
    let mut departures = Vec::new();
    for operation in &operations() {
        let request = secrets
            .request(instance.url(), operation, none)
            .query(&[("titel", "Mars")]);
        let answer = with_body(request, &operation.method, body_of(operation).as_ref())
            .send_checked()
            .await;
        if operation.template == QUESTION_FILE {
            assert_eq!(answer.json::<Value>()["code"], "kernel_unavailable");
            continue;
        }
        let refused = departure(
            &answer,
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid_request",
            operation,
        );
        if refused.is_none() {
            assert_eq!(answer.json::<Value>()["errors"][0]["field"], "titel");
        }
        departures.extend(refused);
    }
    assert!(departures.is_empty(), "{departures:#?}");
}

#[tokio::test]
async fn every_endpoint_that_takes_json_refuses_another_media_type_and_what_is_not_json() {
    let (instance, secrets) = Secrets::new().await;
    let mut departures = Vec::new();
    for operation in &operations() {
        let Some(media_type) = operation
            .media_type
            .as_deref()
            .filter(|media_type| media_type.ends_with("json"))
        else {
            continue;
        };
        for (sent, status, code) in [
            (
                "text/plain",
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "unsupported_media_type",
            ),
            (media_type, StatusCode::BAD_REQUEST, "malformed_request"),
        ] {
            let answer = secrets
                .request(instance.url(), operation, none)
                .header(CONTENT_TYPE, sent)
                .body("{")
                .send_checked()
                .await;
            departures.extend(departure(&answer, status, code, operation));
        }
    }
    assert!(departures.is_empty(), "{departures:#?}");
}

/// services/api-conventions#Faults within an object and beside it
#[tokio::test]
async fn a_change_at_fault_within_an_object_and_beside_it_names_both() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    for (template, change, fields) in [
        (
            "/v1/candidate-records/{record}",
            json!({
                "name": "",
                "access_needs": {
                    "breaks": "yes",
                    "more_time": { "multiplier": "much" },
                },
            }),
            vec![
                "/name",
                "/access_needs/more_time/multiplier",
                "/access_needs/breaks",
            ],
        ),
        (
            "/v1/examinations/{examination}",
            json!({
                "title": "",
                "context_values": { "COHORT": "B2" },
                "rank": { "shown_to_candidates": 1, "cut": { "places": 0 } },
            }),
            vec![
                "/title",
                "/context_values/COHORT",
                "/rank/shown_to_candidates",
                "/rank/cut/places",
            ],
        ),
        (
            "/v1/examinations/{examination}/entries/{entry}",
            json!({
                "context_values": { "SUBJECT": 2 },
                "additional_seconds": { "P1": -1 },
                "room": "",
            }),
            vec!["/context_values/SUBJECT", "/additional_seconds", "/room"],
        ),
    ] {
        let path = filled(template, none);
        let refused = instance.patch(&path, &session, &change).await;
        assert_eq!(invalid_fields(&refused), fields, "{template}");
    }
}

/// platform/api-conventions#Form on another site
#[tokio::test]
async fn every_endpoint_that_a_staff_session_changes_with_refuses_another_origin() {
    let (instance, secrets) = Secrets::new().await;
    let mut departures = Vec::new();
    for operation in &operations() {
        let with_session = operation.secret.as_deref() == Some("staff_session");
        if !with_session || operation.method == Method::GET {
            continue;
        }
        for elsewhere in ["https://elsewhere.example", "null"] {
            let origin = HeaderMap::from_iter([(ORIGIN, HeaderValue::from_static(elsewhere))]);
            let request = secrets.request(instance.url(), operation, none);
            let request = request.headers(origin);
            let answer = with_body(request, &operation.method, body_of(operation).as_ref())
                .send_checked()
                .await;
            departures.extend(departure(
                &answer,
                StatusCode::FORBIDDEN,
                "cross_origin_request",
                operation,
            ));
        }
    }
    assert!(departures.is_empty(), "{departures:#?}");
}

/// Sent as a bearer token to each endpoint that takes a secret, whichever it
/// takes, so that one that takes an entry token without saying so is asked
/// too. An endpoint that takes none reads no secret.
///
/// platform/admission#Any other request with an entry token that ended
#[tokio::test]
async fn every_endpoint_but_the_entry_s_refuses_an_entry_token_that_ended() {
    let (instance, secrets) = Secrets::new().await;
    let mut asked = 0;
    let mut departures = Vec::new();
    for ended in ["refused", "completed", "replaced"] {
        sqlx::query("UPDATE entry_tokens SET standing = $1")
            .bind(ended)
            .execute(&instance.database.pool)
            .await
            .expect("the entry token ended");
        for operation in &operations() {
            if operation.secret.is_none() {
                continue;
            }
            let path = filled(&operation.template, none);
            let request = http_client()
                .request(
                    operation.method.clone(),
                    instance.url().join(&path).expect("a path of the API"),
                )
                .bearer_auth(&secrets.entry_token);
            let answer = with_body(request, &operation.method, body_of(operation).as_ref())
                .send_checked()
                .await;
            if operation.method == Method::GET && operation.template == "/v1/entry" {
                assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
                assert_eq!(answer.json::<Value>()["ended"], ended);
                continue;
            }
            asked += 1;
            departures.extend(departure(
                &answer,
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
                operation,
            ));
        }
    }
    assert!(departures.is_empty(), "{departures:#?}");
    assert!(asked > 0, "an endpoint takes a secret");
}

/// services/operations#Database server gone during requests
#[tokio::test]
async fn every_endpoint_says_when_to_ask_again_while_the_database_does_not_answer() {
    let (instance, secrets) = Secrets::new().await;
    let (proxy, url) = FreezingProxy::before(instance.database.url()).await;
    let served = Served::start(
        &instance.database,
        env!("CARGO_BIN_EXE_provatia-platform"),
        KERNEL,
        &[(configuration::DATABASE_URL, &url)],
    )
    .await;
    proxy.freeze();
    all_refuse(
        served.url(),
        &secrets,
        StatusCode::SERVICE_UNAVAILABLE,
        "temporarily_unavailable",
    )
    .await;
}

#[tokio::test]
async fn every_endpoint_answers_a_failure_of_the_platform_without_its_cause() {
    let (instance, secrets) = Secrets::new().await;
    sqlx::raw_sql(
        "ALTER TABLE staff_sessions RENAME TO lost_sessions;
         ALTER TABLE entry_tokens RENAME TO lost_tokens;
         ALTER TABLE sign_in_links RENAME TO lost_links;
         ALTER TABLE sign_in_counts RENAME TO lost_counts;
         ALTER TABLE entries RENAME TO lost_entries;
         ALTER TABLE examinations RENAME TO lost_examinations;
         ALTER TABLE report_keys RENAME TO lost_keys;
         ALTER TABLE score_reports RENAME TO lost_reports;
         ALTER TABLE organizations RENAME TO lost_boards;
         ALTER TABLE organization_directory RENAME TO lost_organizations;",
    )
    .execute(&instance.database.pool)
    .await
    .expect("the tables are renamed");
    all_refuse(
        instance.url(),
        &secrets,
        StatusCode::INTERNAL_SERVER_ERROR,
        "internal_error",
    )
    .await;
}

/// A name of a later release, or one written by hand, in the place of one
/// this release knows.
#[tokio::test]
async fn a_stored_name_the_release_does_not_know_is_told_to_the_operator_alone() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    sqlx::raw_sql(
        "ALTER TABLE staff_members DROP CONSTRAINT staff_members_locale_check;
         UPDATE staff_members SET locale = 'eo';",
    )
    .execute(&instance.database.pool)
    .await
    .expect("the locale is stored");
    let served = Served::start(
        &instance.database,
        env!("CARGO_BIN_EXE_provatia-platform"),
        KERNEL,
        &[],
    )
    .await;
    let url = served.url().join("/v1/staff-members").expect("a path");
    let refused = http_client()
        .get(url)
        .header(COOKIE, format!("__Host-provatia-staff-session={session}"))
        .send_checked()
        .await;
    assert_eq!(refused.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let told: Value = refused.json();
    assert_eq!(told["code"], "internal_error");
    assert_eq!(
        told["detail"],
        "the assessment platform could not complete the request"
    );
    assert!(!refused.text().contains("eo"), "{}", refused.text());
    let names_it = |record: &Value| {
        let record = record.to_string();
        record.contains("locale") && record.contains("eo is not a locale")
    };
    served.logged(names_it).await;
}
