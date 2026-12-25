//! The engine's HTTP endpoints: the token endpoint, and the six operations
//! of the CAT 1.0 REST binding under its root path (section 2.2).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use axum::Router;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde_json::{Map, Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::engine::{CLIENT_ID, Injection, Ledger, Operation, Received, Section, Session, lock};
use crate::settings::SectionSettings;

/// The root path of the binding's endpoints, section 2.2.
const ROOT: &str = "/ims/cat/v1p0";

/// The values of `sessionStatus` in an item result, the binding's
/// enumeration `SessionStatus` (section 5.4).
const SESSION_STATUSES: [&str; 4] = [
    "final",
    "initial",
    "pendingResponseProcessing",
    "pendingSubmission",
];

/// The number of random bytes of an access token or a session state: 256
/// bits.
const RANDOM_BYTES: usize = 32;

/// The engine's endpoints, at the root of its base URL.
pub(crate) fn router(ledger: Arc<Mutex<Ledger>>) -> Router {
    Router::new()
        .route("/token", post(grant_access_token))
        .route("/operations/{operation}/release", post(release))
        .route("/operations/{operation}/injections", post(inject_status))
        .route(&format!("{ROOT}/sections"), post(create_section))
        .route(
            &format!("{ROOT}/sections/{{section}}"),
            get(get_section).delete(end_section),
        )
        .route(
            &format!("{ROOT}/sections/{{section}}/sessions"),
            post(create_session),
        )
        .route(
            &format!("{ROOT}/sections/{{section}}/sessions/{{session}}"),
            axum::routing::delete(end_session),
        )
        .route(
            &format!("{ROOT}/sections/{{section}}/sessions/{{session}}/results"),
            post(submit_results),
        )
        .with_state(ledger)
}

/// An answer of the engine: its status, headers, and JSON body, if any.
struct Answer {
    status: StatusCode,
    headers: &'static [(HeaderName, &'static str)],
    body: Option<Value>,
}

impl Answer {
    /// An answer with `status` and the JSON `body`.
    fn json(status: StatusCode, body: Value) -> Self {
        Self {
            status,
            headers: &[],
            body: Some(body),
        }
    }

    /// An answer with `status` and no body.
    fn empty(status: StatusCode) -> Self {
        Self {
            status,
            headers: &[],
            body: None,
        }
    }

    /// The failure of the binding's `imsx_StatusInfo` (section 6.2.2), with
    /// `status`, the code minor `code`, and `description`.
    fn failure(status: StatusCode, code: &str, description: &str) -> Self {
        Self::json(
            status,
            json!({
                "imsx_codeMajor": "failure",
                "imsx_severity": "error",
                "imsx_description": description,
                "imsx_codeMinor": {
                    "imsx_codeMinorField": [{
                        "imsx_codeMinorFieldName": "provatia-test-cat-engine",
                        "imsx_codeMinorFieldValue": code,
                    }],
                },
            }),
        )
    }

    /// The failure of a request whose data is invalid, as `description`
    /// says: `400`, the binding's section 2.4 "the request has been
    /// declared as 'bad'", with the code minor of its `imsx_CodeMinorValueEnum`
    /// (section 5.4) that names invalid data, since section 2.4 names none.
    fn invalid(description: &str) -> Self {
        Self::failure(StatusCode::BAD_REQUEST, "invaliddata", description)
    }

    /// The failure of a request naming a section or session the engine
    /// does not know, or has ended: `404` with the statement "Unknown
    /// Object", as the binding's section 2.4 gives it.
    fn unknown() -> Self {
        Self::failure(StatusCode::NOT_FOUND, "unknownobject", "Unknown Object")
    }

