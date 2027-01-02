//! Deliveries: a test version made available to candidates, until its end
//! when it has one.

pub(crate) mod changes;
pub(crate) mod creation;
pub(crate) mod deletion;
pub(crate) mod ends;
mod engine_credentials;
pub(crate) mod rescorings;
pub(crate) mod schedules;

use axum::Json;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use provatia_api::{InvalidField, Page, PageQuery, Tagged, fingerprint, member, safe_exam_browser};

use rescorings::Replaced;

use crate::api::body::Members;
use crate::api::idempotency::{Claim, IdempotencyKey};
use crate::api::pagination::{self, ListOrder};
use crate::api::problem::{ApiCredentialProblems, ApiError, Code};
use crate::database::{Transaction, tenant_transaction};
use crate::events::{self, EventType, NewEvent, Resource};
use crate::id::{DeliveryId, ItemId, TestId};
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;

/// The columns of a delivery, as [`Delivery`] reads them.
macro_rules! delivery_columns {
    () => {
        "delivery_id AS id, title, test_id AS test, test_version,
         CASE WHEN ends_at <= (SELECT moment FROM provatia_time()) THEN 'closed' ELSE state END AS state,
         review_policy, ends_at, end_waits_for_answers, time_warning_minutes,
         break_seconds, part_schedule, latest_rescoring,
         coalesce((SELECT jsonb_agg(jsonb_build_array(latest.content_id, latest.version)
                                    ORDER BY latest.content_id)
                   FROM (SELECT DISTINCT ON (content_id) content_id, version
                         FROM delivery_replacements replacement
                         WHERE replacement.tenant_id = deliveries.tenant_id
                           AND replacement.delivery_id = deliveries.delivery_id
                           AND replacement.content_id <> deliveries.test_id
                           AND NOT replacement.annulled
                         ORDER BY content_id, rescoring DESC) latest),
                  '[]') AS replacements,
         (SELECT version FROM delivery_replacements scoring
          WHERE scoring.tenant_id = deliveries.tenant_id
            AND scoring.delivery_id = deliveries.delivery_id
            AND scoring.content_id = deliveries.test_id
          ORDER BY rescoring DESC LIMIT 1) AS scored_test_version,
         coalesce((SELECT jsonb_agg(jsonb_build_array(nullif(accepted.content_id, deliveries.test_id),
                                                      accepted.version, accepted.annulled, accepted.request)
                                    ORDER BY accepted.rescoring)
                   FROM delivery_replacements accepted
                   WHERE accepted.tenant_id = deliveries.tenant_id
                     AND accepted.delivery_id = deliveries.delivery_id
                     AND NOT accepted.with_test),
                  '[]') AS accepted_rescorings,
         CASE WHEN rescoring_job IS NULL THEN NULL
              ELSE jsonb_build_object('attempts_rescored', attempts_rescored,
                                      'attempts_skipped', attempts_skipped,
                                      'attempts_remaining', attempts_remaining)
         END AS rescoring,
         CASE WHEN safe_exam_browser_config_key IS NULL THEN NULL
              ELSE jsonb_build_object('config_key', safe_exam_browser_config_key,
                                      'browser_exam_keys', to_jsonb(safe_exam_browser_browser_exam_keys))
         END AS safe_exam_browser,
         created_at, engine_credential_changes,
         ARRAY(SELECT engine FROM delivery_cat_engines e
               WHERE e.tenant_id = deliveries.tenant_id AND e.delivery_id = deliveries.delivery_id
               ORDER BY engine) AS cat_engines"
    };
}

use delivery_columns;

/// A query selecting deliveries, completed by the conditions and order
/// given.
macro_rules! select_deliveries {
    ($($rest:literal),+) => {
        concat!("SELECT ", delivery_columns!(), " FROM deliveries ", $($rest),+)
    };
}

use select_deliveries;

provatia_api::named_values! {
    /// What a candidate may see of a completed attempt, besides the test
    /// feedback shown at its end (`specs/kernel/review` "Review after
    /// completion").
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub(crate) enum ReviewPolicy(
        "a review policy",
        "What a candidate may see of a completed attempt, besides the test feedback shown at its end."
    ) {
        /// Nothing more.
        #[default]
        None = "none",
        /// The items and the candidate's responses.
        Responses = "responses",
        /// The items, the candidate's responses, the correct responses, the
        /// outcomes, and the item feedback.
        ResponsesAndSolutions = "responses_and_solutions",
    }
}

