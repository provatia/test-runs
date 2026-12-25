//! Previews: the preview attempts requests start of a test version or an item
//! version, and the removal of what the kernel holds for each, once ended or
//! [`LIFETIME`] after it began, which the queue's worker runs for each
//! organisation as work of the kind [`Kind::Previews`]
//! (`specs/platform/item-bank` "Previews are removed"). What a preview creates
//! in the kernel bears its [name](Preview::name), by which the removal finds
//! it, so that nothing is left of a request whose answer was lost. The module
//! owns the table `previews`.

use std::collections::{BTreeMap, HashSet};
use std::fmt;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use provatia_api::{InvalidField, Members, member};
use provatia_kernel_client::{
    AttemptQuery, AttemptState, CandidateId, CatEngineCredentials, Client, ContentKind,
    ContentQuery, CreateDelivery, Delivery, ItemToPlace, PlacedItem, ProblemCode, QtiValue,
    RequestError, ResourceId, ReviewPolicy, RootId, StartAttempt, TestId,
};
use provatia_qti::Identifier;
use provatia_service::log;
use provatia_service::sealing::SealingKeys;
use serde::Serialize;
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::cat_engines::EngineCredentials;
use super::endpoints::version;
use super::questions::documents::Question;
use super::questions::endpoints as questions;
use super::questions::requests::{self, ChangedQuestion, PreviewedQuestion};
use super::questions::storing::store_module;
use super::questions::{passages, places};
use super::readings;
use super::test_assembly::qti_document::{self, Maxima};
use super::test_assembly::{
    Assembly, AssemblyItem, AssemblyPart, AssemblySection, ExplanationsShown, NavigationMode,
    PartSection, Rules, ScoreScale,
};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, authorize, change};
use crate::api::kernel;
use crate::api::path_id::PathId;
use crate::api::problem::{
    ApiError, ContentReadChangeProblems, KernelProblems, PreviewStartProblems, Problem,
    ServiceProblems,
};
use crate::database::organization_transaction;
use crate::id::{self, ItemId, OrganizationId, PreviewId};
use crate::kernel::{Kernel, SETTLING_TIME, TenantError, deliveries_titled, unless_refused};
use crate::queue::{self, Kind};
use crate::records::AuditRecord;
use crate::state::ApiState;

/// How long after it began a preview left open is removed: an hour less
/// than the 24 hours `specs/platform/item-bank` "Previews are removed"
/// allows, which leaves the kernel the hour to remove the delivery's data
/// before the test of one item goes. Chosen, not measured.
pub const LIFETIME: time::Duration = time::Duration::hours(23);

/// A preview.
#[derive(Debug, Clone)]
pub struct Preview {
    /// Its identifier.
    pub id: PreviewId,
    /// The test it takes a version of, or `None` for a preview of an item or
    /// of an unsaved question, which takes a test of its own of that one.
    pub test: Option<TestId>,
    /// When it began.
    pub started_at: OffsetDateTime,
    /// When it was ended, if it was.
    pub ended_at: Option<OffsetDateTime>,
}

/// The start of a preview's name, before its identifier.
const NAME_PREFIX: &str = "preview-";

impl Preview {
    /// The name of what the preview creates in the kernel: the QTI
    /// identifier of its test of one item and of its item, the title of its
    /// delivery, and the candidate identifier of its attempt.
    #[must_use]
    pub fn name(&self) -> String {
        format!("{NAME_PREFIX}{}", self.id)
    }
}

/// Whether `qti_identifier` is the name of a preview, and what bears it its
/// test of one item or its item, which the item bank does not hold.
#[must_use]
pub fn is_name(qti_identifier: &str) -> bool {
    qti_identifier
        .strip_prefix(NAME_PREFIX)
        .is_some_and(|id| id.parse::<PreviewId>().is_ok())
}

/// The columns of [`Row`], in its order.
macro_rules! preview_columns {
    () => {
        "preview_id, test_id, started_at, ended_at"
    };
}
/// A preview as the database holds it.
type Row = (Uuid, Option<String>, OffsetDateTime, Option<OffsetDateTime>);

impl From<Row> for Preview {
    fn from((id, test, started_at, ended_at): Row) -> Self {
        Self {
            id: PreviewId::from(id),
            test: test.map(TestId::from),
            started_at,
            ended_at,
        }
    }
}

