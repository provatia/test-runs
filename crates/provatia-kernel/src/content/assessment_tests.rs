//! Tests: creating one at a root and path, adding versions, each pinning
//! what its references resolve to, and reading a test, what a version of it
//! pins, and its versions.

use std::collections::HashMap;

use axum::Json;
use axum::body::Body;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use provatia_qti::{AssessmentTest, Identifier};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::description::{self, ContentDescription};
use super::documents::{self, ContentObject, Existing, LocationQuery, Submitted};
use super::pins::{self, PinnedItem, PinnedSection, PinnedStimulus, Pins};
use super::{ContentKind, deletion, references, versions};
use crate::api::authentication::Credential;
use crate::api::idempotency::IdempotencyKey;
use crate::api::problem::{ApiCredentialProblems, ApiError, ContentTurnProblems, Invalid, Problem};
use crate::cat_engines::sections;
use crate::database::{Transaction, tenant_transaction};
use crate::id::{RootId, TestId};
use crate::instance::Instance;
use crate::tenancy::scope::Scope;

/// A test, as of its latest version or of the one a request names.
#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub(crate) struct Test {
    /// The test's identifier.
    #[sqlx(try_from = "Uuid")]
    id: TestId,
    /// The QTI identifier of the version.
    #[schema(value_type = String)]
    #[sqlx(try_from = "String")]
    qti_identifier: Identifier,
    /// The title of the version.
    title: String,
    /// The number of the version, counted from 1.
    #[schema(minimum = 1)]
    version: i32,
    /// The root of the version.
    #[sqlx(try_from = "Uuid")]
    root: RootId,
    /// The path of the version within the root.
    path: String,
    /// The item version that the version pins for each item reference, in
    /// order of reference identifier.
    #[sqlx(skip)]
    items: Vec<PinnedItem>,
    /// The section versions that the version pins, each at every path its
    /// root holds it at, in order of that path.
    #[sqlx(skip)]
    sections: Vec<PinnedSection>,
    /// The stimulus versions that the version pins, in order of path.
    #[sqlx(skip)]
    stimuli: Vec<PinnedStimulus>,
    /// When the test was created.
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

impl ContentObject for Test {
    type Document = AssessmentTest;

    async fn load_as_of(
        transaction: &mut Transaction,
        id: Uuid,
        version: Option<i32>,
    ) -> Result<Self, ApiError> {
        let test: Option<Test> = sqlx::query_as(select_latest!(one "test"))
            .bind(id)
            .bind(version)
            .fetch_optional(&mut **transaction)
            .await?;
        with_pins(transaction, test.into_iter().collect())
            .await?
            .pop()
            .ok_or_else(|| documents::not_found(ContentKind::Test, &TestId::from(id)))
    }

    /// Pins what the version's references resolve to in its root.
    async fn pin(
        transaction: &mut Transaction,
        credential: &Credential,
        id: Uuid,
        version: i32,
        submitted: &Submitted<AssessmentTest>,
    ) -> Result<(), ApiError> {
        let test = (TestId::from(id), version);
        let (Pins { items, documents }, adaptive) =
            references::resolve(transaction, submitted).await?;
        let items: Vec<_> = items.into_iter().map(|item| (test, item)).collect();
        pins::insert_items(transaction, credential.tenant, &items).await?;
        let documents: Vec<_> = documents.into_iter().map(|pinned| (test, pinned)).collect();
        pins::insert_documents(transaction, credential.tenant, &documents).await?;
        sections::refuse_unsendable_files(transaction, &adaptive).await
    }
}

#[utoipa::path(
    post,
    path = "/tests",
    operation_id = "create_test",
    tag = "content",
    summary = "Create a test",
    description = "Creates a test from its QTI document, as its first version, at a path of a root. The version \
                   pins the version that the path each of its references names within the root holds: the section \
                   documents of its section references, at any depth, the items of its item references and of \
                   those of its section documents, and the stimuli of those items.",
    params(
        LocationQuery,
        ("Idempotency-Key" = Option<String>, Header, nullable = false, description = "Makes a repeated request create nothing; see the API conventions"),
    ),
    request_body(content = String, content_type = "application/xml", description = "The test's QTI 3.0.1 document"),
    responses(
        (
            status = 201,
            description = "The test created, or created by the first request with the idempotency key, with what it pins",
            body = Test,
            headers(("Location" = String, description = "The path of the test"))
        ),
        (status = 400, description = "The query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "The test the first request with the idempotency key created was deleted since: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The path or the QTI identifier is in use: `path_in_use`, `qti_identifier_in_use`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts, which the API conventions give: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/xml`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The root, path, idempotency key, or document is invalid, or a reference resolves to nothing: `invalid_request`, `invalid_content`, `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        ContentTurnProblems,
    ),
    security(("api_credential" = ["content:write"])),
)]
pub(crate) async fn create(
    credential: Credential,
    State(instance): State<Instance>,
    idempotency_key: IdempotencyKey,
    location: Result<Query<LocationQuery>, QueryRejection>,
    headers: HeaderMap,
    body: Body,
) -> Result<Response, ApiError> {
    credential.require(Scope::ContentWrite)?;
    let of = (credential, instance);
    documents::submit::<Test>(of, idempotency_key, None, location, &headers, body).await
}