provatia_api::named_values! {
    /// Whether a delivery starts new attempts.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum DeliveryState(
        "a state of a delivery",
        "Whether a delivery starts new attempts."
    ) {
        Open = "open",
        /// A client closed it, or its end came: it starts no new attempt, and
        /// those open when a client closed it run to completion, or to its end.
        Closed = "closed",
    }
}

/// A delivery.
#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub(crate) struct Delivery {
    /// The delivery's identifier.
    #[sqlx(try_from = "Uuid")]
    id: DeliveryId,
    /// Its title: the one a client gave it, or else the title of its test
    /// version.
    title: String,
    /// The test it delivers.
    #[sqlx(try_from = "Uuid")]
    pub(crate) test: TestId,
    /// The version of the test it delivers, with the content that version
    /// pins.
    #[schema(minimum = 1)]
    pub(crate) test_version: i32,
    /// Whether it starts new attempts.
    pub(crate) state: DeliveryState,
    /// What a candidate may see of a completed attempt.
    pub(crate) review_policy: ReviewPolicy,
    /// When the kernel closes it and completes every attempt of it then
    /// open, by its own clock, if it has an end. While an attempt is open,
    /// one that falls within an outage of the kernel, or less than 24 hours
    /// after it, comes later by as long as the outage lasted.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(nullable = false)]
    pub(crate) ends_at: Option<OffsetDateTime>,
    /// Whether a candidate's end of the test, or of a test part, waits until
    /// every question of the part that asks for an answer and is open is
    /// answered.
    end_waits_for_answers: bool,
    /// The minutes before the end of a time limit at which its candidates
    /// are warned.
    #[schema(minimum = 1, maximum = 60)]
    time_warning_minutes: i32,
    /// How many seconds the breaks of one attempt may take together, if they
    /// have a limit of their own.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 0, maximum = 86_400)]
    break_seconds: Option<i32>,
    /// When each test part of its test opens and closes, in the test's
    /// order, if its parts have a schedule.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    #[sqlx(json(nullable))]
    pub(crate) part_schedule: Option<Vec<schedules::ScheduledPart>>,
    /// The number of its latest rescoring, 0 before the first.
    #[serde(skip)]
    pub(crate) latest_rescoring: i32,
    /// The item versions its rescorings put in the place of those its test
    /// version pins, the latest of each item, in order of item: an attempt
    /// started now is presented them, and every completed attempt is
    /// scored with them once its rescoring ends.
    #[sqlx(try_from = "sqlx::types::Json<Vec<(Uuid, i32)>>")]
    #[schema(value_type = Vec<ItemVersion>)]
    replacements: ItemVersions,
    /// The version of its test whose scoring a rescoring put in the place of
    /// that of the version delivered: its outcome declarations, its outcome
    /// processing, and the weights, variable mappings, and categories of its
    /// item references. Absent until one did.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1)]
    pub(crate) scored_test_version: Option<i32>,
    /// What each rescoring accepted for it was asked for with, in the order
    /// they were accepted, those replaced again since included, so that a
    /// client whose request was not answered finds by its key whether the
    /// kernel accepted it.
    #[sqlx(json)]
    accepted_rescorings: Vec<AcceptedRescoring>,
    /// The progress of its rescoring while one runs.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    #[sqlx(json(nullable))]
    rescoring: Option<RescoringProgress>,
    /// The keys of Safe Exam Browser that each candidate request of its open
    /// attempts carries the hashes of, if its attempts are taken in the
    /// browser.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    #[sqlx(json(nullable))]
    pub(crate) safe_exam_browser: Option<SafeExamBrowser>,
    /// When it was created.
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    /// The references of the CAT engines its adaptive sections are created
    /// on, in order, each the `href` of a `qti-adaptive-engine-ref`; the
    /// credentials given for them are never returned.
    cat_engines: Vec<String>,
    /// How often those credentials were given anew.
    #[serde(skip)]
    engine_credential_changes: i32,
}