    /// The failure with `status` injected into a request for `operation`:
    /// the error response of RFC 6749, section 5.2, for an access token,
    /// and otherwise the binding's `imsx_StatusInfo` with the code minor
    /// its section 2.4 gives the status: `unauthorisedrequest` for `401`,
    /// `unknownobject` for `404`, and `internal_server_error` for `500`
    /// and any other. Section 2.4 names no code minor for `400` and lists
    /// no `503`, so these take the values of `imsx_CodeMinorValueEnum`
    /// (section 5.4) that name them, `invaliddata` and `server_busy`.
    fn injected(operation: Operation, status: StatusCode) -> Self {
        if operation == Operation::Token {
            return Self::json(status, json!({ "error": "invalid_request" }));
        }
        let code = match status {
            StatusCode::BAD_REQUEST => "invaliddata",
            StatusCode::UNAUTHORIZED => "unauthorisedrequest",
            StatusCode::NOT_FOUND => "unknownobject",
            StatusCode::SERVICE_UNAVAILABLE => "server_busy",
            _ => "internal_server_error",
        };
        Self::failure(status, code, "the failure a test injected")
    }
}

/// The parts of a request the engine records, besides its answer.
struct Request {
    operation: Operation,
    section: Option<String>,
    session: Option<String>,
    body: Value,
}

/// Answers `request` as the next injection for its operation says, or else
/// with what `scripted` answers, records the request with its answer, and
/// sends the answer once a release lets it go when the engine holds it.
async fn respond(
    ledger: &Mutex<Ledger>,
    request: Request,
    scripted: impl FnOnce(&mut Ledger, &Request) -> Answer,
) -> Response {
    let received_at = OffsetDateTime::now_utc();
    let (answer, hold) = {
        let mut ledger = lock(ledger);
        let answer = match ledger.injected(request.operation) {
            Some(Injection::Status(status)) => Answer::injected(request.operation, status),
            Some(Injection::Answer(body)) => Answer::json(success(request.operation), body),
            Some(Injection::Lost(status)) => {
                scripted(&mut ledger, &request);
                Answer::injected(request.operation, status)
            }
            None => scripted(&mut ledger, &request),
        };
        let hold = ledger.hold_for(request.operation, request.section.as_deref());
        ledger.record(Received {
            operation: request.operation,
            section: request.section,
            session: request.session,
            body: request.body,
            received_at,
            status: answer.status,
        });
        (answer, hold)
    };
    if let Some(releases) = hold {
        // The engine's releases are never closed, so a permit comes.
        if let Ok(release) = releases.acquire().await {
            release.forget();
        }
    }
    let mut response = match answer.body {
        Some(body) => (answer.status, axum::Json(body)).into_response(),
        None => answer.status.into_response(),
    };
    for (name, value) in answer.headers {
        response
            .headers_mut()
            .insert(name, HeaderValue::from_static(value));
    }
    response
}

/// The body of a request as the engine records it: the JSON it holds, or
/// `Value::Null` for none or one that is not JSON, which the operation's
/// own check then refuses as data that is not of its form.
fn json_body(body: &[u8]) -> Value {
    serde_json::from_slice(body).unwrap_or(Value::Null)
}

/// Lets go of one answer the engine holds for the operation whose
/// identifier in the binding the path names, such as `createSession`, or
/// of the next it holds, for a test that runs the engine in its own
/// process.
async fn release(
    State(ledger): State<Arc<Mutex<Ledger>>>,
    Path(operation): Path<String>,
) -> StatusCode {
    match Operation::from_binding_id(&operation) {
        Some(operation) => {
            lock(&ledger).releases(operation).add_permits(1);
            StatusCode::NO_CONTENT
        }
        None => StatusCode::NOT_FOUND,
    }
}

