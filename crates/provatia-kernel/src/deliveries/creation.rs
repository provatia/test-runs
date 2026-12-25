//! The creation of a delivery, with its adaptive sections on their engines.

use std::collections::BTreeSet;
use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::IntoResponse;
use axum::response::Response;
use provatia_api::{fingerprint, member};
use provatia_qti_runtime::ExposureLimit;
use reqwest::Url;
use serde_json::{Value, json};
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::schedules::{self, ScheduledPart};
use super::{
    Delivery, DeliveryState, ReviewPolicy, SafeExamBrowser, ends, future_time, load, not_found,
};
use crate::api::body::Members;
use crate::api::idempotency::{Claim, IdempotencyKey};
use crate::api::problem::{ApiError, Code, ContentTurnProblems, Invalid, Problem};
use crate::cat_engines::sections::{CreatedSection, Creation, EngineCredentials};
use crate::cat_engines::{self, CatEngines, CredentialKeys, Credentials};
use crate::content::cache::ContentCache;
use crate::content::section_files::{self, SectionSource};
use crate::content::test_content;
use crate::database::locks::{self, LockMode};
use crate::database::{Transaction, tenant_transaction};
use crate::events::{self, EventActor, EventType, NewEvent, Resource};
use crate::id::{DeliveryId, TenantId, TestId};
use crate::storage::Storage;
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;

/// The CAT engines a request may give credentials for, one entry each, a
/// chosen value.
const MAX_CAT_ENGINES: usize = 16;

/// The longest engine reference or token endpoint a request gives, in
/// characters.
const MAX_URL_CHARACTERS: usize = 2048;

// A request holds them as `EngineCredentials`, whose `Debug` form leaves out
// the secret.
/// The CAT engine credentials a client gives for one engine.
#[derive(ToSchema)]
#[expect(
    dead_code,
    reason = "it only describes the credentials in the API description"
)]
struct CatEngineCredentials {
    /// The engine reference: the `href` of the `qti-adaptive-engine-ref`
    /// that names the engine, of 1 to 2048 characters.
    #[schema(min_length = 1, max_length = 2048)]
    engine: String,
    /// The OAuth 2.0 client identifier the engine registered the kernel
    /// with, of 1 to 255 characters.
    #[schema(min_length = 1, max_length = 255)]
    client_id: String,
    /// The client's secret, of 1 to 1024 characters.
    #[schema(min_length = 1, max_length = 1024)]
    client_secret: String,
    /// The `http` or `https` URL of the token endpoint that grants the
    /// client access tokens, of at most 2048 characters.
    #[schema(value_type = String, format = "uri", max_length = 2048)]
    token_endpoint: Url,
}

/// The bounds of a delivery's warning minutes, and its warning minutes when a
/// request states none (`specs/kernel/deliveries` "Time warning minutes").
const MIN_WARNING_MINUTES: i32 = 1;
const MAX_WARNING_MINUTES: i32 = 60;
const DEFAULT_WARNING_MINUTES: i32 = 5;

/// The longest limit of the breaks of one attempt, in seconds: a day, a
/// chosen value.
const MAX_BREAK_SECONDS: i32 = 86_400;