impl Delivery {
    /// The versions of its test that rescorings put in place, in their order.
    pub(crate) fn corrected_tests(&self) -> Vec<i32> {
        self.accepted_rescorings
            .iter()
            .filter_map(|accepted| match &accepted.rescoring {
                Rescoring::Test(scoring) => Some(scoring.test_version),
                Rescoring::Item(_) | Rescoring::Annulment(_) => None,
            })
            .collect()
    }
}

/// The keys of Safe Exam Browser of a delivery, each 64 hexadecimal digits,
/// returned in lower case (`specs/kernel/safe-exam-browser` "Keys of a
/// delivery").
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct SafeExamBrowser {
    /// The Config Key of the configuration the browser is opened with.
    #[schema(pattern = "^[0-9a-fA-F]{64}$")]
    pub(crate) config_key: String,
    /// The Browser Exam Keys of the versions of the browser its candidates
    /// run, from 1 to 20.
    #[schema(min_items = 1, max_items = 20, value_type = Vec<SafeExamBrowserKey>)]
    pub(crate) browser_exam_keys: Vec<String>,
}

/// A key of Safe Exam Browser: 64 hexadecimal digits.
#[derive(ToSchema)]
#[schema(pattern = "^[0-9a-fA-F]{64}$")]
#[expect(dead_code, reason = "it only describes a key in the API description")]
struct SafeExamBrowserKey(String);

impl SafeExamBrowser {
    /// The keys that the members of `object` hold.
    pub(crate) fn read(object: &mut Members) -> Option<Self> {
        let config_key = object.required("config_key", |value| {
            value
                .as_str()
                .and_then(safe_exam_browser::key)
                .ok_or_else(|| "must be 64 hexadecimal digits".to_owned())
        });
        let browser_exam_keys = object.required("browser_exam_keys", |value| {
            let keys: Option<Vec<String>> = value.as_array().and_then(|keys| {
                keys.iter()
                    .map(|key| key.as_str().and_then(safe_exam_browser::key))
                    .collect()
            });
            keys.filter(|keys| (1..=safe_exam_browser::MAX_BROWSER_EXAM_KEYS).contains(&keys.len()))
                .ok_or_else(|| {
                    format!(
                        "must be an array of 1 to {} strings of 64 hexadecimal digits",
                        safe_exam_browser::MAX_BROWSER_EXAM_KEYS
                    )
                })
        });
        Some(Self {
            config_key: config_key?,
            browser_exam_keys: browser_exam_keys?,
        })
    }
}

/// How far the rescoring of a delivery has gone.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[expect(
    clippy::struct_field_names,
    reason = "each member counts attempts, and is named as its column is"
)]
pub(crate) struct RescoringProgress {
    /// The completed attempts re-evaluated since the latest rescoring was
    /// asked for.
    #[schema(minimum = 0)]
    attempts_rescored: i32,
    /// The completed attempts whose stored state could not be re-evaluated
    /// since the latest rescoring was asked for, which keep the outcomes
    /// they had.
    #[schema(minimum = 0)]
    attempts_skipped: i32,
    /// The attempts, completed when the latest rescoring was asked for, that
    /// remain to be re-evaluated.
    #[schema(minimum = 0)]
    attempts_remaining: i32,
}

/// An item and the number of one of its versions.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ItemVersion {
    item: ItemId,
    /// Counted from 1, in the order the item's versions were created.
    #[schema(minimum = 1)]
    version: i32,
}

impl ItemVersion {
    /// Version `version` of `item`.
    pub(crate) fn new(item: ItemId, version: i32) -> Self {
        Self { item, version }
    }
}

/// What a rescoring puts in place.
#[derive(Debug, Serialize, ToSchema)]
#[serde(untagged)]
pub(crate) enum Rescoring {
    /// A version of an item in the place of the one that scores it, as when
    /// an answer key was wrong.
    Item(ItemVersion),
    /// The scoring of a version of the test, with the later versions of the
    /// items that it pins, as when a conversion table, a pass mark, or a
    /// weight was wrong, or an item is worth other points.
    Test(ScoringVersion),
    /// The highest score of an item, whatever was answered, as when a
    /// question has no right answer. It goes to each candidate given the item,
    /// opened or not, and not to one whom a pre-condition or a branch rule led
    /// past it. The item is presented as before.
    Annulment(AnnulledItem),
}

