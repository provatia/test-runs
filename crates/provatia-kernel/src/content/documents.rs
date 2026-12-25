//! Content documents submitted in requests: a QTI document at a root and
//! path, read as its kind with its parts, and stored as the first version
//! of a new content object or as the next version of one.

use std::collections::BTreeMap;
use std::fmt;

use axum::Json;
use axum::body::{Body, Bytes};
use axum::extract::Query;
use axum::extract::rejection::QueryRejection;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use provatia_qti::xml::Element;
use provatia_qti::{
    AssessmentItem, AssessmentSection, AssessmentStimulus, AssessmentTest, DocumentError,
    Identifier, ResponseProcessing,
};
use provatia_qti_package::{ModuleLocations, package_path, resolve_href};
use provatia_qti_runtime::image_files;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::item_summary::ItemSummary;
use super::versions::{self, NewDocument, NewVersion};
use super::{ContentKind, Location, modules, parts, roots, test_content};
use crate::api::authentication::Credential;
use crate::api::blocking;
use crate::api::idempotency::{Claim, IdempotencyKey};
use crate::api::problem::{ApiError, Code, Invalid};
use crate::database::locks::{self, LockMode};
use crate::database::{Transaction, tenant_transaction, uninterrupted};
use crate::events;
use crate::id::RootId;
use crate::instance::Instance;
use crate::storage::Storage;
use provatia_api::{MAX_DOCUMENT_BYTES, fingerprint, read_document, require_media_type};

/// The bytes of documents sent alone that an instance holds while they wait
/// for their turn: 16 MiB, eight of the largest. One beyond them waits before
/// its body is read.
pub(crate) const MAX_HELD_DOCUMENT_BYTES: usize = 8 * MAX_DOCUMENT_BYTES;

/// The root and path a document or an asset is created at, as the query
/// gives them.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct LocationQuery {
    /// The root it is placed in.
    #[param(required = true, value_type = RootId)]
    root: Option<String>,
    /// Its path within the root, in canonical form.
    #[param(required = true, value_type = String)]
    path: Option<String>,
}

impl LocationQuery {
    /// The location, or a problem listing each missing or invalid field.
    pub(super) fn validate(self) -> Result<Location, ApiError> {
        let root = required_parameter(self.root)
            .and_then(|root| root.parse::<RootId>().map_err(|error| error.to_string()));
        let path = required_parameter(self.path).and_then(canonical_path);
        match (root, path) {
            (Ok(root), Ok(path)) => Ok(Location { root, path }),
            (root, path) => Err(ApiError::invalid_request(
                [
                    root.err().map(|detail| Invalid::field("root", detail)),
                    path.err().map(|detail| Invalid::field("path", detail)),
                ]
                .into_iter()
                .flatten()
                .collect(),
            )),
        }
    }
}

/// A QTI document of one kind of content.
pub(super) trait QtiDocument: Sized + Send + Sync + 'static {
    /// The kind of content the document is.
    const KIND: ContentKind;

    /// Reads the document from its tree, its inclusions resolved, rejecting
    /// it with every violation found.
    fn read_tree(root: &Element) -> Result<Self, DocumentError>;

    /// The QTI identifier the document declares.
    fn qti_identifier(&self) -> &Identifier;

    /// The title the document declares.
    fn title(&self) -> &str;

    /// The template the document's response processing takes its rules from
    /// when it is not a standard template, with its `template-location`.
    fn own_template(&self) -> Option<(String, Option<String>)> {
        None
    }

    /// Gives the document the rules of `template` as its response
    /// processing, in the place of its reference to the template, and reads
    /// it again so that it is checked as a document of its own would be.
    ///
    /// # Errors
    ///
    /// Rejects the document scored by `template` with every violation.
    fn score_by(&mut self, _template: &ResponseProcessing) -> Result<(), DocumentError> {
        Ok(())
    }

    /// The `href` of each reference to other content that the document
    /// holds, unless it is a test, whose versions pin what they refer to.
    fn references(&self) -> Vec<&str>;

    /// The document, when it is an item, whose portable custom interactions
    /// name the modules that resolve within its root.
    fn as_item(&self) -> Option<&AssessmentItem> {
        None
    }
}

