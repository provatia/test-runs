//! Starting an attempt of a delivery for a candidate.

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use provatia_api::{QtiValue, fingerprint, member};
use provatia_qti::binding::from_json;
use provatia_qti::pnp::AdditionalTime;
use provatia_qti::{ContextDeclaration, Identifier, VariableValue};
use provatia_qti_runtime::{
    Context, PartWindow, TestContent, TestInputError, TestSession, TestSetup, TestState,
};
use provatia_service::log;
use serde::Serialize;
use serde_json::{Map, Value, json};
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::observation::{Attempt, load};
use crate::api::blocking;
use crate::api::body::Members;
use crate::api::idempotency::{self, Claim, IdempotencyKey};
use crate::api::problem::{ApiCredentialProblems, ApiError, Code, Invalid};
use crate::attempts::accommodations::{self, Granted};
use crate::attempts::candidate_session_tokens::{self, CandidateSessionToken};
use crate::attempts::plan::{self, DeliveredItem, PlannedItem, stored_index};
use crate::attempts::reevaluation::{self, Refused};
use crate::attempts::session::{AttemptSession, Restore};
use crate::attempts::status::{AwaitedTestPart, NamedTestPart, PositionChange};
use crate::attempts::timers::Timers;
use crate::attempts::{AttemptState, deadlines, not_found, stages};
use crate::content::cache::ContentCache;
use crate::content::cached_test::CachedTest;
use crate::content::pins::PinnedItem;
use crate::content::test_content::Source;
use crate::content::tests_at_hand::{Halt, TestsAtHand};
use crate::database::locks::{self, LockKey, LockMode};
use crate::database::{Transaction, read_time};
use crate::deliveries::{self, Delivered, schedules};
use crate::events::{self, EventType, NewEvent, Resource};
use crate::id::{AttemptId, DeliveryId};
use crate::secret;
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;
use crate::timestamps::{moment, timestamp};

/// The context variable whose fields the kernel sets: the test's QTI
/// identifier, the candidate's identifier, and the environment identifier.
const QTI_CONTEXT: &str = "QTI_CONTEXT";

/// A request to start an attempt.
#[derive(Debug, ToSchema)]
struct StartAttempt {
    /// The candidate's identifier: opaque to the kernel, from 1 to 255
    /// characters.
    #[schema(min_length = 1, max_length = 255)]
    candidate: String,
    /// Where the candidate takes the attempt, from 1 to 255 characters:
    /// the field `environmentIdentifier` of `QTI_CONTEXT`, which the
    /// test's expressions and its items read.
    #[schema(nullable = false, min_length = 1, max_length = 255)]
    environment_identifier: Option<String>,
    /// Values of context variables the test or its items declare, by the
    /// variable's identifier, each in the JSON binding of QTI values; a
    /// declared variable without one takes its default. `QTI_CONTEXT` is
    /// not among them, since the kernel sets its fields.
    #[schema(value_type = Option<BTreeMap<String, QtiValue>>, nullable = false)]
    context_values: Option<Map<String, Value>>,
    /// Whether the attempt is a preview, as when an author tries a test:
    /// its result and its events are marked so; `false` when omitted.
    #[schema(nullable = false)]
    preview: Option<bool>,
    /// The candidate's PNP document, which applies to this attempt alone:
    /// XML text in the QTI 3 profile of AccessForAll PNP 3.0, of at most
    /// 65,536 bytes of UTF-8.
    #[schema(nullable = false)]
    pnp_document: Option<String>,
    /// Seconds added to the maximum time of each timed unit named, the test
    /// or a test part, section, or item reference by its identifier, in
    /// place of the additional testing time of the PNP document, which
    /// applies to every other unit.
    #[schema(value_type = Option<BTreeMap<String, u32>>, nullable = false)]
    additional_seconds: Option<BTreeMap<String, u32>>,
}