/// A rescoring that a delivery accepted.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(from = "(Option<Uuid>, i32, bool, Option<String>)")]
struct AcceptedRescoring {
    /// What it was asked for with.
    #[serde(flatten)]
    rescoring: Rescoring,
    /// The `Idempotency-Key` of its request, if that had one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    idempotency_key: Option<String>,
}

impl From<(Option<Uuid>, i32, bool, Option<String>)> for AcceptedRescoring {
    /// The rescoring that a query reads as an item, or none for the scoring of
    /// the test, the number of the version, whether the item is annulled, and
    /// the key.
    fn from(
        (item, version, annulled, idempotency_key): (Option<Uuid>, i32, bool, Option<String>),
    ) -> Self {
        Self {
            rescoring: Rescoring::new(Replaced::read(item, annulled), version),
            idempotency_key,
        }
    }
}

/// An item that a rescoring annuls.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct AnnulledItem {
    item: ItemId,
    /// Always `true`.
    annulled: bool,
}

/// The version of a delivery's test whose scoring a rescoring puts in place.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ScoringVersion {
    /// Counted from 1, in the order the test's versions were created.
    #[schema(minimum = 1)]
    test_version: i32,
}

impl Rescoring {
    /// The rescoring that puts version `version` of what is `replaced` in
    /// place.
    pub(crate) fn new(replaced: Replaced, version: i32) -> Self {
        match replaced {
            Replaced::Item(item) => Self::Item(ItemVersion::new(item, version)),
            Replaced::Scoring => Self::Test(ScoringVersion {
                test_version: version,
            }),
            Replaced::Annulled(item) => Self::Annulment(AnnulledItem {
                item,
                annulled: true,
            }),
        }
    }
}

#[utoipa::path(
    get,
    path = "/deliveries/{delivery}",
    operation_id = "get_delivery",
    tag = "deliveries",
    summary = "Retrieve a delivery",
    description = "The delivery, with its title, pinned test version, state, review policy, and end, the item versions \
                   its rescorings put in the place of those the test version pins, the version of the test whose \
                   scoring one put in place, the progress of its rescoring while one runs, and the references of the \
                   CAT engines its adaptive sections are created on, never their credentials.",
    params(("delivery" = DeliveryId, Path, description = "The delivery")),
    responses(
        (status = 200, description = "The delivery", body = Delivery, headers(
            ("ETag" = String, description = "The entity tag of what a change of the delivery changes"),
        )),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["deliveries:read"])),
)]
pub(crate) async fn get(
    credential: Credential,
    delivery: Result<Path<String>, PathRejection>,
) -> Result<Tagged<Delivery>, ApiError> {
    credential.require(Scope::DeliveriesRead)?;
    let id: DeliveryId = provatia_api::from_path(&delivery?.0)?;
    let delivery = retrieve(&credential, id).await?;
    Ok(changes::tagged(delivery))
}

/// The delivery `id` of the tenant of `credential`, once its end, if it has
/// passed, is applied.
async fn retrieve(credential: &Credential, id: DeliveryId) -> Result<Delivery, ApiError> {
    let (mut transaction, _) =
        ends::begin_request(&credential.database, credential.tenant, id).await?;
    let delivery = load(&mut transaction, id)
        .await?
        .ok_or_else(|| not_found(id))?;
    transaction.commit().await?;
    Ok(delivery)
}

/// The deliveries a list is limited to, as the query gives them.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct DeliveryFilter {
    /// Only deliveries in this state.
    #[param(value_type = Option<DeliveryState>, nullable = false)]
    state: Option<String>,
    /// Only deliveries of a version of this test.
    #[param(value_type = Option<TestId>, nullable = false)]
    test: Option<String>,
    /// Only deliveries whose title contains this text, compared without
    /// regard to case or to how an accent is encoded.
    #[param(nullable = false)]
    title: Option<String>,
    /// Which delivery leads; the one created first when omitted.
    #[param(value_type = Option<ListOrder>, inline, nullable = false)]
    order: Option<String>,
}