/// A request to create a delivery.
#[derive(Debug, ToSchema)]
struct CreateDelivery {
    /// The test to deliver.
    test: TestId,
    /// The version of the test to deliver.
    #[schema(minimum = 1)]
    test_version: i32,
    /// The delivery's title, of 1 to 255 characters; the title of the test
    /// version when omitted.
    #[schema(nullable = false, min_length = 1, max_length = 255)]
    title: Option<String>,
    /// What a candidate may see of a completed attempt; `none` when
    /// omitted.
    #[schema(nullable = false)]
    review_policy: Option<ReviewPolicy>,
    /// When the kernel closes the delivery and completes every attempt of
    /// it then open, an RFC 3339 time in the future; no end when omitted.
    #[schema(nullable = false)]
    ends_at: Option<OffsetDateTime>,
    /// Whether a candidate's end of the test, or of a test part, waits until
    /// every question that asks for an answer is answered; `false` when
    /// omitted.
    #[schema(nullable = false)]
    end_waits_for_answers: Option<bool>,
    /// Whether the first option a candidate chooses in a question of one
    /// choice is their final answer; `false` when omitted.
    #[schema(nullable = false)]
    answers_final_when_chosen: Option<bool>,
    /// The minutes before the end of a time limit at which its candidates
    /// are warned, from 1 to 60; 5 when omitted.
    #[schema(nullable = false, minimum = 1, maximum = 60)]
    time_warning_minutes: Option<i32>,
    /// The share of its attempts, in per cent from 1 to 99, that may draw
    /// an item while enough others remain; no limit when omitted.
    #[schema(nullable = false, minimum = 1, maximum = 99)]
    exposure_limit_percent: Option<i32>,
    /// How many seconds the breaks of one attempt may take together, from 0,
    /// which allows none, to 86,400; limited by the attempt's end alone when
    /// omitted. Only a candidate whose PNP document grants breaks takes any.
    #[schema(nullable = false, minimum = 0, maximum = 86_400)]
    break_seconds: Option<i32>,
    /// The keys of Safe Exam Browser that each candidate request of its
    /// open attempts carries the hashes of; taken in any browser when
    /// omitted.
    #[schema(nullable = false)]
    safe_exam_browser: Option<SafeExamBrowser>,
    /// When each test part of the test opens and closes, in the test's
    /// order; no schedule when omitted.
    #[schema(nullable = false, max_items = 100)]
    part_schedule: Option<Vec<ScheduledPart>>,
    /// The credentials of each CAT engine the test's adaptive sections
    /// reference, at most 16, one for each engine; required for a test
    /// with adaptive sections.
    #[schema(value_type = Option<Vec<CatEngineCredentials>>, nullable = false, max_items = 16)]
    cat_engine_credentials: Vec<EngineCredentials>,
}

impl CreateDelivery {
    fn read(body: Result<Members, ApiError>) -> Result<Self, ApiError> {
        let mut members = body?;
        let test = members.required("test", member::identifier::<TestId>);
        let test_version = members.required("test_version", member::positive_integer);
        let title = members.optional("title", member::short_string);
        let review_policy = members.optional("review_policy", member::enumerated::<ReviewPolicy>);
        let ends_at = members.optional("ends_at", future_time);
        let end_waits_for_answers = members.optional("end_waits_for_answers", member::boolean);
        let answers_final_when_chosen =
            members.optional("answers_final_when_chosen", member::boolean);
        let time_warning_minutes = members.optional("time_warning_minutes", |value| {
            member::integer_within(value, MIN_WARNING_MINUTES..=MAX_WARNING_MINUTES)
        });
        let exposure_limit_percent = members.optional("exposure_limit_percent", |value| {
            member::integer_within(
                value,
                i32::from(ExposureLimit::MIN_PERCENT)..=i32::from(ExposureLimit::MAX_PERCENT),
            )
        });
        let break_seconds = members.optional("break_seconds", |value| {
            member::integer_within(value, 0..=MAX_BREAK_SECONDS)
        });
        let safe_exam_browser = members.optional_object("safe_exam_browser", SafeExamBrowser::read);
        let part_schedule = schedules::read(&mut members);
        let cat_engine_credentials = members.optional_each(
            "cat_engine_credentials",
            0..=MAX_CAT_ENGINES,
            engine_credentials,
        );
        let mut engines = BTreeSet::new();
        for given in cat_engine_credentials.iter().flatten() {
            if !engines.insert(given.engine.as_str()) {
                members.fault(
                    "cat_engine_credentials",
                    &format!("names the CAT engine {} more than once", given.engine),
                );
            }
        }
        members.finish(test.zip(test_version).map(|(test, test_version)| Self {
            test,
            test_version,
            title,
            review_policy,
            ends_at,
            end_waits_for_answers,
            answers_final_when_chosen,
            time_warning_minutes,
            exposure_limit_percent,
            break_seconds,
            safe_exam_browser,
            part_schedule,
            cat_engine_credentials: cat_engine_credentials.unwrap_or_default(),
        }))
    }