/// Records a preview, beginning now, of a version of `test`, or of an item
/// or a question when `None`, in the organisation `organization`, which `transaction`
/// acts for, before the kernel holds anything for it.
///
/// # Errors
///
/// Returns the database's error.
pub async fn insert(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    test: Option<TestId>,
) -> Result<Preview, sqlx::Error> {
    let preview = Preview {
        id: PreviewId::generate(),
        test,
        started_at: OffsetDateTime::now_utc(),
        ended_at: None,
    };
    sqlx::query(
        "INSERT INTO previews (organization_id, preview_id, test_id, started_at)
         VALUES ($1, $2, $3, $4)",
    )
    .bind(organization.uuid())
    .bind(preview.id.uuid())
    .bind(preview.test.as_ref().map(TestId::as_str))
    .bind(preview.started_at)
    .execute(&mut *transaction)
    .await?;
    queue::insert(transaction, Kind::Previews, preview.started_at + LIFETIME).await?;
    Ok(preview)
}

/// The preview `preview`, of the organisation `transaction` acts for, if
/// it has one.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load(
    transaction: &mut PgConnection,
    preview: PreviewId,
) -> Result<Option<Preview>, sqlx::Error> {
    let row: Option<Row> = sqlx::query_as(concat!(
        "SELECT ",
        preview_columns!(),
        " FROM previews WHERE preview_id = $1"
    ))
    .bind(preview.uuid())
    .fetch_optional(transaction)
    .await?;
    Ok(row.map(Preview::from))
}

/// The previews of the organisation `transaction` acts for that are to be
/// removed: those ended, and those that began at or before `began_by`.
///
/// # Errors
///
/// Returns the database's error.
pub async fn list(
    transaction: &mut PgConnection,
    began_by: OffsetDateTime,
) -> Result<Vec<Preview>, sqlx::Error> {
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "SELECT ",
        preview_columns!(),
        " FROM previews WHERE ended_at IS NOT NULL OR started_at <= $1 ORDER BY started_at"
    ))
    .bind(began_by)
    .fetch_all(transaction)
    .await?;
    Ok(rows.into_iter().map(Preview::from).collect())
}

/// Ends `preview`, and returns whether it was not ended before.
///
/// # Errors
///
/// Returns the database's error.
pub async fn update_ended(
    transaction: &mut PgConnection,
    preview: PreviewId,
) -> Result<bool, sqlx::Error> {
    let now = OffsetDateTime::now_utc();
    let ended =
        sqlx::query("UPDATE previews SET ended_at = $2 WHERE preview_id = $1 AND ended_at IS NULL")
            .bind(preview.uuid())
            .bind(now)
            .execute(&mut *transaction)
            .await?;
    queue::insert(transaction, Kind::Previews, now).await?;
    Ok(ended.rows_affected() == 1)
}

/// When the first of the previews of the organisation `transaction` acts for
/// is to be removed, or `None` when it has none.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load_due(
    transaction: &mut PgConnection,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT min(least(ended_at, started_at + make_interval(secs => $1))) FROM previews",
    )
    .bind(LIFETIME.as_seconds_f64())
    .fetch_one(transaction)
    .await
}

/// Deletes `preview`, once the kernel holds nothing for it.
///
/// # Errors
///
/// Returns the database's error.
pub async fn delete(transaction: &mut PgConnection, preview: PreviewId) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM previews WHERE preview_id = $1")
        .bind(preview.uuid())
        .execute(transaction)
        .await?;
    Ok(())
}

/// Removes the previews of `organization` that [`list`] finds now, as
/// [`remove`] does, with a client of its tenant from `kernel`, whose API
/// credential opens with `key`. A removal the kernel refuses is logged and
/// keeps no other preview from its own; the next run tries it again.
///
/// # Errors
///
/// Returns the failure of the database, of the credential, or of the
/// kernel itself, which would fail every removal.
pub async fn remove_due(
    pool: &PgPool,
    kernel: &Kernel,
    key: &SealingKeys,
    organization: OrganizationId,
) -> Result<(), TenantError> {
    let mut transaction = organization_transaction(pool, organization).await?;
    let due = list(&mut transaction, OffsetDateTime::now_utc() - LIFETIME).await?;
    transaction.commit().await?;
    if due.is_empty() {
        return Ok(());
    }
    let client = kernel.client(pool, key, organization).await?;
    for preview in &due {
        let done = remove(pool, &client, organization, preview).await;
        unless_refused(
            done,
            "a preview was not removed, which the next run tries again",
            ("preview", json!(preview.id.to_string())),
        )?;
    }
    Ok(())
}