/// Queues an injection of the error status the JSON body's `status` gives,
/// such as `{"status": 503}`, for the next request of the operation whose
/// identifier in the binding the path names, after those queued before, as
/// [`TestCatEngine::inject`](crate::TestCatEngine::inject) does, for a test
/// that runs the engine in its own process. A body that names no status of
/// a client or server error is refused with `422`.
async fn inject_status(
    State(ledger): State<Arc<Mutex<Ledger>>>,
    Path(operation): Path<String>,
    body: Bytes,
) -> StatusCode {
    let Some(operation) = Operation::from_binding_id(&operation) else {
        return StatusCode::NOT_FOUND;
    };
    let status = json_body(&body)["status"]
        .as_u64()
        .and_then(|status| u16::try_from(status).ok())
        .and_then(|status| StatusCode::from_u16(status).ok())
        .filter(|status| status.is_client_error() || status.is_server_error());
    match status {
        Some(status) => {
            lock(&ledger).queue(operation, [Injection::Status(status)]);
            StatusCode::NO_CONTENT
        }
        None => StatusCode::UNPROCESSABLE_ENTITY,
    }
}

/// The status of a success of `operation`: the binding's section 2.4, and
/// RFC 6749, section 5.1, for an access token.
fn success(operation: Operation) -> StatusCode {
    match operation {
        Operation::Token | Operation::GetSection => StatusCode::OK,
        Operation::CreateSection | Operation::CreateSession | Operation::SubmitResults => {
            StatusCode::CREATED
        }
        Operation::EndSession | Operation::EndSection => StatusCode::NO_CONTENT,
    }
}

/// Issues an access token to the registered client, which authenticates
/// with HTTP Basic credentials encoded as RFC 6749, section 2.3.1, states,
/// for the client credentials grant of section 4.4.2.
async fn grant_access_token(
    State(ledger): State<Arc<Mutex<Ledger>>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let parameters: BTreeMap<String, String> = form_urlencoded::parse(&body).into_owned().collect();
    let request = Request {
        operation: Operation::Token,
        section: None,
        session: None,
        body: json!(parameters),
    };
    respond(&ledger, request, |ledger, _| {
        if !authenticated(&headers, &ledger.client_secret) {
            return Answer {
                headers: &[(header::WWW_AUTHENTICATE, "Basic")],
                ..Answer::json(
                    StatusCode::UNAUTHORIZED,
                    json!({ "error": "invalid_client" }),
                )
            };
        }
        if parameters.get("grant_type").map(String::as_str) != Some("client_credentials") {
            return Answer::json(
                StatusCode::BAD_REQUEST,
                json!({ "error": "unsupported_grant_type" }),
            );
        }
        let token = random_hex();
        let lifetime = ledger.token_lifetime;
        ledger
            .access_tokens
            .insert(token.clone(), Instant::now().checked_add(lifetime));
        let mut granted = json!({
            "access_token": token,
            "token_type": "bearer",
            "expires_in": lifetime.as_secs(),
        });
        if let Some(scope) = parameters.get("scope") {
            granted["scope"] = json!(scope);
        }
        Answer {
            headers: &[
                (header::CACHE_CONTROL, "no-store"),
                (header::PRAGMA, "no-cache"),
            ],
            ..Answer::json(StatusCode::OK, granted)
        }
    })
    .await
}

/// Creates a section from the request's Section Data (section 5.2.1), whose
/// `sectionConfiguration` is the Base64 of a [`SectionSettings`] document.
async fn create_section(
    State(ledger): State<Arc<Mutex<Ledger>>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let request = Request {
        operation: Operation::CreateSection,
        section: None,
        session: None,
        body: json_body(&body),
    };
    respond(&ledger, request, |ledger, request| {
        if let Some(refusal) = authorized(ledger, &headers) {
            return refusal;
        }
        let settings = match section_data(&request.body) {
            Ok(settings) => settings,
            Err(refusal) => return refusal,
        };
        let identifier = ledger.identifier("section");
        ledger.sections.insert(
            identifier.clone(),
            Section {
                data: request.body.clone(),
                settings,
                sessions: BTreeMap::new(),
                ended: false,
            },
        );
        Answer::json(
            StatusCode::CREATED,
            json!({ "sectionIdentifier": identifier }),
        )
    })
    .await
}