/// Implements [`QtiDocument`] for model types with `identifier` and
/// `title` fields, read from a tree by `$read`, which refer to other content
/// by the `href`s that `$references` lists, and name no response processing
/// template.
macro_rules! qti_document {
    ($($model:ty: $kind:ident, $read:expr, $references:expr;)+) => {
        $(impl QtiDocument for $model {
            const KIND: ContentKind = ContentKind::$kind;

            fn read_tree(root: &Element) -> Result<Self, DocumentError> {
                $read(root)
            }

            fn qti_identifier(&self) -> &Identifier {
                &self.identifier
            }

            fn title(&self) -> &str {
                &self.title
            }

            fn references(&self) -> Vec<&str> {
                $references(self)
            }
        })+
    };
}

qti_document! {
    // A test is read without the section documents its references name,
    // which pinning reads it with.
    AssessmentTest: Test, |root| AssessmentTest::read_tree_with_sections(root, |_, _| None), |_| Vec::new();
    AssessmentSection: Section, AssessmentSection::read_tree, section_references;
    AssessmentStimulus: Stimulus, AssessmentStimulus::read_tree, |_| Vec::new();
}

/// The `href` of each item reference and section reference of `section`.
fn section_references(section: &AssessmentSection) -> Vec<&str> {
    let items = section.item_refs().into_iter().map(|item| &item.href);
    let sections = section
        .section_refs()
        .into_iter()
        .map(|section| &section.href);
    items.chain(sections).map(String::as_str).collect()
}

impl QtiDocument for AssessmentItem {
    const KIND: ContentKind = ContentKind::Item;

    fn read_tree(root: &Element) -> Result<Self, DocumentError> {
        AssessmentItem::read_tree(root)
    }

    fn qti_identifier(&self) -> &Identifier {
        &self.identifier
    }

    fn title(&self) -> &str {
        &self.title
    }

    fn own_template(&self) -> Option<(String, Option<String>)> {
        let processing = self.response_processing.as_ref()?;
        let template = processing.used_template()?;
        match processing.standard_template() {
            Some(_) => None,
            None => Some((template.to_owned(), processing.template_location.clone())),
        }
    }

    fn references(&self) -> Vec<&str> {
        let stimuli = self.stimulus_refs.iter();
        stimuli.map(|stimulus| stimulus.href.as_str()).collect()
    }

    fn score_by(&mut self, template: &ResponseProcessing) -> Result<(), DocumentError> {
        if let Some(processing) = &mut self.response_processing {
            processing.template = None;
            processing.template_location = None;
            processing.rules.clone_from(&template.rules);
        }
        AssessmentItem::read(&self.to_xml()).map(drop)
    }

    fn as_item(&self) -> Option<&AssessmentItem> {
        Some(self)
    }
}

/// A content object as the API represents it, as of one of its versions.
pub(super) trait ContentObject: Serialize + Send + Sized {
    /// The document of a version of the object.
    type Document: QtiDocument;

    /// The content object `id` as of its latest version.
    ///
    /// # Errors
    ///
    /// Answers 404 when the tenant has no such object.
    fn load(
        transaction: &mut Transaction,
        id: Uuid,
    ) -> impl Future<Output = Result<Self, ApiError>> + Send {
        Self::load_as_of(transaction, id, None)
    }

    /// The content object `id` as of its version `version`, or of its latest
    /// without one.
    ///
    /// # Errors
    ///
    /// Answers 404 when the tenant has no such object, or it no such version.
    fn load_as_of(
        transaction: &mut Transaction,
        id: Uuid,
        version: Option<i32>,
    ) -> impl Future<Output = Result<Self, ApiError>> + Send;