/// The version that the next version of a test follows, as the query gives
/// it.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct FollowsQuery {
    /// The number of the version the document was written from. Once the test
    /// has a later one, the request is refused.
    #[param(value_type = Option<u32>, nullable = false, minimum = 1)]
    follows: Option<String>,
}

#[utoipa::path(
    post,
    path = "/tests/{test}/versions",
    operation_id = "create_test_version",
    tag = "content",
    summary = "Create a test version",
    description = "Stores a QTI document of the test as its next version, at a path of a root: the test's path, \
                   or a path that holds nothing. The document declares the test's QTI identifier, and the version \
                   pins what its references resolve to, as a test's first version does.",
    params(
        ("test" = TestId, Path, description = "The test"),
        LocationQuery,
        FollowsQuery,
        ("Idempotency-Key" = Option<String>, Header, nullable = false, description = "Makes a repeated request create nothing; see the API conventions"),
    ),
    request_body(content = String, content_type = "application/xml", description = "The test's QTI 3.0.1 document"),
    responses(
        (
            status = 201,
            description = "The test as of the version that the request, or the first request with the idempotency key, created, with what it pins",
            body = Test,
            headers(("Location" = String, description = "The path of the test"))
        ),
        (status = 400, description = "The path or query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such test, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The path holds another content object or an asset: `path_in_use`; or the test has a later version than the one `follows` names: `stale_version`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts, which the API conventions give: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/xml`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The root, path, `follows`, idempotency key, or document is invalid, the document declares another QTI identifier, or a reference resolves to nothing: `invalid_request`, `invalid_content`, `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        ContentTurnProblems,
    ),
    security(("api_credential" = ["content:write"])),
)]
pub(crate) async fn create_version(
    credential: Credential,
    State(instance): State<Instance>,
    idempotency_key: IdempotencyKey,
    test: Result<Path<String>, PathRejection>,
    (location, follows): (
        Result<Query<LocationQuery>, QueryRejection>,
        Result<Query<FollowsQuery>, QueryRejection>,
    ),
    headers: HeaderMap,
    body: Body,
) -> Result<Response, ApiError> {
    credential.require(Scope::ContentWrite)?;
    let id: TestId = provatia_api::from_path(&test?.0)?;
    let existing = Existing {
        id: id.uuid(),
        follows: version_number("follows", follows?.0.follows)?,
    };
    let (of, existing) = ((credential, instance), Some(existing));
    documents::submit::<Test>(of, idempotency_key, existing, location, &headers, body).await
}

/// The version a test is read as of, as the query gives it.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct AsOfQuery {
    /// The number of the version to give the test as of, rather than its
    /// latest.
    #[param(value_type = Option<u32>, nullable = false, minimum = 1)]
    version: Option<String>,
}

/// `value`, the parameter `name` of a query, as the number of a version.
///
/// # Errors
///
/// Refuses what is no whole number from 1.
fn version_number(name: &str, value: Option<String>) -> Result<Option<i32>, ApiError> {
    value
        .map(|value| value.parse().ok().filter(|version| *version >= 1))
        .map(|version| {
            version.ok_or_else(|| {
                let invalid = Invalid::field(name, "must be a whole number from 1");
                ApiError::invalid_request(vec![invalid])
            })
        })
        .transpose()
}

#[utoipa::path(
    get,
    path = "/tests/{test}",
    operation_id = "get_test",
    tag = "content",
    summary = "Retrieve a test",
    description = "The test as of its latest version, or of the one the request names, with what that version pins.",
    params(("test" = TestId, Path, description = "The test"), AsOfQuery),
    responses(
        (status = 200, description = "The test, as of the version, with the versions of its items, sections, and stimuli it pins", body = Test),
        (status = 400, description = "The path or query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such test or test version, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The version is no whole number from 1: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["content:read"])),
)]
pub(crate) async fn get(
    credential: Credential,
    test: Result<Path<String>, PathRejection>,
    as_of: Result<Query<AsOfQuery>, QueryRejection>,
) -> Result<Json<Test>, ApiError> {
    credential.require(Scope::ContentRead)?;
    let id: TestId = provatia_api::from_path(&test?.0)?;
    let version = version_number("version", as_of?.0.version)?;
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    let test = Test::load_as_of(&mut transaction, id.uuid(), version).await?;
    transaction.commit().await?;
    Ok(Json(test))
}