/// Removes what the kernel holds for `preview`, of `organization`, with
/// `client`: terminates the open attempts of its delivery and deletes the
/// delivery, and deletes its test of one item, and then its item, once the
/// kernel has removed the delivery's data, which refers to them, on a later
/// call. The preview is deleted once nothing is left and no request that started it is still
/// at work, [`SETTLING_TIME`] after it began. Each step is repeated safely.
///
/// # Errors
///
/// Returns the failure of the database or of the kernel.
pub async fn remove(
    pool: &PgPool,
    client: &Client,
    organization: OrganizationId,
    preview: &Preview,
) -> Result<(), TenantError> {
    let test_of_one_item = match preview.test {
        Some(_) => None,
        None => created(client, preview, ContentKind::Test).await?,
    };
    let created_test = test_of_one_item
        .as_ref()
        .map(|test| TestId::from(test.as_str().to_owned()));
    if let Some(test) = preview.test.as_ref().or(created_test.as_ref()) {
        let deliveries = deliveries_titled(client, test, &preview.name()).await?;
        for delivery in &deliveries {
            delete_delivery(client, delivery).await?;
        }
    }
    // The kernel removes the delivery's data in the background, and refuses
    // the test until it has.
    if let Some(test) = &test_of_one_item
        && !deleted(client, ContentKind::Test, test).await?
    {
        return Ok(());
    }
    // Looked for after the test, which a request creates after it.
    if preview.test.is_none()
        && let Some(item) = created(client, preview, ContentKind::Item).await?
        && !deleted(client, ContentKind::Item, &item).await?
    {
        return Ok(());
    }
    if preview.started_at + SETTLING_TIME <= OffsetDateTime::now_utc() {
        let mut transaction = organization_transaction(pool, organization).await?;
        delete(&mut transaction, preview.id).await?;
        transaction.commit().await?;
    }
    Ok(())
}

/// The content of `kind` created for `preview`, its test of one item or its
/// item, if the kernel holds it.
async fn created(
    client: &Client,
    preview: &Preview,
    kind: ContentKind,
) -> Result<Option<ResourceId>, RequestError> {
    let name = preview.name();
    let page = client
        .list_content(&ContentQuery {
            kind: Some(kind),
            qti_identifier: Some(&name),
            ..ContentQuery::default()
        })
        .await?;
    Ok(page.data.into_iter().next().map(|content| content.id))
}

/// Deletes `content` of `kind`, and returns whether the kernel holds it no
/// more, which it does while something refers to it.
async fn deleted(
    client: &Client,
    kind: ContentKind,
    content: &ResourceId,
) -> Result<bool, RequestError> {
    match client.delete_content(kind, content).await {
        Ok(()) => Ok(true),
        Err(error) if error.is_refused_with(&ProblemCode::NotFound) => Ok(true),
        Err(error) if error.is_refused_with(&ProblemCode::ContentInUse) => Ok(false),
        Err(error) => Err(error),
    }
}

/// Terminates the open attempts of `delivery`, a preview's, which has one
/// at most, and deletes it.
async fn delete_delivery(client: &Client, delivery: &Delivery) -> Result<(), RequestError> {
    let attempts = client
        .list_attempts(&delivery.id, &AttemptQuery::default())
        .await?;
    for attempt in attempts.data {
        if attempt.state != AttemptState::Completed {
            let key = format!("terminate-{}", attempt.id);
            client.terminate_attempt(&attempt.id, &key).await?;
        }
    }
    client.delete_delivery(&delivery.id).await
}

/// What a preview takes.
#[derive(Debug)]
enum Previewed {
    /// A test version: the test and the number of its version.
    TestVersion(id::TestId, u32),
    /// An item version: the item and the number of its version.
    ItemVersion(ItemId, u32),
    /// A question the item bank does not hold.
    Question(Box<PreviewedQuestion>),
}