    /// Stores what version `version` of the object `id`, the document
    /// `submitted`, pins, when its documents pin anything.
    ///
    /// # Errors
    ///
    /// Refuses a version whose references resolve to nothing.
    fn pin(
        _transaction: &mut Transaction,
        _credential: &Credential,
        _id: Uuid,
        _version: i32,
        _submitted: &Submitted<Self::Document>,
    ) -> impl Future<Output = Result<(), ApiError>> + Send {
        async { Ok(()) }
    }
}

/// A content object that a request stores the next version of.
#[derive(Debug, Clone, Copy)]
pub(super) struct Existing {
    /// The content object.
    pub(super) id: Uuid,
    /// The number of the version the next one follows, when the request
    /// states it.
    pub(super) follows: Option<i32>,
}

impl From<Uuid> for Existing {
    fn from(id: Uuid) -> Self {
        Self { id, follows: None }
    }
}

/// A document a request submits at a location, read as its kind with its
/// parts.
#[derive(Debug)]
pub(super) struct Submitted<D> {
    /// Where the document is placed.
    pub(super) location: Location,
    /// The document as submitted.
    pub(super) text: String,
    /// The document read, its parts resolved within its root.
    pub(super) document: D,
    /// The document's tree, its inclusions resolved.
    pub(super) tree: Element,
    /// The locations of each module its portable custom interactions name,
    /// among the assets of its root; none unless it is an item.
    pub(super) modules: BTreeMap<Identifier, ModuleLocations>,
    /// The fingerprint of the request, for its idempotency key.
    pub(super) fingerprint: Vec<u8>,
}