impl DeliveryFilter {
    /// The filter, or each invalid parameter.
    fn check(self) -> Result<CheckedFilter, Vec<InvalidField>> {
        let state = self.state.map(|state| {
            member::enumerated::<DeliveryState>(&Value::from(state))
                .map_err(|detail| InvalidField::new("state", detail))
        });
        let test = self.test.map(|test| {
            test.parse::<TestId>()
                .map_err(|error| InvalidField::new("test", error.to_string()))
        });
        let order = self.order.map(|order| {
            member::enumerated::<ListOrder>(&Value::from(order))
                .map_err(|detail| InvalidField::new("order", detail))
        });
        match (state.transpose(), test.transpose(), order.transpose()) {
            (Ok(state), Ok(test), Ok(order)) => Ok(CheckedFilter {
                state,
                test,
                title: self.title,
                order: order.unwrap_or_default(),
            }),
            (state, test, order) => Err([state.err(), test.err(), order.err()]
                .into_iter()
                .flatten()
                .collect()),
        }
    }
}

/// The query of the list whose page holds the deliveries whose identifiers
/// are `$after` the cursor's, in the order `$order` of their identifiers, in
/// which they were created. `$6` holds those that are closed, but whose end is
/// not applied, where the list asks for closed ones and there are any; without
/// it, the condition on the state is one that its index answers.
macro_rules! select_page {
    ($after:literal, $order:literal) => {
        select_deliveries!(
            "WHERE removal_job IS NULL AND ($1::uuid IS NULL OR delivery_id ",
            $after,
            " $1)
               AND ($3::text IS NULL
                    OR state = $3 AND ($3 = 'closed' OR ends_at IS NULL
                                       OR ends_at > (SELECT moment FROM provatia_time()))
                    OR $6::uuid[] IS NOT NULL AND delivery_id = ANY ($6))
               AND ($4::uuid IS NULL OR test_id = $4)
               AND ($5::text IS NULL OR strpos(lower(normalize(title) COLLATE pg_c_utf8),
                                               lower(normalize($5) COLLATE pg_c_utf8)) > 0)
             ORDER BY delivery_id ",
            $order,
            " LIMIT $2"
        )
    };
}