impl StartAttempt {
    fn read(body: Result<Members, ApiError>) -> Result<Self, ApiError> {
        let mut members = body?;
        let candidate = members.required("candidate", member::short_string);
        let environment_identifier =
            members.optional("environment_identifier", member::short_string);
        let context_values = members.optional("context_values", |value| {
            value
                .as_object()
                .cloned()
                .ok_or_else(|| "must be an object of values by context variable".to_owned())
        });
        let preview = members.optional("preview", member::boolean);
        let pnp_document = members.optional("pnp_document", accommodations::text);
        let additional_seconds =
            members.optional_by_name("additional_seconds", accommodations::additional_seconds);
        members.finish(candidate.map(|candidate| Self {
            candidate,
            environment_identifier,
            context_values,
            preview,
            pnp_document,
            additional_seconds,
        }))
    }
}

/// An attempt, with a candidate session token for it.
#[derive(Serialize, ToSchema)]
pub(crate) struct StartedAttempt {
    attempt: Attempt,
    /// A new candidate session token for it.
    candidate_session_token: CandidateSessionToken,
}

#[utoipa::path(
    post,
    path = "/deliveries/{delivery}/attempts",
    operation_id = "start_attempt",
    tag = "attempts",
    summary = "Start an attempt",
    description = "Starts an attempt of the open delivery for a candidate, and issues a candidate session token for it. \
                   The environment identifier and the context values, with the test's QTI identifier and the \
                   candidate's identifier, are the context every item session of the attempt reads, and the PNP \
                   document applies to the attempt alone. When the candidate already has an open attempt in the \
                   delivery, whether the delivery is open or closed, that attempt is returned instead, with a new \
                   token, and stays as it was started: the request's environment identifier, context values, PNP \
                   document, additional seconds, and `preview` are checked as for a new attempt, and give it \
                   nothing. The kernel limits no candidate's attempts: a client that allows a number of them first \
                   counts those completed in the list of the delivery's, and starts one candidate's attempts one \
                   after the other, since two starts at once may both count too few.",
    params(
        ("delivery" = DeliveryId, Path, description = "The delivery"),
        ("Idempotency-Key" = Option<String>, Header, nullable = false, description = "Makes a repeated request start nothing; see the API conventions"),
    ),
    request_body(content = StartAttempt, content_type = "application/json"),
    responses(
        (status = 201, description = "The attempt started, with a candidate session token", body = StartedAttempt, headers(("Location" = String, description = "The path of the attempt"))),
        (status = 200, description = "The candidate's open attempt, or the attempt the first request with the idempotency key started, with a new candidate session token", body = StartedAttempt),
        (status = 409, description = "The delivery is closed, or the last of its scheduled test parts has, and the candidate has no open attempt in it: `delivery_closed`; or the attempt would present no item: `nothing_presented`"),
        (status = 422, description = "The body is invalid, a context value is not one of a variable that the test or an item of it declares, additional seconds name a unit the test does not hold, or the PNP document violates its profile or declares a time multiplier below 1, one not finite, or negative fixed minutes: `invalid_request`"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["attempts:write"])),
)]
pub(crate) async fn start(
    credential: Credential,
    State(cache): State<Arc<ContentCache>>,
    idempotency_key: IdempotencyKey,
    delivery: Result<Path<String>, PathRejection>,
    body: Result<Members, ApiError>,
) -> Result<Response, ApiError> {
    credential.require(Scope::AttemptsWrite)?;
    let delivery: DeliveryId = provatia_api::from_path(&delivery?.0)?;
    let request = StartAttempt::read(body)?;
    // The document is checked whatever attempt the start returns, so that one
    // rule refuses it.
    let granted = match request.pnp_document.clone() {
        Some(text) => blocking::run(move || accommodations::granted(&text)).await?,
        None => Granted::default(),
    };
    let mut tests = TestsAtHand::new(&cache, credential.tenant);
    loop {
        let asked = (&request, &granted);
        match started(&credential, &tests, &idempotency_key, delivery, asked).await {
            Ok(response) => return Ok(response),
            Err(halt) => {
                let source = Source::Apart(&credential.database);
                tests.read(halt, source).await?;
            }
        }
    }
}