/// Creates what the document `body` submits at `location`, for the client of
/// `credential` in `instance`: a new content object of the kind `C`
/// represents, or, when the request names the object `existing`, its next
/// version. The document is received before it takes the turn of the
/// instance, so that a slow client holds up no other. Reading it goes on
/// when the client leaves, so the turn does too, until it is stored and
/// dropped.
///
/// # Errors
///
/// Refuses a missing or invalid location, a body that is not
/// `application/xml`, and what [`read`] and [`create`] refuse.
pub(super) async fn submit<C: ContentObject>(
    (credential, instance): (Credential, Instance),
    idempotency_key: IdempotencyKey,
    existing: Option<Existing>,
    location: Result<Query<LocationQuery>, QueryRejection>,
    headers: &HeaderMap,
    mut body: Body,
) -> Result<Response, ApiError> {
    let location = location?.0.validate()?;
    require_media_type(
        headers,
        "application/xml",
        "a QTI document is sent as application/xml",
    )?;
    let documents = &instance.documents;
    let received = documents
        .room_for_body(&mut body, MAX_DOCUMENT_BYTES)
        .await?;
    let body = read_document(body).await?;
    let turn = documents.take().await?;
    drop(received);
    uninterrupted(async move {
        let _turn = turn;
        let of = (&credential, &instance.storage);
        let submitted = read::<C::Document>(of, existing, location, body).await?;
        create::<C>(&credential, &idempotency_key, &submitted, existing).await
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
/// Refuses a root the tenant does not have, a document that does not read as
/// its kind with its parts, and an item naming a module that does not
/// resolve within its root.
async fn read<D: QtiDocument>(
    (credential, storage): (&Credential, &Storage),
    existing: Option<Existing>,
    location: Location,
    body: Bytes,
) -> Result<Submitted<D>, ApiError> {
    let (operation, target) = match existing {
        None => (format!("create {}", D::KIND.noun()), String::new()),
        Some(Existing { id, .. }) => (
            format!("create {} version", D::KIND.noun()),
            D::KIND.identifier(id),
        ),
    };
    let follows = existing.and_then(|existing| existing.follows);
    let parts = [
        target.into_bytes(),
        follows
            .map_or_default(|version| version.to_string())
            .into_bytes(),
        location.root.to_string().into_bytes(),
        location.path.clone().into_bytes(),
    ];
    let (text, fingerprint) = blocking::run(move || {
        let text = std::str::from_utf8(&body)
            .map_err(|_| ApiError::new(Code::InvalidContent, "the document is not UTF-8"))?;
        let fingerprint = fingerprint(
            &operation,
            &[&parts[0], &parts[1], &parts[2], &parts[3], &body],
        );
        Ok((text.to_owned(), fingerprint))
    })
    .await?;
    let resolved = parts::read_submitted::<D>(credential, &location, &text).await?;
    let modules = match resolved.document.as_item() {
        Some(item) => {
            refuse_image_problem(credential, &location, item).await?;
            modules::read_submitted(credential, storage, &location, item).await?
        }
        None => BTreeMap::new(),
    };
    Ok(Submitted {
        location,
        text,
        document: resolved.document,
        tree: resolved.tree,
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
        blocking::run(move || Ok(test_content::image_problem(&path, item, &images))).await?;
    match problem {
        None => Ok(()),
        Some(problem) => Err(ApiError::new(
            Code::InvalidContent,
            "the item would not be delivered for its images; errors lists why",
        )
        .with_errors([problem])),
    }
}

/// Stores `submitted` as the first version of a new content object of the
/// kind `C` represents, or, when the request names the object `existing`,
/// as its next version, unless the request repeats one with its idempotency
/// key; and answers `201 Created`, locating the object, with the object as
/// of the version that the request, or the one it repeats, stored.
///
/// # Errors
///
/// Refuses a root the tenant does not have, a QTI identifier in use, a path
/// that holds something else, a version declaring another QTI identifier
/// than its object's, a reused idempotency key, and what [`ContentObject::pin`]
/// refuses; answers 404 when the tenant has no object `existing`, or no
/// longer has the object a repeated request created.
async fn create<C: ContentObject>(
    credential: &Credential,
    idempotency_key: &IdempotencyKey,
    submitted: &Submitted<C::Document>,
    existing: Option<Existing>,
) -> Result<Response, ApiError> {
    let kind = C::Document::KIND;
    let id = existing.map_or_else(|| kind.generate(), |existing| existing.id);
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    let claim = idempotency_key
        .claim(
            &mut transaction,
            credential.tenant,
            &submitted.fingerprint,
            id,
        )
        .await?;
    let (id, version) = match claim {
        Claim::New => {
            let version = match existing {
                None => insert_new(&mut transaction, credential, id, submitted).await?,
                Some(existing) => {
                    insert_next(&mut transaction, credential, existing, submitted).await?
                }
            };
            let tenant = credential.tenant;
            let modules = submitted
                .modules
                .iter()
                .map(|module| ((id, version), module));
            modules::insert(&mut transaction, tenant, modules).await?;
            C::pin(&mut transaction, credential, id, version, submitted).await?;
            idempotency_key
                .keep_version(&mut transaction, version)
                .await?;
            (id, Some(version))
        }
        Claim::Repeat(earlier) => {
            let version = idempotency_key.kept_version(&mut transaction).await?;
            (earlier, version)
        }
    };
    let object = C::load_as_of(&mut transaction, id, version).await?;
    transaction.commit().await?;
    Ok((
        StatusCode::CREATED,
        [(
            header::LOCATION,
            format!("{}/{}", kind.collection(), kind.identifier(id)),
        )],
        Json(object),
    )
        .into_response())
}

/// The problem of an identifier of `kind`, written as `id` displays it,
/// that names no content object of the tenant.
pub(super) fn not_found(kind: ContentKind, id: &impl fmt::Display) -> ApiError {
    ApiError::not_found(format!("no {} has the identifier {id}", kind.noun()))
}

/// The problem of a document that does not read as `kind`: each violation
/// at its line and column.
pub(super) fn invalid(kind: ContentKind, diagnostics: DocumentError) -> ApiError {
    let omitted = diagnostics.omitted();
    ApiError::new(
        Code::InvalidContent,
        format!(
            "the document is not a valid QTI 3.0.1 {}; errors lists each violation",
            kind.noun()
        ),
    )
    .with_errors(diagnostics.into_iter().map(|diagnostic| Invalid::Content {
        line: diagnostic.position().line(),
        column: diagnostic.position().column(),
        detail: diagnostic.message().to_owned(),
    }))
    .with_omitted(omitted)
}

/// Stores `submitted` as version 1 of the new content object `id`, and
/// records the event, returning the version's number.
async fn insert_new<D: QtiDocument>(
    transaction: &mut Transaction,
    credential: &Credential,
    id: Uuid,
    submitted: &Submitted<D>,
) -> Result<i32, ApiError> {
    roots::hold_roots(transaction, credential.tenant).await?;
    roots::require_root(transaction, submitted.location.root).await?;
    let new = NewDocument {
        kind: D::KIND,
        id,
        qti_identifier: submitted.document.qti_identifier(),
        version: submitted_version(submitted),
    };
    versions::insert(transaction, credential.tenant, &submitted.location, new).await?;
    let event = versions::versioned_event(credential.actor(), D::KIND.resource(id), 1);
    events::insert(transaction, credential.tenant, event).await?;
    Ok(1)
}

/// Stores `submitted` as the next version of the content object `id`, and
/// records the event, returning the version's number.
///
/// # Errors
///
/// Answers 404 when the tenant has no such content object, and refuses a
/// root the tenant does not have, a document that declares another QTI
/// identifier than the object's, a path that holds something else, and a
/// version that is to follow one which is not the latest.
async fn insert_next<D: QtiDocument>(
    transaction: &mut Transaction,
    credential: &Credential,
    Existing { id, follows }: Existing,
    submitted: &Submitted<D>,
) -> Result<i32, ApiError> {
    locks::lock_content_objects(transaction, &[id], LockMode::Shared).await?;
    let held = versions::load_qti_identifier(transaction, D::KIND, id)
        .await?
        .ok_or_else(|| not_found(D::KIND, &D::KIND.identifier(id)))?;
    let declared = submitted.document.qti_identifier();
    if held != declared.as_str() {
        return Err(ApiError::new(
            Code::InvalidContent,
            format!(
                "the document declares the QTI identifier {declared}, and the {} has {held}",
                D::KIND.noun()
            ),
        ));
    }
    roots::hold_roots(transaction, credential.tenant).await?;
    roots::require_root(transaction, submitted.location.root).await?;
    let version = versions::insert_next(
        transaction,
        credential.tenant,
        id,
        &submitted.location,
        submitted_version(submitted),
    )
    .await?;
    let latest = version - 1;
    if follows.is_some_and(|follows| follows != latest) {
        return Err(ApiError::new(
            Code::StaleVersion,
            format!("the latest version of the {} is {latest}", D::KIND.noun()),
        ));
    }
    let event = versions::versioned_event(credential.actor(), D::KIND.resource(id), version);
    events::insert(transaction, credential.tenant, event).await?;
    Ok(version)
}

/// The version `submitted` stores: the document as submitted, which no
/// import stored.
fn submitted_version<D: QtiDocument>(submitted: &Submitted<D>) -> NewVersion<'_> {
    NewVersion {
        title: submitted.document.title(),
        item: submitted.document.as_item().map(ItemSummary::of),
        document: &submitted.text,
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

fn required_parameter(value: Option<String>) -> Result<String, String> {
    value.ok_or_else(|| "is required".to_owned())
}

/// The path, if it is a package path in canonical form.
fn canonical_path(path: String) -> Result<String, String> {
    match package_path(&path) {
        Some(canonical) if canonical.as_str() == path => Ok(path),
        Some(canonical) => Err(format!("is not in canonical form, which is {canonical}")),
        None => Err(
            "must be a relative path of at most 1,024 bytes that stays within the root".to_owned(),
        ),
    }
}