#[utoipa::path(
    get,
    path = "/deliveries",
    operation_id = "list_deliveries",
    tag = "deliveries",
    summary = "List deliveries",
    description = "The tenant's deliveries, in the order asked for, a page at a time, limited to those every filter \
                   given matches.",
    params(PageQuery, DeliveryFilter),
    responses(
        (status = 200, description = "A page of the tenant's deliveries", body = Page<Delivery>),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["deliveries:read"])),
)]
pub(crate) async fn list(
    credential: Credential,
    page: Result<Query<PageQuery>, QueryRejection>,
    filter: Result<Query<DeliveryFilter>, QueryRejection>,
) -> Result<Json<Page<Delivery>>, ApiError> {
    credential.require(Scope::DeliveriesRead)?;
    let (page, filter) = page?.0.validate_with(filter?.0.check())?;
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    let passed = match filter.state {
        Some(DeliveryState::Closed) => ends::list_passed(&mut transaction).await?,
        Some(DeliveryState::Open) | None => None,
    };
    let query = match filter.order {
        ListOrder::OldestFirst => select_page!(">", "ASC"),
        ListOrder::NewestFirst => select_page!("<", "DESC"),
    };
    let deliveries: Vec<Delivery> = pagination::planned_for_filters(sqlx::query_as(query))
        .bind(page.after())
        .bind(page.rows_to_fetch())
        .bind(filter.state)
        .bind(filter.test.map(TestId::uuid))
        .bind(filter.title)
        .bind(passed)
        .fetch_all(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(Json(
        page.page(deliveries, |delivery| delivery.id.uuid().as_u128()),
    ))
}

#[utoipa::path(
    post,
    path = "/deliveries/{delivery}/close",
    operation_id = "close_delivery",
    tag = "deliveries",
    summary = "Close a delivery",
    description = "Closes the delivery: it starts no new attempt, while the attempts open in it run to completion, or \
                   to its end. Closing a closed delivery changes nothing.",
    params(
        ("delivery" = DeliveryId, Path, description = "The delivery"),
        ("Idempotency-Key" = Option<String>, Header, nullable = false, description = "Makes a repeated request act on nothing; see the API conventions"),
    ),
    responses(
        (status = 200, description = "The delivery, closed", body = Delivery),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["deliveries:write"])),
)]
pub(crate) async fn close(
    credential: Credential,
    idempotency_key: IdempotencyKey,
    delivery: Result<Path<String>, PathRejection>,
) -> Result<Json<Delivery>, ApiError> {
    credential.require(Scope::DeliveriesWrite)?;
    let id: DeliveryId = provatia_api::from_path(&delivery?.0)?;
    let (mut transaction, _) =
        ends::begin_request(&credential.database, credential.tenant, id).await?;
    let claim = idempotency_key
        .claim(
            &mut transaction,
            credential.tenant,
            &fingerprint("close delivery", &[id.to_string().as_bytes()]),
            id.uuid(),
        )
        .await?;
    let closed: Option<Delivery> = match claim {
        Claim::New => {
            // A closed delivery matches no row: a repeated closing records no
            // second event. The update waits for the starts that locked the
            // row, as `load_open` states.
            sqlx::query_as(concat!(
                "UPDATE deliveries SET state = $2 WHERE delivery_id = $1 AND state = $3 AND removal_job IS NULL
                 RETURNING ",
                delivery_columns!()
            ))
            .bind(id.uuid())
            .bind(DeliveryState::Closed)
            .bind(DeliveryState::Open)
            .fetch_optional(&mut *transaction)
            .await?
        }
        Claim::Repeat(_) => None,
    };
    let delivery = match closed {
        Some(delivery) => {
            ends::end_sections_if_finished(&mut transaction, credential.tenant, id).await?;
            events::insert(
                &mut transaction,
                credential.tenant,
                NewEvent {
                    kind: EventType::DeliveryClosed,
                    actor: credential.actor(),
                    resource: Resource::Delivery(id),
                    state: json!({ "state": DeliveryState::Closed }),
                    preview: false,
                },
            )
            .await?;
            delivery
        }
        None => load(&mut transaction, id)
            .await?
            .ok_or_else(|| not_found(id))?,
    };
    transaction.commit().await?;
    Ok(Json(delivery))
}

/// The problem of a delivery identifier that names no delivery.
pub(crate) fn not_found(id: DeliveryId) -> ApiError {
    ApiError::not_found(format!("no delivery has the identifier {id}"))
}

/// The delivery `id`, or `None` when the tenant has no such delivery.
pub(crate) async fn load(
    transaction: &mut Transaction,
    id: DeliveryId,
) -> Result<Option<Delivery>, sqlx::Error> {
    sqlx::query_as(select_deliveries!(
        "WHERE delivery_id = $1 AND removal_job IS NULL"
    ))
    .bind(id.uuid())
    .fetch_optional(&mut **transaction)
    .await
}

/// What a delivery delivers to its attempts, without the rescorings that its
/// representation lists.
#[derive(Debug, sqlx::FromRow)]
pub(crate) struct Delivered {
    state: DeliveryState,
    #[sqlx(try_from = "Uuid")]
    pub(crate) test: TestId,
    pub(crate) test_version: i32,
    #[sqlx(json(nullable))]
    pub(crate) part_schedule: Option<Vec<schedules::ScheduledPart>>,
    /// The number of its latest rescoring, 0 before the first.
    pub(crate) latest_rescoring: i32,
}

/// The query of what the delivery `$1` delivers, completed by the lock given.
macro_rules! select_delivered {
    ($lock:literal) => {
        concat!(
            "SELECT state, test_id AS test, test_version, part_schedule, latest_rescoring
             FROM deliveries WHERE delivery_id = $1 AND removal_job IS NULL ",
            $lock
        )
    };
}

/// What the delivery `id` delivers.
///
/// # Errors
///
/// Answers 404 when the tenant has no such delivery.
pub(crate) async fn load_delivered(
    transaction: &mut Transaction,
    id: DeliveryId,
) -> Result<Delivered, ApiError> {
    sqlx::query_as(select_delivered!(""))
        .bind(id.uuid())
        .fetch_optional(&mut **transaction)
        .await?
        .ok_or_else(|| not_found(id))
}