/// Starts the attempt of `delivery` that a client asks for, with a request and
/// what its PNP document grants, or takes the candidate's open one, and
/// answers with it. The transaction, with its lock on the delivery, has ended
/// where the start halts for want of its test.
async fn started(
    credential: &Credential,
    tests: &TestsAtHand<'_>,
    idempotency_key: &IdempotencyKey,
    delivery: DeliveryId,
    (request, granted): (&StartAttempt, &Granted),
) -> Result<Response, Halt> {
    let tenant = credential.tenant;
    // A delivery whose end has passed closes, and the candidate's attempt
    // open at the end completes, each in a transaction of its own, before
    // the start looks for an open attempt.
    let (mut transaction, ended) =
        deliveries::ends::begin_request(&credential.database, tenant, delivery).await?;
    if ended
        && let Some((open, _)) =
            open_attempt(&mut transaction, delivery, &request.candidate).await?
    {
        // The connection returns to the pool before another is taken.
        drop(transaction);
        (transaction, _) = AttemptSession::begin(
            &credential.database,
            tests.cache,
            (tenant, open),
            Restore::Current,
        )
        .await?;
    }
    locks::lock(
        &mut transaction,
        LockKey::Start(delivery, &request.candidate),
        LockMode::Exclusive,
    )
    .await?;
    let open = open_attempt(&mut transaction, delivery, &request.candidate).await?;
    let id = open.map_or_else(AttemptId::generate, |(id, _)| id);
    // The fingerprint leaves out the candidate's identifier, which a repeat
    // compares with the attempt it started instead, so that no digest of
    // the identifier outlives the candidate's erasure.
    let fingerprint = fingerprint(
        "start attempt",
        &[
            delivery.to_string().as_bytes(),
            json!(request.environment_identifier).to_string().as_bytes(),
            json!(request.context_values).to_string().as_bytes(),
            json!(request.preview).to_string().as_bytes(),
            json!(request.pnp_document).to_string().as_bytes(),
            json!(request.additional_seconds).to_string().as_bytes(),
        ],
    );
    let claim = idempotency_key
        .claim(&mut transaction, tenant, &fingerprint, id.uuid())
        .await?;
    let (id, status) = match (claim, open) {
        (Claim::New, None) => {
            insert(
                &mut transaction,
                tests,
                credential,
                delivery,
                id,
                request,
                granted,
            )
            .await?;
            (id, StatusCode::CREATED)
        }
        (Claim::New, Some((_, rescoring))) => {
            require_settings(&mut transaction, tests, (delivery, rescoring), request).await?;
            (id, StatusCode::OK)
        }
        (Claim::Repeat(earlier), _) => (AttemptId::from(earlier), StatusCode::OK),
    };
    let attempt = load(&mut transaction, id)
        .await?
        .ok_or_else(|| not_found(id))?;
    if attempt.candidate() != request.candidate {
        return Err(idempotency::reused().into());
    }
    let candidate_session_token =
        candidate_session_tokens::insert(&mut transaction, tenant, id).await?;
    transaction.commit().await?;
    let started = Json(StartedAttempt {
        attempt,
        candidate_session_token,
    });
    Ok(if status == StatusCode::CREATED {
        (
            status,
            [(header::LOCATION, format!("/v1/attempts/{id}"))],
            started,
        )
            .into_response()
    } else {
        (status, started).into_response()
    })
}

