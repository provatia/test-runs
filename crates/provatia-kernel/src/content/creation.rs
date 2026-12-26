//! Creating content: a QTI document that a request submits at a path of a
//! root, read with its parts, and stored as the first version of a new
//! content object or as the next version of one.

use std::collections::BTreeMap;

use axum::Json;
use axum::body::{Body, Bytes};
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use provatia_api::{
    MAX_DOCUMENT_BYTES, fingerprint, held_length, read_document, require_media_type,
};
use provatia_qti::xml::Element;
use provatia_qti::{AssessmentItem, AssessmentTest, Identifier};
use provatia_qti_package::{ModuleLocations, resolve_href};
use provatia_qti_runtime::image_files;
use provatia_service::transactions::uninterrupted;
use serde::Deserialize;

use super::documents::{Document, Measure};
use super::item_summary::ItemSummary;
use super::objects::{self, ContentObject, Hold};
use super::parts::Resolved;
use super::pins::{self, Pins, TestVersion};
use super::versions::{self, NewDocument, NewVersion, version_number};
use super::{
    Location, LocationQuery, assets, modules, not_found, parts, references, roots, section_files,
    test_content,
};
use crate::api::blocking;
use crate::api::idempotency::{Claim, IdempotencyKey};
use crate::api::problem::{ApiCredentialProblems, ApiError, Code, Problem};
use crate::database::{Transaction, tenant_transaction};
use crate::id::{AssetId, ContentId, TenantId, TestId};
use crate::storage::Storage;
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;
use crate::turns::Turns;

/// The bytes of documents and stylesheets sent alone that an instance holds
/// while they wait for their turn, or are stored: 16 MiB, eight of the largest.
/// One beyond them waits before its body is read.
const MAX_HELD_DOCUMENT_BYTES: usize = 8 * MAX_DOCUMENT_BYTES;

/// The turns of the documents and stylesheets sent alone that an instance
/// reads, of which it holds what it reads of one at a time, and at most
/// [`MAX_HELD_DOCUMENT_BYTES`] of their bodies.
#[derive(Debug, Clone)]
pub(crate) struct DocumentTurns(pub(super) Turns);

impl Default for DocumentTurns {
    fn default() -> Self {
        Self(Turns::new(MAX_HELD_DOCUMENT_BYTES))
    }
}

#[utoipa::path(
    post,
    path = "/content",
    operation_id = "create_content",
    tag = "content",
    summary = "Create a content object",
    description = "Creates the item, the test, the section, or the stimulus that a QTI document is, as its root element \
                   names it, with the document as its first version, at a path of a root. The version of a test pins the \
                   version that the path each of its references names within the root holds: the section documents of \
                   its section references, at any depth, the items of its item references and of those of its section \
                   documents, and the stimuli of those items.",
    params(
        LocationQuery,
        ("Idempotency-Key" = Option<String>, Header, nullable = false, description = "Makes a repeated request create nothing; see the API conventions"),
    ),
    request_body(content = String, content_type = "application/xml", description = "The QTI 3.0.1 document"),
    responses(
        (
            status = 201,
            description = "The content object created, or created by the first request with the idempotency key",
            body = ContentObject,
            headers(("Location" = String, description = "The path of the content object"))
        ),
        (status = 400, description = "The query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "The content object the first request with the idempotency key created was deleted since: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The path is in use, or the QTI identifier by another content object of the kind: `path_in_use`, `qti_identifier_in_use`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts, which the API conventions give: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/xml`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The root, path, idempotency key, or document is invalid, or a reference of a test resolves to nothing: `invalid_request`, `invalid_content`, `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["content:write"])),
)]
pub(crate) async fn create(
    credential: Credential,
    State(storage): State<Storage>,
    State(documents): State<DocumentTurns>,
    idempotency_key: IdempotencyKey,
    location: Result<Query<LocationQuery>, QueryRejection>,
    headers: HeaderMap,
    body: Body,
) -> Result<Response, ApiError> {
    credential.require(Scope::ContentWrite)?;
    let of = (credential, storage, documents);
    submit(of, idempotency_key, None, location, &headers, body).await
}

/// The version that the next version of a content object follows, as the
/// query gives it.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct FollowsQuery {
    /// The number of the version the document was written from. Once the
    /// content object has a later one, the request is refused.
    #[param(value_type = Option<u32>, nullable = false, minimum = 1)]
    follows: Option<String>,
}