    /// The fingerprint of the request, which leaves out each client secret
    /// but its digest.
    fn fingerprint(&self) -> Vec<u8> {
        let credentials: Vec<Value> = self
            .cat_engine_credentials
            .iter()
            .map(|given| {
                json!([
                    given.engine,
                    given.credentials.client_id,
                    base16ct::lower::encode_string(&provatia_api::secret_digest(
                        &given.credentials.client_secret
                    )),
                    given.credentials.token_endpoint.as_str(),
                ])
            })
            .collect();
        fingerprint(
            "create delivery",
            &[
                self.test.to_string().as_bytes(),
                &self.test_version.to_be_bytes(),
                json!(self.title).to_string().as_bytes(),
                json!(self.review_policy).to_string().as_bytes(),
                self.ends_at
                    .map_or_else(String::new, |time| time.unix_timestamp_nanos().to_string())
                    .as_bytes(),
                json!(credentials).to_string().as_bytes(),
                json!(self.end_waits_for_answers).to_string().as_bytes(),
                json!(self.time_warning_minutes).to_string().as_bytes(),
                json!(self.answers_final_when_chosen).to_string().as_bytes(),
                json!(self.exposure_limit_percent).to_string().as_bytes(),
                json!(self.break_seconds).to_string().as_bytes(),
                json!(self.safe_exam_browser).to_string().as_bytes(),
                json!(self.part_schedule).to_string().as_bytes(),
            ],
        )
    }
}