/// Refuses the context values and additional seconds of `request`, a start
/// that returns the candidate's open attempt of `delivery`, where they would
/// start no attempt. They are held against what that attempt started with,
/// the replacements of the rescorings up to the one numbered `rescoring`, so
/// that its own start, repeated, is not refused after a later one.
async fn require_settings(
    transaction: &mut Transaction,
    tests: &TestsAtHand<'_>,
    (delivery, rescoring): (DeliveryId, i32),
    request: &StartAttempt,
) -> Result<(), Halt> {
    if request.context_values.is_none() && request.additional_seconds.is_none() {
        return Ok(());
    }
    let delivered = deliveries::load_delivered(transaction, delivery).await?;
    let content = content_since(transaction, tests, (delivery, rescoring), &delivered).await?;
    let now = read_time(transaction).await?;
    // Made and let go, so that one rule refuses the settings of either start.
    let keys = content.pins().keys();
    new_session(&content, keys, request, (None, BTreeMap::new()), now)?;
    Ok(())
}

/// The content of `delivered`, what `delivery` delivers, for an attempt that
/// starts, or started, with the replacements of the rescorings up to the one
/// numbered `rescoring`.
async fn content_since(
    transaction: &mut Transaction,
    tests: &TestsAtHand<'_>,
    (delivery, rescoring): (DeliveryId, i32),
    delivered: &Delivered,
) -> Result<Arc<CachedTest>, Halt> {
    let pinned = (rescoring, rescoring);
    let (replacements, _) =
        reevaluation::replacements(transaction, delivery, pinned, &Refused::new()).await?;
    tests.get((delivered.test, delivered.test_version), &replacements)
}

/// The attempt of `candidate` in `delivery` that is open, if one is, and the
/// number of the latest rescoring when it started. Its record is locked FOR
/// SHARE until the transaction ends, so that it is open when the start
/// returns it: its end or its erasure waits for the start, or was committed
/// before, and then the look-up, which reads the record again once it has
/// waited, does not find it (PostgreSQL, "Read Committed Isolation Level").
async fn open_attempt(
    transaction: &mut Transaction,
    delivery: DeliveryId,
    candidate: &str,
) -> Result<Option<(AttemptId, i32)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT attempt_id, pinned_rescoring FROM open_attempts
         WHERE delivery_id = $1 AND candidate = $2 FOR SHARE",
    )
    .bind(delivery)
    .bind(candidate)
    .fetch_optional(&mut **transaction)
    .await
}

/// Stores the attempt `id` of `delivery`, which must be open, as
/// `credential`'s `request` asks: its record holding the test-level part of
/// a new test session, whose context `request` gives with the test's QTI
/// identifier and whose maximum time limits `additional_time`, that of the
/// request's PNP document, adjusts; and its plan holding each item's
/// instance part.
async fn insert(
    transaction: &mut Transaction,
    tests: &TestsAtHand<'_>,
    credential: &Credential,
    delivery: DeliveryId,
    id: AttemptId,
    request: &StartAttempt,
    granted: &Granted,
) -> Result<(), Halt> {
    let tenant = credential.tenant;
    let delivered = deliveries::load_open(transaction, delivery).await?;
    // The delivery's row is locked FOR SHARE, so the latest rescoring stays
    // the latest until the attempt is stored, pinning its replacements.
    let rescoring = delivered.latest_rescoring;
    let content = content_since(transaction, tests, (delivery, rescoring), &delivered).await?;
    let pinned = content.pins();
    let preview = request.preview.unwrap_or(false);
    // Read last, since loading the content takes nothing from the candidate's
    // time.
    let now = read_time(transaction).await?;
    let schedule = delivered.part_schedule.as_deref().unwrap_or_default();
    let closed_before_start = closed_before_start(delivery, schedule, &content, now)?;
    let session = new_session(
        &content,
        pinned.keys(),
        request,
        (granted.additional_time, schedules::windows(schedule)),
        now,
    )?;
    // Nothing would ever end an attempt that has ended as it begins, and it
    // would count for a candidate who may yet be given a part.
    if session.state() == TestState::Closed {
        return Err(nothing_presented(delivery).into());
    }
    let planned = planned_items(&session, &content, pinned)?;
    let deadline = session.next_expiry(&content).and_then(moment);
    let position = session.position(&content).and_then(|position| {
        planned
            .iter()
            .position(|planned| planned.delivered.key == *position.key)
    });
    let awaited = session.stage_request(&content);
    sqlx::query(
        "INSERT INTO attempts
             (tenant_id, attempt_id, delivery_id, candidate, preview, pnp_document, state, position,
              position_change, awaiting_stage, test_session, timers, pinned_rescoring,
              scored_rescoring, awaiting_test_part, test_parts_closed_before_start, breaks_granted)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $13, $14, $15, $16)",
    )
    .bind(tenant)
    .bind(id)
    .bind(delivery)
    .bind(&request.candidate)
    .bind(preview)
    .bind(&request.pnp_document)
    .bind(AttemptState::InProgress)
    .bind(position.map(stored_index).transpose()?)
    .bind(PositionChange::Started)
    .bind(awaited.is_some())
    .bind(session.save_test())
    .bind(Timers::of(&session, &content, now).stored())
    .bind(rescoring)
    .bind(AwaitedTestPart::of(&session, &content).map(sqlx::types::Json))
    .bind(sqlx::types::Json(&closed_before_start))
    .bind(granted.breaks)
    .execute(&mut **transaction)
    .await?;
    plan::insert(transaction, tenant, id, &planned).await?;
    if deadline.is_some() {
        deadlines::update(transaction, (tenant, id), now, deadline).await?;
    }
    // A test whose first section is adaptive starts awaiting its first
    // stage.
    if let Some(request) = awaited {
        stages::request(transaction, (tenant, id, delivery), &request, || {
            session.item_results(&content, &request)
        })
        .await?;
    }
    events::insert(
        transaction,
        tenant,
        NewEvent {
            kind: EventType::AttemptStarted,
            actor: credential.actor(),
            resource: Resource::Attempt(id),
            state: serde_json::json!({ "delivery": delivery, "state": AttemptState::InProgress }),
            preview,
        },
    )
    .await?;
    Ok(())
}