#[utoipa::path(
    delete,
    path = "/tests/{test}",
    operation_id = "delete_test",
    tag = "content",
    summary = "Delete a test",
    description = "Deletes the test and every version of it, permanently, unless a delivery references one.",
    params(("test" = TestId, Path, description = "The test")),
    responses(
        (status = 204, description = "The test was deleted"),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such test, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "A delivery delivers a version of the test, which `referenced_by` names: `content_in_use`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["content:write"])),
)]
pub(crate) async fn delete(
    credential: Credential,
    test: Result<Path<String>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    credential.require(Scope::ContentWrite)?;
    let written = test?.0;
    let id: TestId = provatia_api::from_path(&written)?;
    deletion::delete(&credential, ContentKind::Test, id.uuid(), &written).await
}

/// The path of a version: the test's identifier and the version's number.
#[derive(Debug, Deserialize)]
pub(crate) struct VersionPath {
    test: String,
    version: String,
}

#[utoipa::path(
    get,
    path = "/tests/{test}/versions/{version}",
    operation_id = "get_test_version",
    tag = "content",
    summary = "Retrieve a test version",
    description = "The version's QTI document, byte for byte as it was submitted, through the API or in a package, \
                   its inclusions and template location as written.",
    params(
        ("test" = TestId, Path, description = "The test"),
        ("version" = u32, Path, minimum = 1, description = "The version's number, counted from 1")
    ),
    responses(
        (status = 200, description = "The version's QTI document", body = String, content_type = "application/xml"),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such test or test version, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["content:read"])),
)]
pub(crate) async fn version(
    credential: Credential,
    path: Result<Path<VersionPath>, PathRejection>,
) -> Result<Response, ApiError> {
    credential.require(Scope::ContentRead)?;
    let Path(VersionPath { test, version }) = path?;
    let id: TestId = provatia_api::from_path(&test)?;
    versions::load(&credential, ContentKind::Test, id.uuid(), &test, &version)
        .await
        .map(versions::xml_response)
}

#[utoipa::path(
    get,
    path = "/tests/{test}/versions/{version}/description",
    operation_id = "describe_test_version",
    tag = "content",
    summary = "Describe a test version",
    description = "What the version declares and uses, read without executing it: its outcome variables with their declared ranges, the interactions of the items it pins, its adaptive sections with the CAT engine each references, those of the section documents it pins included, the features of the QTI 3 Conformance Certification Guide it uses, and its uses of elements whose behaviour QTI leaves to a vendor.",
    params(
        ("test" = TestId, Path, description = "The test"),
        ("version" = u32, Path, minimum = 1, description = "The version's number, counted from 1")
    ),
    responses(
        (status = 200, description = "The version's description", body = ContentDescription),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such test or test version, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["content:read"])),
)]
pub(crate) async fn describe(
    credential: Credential,
    path: Result<Path<VersionPath>, PathRejection>,
) -> Result<Json<ContentDescription>, ApiError> {
    credential.require(Scope::ContentRead)?;
    let Path(VersionPath { test, version }) = path?;
    let id: TestId = provatia_api::from_path(&test)?;
    description::describe(&credential, ContentKind::Test, id.uuid(), &test, &version)
        .await
        .map(Json)
}

/// The tests an import stored a version of in `root`, each as of that
/// version and with what it pins, in order of path.
pub(super) async fn list_imported(
    transaction: &mut Transaction,
    root: RootId,
) -> Result<Vec<Test>, sqlx::Error> {
    let tests = versions::list_imported(transaction, ContentKind::Test, root).await?;
    with_pins(transaction, tests).await
}

/// Gives each of `tests` what the version it holds pins.
async fn with_pins(
    transaction: &mut Transaction,
    mut tests: Vec<Test>,
) -> Result<Vec<Test>, sqlx::Error> {
    let versions: Vec<(TestId, i32)> = tests.iter().map(|test| (test.id, test.version)).collect();
    let index: HashMap<TestId, usize> = tests
        .iter()
        .enumerate()
        .map(|(index, test)| (test.id, index))
        .collect();
    for (test, pinned) in pins::list(transaction, &versions).await? {
        if let Some(index) = index.get(&test) {
            tests[*index].items.push(pinned);
        }
    }
    for (test, pinned) in pins::list_sections(transaction, &versions).await? {
        if let Some(index) = index.get(&test) {
            tests[*index].sections.push(pinned);
        }
    }
    for (test, pinned) in pins::list_stimuli(transaction, &versions).await? {
        if let Some(index) = index.get(&test) {
            tests[*index].stimuli.push(pinned);
        }
    }
    Ok(tests)
}