#[utoipa::path(
    post,
    path = "/content/{content}/versions",
    operation_id = "create_content_version",
    tag = "content",
    summary = "Create a version of a content object",
    description = "Stores a QTI document as the next version of the content object, at a path of a root: the content \
                   object's path, or a path that holds nothing. The document is of the content object's kind and \
                   declares its QTI identifier. The version of a test pins what its references resolve to, as its \
                   first version does.",
    params(
        ("content" = ContentId, Path, description = "The content object"),
        LocationQuery,
        FollowsQuery,
        ("Idempotency-Key" = Option<String>, Header, nullable = false, description = "Makes a repeated request create nothing; see the API conventions"),
    ),
    request_body(content = String, content_type = "application/xml", description = "The QTI 3.0.1 document"),
    responses(
        (
            status = 201,
            description = "The content object as of the version that the request, or the first request with the idempotency key, created",
            body = ContentObject,
            headers(("Location" = String, description = "The path of the content object"))
        ),
        (status = 400, description = "The path or query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such content object, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The path holds another content object or an asset: `path_in_use`; or the content object has a later version than the one `follows` names: `stale_version`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts, which the API conventions give: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/xml`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The root, path, `follows`, idempotency key, or document is invalid, the document is of another kind or declares another QTI identifier, or a reference of a test resolves to nothing: `invalid_request`, `invalid_content`, `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["content:write"])),
)]
pub(crate) async fn create_version(
    credential: Credential,
    (State(storage), State(documents)): (State<Storage>, State<DocumentTurns>),
    idempotency_key: IdempotencyKey,
    content: Result<Path<String>, PathRejection>,
    (location, follows): (
        Result<Query<LocationQuery>, QueryRejection>,
        Result<Query<FollowsQuery>, QueryRejection>,
    ),
    headers: HeaderMap,
    body: Body,
) -> Result<Response, ApiError> {
    credential.require(Scope::ContentWrite)?;
    let existing = Existing {
        id: provatia_api::from_path(&content?.0)?,
        follows: version_number("follows", follows?.0.follows)?,
    };
    let (of, existing) = ((credential, storage, documents), Some(existing));
    submit(of, idempotency_key, existing, location, &headers, body).await
}

/// A content object that a request stores the next version of.
#[derive(Debug, Clone, Copy)]
struct Existing {
    /// The content object.
    id: ContentId,
    /// The number of the version the next one follows, when the request
    /// states it.
    follows: Option<i32>,
}

/// A document a request submits at a location, read with its parts.
#[derive(Debug)]
struct Submitted {
    /// Where the document is placed.
    location: Location,
    /// The document as submitted.
    text: String,
    /// The document read, its parts resolved within its root.
    document: Document,
    /// The document's tree, its inclusions resolved.
    tree: Element,
    /// What the document takes.
    measure: Measure,
    /// The assets of its root that the document names.
    assets: Vec<AssetId>,
    /// The locations of each module its portable custom interactions name,
    /// among the assets of its root; none unless it is an item.
    modules: BTreeMap<Identifier, ModuleLocations>,
    /// The fingerprint of the request, for its idempotency key.
    fingerprint: Vec<u8>,
}

/// Creates what the document `body` submits at `location`, for the client of
/// `credential`: a new content object, or, when the request names the object
/// `existing`, its next version. The document is received before it takes its
/// turn, so that a slow client holds up no other. Reading it goes on when the
/// client leaves, so the turn does too, until it is stored and dropped.
///
/// # Errors
///
/// Refuses a missing or invalid location, a body that is not
/// `application/xml`, and what [`read`] and [`store`] refuse.
async fn submit(
    (credential, storage, DocumentTurns(documents)): (Credential, Storage, DocumentTurns),
    idempotency_key: IdempotencyKey,
    existing: Option<Existing>,
    location: Result<Query<LocationQuery>, QueryRejection>,
    headers: &HeaderMap,
    body: Body,
) -> Result<Response, ApiError> {
    let location = location?.0.validate()?;
    require_media_type(
        headers,
        "application/xml",
        "a QTI document is sent as application/xml",
    )?;
    let received = documents
        .room_for(held_length(&body, MAX_DOCUMENT_BYTES))
        .await?;
    let body = read_document(body).await?;
    let turn = documents.take().await?;
    drop(received);
    uninterrupted(async move {
        let _turn = turn;
        let of = (&credential, &storage);
        let submitted = read(of, existing, location, body).await?;
        store(&credential, &idempotency_key, &submitted, existing).await
    })
    .await
}