/// Returns the section's item pool and the Section Data it was created
/// with.
async fn get_section(
    State(ledger): State<Arc<Mutex<Ledger>>>,
    Path(section): Path<String>,
    headers: HeaderMap,
) -> Response {
    let request = Request {
        operation: Operation::GetSection,
        section: Some(section.clone()),
        session: None,
        body: Value::Null,
    };
    respond(&ledger, request, |ledger, _| {
        if let Some(refusal) = authorized(ledger, &headers) {
            return refusal;
        }
        match ledger.sections.get(&section).filter(|found| !found.ended) {
            Some(found) => Answer::json(
                StatusCode::OK,
                json!({
                    "items": { "itemIdentifiers": found.settings.pool },
                    "section": found.data,
                }),
            ),
            None => Answer::unknown(),
        }
    })
    .await
}

/// Creates a candidate session of the section, answering with its first
/// stage and a session state.
async fn create_session(
    State(ledger): State<Arc<Mutex<Ledger>>>,
    Path(section): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let request = Request {
        operation: Operation::CreateSession,
        section: Some(section.clone()),
        session: None,
        body: json_body(&body),
    };
    respond(&ledger, request, |ledger, request| {
        if let Some(refusal) = authorized(ledger, &headers) {
            return refusal;
        }
        if ledger
            .sections
            .get(&section)
            .is_none_or(|found| found.ended)
        {
            return Answer::unknown();
        }
        if let Err(refusal) = session_data(&request.body) {
            return refusal;
        }
        let identifier = ledger.identifier("session");
        let session_state = random_hex();
        let Some(found) = ledger.sections.get_mut(&section) else {
            return Answer::unknown();
        };
        let first = found.settings.stages.first().cloned().unwrap_or_default();
        found.sessions.insert(
            identifier.clone(),
            Session {
                stage: 0,
                state: Some(session_state.clone()),
                answered: None,
            },
        );
        Answer::json(
            StatusCode::CREATED,
            json!({
                "sessionIdentifier": identifier,
                "nextItems": { "itemIdentifiers": first, "stageLength": first.len() },
                "sessionState": session_state,
            }),
        )
    })
    .await
}

/// Takes the results of the session's last stage with the session state
/// last answered, and answers with the next stage and a new session state,
/// or, after the last stage, ends the session; the answer reports the
/// section's outcome variables. Results that carry the session state the
/// last Submit Results carried are answered as that one was, as an engine
/// that derives each stage from the session state does.
async fn submit_results(
    State(ledger): State<Arc<Mutex<Ledger>>>,
    Path((section, session)): Path<(String, String)>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let request = Request {
        operation: Operation::SubmitResults,
        section: Some(section.clone()),
        session: Some(session.clone()),
        body: json_body(&body),
    };
    respond(&ledger, request, |ledger, request| {
        if let Some(refusal) = authorized(ledger, &headers) {
            return refusal;
        }
        let Some(found) = ledger
            .sections
            .get_mut(&section)
            .filter(|found| !found.ended)
        else {
            return Answer::unknown();
        };
        let Some(running) = found.sessions.get_mut(&session) else {
            return Answer::unknown();
        };
        if let Some((submitted, answered)) = &running.answered
            && results(&request.body, submitted).is_ok()
        {
            return Answer::json(StatusCode::CREATED, answered.clone());
        }
        let Some(last_state) = running.state.clone() else {
            return Answer::unknown();
        };
        if let Err(refusal) = results(&request.body, &last_state) {
            return refusal;
        }
        running.stage += 1;
        let mut answer = Map::new();
        let mut result = Map::new();
        if !found.settings.outcomes.is_empty() {
            result.insert(
                "testResult".to_owned(),
                json!({
                    "identifier": section,
                    "datestamp": now(),
                    "outcomeVariables": found.settings.outcomes,
                }),
            );
        }
        if !found.settings.item_outcomes.is_empty() {
            let items: Vec<Value> = found
                .settings
                .item_outcomes
                .iter()
                .map(|(item, outcomes)| {
                    json!({
                        "identifier": item,
                        "datestamp": now(),
                        "sessionStatus": "final",
                        "outcomeVariables": outcomes,
                    })
                })
                .collect();
            result.insert("itemResult".to_owned(), json!(items));
        }
        if !result.is_empty() {
            answer.insert("assessmentResult".to_owned(), Value::Object(result));
        }
        match found.settings.stages.get(running.stage) {
            Some(next) => {
                let session_state = random_hex();
                answer.insert(
                    "nextItems".to_owned(),
                    json!({ "itemIdentifiers": next, "stageLength": next.len() }),
                );
                answer.insert("sessionState".to_owned(), json!(session_state));
                running.state = Some(session_state);
            }
            None => running.state = None,
        }
        let answer = Value::Object(answer);
        running.answered = Some((last_state, answer.clone()));
        Answer::json(StatusCode::CREATED, answer)
    })
    .await
}