#[utoipa::path(
    post,
    path = "/deliveries",
    operation_id = "create_delivery",
    tag = "deliveries",
    summary = "Create a delivery",
    description = "Makes a test version available to candidates. The delivery is open, and takes the title of the \
                   test version and the review policy `none` unless the request gives others. With \
                   `end_waits_for_answers`, a candidate's end waits until every question is answered; with \
                   `answers_final_when_chosen`, the first option chosen in a question of one choice is the \
                   final answer; with `time_warning_minutes`, its candidates are warned that many minutes \
                   before the end of a time limit, 5 unless it states another; with `exposure_limit_percent`, each attempt draws \
                   first the items that fewer than that share of its attempts drew; and with `break_seconds`, the \
                   breaks a candidate takes may take that long together. With `part_schedule`, no \
                   attempt enters a test part before it opens, each part closes for an attempt at its time, later \
                   by the attempt's additional time and the time it was suspended or granted in the part, and no \
                   attempt starts once the last has closed. With `safe_exam_browser`, each candidate request of \
                   its open attempts carries the hashes of its keys, and one that does not is refused and \
                   suspends the attempt. With `ends_at`, the \
                   kernel closes it at that time and completes every attempt of it then open. For a test with \
                   adaptive sections, the request gives the credentials of each CAT engine they reference, and \
                   each section is created on its engine, its item pool verified, before the delivery is. \
                   A schedule that does not name each test part of the test once, in its order, is refused.",
    params(
        ("Idempotency-Key" = Option<String>, Header, nullable = false, description = "Makes a repeated request create nothing; see the API conventions"),
    ),
    request_body(content = CreateDelivery, content_type = "application/json"),
    responses(
        (
            status = 201,
            description = "The delivery created, or created by the first request with the idempotency key",
            body = Delivery,
            headers(("Location" = String, description = "The path of the delivery"))
        ),
        (status = 400, description = "The body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts, which the API conventions give: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Members of the body or the idempotency key are invalid, `ends_at` is not in the future, the test version does not exist, it uses a feature the kernel does not deliver, a CAT engine or token endpoint is at an address the kernel does not call, or the item pool an engine reports differs from its section's: `invalid_request`, `idempotency_key_reused`, `content_not_deliverable`, `cat_engine_refused`, `item_pool_mismatch`", body = Problem, content_type = "application/problem+json"),
        (status = 502, description = "A CAT engine or its token endpoint could not be reached, or did not create or report a section: `cat_engine_failed`", body = Problem, content_type = "application/problem+json"),
        ContentTurnProblems,
    ),
    security(("api_credential" = ["deliveries:write"])),
)]
pub(crate) async fn create(
    credential: Credential,
    State(cache): State<Arc<ContentCache>>,
    State(engines): State<Arc<CatEngines>>,
    State(keys): State<Option<CredentialKeys>>,
    State(storage): State<Storage>,
    idempotency_key: IdempotencyKey,
    body: Result<Members, ApiError>,
) -> Result<Response, ApiError> {
    credential.require(Scope::DeliveriesWrite)?;
    let request = CreateDelivery::read(body)?;
    let fingerprint = request.fingerprint();
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    if let Some(earlier) = idempotency_key
        .earlier(&mut transaction, &fingerprint)
        .await?
    {
        let id = DeliveryId::from(earlier);
        let delivery = load(&mut transaction, id)
            .await?
            .ok_or_else(|| not_found(id))?;
        transaction.commit().await?;
        return Ok(created(delivery));
    }
    let sources = adaptive_sources(&mut transaction, &cache, credential.tenant, &request).await?;
    transaction.commit().await?;
    let key = match (&sources[..], &keys) {
        ([], _) => None,
        (_, Some(key)) => Some(key),
        (_, None) => {
            return Err(ApiError::new(
                Code::ContentNotDeliverable,
                "the test has adaptive sections, and the kernel holds no key to seal the credentials of their CAT engines with",
            ));
        }
    };
    let given = &request.cat_engine_credentials;
    cat_engines::sections::check_coverage(&sources, given)?;
    let id = DeliveryId::generate();
    let mut sections = Vec::with_capacity(sources.len());
    let sections_created = match key {
        Some(key) => {
            let creation = Creation {
                database: &credential.database,
                tenant: credential.tenant,
                delivery: id,
                key,
            };
            cat_engines::sections::create(
                &engines,
                (&storage, creation),
                (&sources, given),
                &mut sections,
            )
            .await
        }
        None => Ok(()),
    };
    let stored = match sections_created {
        Ok(()) => {
            store(
                &credential,
                (&idempotency_key, &fingerprint),
                (id, &request),
                (key, given, &sections),
            )
            .await
        }
        Err(problem) => Err(problem),
    };
    let abandoned = match stored {
        Ok((delivery, Claim::New)) => return Ok(created(delivery)),
        // A request with the key committed first: the sections this one
        // created are not used.
        Ok((delivery, Claim::Repeat(_))) => Ok(created(delivery)),
        Err(problem) => Err(problem),
    };
    cat_engines::sections::abandon((&credential.database, credential.tenant), &sections).await;
    abandoned
}

/// The answer to a request that created `delivery`, or repeats one that
/// did.
fn created(delivery: Delivery) -> Response {
    let id = delivery.id;
    (
        StatusCode::CREATED,
        [(header::LOCATION, format!("/v1/deliveries/{id}"))],
        Json(delivery),
    )
        .into_response()
}

/// The adaptive sections of the test version `request` asks to deliver,
/// with the files their selections name, once the version is found to be
/// one the kernel delivers and the schedule `request` gives its test parts
/// is found to fit them.
async fn adaptive_sources(
    transaction: &mut Transaction,
    cache: &ContentCache,
    tenant: TenantId,
    request: &CreateDelivery,
) -> Result<Vec<SectionSource>, ApiError> {
    test_title(transaction, request).await?;
    let content = test_content::content(
        transaction,
        cache,
        tenant,
        request.test,
        request.test_version,
    )
    .await?;
    if let Some(schedule) = &request.part_schedule {
        schedules::check(schedule, &content)?;
    }
    section_files::sources(transaction, content.adaptive_sections()).await
}