/// Reads the document `body`, submitted at `location` for the content object
/// `existing` or for a new one, with its parts resolved within its root, and
/// the modules of an item among the assets of its root, whose module
/// resolution files are read from `storage`. The document is read off the
/// asynchronous workers.
///
/// # Errors
///
/// Refuses a root the tenant does not have, a document that does not read
/// with its parts, one that names a file its root does not hold, and an item
/// naming a module that does not resolve within its root.
async fn read(
    (credential, storage): (&Credential, &Storage),
    existing: Option<Existing>,
    location: Location,
    body: Bytes,
) -> Result<Submitted, ApiError> {
    let operation = match existing {
        None => "create content",
        Some(_) => "create content version",
    };
    let follows = existing.and_then(|existing| existing.follows);
    let parts = [
        existing.map_or_default(|existing| existing.id.to_string()),
        follows.map_or_default(|version| version.to_string()),
        location.root.to_string(),
        location.path.clone(),
    ]
    .map(String::into_bytes);
    let (text, fingerprint) = blocking::run(move || {
        let text = std::str::from_utf8(&body)
            .map_err(|_| ApiError::new(Code::InvalidContent, "the document is not UTF-8"))?;
        let fingerprint = fingerprint(
            operation,
            &[&parts[0], &parts[1], &parts[2], &parts[3], &body],
        );
        Ok((text.to_owned(), fingerprint))
    })
    .await?;
    let keep = |resolved: Resolved| {
        let measure = resolved.document.measure();
        (measure, assets::references(&resolved.tree), resolved)
    };
    let (measure, named, resolved) =
        parts::read_submitted(credential, &location, &text, keep).await?;
    let assets = assets::require_assets(credential, &location, &named).await?;
    let modules = match &resolved.document {
        Document::Item(item) => {
            refuse_image_problem(credential, &location, item).await?;
            modules::read_submitted(credential, storage, &location, item).await?
        }
        Document::Test(_) | Document::Section(_) | Document::Stimulus(_) => BTreeMap::new(),
    };
    Ok(Submitted {
        location,
        text,
        document: resolved.document,
        tree: resolved.tree,
        measure,
        assets,
        modules,
        fingerprint,
    })
}

/// Refuses `item`, submitted at `location`, when a delivery would not run
/// it for an image file the assets of its root give or lack, as
/// [`test_content::image_problem`] tells.
async fn refuse_image_problem(
    credential: &Credential,
    location: &Location,
    item: &AssessmentItem,
) -> Result<(), ApiError> {
    if image_files(item).is_empty() {
        return Ok(());
    }
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    let images = test_content::images(&mut transaction, [(location, item)])
        .await?
        .pop()
        .unwrap_or_default();
    transaction.commit().await?;
    let (path, item) = (location.path.clone(), item.clone());
    let problem =
        blocking::run(move || Ok(test_content::image_problem(&path, &item, &images))).await?;
    match problem {
        None => Ok(()),
        Some(problem) => Err(ApiError::new(
            Code::InvalidContent,
            "the item would not be delivered for its images; errors lists why",
        )
        .with_errors([problem])),
    }
}

/// Stores `submitted` as the first version of a new content object, or, when
/// the request names the object `existing`, as its next version, unless the
/// request repeats one with its idempotency key; and answers `201 Created`,
/// locating the object, with the object as of the version that the request,
/// or the one it repeats, stored.
///
/// # Errors
///
/// Refuses a root the tenant does not have, a QTI identifier in use, a path
/// that holds something else, a version of another kind or QTI identifier
/// than its object's, a reused idempotency key, and a document of which a
/// reference resolves to nothing; answers 404 when the tenant has no object
/// `existing`, or no longer has the object a repeated request created.
async fn store(
    credential: &Credential,
    idempotency_key: &IdempotencyKey,
    submitted: &Submitted,
    existing: Option<Existing>,
) -> Result<Response, ApiError> {
    let id = existing.map_or_else(
        || ContentId::generate(submitted.document.kind()),
        |existing| existing.id,
    );
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    let claim = idempotency_key
        .claim(
            &mut transaction,
            credential.tenant,
            &submitted.fingerprint,
            id.uuid,
        )
        .await?;
    let (id, version) = match claim {
        Claim::New => {
            let version = insert(&mut transaction, credential, (id, existing), submitted).await?;
            let tenant = credential.tenant;
            let modules = submitted
                .modules
                .iter()
                .map(|module| ((id.uuid, version), module));
            modules::insert(&mut transaction, tenant, modules).await?;
            match &submitted.document {
                Document::Test(test) => {
                    let pinning = (TestId::from(id.uuid), version);
                    pin(&mut transaction, tenant, pinning, submitted, test).await?;
                }
                Document::Section(section) => {
                    let document = (&submitted.location, submitted.measure.memory);
                    references::require_of_section(&mut transaction, document, section).await?;
                }
                Document::Item(item) => {
                    let document = (&submitted.location, submitted.measure);
                    references::require_of_item(&mut transaction, document, item).await?;
                }
                Document::Stimulus(_) => {}
            }
            idempotency_key
                .keep_version(&mut transaction, version)
                .await?;
            (id, Some(version))
        }
        // The request it repeats sent the same document, of the same kind.
        Claim::Repeat(earlier) => {
            let version = idempotency_key.kept_version(&mut transaction).await?;
            let id = ContentId {
                uuid: earlier,
                ..id
            };
            (id, version)
        }
    };
    let object = objects::load(&mut transaction, id, version).await?;
    transaction.commit().await?;
    Ok((
        StatusCode::CREATED,
        [(header::LOCATION, format!("/v1/content/{id}"))],
        Json(object),
    )
        .into_response())
}