/// Ends a candidate session of the section.
async fn end_session(
    State(ledger): State<Arc<Mutex<Ledger>>>,
    Path((section, session)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    let request = Request {
        operation: Operation::EndSession,
        section: Some(section.clone()),
        session: Some(session.clone()),
        body: Value::Null,
    };
    respond(&ledger, request, |ledger, _| {
        if let Some(refusal) = authorized(ledger, &headers) {
            return refusal;
        }
        let running = ledger
            .sections
            .get_mut(&section)
            .filter(|found| !found.ended)
            .and_then(|found| found.sessions.get_mut(&session))
            .filter(|running| running.state.is_some());
        match running {
            Some(running) => {
                running.state = None;
                running.answered = None;
                Answer::empty(StatusCode::NO_CONTENT)
            }
            None => Answer::unknown(),
        }
    })
    .await
}

/// Ends the section and every session of it.
async fn end_section(
    State(ledger): State<Arc<Mutex<Ledger>>>,
    Path(section): Path<String>,
    headers: HeaderMap,
) -> Response {
    let request = Request {
        operation: Operation::EndSection,
        section: Some(section.clone()),
        session: None,
        body: Value::Null,
    };
    respond(&ledger, request, |ledger, _| {
        if let Some(refusal) = authorized(ledger, &headers) {
            return refusal;
        }
        match ledger
            .sections
            .get_mut(&section)
            .filter(|found| !found.ended)
        {
            Some(found) => {
                found.ended = true;
                for running in found.sessions.values_mut() {
                    running.state = None;
                    running.answered = None;
                }
                Answer::empty(StatusCode::NO_CONTENT)
            }
            None => Answer::unknown(),
        }
    })
    .await
}

/// The credentials `headers` carry in the scheme `scheme`, such as
/// `Basic`, which is compared ignoring case: RFC 9110, section 11.1, makes
/// a scheme's token case-insensitive.
fn credentials<'a>(headers: &'a HeaderMap, scheme: &str) -> Option<&'a str> {
    let (named, credentials) = headers
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .split_once(' ')?;
    named.eq_ignore_ascii_case(scheme).then_some(credentials)
}

/// Whether `headers` carry the HTTP Basic credentials of the registered
/// client, whose secret is `client_secret`, each part of them decoded from
/// `application/x-www-form-urlencoded` as RFC 6749, section 2.3.1, requires.
fn authenticated(headers: &HeaderMap, client_secret: &str) -> bool {
    let decoded = credentials(headers, "Basic")
        .and_then(|encoded| BASE64.decode(encoded).ok())
        .and_then(|credentials| String::from_utf8(credentials).ok());
    let Some((id, secret)) = decoded.as_deref().and_then(|text| text.split_once(':')) else {
        return false;
    };
    let decode = |part: &str| -> String {
        form_urlencoded::parse(format!("x={part}").as_bytes())
            .next()
            .map_or_else(String::new, |(_, value)| value.into_owned())
    };
    decode(id) == CLIENT_ID && decode(secret) == client_secret
}