/// Stores the delivery `request` asks for, under the identifier `id`, as
/// `credential` asks, with the credentials of its CAT engines sealed with
/// `key` and the sections `created` on them, unless the idempotency key of
/// `claimed` was claimed by a request with its fingerprint, whose delivery
/// is returned instead; and the claim.
async fn store(
    credential: &Credential,
    claimed: (&IdempotencyKey, &[u8]),
    (id, request): (DeliveryId, &CreateDelivery),
    (key, given, created): (
        Option<&CredentialKeys>,
        &[EngineCredentials],
        &[CreatedSection<'_>],
    ),
) -> Result<(Delivery, Claim), ApiError> {
    let (idempotency_key, fingerprint) = claimed;
    let tenant = credential.tenant;
    let mut transaction = tenant_transaction(&credential.database, tenant).await?;
    let claim = idempotency_key
        .claim(&mut transaction, tenant, fingerprint, id.uuid())
        .await?;
    let id = match claim {
        Claim::New => {
            insert(&mut transaction, tenant, credential.actor(), id, request).await?;
            if let Some(key) = key {
                cat_engines::sections::insert(&mut transaction, key, (tenant, id), given, created)
                    .await?;
            }
            id
        }
        Claim::Repeat(earlier) => DeliveryId::from(earlier),
    };
    let delivery = load(&mut transaction, id)
        .await?
        .ok_or_else(|| not_found(id))?;
    transaction.commit().await?;
    Ok((delivery, claim))
}

/// The title of the test version `request` asks to deliver.
///
/// # Errors
///
/// Refuses a test the tenant does not have, or a version it lacks
/// (`invalid_request`).
async fn test_title(
    transaction: &mut Transaction,
    request: &CreateDelivery,
) -> Result<String, ApiError> {
    let title: Option<Option<String>> = sqlx::query_scalar(
        "SELECT v.title FROM content_objects o
         LEFT JOIN content_versions v
                ON v.tenant_id = o.tenant_id AND v.content_id = o.content_id AND v.version = $2
         WHERE o.content_id = $1 AND o.kind = 'test'",
    )
    .bind(request.test.uuid())
    .bind(request.test_version)
    .fetch_optional(&mut **transaction)
    .await?;
    let (member, detail) = match title {
        Some(Some(title)) => return Ok(title),
        None => (
            "test",
            format!("no test has the identifier {}", request.test),
        ),
        Some(None) => (
            "test_version",
            format!(
                "the test {} has no version {}",
                request.test, request.test_version
            ),
        ),
    };
    Err(ApiError::invalid_request(vec![Invalid::field(
        provatia_api::json_pointer(&[member]),
        detail,
    )]))
}

/// Stores a new open delivery of the requested test version, with the
/// title and review policy requested, or else that version's title and the
/// review policy `none`. [`adaptive_sources`] found the version's content
/// one the kernel delivers, which stays so while the version exists, since
/// a version never changes and nothing it pins can be deleted.
async fn insert(
    transaction: &mut Transaction,
    tenant: TenantId,
    actor: EventActor,
    id: DeliveryId,
    request: &CreateDelivery,
) -> Result<(), ApiError> {
    locks::lock_content_objects(transaction, &[request.test.uuid()], LockMode::Shared).await?;
    let test_title = test_title(transaction, request).await?;
    sqlx::query(
        "INSERT INTO deliveries (tenant_id, delivery_id, test_id, test_version, title, review_policy, state,
                                 ends_at, end_waits_for_answers, time_warning_minutes,
                                 answers_final_when_chosen, exposure_limit_percent, break_seconds,
                                 part_schedule, safe_exam_browser_config_key,
                                 safe_exam_browser_browser_exam_keys)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)",
    )
    .bind(tenant.uuid())
    .bind(id.uuid())
    .bind(request.test.uuid())
    .bind(request.test_version)
    .bind(request.title.as_ref().unwrap_or(&test_title))
    .bind(request.review_policy.unwrap_or_default())
    .bind(DeliveryState::Open)
    .bind(request.ends_at)
    .bind(request.end_waits_for_answers.unwrap_or(false))
    .bind(request.time_warning_minutes.unwrap_or(DEFAULT_WARNING_MINUTES))
    .bind(request.answers_final_when_chosen.unwrap_or(false))
    .bind(request.exposure_limit_percent)
    .bind(request.break_seconds)
    .bind(request.part_schedule.as_ref().map(sqlx::types::Json))
    .bind(request.safe_exam_browser.as_ref().map(|keys| &keys.config_key))
    .bind(request.safe_exam_browser.as_ref().map(|keys| &keys.browser_exam_keys))
    .execute(&mut **transaction)
    .await?;
    if request.exposure_limit_percent.is_some() {
        super::exposures::insert(transaction, tenant, id).await?;
    }
    ends::schedule(transaction, tenant, id, request.ends_at).await?;
    events::insert(
        transaction,
        tenant,
        NewEvent {
            kind: EventType::DeliveryCreated,
            actor,
            resource: Resource::Delivery(id),
            state: json!({
                "test": request.test,
                "test_version": request.test_version,
                "state": DeliveryState::Open,
            }),
            preview: false,
        },
    )
    .await?;
    Ok(())
}