/// The test parts of `content` that `schedule`, the schedule of the
/// delivery `delivery`, closed by `now`, when an attempt starts.
///
/// # Errors
///
/// Refuses a start after the last test part closed (`delivery_closed`).
fn closed_before_start(
    delivery: DeliveryId,
    schedule: &[schedules::ScheduledPart],
    content: &TestContent,
    now: OffsetDateTime,
) -> Result<Vec<NamedTestPart>, ApiError> {
    if schedules::last_close(schedule).is_some_and(|close| close <= now) {
        return Err(ApiError::new(
            Code::DeliveryClosed,
            format!(
                "the last test part of the delivery {delivery} has closed, so it starts no new attempt"
            ),
        ));
    }
    Ok(schedule
        .iter()
        .filter(|scheduled| scheduled.closes_at <= now)
        .map(|scheduled| NamedTestPart::of(content, &scheduled.test_part))
        .collect())
}

/// The refusal of a start of an attempt of `delivery` whose test would end as
/// it begins.
fn nothing_presented(delivery: DeliveryId) -> ApiError {
    ApiError::new(
        Code::NothingPresented,
        format!(
            "an attempt of the delivery {delivery} with these context values would present no \
             item: the pre-conditions of the test pass over every test part that has not closed"
        ),
    )
}

/// The items of the new `session` of `content`, in the order presented,
/// each with its instance and the item version `pinned` gives its
/// reference.
fn planned_items(
    session: &TestSession,
    content: &TestContent,
    pinned: &BTreeMap<Identifier, PinnedItem>,
) -> Result<Vec<PlannedItem>, ApiError> {
    // The plan lists the items in the order the session presents them, so
    // each one's index is the position of its instance there.
    session
        .presented_items(content)
        .enumerate()
        .map(|(index, (key, _))| {
            let pinned = pinned.get(&key.reference).ok_or_else(|| {
                ApiError::unusable_stored(
                    "content",
                    "a test version pins no item for one of its references",
                )
            })?;
            let instance = session.save_instance(index).ok_or_else(|| {
                ApiError::internal(
                    "a new test session holds no instance of a planned item",
                    [("item", json!(key.to_string()))],
                )
            })?;
            Ok(PlannedItem {
                index,
                delivered: DeliveredItem {
                    key: key.clone(),
                    item: pinned.item,
                    version: pinned.version,
                },
                instance,
            })
        })
        .collect()
}