/// `None` when `headers` carry a bearer access token the engine issued that
/// has not expired; otherwise the refusal of the binding's section 2.4.
fn authorized(ledger: &Ledger, headers: &HeaderMap) -> Option<Answer> {
    let valid = credentials(headers, "Bearer")
        .and_then(|token| ledger.access_tokens.get(token))
        .is_some_and(|expires| expires.is_none_or(|expires| Instant::now() < expires));
    (!valid).then(|| {
        Answer::failure(
            StatusCode::UNAUTHORIZED,
            "unauthorisedrequest",
            "the request carries no valid access token",
        )
    })
}

/// The settings of the Section Data `body` (section 5.2.1): an object whose
/// `sectionConfiguration` is the Base64 of a [`SectionSettings`] document,
/// with an optional string `qtiUsagedata` and an optional object
/// `qtiMetadata`.
fn section_data(body: &Value) -> Result<SectionSettings, Answer> {
    let data = body
        .as_object()
        .ok_or_else(|| Answer::invalid("the Section Data is not a JSON object"))?;
    if data
        .get("qtiUsagedata")
        .is_some_and(|value| !value.is_string())
    {
        return Err(Answer::invalid("qtiUsagedata is not a string"));
    }
    if data
        .get("qtiMetadata")
        .is_some_and(|value| !value.is_object())
    {
        return Err(Answer::invalid("qtiMetadata is not an object"));
    }
    data.get("sectionConfiguration")
        .and_then(Value::as_str)
        .and_then(|encoded| BASE64.decode(encoded).ok())
        .and_then(|settings| serde_json::from_slice(&settings).ok())
        .ok_or_else(|| {
            Answer::invalid("sectionConfiguration is not the Base64 of the engine's settings")
        })
}

/// Checks the Session `body` (section 5.2.4): an object whose optional
/// `personalNeedsAndPreferences` and `demographics` are Base64 strings.
fn session_data(body: &Value) -> Result<(), Answer> {
    let data = body
        .as_object()
        .ok_or_else(|| Answer::invalid("the Session is not a JSON object"))?;
    for name in ["personalNeedsAndPreferences", "demographics"] {
        let encoded = data.get(name).map(|value| {
            value
                .as_str()
                .is_some_and(|text| BASE64.decode(text).is_ok())
        });
        if encoded == Some(false) {
            return Err(Answer::invalid(&format!("{name} is not a Base64 string")));
        }
    }
    Ok(())
}

/// Checks the Results `body` (section 5.2.7): an object whose
/// `assessmentResult` holds item results, each with its identifier,
/// datestamp, and session status (section 5.3.4), and whose `sessionState`
/// is `state`, the one last answered.
fn results(body: &Value, state: &str) -> Result<(), Answer> {
    let item_results = body
        .get("assessmentResult")
        .and_then(|result| result.get("itemResult"))
        .and_then(Value::as_array)
        .ok_or_else(|| Answer::invalid("the Results hold no item results"))?;
    for item in item_results {
        let complete = item.get("identifier").is_some_and(Value::is_string)
            && item.get("datestamp").is_some_and(Value::is_string)
            && item
                .get("sessionStatus")
                .and_then(Value::as_str)
                .is_some_and(|status| SESSION_STATUSES.contains(&status));
        if !complete {
            return Err(Answer::invalid(
                "an item result lacks its identifier, datestamp, or session status",
            ));
        }
    }
    if body.get("sessionState").and_then(Value::as_str) != Some(state) {
        return Err(Answer::invalid("sessionState is not the one last returned"));
    }
    Ok(())
}

/// The current time in RFC 3339, as the binding's `DateTime` is written.
fn now() -> String {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .expect("the current time is within the years RFC 3339 writes")
}

/// A random value of [`RANDOM_BYTES`] in lowercase hexadecimal.
fn random_hex() -> String {
    let mut bytes = [0; RANDOM_BYTES];
    getrandom::fill(&mut bytes).expect("the system's random source is readable");
    base16ct::lower::encode_string(&bytes)
}