/// What the delivery `id`, open, delivers, in which an attempt is to start.
/// Its row is locked FOR SHARE until the transaction ends, which blocks the
/// update of a closing (PostgreSQL, "Row-Level Locks"): the start sees a
/// closing that committed first, and a later one waits until the start ends.
///
/// # Errors
///
/// Answers 404 when the tenant has no such delivery, and refuses a closed
/// one (`delivery_closed`).
pub(crate) async fn load_open(
    transaction: &mut Transaction,
    id: DeliveryId,
) -> Result<Delivered, ApiError> {
    let delivered: Delivered = sqlx::query_as(select_delivered!("FOR SHARE"))
        .bind(id.uuid())
        .fetch_optional(&mut **transaction)
        .await?
        .ok_or_else(|| not_found(id))?;
    if delivered.state == DeliveryState::Closed {
        return Err(ApiError::new(
            Code::DeliveryClosed,
            format!("the delivery {id} is closed, so it starts no new attempt"),
        ));
    }
    Ok(delivered)
}

/// The deliveries of any of the test versions `versions`, a test and the
/// number of its version each, oldest first, each with whether its removal
/// is in progress.
pub(crate) async fn list_by_test_versions(
    transaction: &mut Transaction,
    versions: &[(TestId, i32)],
) -> Result<Vec<(DeliveryId, bool)>, sqlx::Error> {
    if versions.is_empty() {
        return Ok(Vec::new());
    }
    let tests: Vec<Uuid> = versions.iter().map(|(test, _)| test.uuid()).collect();
    let numbers: Vec<i32> = versions.iter().map(|(_, version)| *version).collect();
    // PostgreSQL plans for the tests that `= ANY` names. It knows none that
    // `unnest` returns, and would read every delivery of the table where its
    // statistics hold those of a few tests.
    let deliveries: Vec<(Uuid, bool)> = sqlx::query_as(
        "SELECT d.delivery_id, d.removal_job IS NOT NULL FROM deliveries d
         JOIN unnest($1::uuid[], $2::integer[]) AS listed (test_id, test_version) USING (test_id, test_version)
         WHERE d.test_id = ANY($1)
         ORDER BY d.delivery_id",
    )
    .bind(&tests)
    .bind(&numbers)
    .fetch_all(&mut **transaction)
    .await?;
    Ok(deliveries
        .into_iter()
        .map(|(delivery, removing)| (DeliveryId::from(delivery), removing))
        .collect())
}

/// The first deliveries, at most `most`, of the transaction's tenant, in
/// order of identifier, after `after`.
pub(crate) async fn list_by_tenant(
    transaction: &mut Transaction,
    after: Uuid,
    most: usize,
) -> Result<Vec<DeliveryId>, sqlx::Error> {
    let deliveries: Vec<Uuid> = sqlx::query_scalar(
        "SELECT delivery_id FROM deliveries WHERE delivery_id > $1 ORDER BY delivery_id LIMIT $2",
    )
    .bind(after)
    .bind(i64::try_from(most).unwrap_or(i64::MAX))
    .fetch_all(&mut **transaction)
    .await?;
    Ok(deliveries.into_iter().map(DeliveryId::from).collect())
}

/// The filters of a list, checked.
#[derive(Debug)]
struct CheckedFilter {
    state: Option<DeliveryState>,
    test: Option<TestId>,
    title: Option<String>,
    order: ListOrder,
}

/// The item versions that replace those a delivery's test version pins, as
/// a query reads them: each an item and the number of its version.
#[derive(Debug, Serialize)]
#[serde(transparent)]
struct ItemVersions(Vec<ItemVersion>);

impl From<sqlx::types::Json<Vec<(Uuid, i32)>>> for ItemVersions {
    fn from(read: sqlx::types::Json<Vec<(Uuid, i32)>>) -> Self {
        Self(
            read.0
                .into_iter()
                .map(|(item, version)| ItemVersion::new(ItemId::from(item), version))
                .collect(),
        )
    }
}