/// The credentials of one CAT engine that the members of `entry` hold.
fn engine_credentials(entry: &mut Members) -> Option<EngineCredentials> {
    let engine = entry.required("engine", |value| text(value, MAX_URL_CHARACTERS));
    let client_id = entry.required("client_id", |value| text(value, 255));
    let client_secret = entry.required("client_secret", |value| text(value, 1024));
    let token_endpoint = entry.required("token_endpoint", |value| {
        Url::parse(&text(value, MAX_URL_CHARACTERS)?)
            .ok()
            .filter(|url| {
                ["http", "https"].contains(&url.scheme())
                    && url.username().is_empty()
                    && url.password().is_none()
            })
            .ok_or_else(|| {
                "must be an http or https URL without a user name or password".to_owned()
            })
    });
    Some(EngineCredentials {
        engine: engine?,
        credentials: Credentials {
            client_id: client_id?,
            client_secret: client_secret?,
            token_endpoint: token_endpoint?,
        },
    })
}

/// Reads a member that must be a string of 1 to `longest` characters.
fn text(value: &Value, longest: usize) -> Result<String, String> {
    value
        .as_str()
        .filter(|text| (1..=longest).contains(&text.chars().count()))
        .map(str::to_owned)
        .ok_or_else(|| format!("must be a string of 1 to {longest} characters"))
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::extract::{FromRequest, Request};
    use axum::http::header;
    use serde_json::json;

    use super::{CreateDelivery, Members};
    use crate::id::TestId;

    /// The secret of an engine's client never reaches a log through the
    /// request's `Debug` form, as that of `Credentials` does not.
    #[tokio::test]
    async fn a_request_s_debug_form_leaves_out_each_client_secret() {
        let body = json!({
            "test": TestId::generate(),
            "test_version": 1,
            "cat_engine_credentials": [{
                "engine": "https://engine.example/",
                "client_id": "kernel",
                "client_secret": "secret-of-the-engine-client",
                "token_endpoint": "https://engine.example/token",
            }],
        });
        let request = Request::builder()
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .expect("the request is valid");
        let request = CreateDelivery::read(Members::from_request(request, &()).await)
            .expect("the request is valid");
        let written = format!("{request:?}");
        assert!(written.contains("kernel"), "{written}");
        assert!(
            !written.contains("secret-of-the-engine-client"),
            "{written}"
        );
    }
}