/// What a preview attempt is of.
#[derive(Debug)]
enum Subject {
    /// A version of a test of the item bank.
    TestVersion(TestId, u32),
    /// The item placed in a root, for the test of it created there.
    Item(RootId, PlacedItem),
    /// A question, for the item of it created in the directory of the root,
    /// or in a root of its own without one, and the test of that item.
    Question {
        question: Box<Question>,
        root: Option<RootId>,
        directory: String,
    },
}

/// A request to start a preview.
#[derive(Debug)]
pub(crate) struct StartPreview {
    /// What the preview takes.
    previewed: Previewed,
    /// The environment identifier the attempt's items read.
    environment_identifier: Option<String>,
    /// Values of context variables the test or its items declare.
    context_values: BTreeMap<String, QtiValue>,
    /// The credentials of each CAT engine the test's adaptive sections
    /// reference.
    cat_engine_credentials: Vec<CatEngineCredentials>,
}

impl StartPreview {
    /// The request `members` hold.
    fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let test = members.optional("test", member::identifier::<id::TestId>);
        let test_version = members.optional("test_version", version);
        let item = members.optional("item", member::identifier::<ItemId>);
        let item_version = members.optional("version", version);
        let question = members.optional_object("question", requests::previewed_question);
        let previewed = match (test, test_version, item, item_version, question) {
            (Some(test), Some(version), None, None, None) => {
                Some(Previewed::TestVersion(test, version))
            }
            (None, None, Some(item), Some(version), None) => {
                Some(Previewed::ItemVersion(item, version))
            }
            (None, None, None, None, Some(question)) => {
                Some(Previewed::Question(Box::new(question)))
            }
            _ if members.has_faults() => None,
            _ => {
                members.fault(
                    "",
                    "names one of a test with its test_version, an item with its version, and a question",
                );
                None
            }
        };
        let environment_identifier = members.optional("environment_identifier", member::string);
        let context_values = members
            .optional("context_values", |value| {
                value
                    .as_object()
                    .map(|values| {
                        values
                            .iter()
                            .map(|(name, value)| (name.clone(), QtiValue(value.clone())))
                            .collect()
                    })
                    .ok_or_else(|| "must be an object of context variables".to_owned())
            })
            .unwrap_or_default();
        let cat_engine_credentials = EngineCredentials::read(&mut members);
        members.finish(previewed.map(|previewed| Self {
            previewed,
            environment_identifier,
            context_values,
            cat_engine_credentials: cat_engine_credentials.into_iter().map(Into::into).collect(),
        }))
    }
}

/// What the player takes a preview's attempt with.
#[derive(Serialize, ToSchema)]
pub(crate) struct PreviewAccess {
    /// The preview, which a request ends.
    id: PreviewId,
    /// The kernel's base URL, to which the player sends the candidate's
    /// requests.
    kernel_url: String,
    /// The preview attempt, in the kernel.
    #[schema(value_type = id::AttemptId)]
    attempt: String,
    /// A candidate session token of the attempt.
    candidate_session_token: String,
    /// When the preview is removed, unless it is ended before.
    #[serde(with = "time::serde::rfc3339")]
    expires_at: OffsetDateTime,
}

impl fmt::Debug for PreviewAccess {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PreviewAccess")
            .field("id", &self.id)
            .field("kernel_url", &self.kernel_url)
            .field("attempt", &self.attempt)
            .field("expires_at", &self.expires_at)
            .finish_non_exhaustive()
    }
}