/// A new test session of `content` as of `now`, whose context `request`
/// gives with the test's QTI identifier, the values of its context
/// variables read as [`context_values`] reads them from the items of
/// `references`, with the additional testing time and the schedule of test
/// parts of `(additional_time, part_schedule)`.
fn new_session<'a>(
    content: &TestContent,
    references: impl Iterator<Item = &'a Identifier>,
    request: &StartAttempt,
    (additional_time, part_schedule): (Option<AdditionalTime>, BTreeMap<Identifier, PartWindow>),
    now: OffsetDateTime,
) -> Result<TestSession, ApiError> {
    let variables = match &request.context_values {
        Some(values) => context_values(content, references, values)?,
        None => BTreeMap::new(),
    };
    let unit_additional_time = match &request.additional_seconds {
        Some(seconds) => accommodations::unit_additional_time(content, seconds)?,
        None => BTreeMap::new(),
    };
    let setup = TestSetup {
        seed: u64::from_be_bytes(secret::random_bytes()),
        context: Context {
            test_identifier: Some(content.test().identifier.to_string()),
            candidate_identifier: Some(request.candidate.clone()),
            environment_identifier: request.environment_identifier.clone(),
            variables,
        },
        additional_time,
        unit_additional_time,
        part_schedule,
    };
    TestSession::with_setup(content, timestamp(now), setup).map_err(|rejection| match &rejection {
        TestInputError::ContextVariable(variable) => {
            ApiError::invalid_request(vec![Invalid::field(
                provatia_api::json_pointer(&["context_values", variable.as_str()]),
                rejection.to_string(),
            )])
        }
        _ => ApiError::internal(
            "a test session cannot be created",
            [("reason", json!(log::chain(&rejection)))],
        ),
    })
}

/// The context values `values` of a start, decoded against the declaration
/// of each variable by the test of `content` or the first of the items of
/// `references` that declares it; the runtime checks each against every
/// other declaration.
///
/// # Errors
///
/// Refuses a value of `QTI_CONTEXT`, of a variable none of them declares,
/// and one that is not the binding of a value of its declaration
/// (`invalid_request`).
fn context_values<'a>(
    content: &TestContent,
    references: impl Iterator<Item = &'a Identifier>,
    values: &Map<String, Value>,
) -> Result<BTreeMap<Identifier, VariableValue>, ApiError> {
    let items = references
        .filter_map(|reference| content.item(reference))
        .flat_map(|item| &item.item().context_declarations);
    let mut declarations: BTreeMap<&str, &ContextDeclaration> = BTreeMap::new();
    for declaration in content.test().context_declarations.iter().chain(items) {
        declarations
            .entry(declaration.identifier.as_str())
            .or_insert(declaration);
    }
    let mut decoded = BTreeMap::new();
    let mut errors = Vec::new();
    for (variable, value) in values {
        let field = provatia_api::json_pointer(&["context_values", variable]);
        let declaration = match declarations.get(variable.as_str()) {
            _ if variable == QTI_CONTEXT => {
                errors.push(Invalid::field(
                    field,
                    "is set by the kernel, from the test, the candidate, and environment_identifier",
                ));
                continue;
            }
            Some(declaration) => declaration,
            None => {
                errors.push(Invalid::field(
                    field,
                    "neither the test nor an item of it declares this context variable",
                ));
                continue;
            }
        };
        match from_json(value, declaration.cardinality, declaration.base_type) {
            Ok(value) => {
                decoded.insert(declaration.identifier.clone(), value);
            }
            Err(error) => errors.push(Invalid::field(field, error.to_string())),
        }
    }
    if errors.is_empty() {
        Ok(decoded)
    } else {
        Err(ApiError::invalid_request(errors))
    }
}