/// Stores `submitted` as the next version of the content object `id`, the
/// first of a new object unless it is `existing`, returning the version's
/// number.
///
/// # Errors
///
/// Refuses a root the tenant does not have, a path that holds something
/// else, a QTI identifier that another object of the kind has, and, for an
/// object that exists, what [`require_object`] refuses and a version that is
/// to follow one which is not the latest.
async fn insert(
    transaction: &mut Transaction,
    credential: &Credential,
    (id, existing): (ContentId, Option<Existing>),
    submitted: &Submitted,
) -> Result<i32, ApiError> {
    if existing.is_some() {
        require_object(transaction, id, &submitted.document).await?;
    }
    roots::hold_roots(transaction, credential.tenant).await?;
    roots::require_root(transaction, submitted.location.root).await?;
    let new = NewDocument {
        id,
        qti_identifier: submitted.document.qti_identifier(),
        version: submitted_version(submitted),
    };
    let version =
        versions::insert(transaction, credential.tenant, &submitted.location, new).await?;
    assets::mark_named(transaction, &submitted.assets).await?;
    let latest = version - 1;
    if existing
        .and_then(|existing| existing.follows)
        .is_some_and(|follows| follows != latest)
    {
        return Err(ApiError::new(
            Code::StaleVersion,
            format!("the latest version of the {} is {latest}", id.kind.noun()),
        ));
    }
    Ok(version)
}

/// Holds the content object `id`, of which `document` is to be a version.
///
/// # Errors
///
/// Answers 404 when the tenant has no such object, and refuses a document of
/// another kind or QTI identifier than the object's.
async fn require_object(
    transaction: &mut Transaction,
    id: ContentId,
    document: &Document,
) -> Result<(), ApiError> {
    objects::hold(transaction, &[id.uuid], Hold::Changed).await?;
    let held = versions::load_qti_identifier(transaction, id)
        .await?
        .ok_or_else(|| not_found(id))?;
    let (kind, declared) = (document.kind(), document.qti_identifier());
    if kind == id.kind && held == declared.as_str() {
        return Ok(());
    }
    Err(ApiError::new(
        Code::InvalidContent,
        format!(
            "the document is of the {} {declared}, and {id} is the {} {held}",
            kind.noun(),
            id.kind.noun()
        ),
    ))
}

/// The version `submitted` stores: the document as submitted, which no
/// import stored.
fn submitted_version(submitted: &Submitted) -> NewVersion<'_> {
    NewVersion {
        title: submitted.document.title(),
        item: match &submitted.document {
            Document::Item(item) => Some(ItemSummary::of(item)),
            Document::Test(_) | Document::Section(_) | Document::Stimulus(_) => None,
        },
        scorers: versions::scorers(submitted.document.outcomes()),
        document: &submitted.text,
        measure: submitted.measure,
        references: submitted
            .document
            .references()
            .into_iter()
            .filter_map(|href| resolve_href(&submitted.location.path, href))
            .map(|path| path.as_str().to_owned())
            .collect(),
        imported: false,
    }
}

/// Stores what `version`, the version of a test that `submitted`, which
/// reads as `test`, was stored as, pins.
///
/// # Errors
///
/// Refuses a test of which a reference resolves to nothing, and one whose
/// adaptive sections name a file that their CAT engines cannot be sent.
async fn pin(
    transaction: &mut Transaction,
    tenant: TenantId,
    version: TestVersion,
    submitted: &Submitted,
    test: &AssessmentTest,
) -> Result<(), ApiError> {
    let document = (&submitted.location, submitted.measure.memory);
    let (Pins { items, documents }, adaptive) =
        references::resolve(transaction, document, test, &submitted.tree).await?;
    let items: Vec<_> = items.into_iter().map(|item| (version, item)).collect();
    pins::insert_items(transaction, tenant, &items).await?;
    let documents: Vec<_> = documents
        .into_iter()
        .map(|pinned| (version, pinned))
        .collect();
    pins::insert_documents(transaction, tenant, &documents).await?;
    pins::update_scorers(transaction, &[version], &items).await?;
    section_files::record(transaction, &adaptive).await
}