#[utoipa::path(
    post,
    path = "/previews",
    operation_id = "start_preview",
    tag = "content",
    summary = "Start a preview",
    description = "Takes a test version, or an item version or an unsaved question presented in a test of that one \
                   item, in a preview attempt of the kernel that belongs to no examination, started with the environment identifier \
                   and context values given, and for a test with adaptive sections with the credentials of its CAT \
                   engines, which are passed to the kernel and kept nowhere else. Answers with what the player \
                   takes the attempt with.",
    request_body(content = Object, content_type = "application/json", description = "`test` and `test_version`, or `item` and `version`, or `question`, as `POST /questions` takes it, or with the `item` it is a change of, as `POST /questions/{item}/versions` does; and optionally `environment_identifier`, `context_values`, and `cat_engine_credentials`, as a delivery and an attempt of the kernel take them"),
    responses(
        (status = 201, description = "The preview, and its attempt's access", body = PreviewAccess),
        (status = 400, description = "The body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        PreviewStartProblems,
        (status = 404, description = "No item of the item bank has the identifier that a change of a question names, or it has no version of the number it changes: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The version that a change of a question names holds what a question does not, which `errors` names: `question_not_editable`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than 2 MiB: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The body is invalid, names a version the item bank lacks, a context the kernel refuses, or lacks the credentials of a CAT engine: `invalid_request`; the kernel refused the document of the question: `invalid_content`; the test uses a feature the kernel does not deliver: `content_not_deliverable`; a CAT engine is at an address the kernel does not call: `cat_engine_refused`; or its item pool differs from the section's: `item_pool_mismatch`", body = Problem, content_type = "application/problem+json"),
        (status = 502, description = "A CAT engine could not be reached, or did not accept a call; the request may be repeated: `cat_engine_failed`", body = Problem, content_type = "application/problem+json"),
        KernelProblems,
    ),
    security(("staff_session" = ["content:read"]), ("platform_credential" = ["content:read"])),
)]
pub(crate) async fn start(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    members: Members<ApiError>,
) -> Result<(StatusCode, Json<PreviewAccess>), ApiError> {
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::ContentRead).await?;
    let request = StartPreview::read(members)?;
    if let Previewed::Question(_) = request.previewed {
        authorize(state.pool(), organization, actor, Scope::ContentWrite).await?;
    }
    let subject = prepare(&client, &request.previewed).await?;
    let shown = match &request.previewed {
        Previewed::TestVersion(test, version) => Some(readings::record_of(test, *version)),
        Previewed::ItemVersion(item, version) => Some(readings::record_of(item, *version)),
        Previewed::Question(_) => None,
    };
    let test = match &subject {
        Subject::TestVersion(test, _) => Some(test.clone()),
        Subject::Item(..) | Subject::Question { .. } => None,
    };
    let preview = change(
        &state.database,
        organization,
        actor,
        Access::Scope(Scope::ContentRead),
        async |transaction| {
            let preview = insert(transaction, organization, test).await?;
            let started = AuditRecord::new("preview.start", &preview.id);
            let records = std::iter::once(started).chain(shown).collect();
            Ok(Changed::of_each(preview, records, Vec::new()))
        },
    )
    .await?;
    let started = take(&state, &client, &preview, &request, subject).await;
    if started.is_err() {
        end_at_once(&state, &client, organization, preview.id).await;
    }
    Ok((StatusCode::CREATED, Json(started?)))
}

#[utoipa::path(
    post,
    path = "/previews/{preview}/end",
    operation_id = "end_preview",
    tag = "content",
    summary = "End a preview",
    description = "Ends a preview: its attempt is terminated if open, and what the kernel holds for it is removed, \
                   at once or, for what the kernel's removal of the delivery's data holds up, by the queue soon \
                   after.",
    params(("preview" = PreviewId, Path, description = "The preview")),
    responses(
        (status = 204, description = "The preview is ended"),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ContentReadChangeProblems,
        (status = 404, description = "No preview of the organisation has the identifier: `not_found`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = ["content:read"]), ("platform_credential" = ["content:read"])),
)]
pub(crate) async fn end(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(preview): PathId<PreviewId>,
) -> Result<StatusCode, ApiError> {
    let organization = authenticated.organization();
    let client = change(
        &state.database,
        organization,
        authenticated.actor(),
        Access::Scope(Scope::ContentRead),
        async |transaction| {
            load(transaction, preview)
                .await?
                .ok_or_else(|| ApiError::not_found(format!("no preview is {preview}")))?;
            let ended = update_ended(transaction, preview).await?;
            // A credential that does not open leaves the preview to the
            // queue, which removes it as it removes one left open.
            let client = kernel::client_in(&state, transaction, organization)
                .await
                .ok();
            let record = AuditRecord::new("preview.end", &preview);
            Ok(Changed::recorded_if(ended, client, record))
        },
    )
    .await?;
    if let Some(client) = client {
        end_at_once(&state, &client, organization, preview).await;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// What the preview attempt of `previewed` is of, which an item version is
/// placed for in a root created with `client`.
///
/// # Errors
///
/// Refuses an item version the item bank lacks, or returns the failure of
/// the kernel.
async fn prepare(client: &Client, previewed: &Previewed) -> Result<Subject, ApiError> {
    let (item, version) = match previewed {
        Previewed::TestVersion(test, version) => {
            let test = TestId::from(test.to_string());
            return Ok(Subject::TestVersion(test, *version));
        }
        Previewed::ItemVersion(item, version) => (*item, *version),
        Previewed::Question(previewed) => return question_to_take(client, previewed).await,
    };
    let missing = || {
        ApiError::from(provatia_api::RequestError::Invalid(vec![
            InvalidField::new(
                "/version",
                format!("the item {item} has no version {version}"),
            ),
        ]))
    };
    let items = [ItemToPlace {
        item: provatia_kernel_client::ItemId::from(item.to_string()),
        version: Some(version),
    }];
    let root = client
        .create_root(&items, &[], &Uuid::now_v7().to_string())
        .await
        .map_err(|error| match &error {
            RequestError::Problem(problem) if problem.code == ProblemCode::InvalidRequest => {
                missing()
            }
            _ => kernel::failure(&error),
        })?;
    // The root lacks an item deleted since the kernel placed it.
    let placed = root.items.into_iter().next().ok_or_else(missing)?;
    Ok(Subject::Item(root.id, placed))
}

/// What the preview attempt of the question `previewed` is of: a change
/// stands beside the version it changes, so that its texts name the files
/// that the version's do, and shows the same passage.
///
/// # Errors
///
/// Refuses a change of what is no question, or returns the failure of the
/// kernel.
async fn question_to_take(
    client: &Client,
    previewed: &PreviewedQuestion,
) -> Result<Subject, ApiError> {
    match previewed {
        PreviewedQuestion::New(asked) => {
            let (root, passage) = passages::place(client, asked, "/question").await?;
            let mut question = Box::new(asked.question.clone());
            question.common.passage = passage;
            Ok(Subject::Question {
                question,
                root,
                directory: String::new(),
            })
        }
        PreviewedQuestion::Changed(item, ChangedQuestion { version, question }) => {
            let (_, place, before) = questions::read(client, *item, Some(*version)).await?;
            let mut question = Box::new(question.clone());
            question.common.passage = before.common.passage;
            Ok(Subject::Question {
                question,
                directory: place.directory().to_owned(),
                root: Some(place.root),
            })
        }
    }
}

/// Creates in the kernel what `subject` lacks for an attempt, the item of a
/// question and the test of one item, each bearing the name of `preview`, and
/// then the [`attempt`] that `request` asks for.
async fn take(
    state: &ApiState,
    client: &Client,
    preview: &Preview,
    request: &StartPreview,
    subject: Subject,
) -> Result<PreviewAccess, ApiError> {
    let name = preview.name();
    let key = |step: &str| format!("{name}-{step}");
    let identifier =
        Identifier::try_from(name.clone()).expect("a preview's name is a QTI identifier");
    let (root, placed) = match subject {
        Subject::TestVersion(test, version) => {
            return attempt(state, client, preview, request, (&test, version)).await;
        }
        Subject::Item(root, placed) => (root, placed),
        Subject::Question {
            question,
            root,
            directory,
        } => {
            let is_stated = root.is_some();
            let root = match root {
                Some(root) => root,
                None => {
                    client
                        .create_root(&[], &[], &key("root"))
                        .await
                        .map_err(|error| kernel::failure(&error))?
                        .id
                }
            };
            let path = format!("{directory}{name}.xml");
            let refusal = |error: &RequestError| {
                if is_stated && error.is_refused_with(&ProblemCode::InvalidRequest) {
                    places::no_root("/question/root")
                } else {
                    kernel::document_refusal(error, &path)
                }
            };
            store_module(client, &root, &question, &key("module"))
                .await
                .map_err(|error| refusal(&error))?;
            let document = question.document(&identifier);
            let item = client
                .create_content(ContentKind::Item, (&root, &path), document, &key("item"))
                .await
                .map_err(|error| refusal(&error))?;
            let placed = PlacedItem {
                item: item.id.as_str().to_owned().into(),
                version: item.version,
                path,
            };
            (root, placed)
        }
    };
    let assembly = one_item(&placed);
    let document = qti_document::document(
        identifier,
        &assembly,
        (&[placed], &[]),
        &Maxima::of(&assembly, &[], &[]),
        None,
    );
    let created = client
        .create_test(&root, &format!("{name}-test.xml"), document, &key("test"))
        .await
        .map_err(|error| kernel::failure(&error))?;
    let version = (&created.id, created.version);
    attempt(state, client, preview, request, version).await
}

/// Creates in the kernel a delivery of the version `test_version` of `test`
/// and its preview attempt, as `request` asks, each bearing the name of
/// `preview`, and answers with the attempt's access.
async fn attempt(
    state: &ApiState,
    client: &Client,
    preview: &Preview,
    request: &StartPreview,
    (test, test_version): (&TestId, u32),
) -> Result<PreviewAccess, ApiError> {
    let name = preview.name();
    let delivery = client
        .create_delivery(
            &CreateDelivery {
                test,
                test_version,
                title: Some(&name),
                review_policy: ReviewPolicy::None,
                ends_at: None,
                end_waits_for_answers: false,
                answers_final_when_chosen: false,
                exposure_limit_percent: None,
                break_seconds: None,
                part_schedule: &[],
                time_warning_minutes: None,
                safe_exam_browser: None,
                cat_engine_credentials: &request.cat_engine_credentials,
            },
            &format!("{name}-delivery"),
        )
        .await
        .map_err(|error| kernel::refusal(&error))?;
    let candidate = CandidateId::from(name);
    let started = client
        .start_attempt(
            &delivery.id,
            &StartAttempt {
                candidate: &candidate,
                preview: true,
                environment_identifier: request.environment_identifier.as_deref(),
                context_values: request
                    .context_values
                    .iter()
                    .map(|(name, value)| (name.as_str(), value))
                    .collect(),
                pnp_document: None,
                additional_seconds: BTreeMap::new(),
            },
        )
        .await
        .map_err(|error| kernel::refusal(&error))?;
    Ok(PreviewAccess {
        id: preview.id,
        kernel_url: state.kernel.url().as_url().to_string(),
        attempt: started.attempt.id.to_string(),
        candidate_session_token: started.candidate_session_token.token,
        expires_at: preview.started_at + LIFETIME,
    })
}

/// Ends `preview`, of `organization`, and removes what the kernel holds for
/// it with `client`; what is left, or a failure, which is logged, leaves
/// the rest to the queue.
async fn end_at_once(
    state: &ApiState,
    client: &Client,
    organization: OrganizationId,
    preview: PreviewId,
) {
    let removed = async {
        let mut transaction = organization_transaction(state.pool(), organization).await?;
        update_ended(&mut transaction, preview).await?;
        let ended = load(&mut transaction, preview).await?;
        transaction.commit().await?;
        match ended {
            Some(ended) => remove(state.pool(), client, organization, &ended).await,
            None => Ok(()),
        }
    }
    .await;
    if let Err(error) = removed {
        log::warning(
            "a preview was not removed at once, which the queue retries",
            [
                ("preview", json!(preview.to_string())),
                ("error", json!(log::chain(&error))),
            ],
        );
    }
}

/// The assembly of a test of the item version `placed` alone.
fn one_item(placed: &PlacedItem) -> Assembly {
    let mut assembly = Assembly {
        title: "Preview".to_owned(),
        navigation_mode: NavigationMode::Nonlinear,
        // So that its author reads its explanation, as they submit it.
        explanations_shown: ExplanationsShown::AfterEachItem,
        time_limit_seconds: None,
        least_time_seconds: None,
        instructions: None,
        score_scale: ScoreScale::Points,
        pass_score: None,
        pass_label: None,
        scores_shown: None,
        parts: vec![AssemblyPart {
            title: "Preview".to_owned(),
            qti_identifier: None,
            rules: Rules::default(),
            sections: vec![PartSection::Stated(AssemblySection {
                title: "Preview".to_owned(),
                qti_identifier: None,
                time_limit_seconds: None,
                rules: Rules::default(),
                instructions: None,
                pass_score: None,
                shuffle: false,
                select: None,
                items: vec![AssemblyItem {
                    item: placed.item.as_str().parse().expect("an item of the kernel"),
                    version: Some(placed.version),
                }],
            })],
        }],
    };
    assembly.identify(HashSet::new());
    assembly
}
