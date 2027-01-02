//! Content packages: the import of one into the item bank, and the export
//! of a test version or of item versions as one, both carried out by the
//! kernel.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::time::Duration;

use axum::Json;
use axum::body::Body;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::http::header::CONTENT_TYPE;
use axum::http::{HeaderMap, HeaderName, StatusCode};
use provatia_api::{
    InvalidField, MAX_BODY_READ_TIME, MAX_PACKAGE_BYTES, Members, RequestError, fingerprint,
    held_length, member, read_limited, require_media_type,
};
use provatia_kernel_client::{
    ContentObject, ExportContent, ExportedItem, Import, ImportQuery as Relation, ProblemCode,
};
use provatia_qti::Identifier;
use provatia_service::log;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::sync::SemaphorePermit;
use tokio::time::timeout;
use utoipa::ToSchema;
use utoipa::openapi::RefOr;
use utoipa::openapi::schema::{ArrayBuilder, ObjectBuilder, OneOfBuilder, Schema, Type};

use super::ContentKind;
use super::endpoints::version;
use super::item_faults::{CompanionMaterialKind, KeyFault};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, change, change_once};
use crate::api::idempotency::{IdempotencyKey, reused};
use crate::api::kernel;
use crate::api::problem::{ApiError, Code, KernelProblems, ProblemEntry};
use crate::id::{ItemId, TestId};
use crate::imports;
use crate::kernel::IMPORT_SETTLING_TIME;
use crate::records::event_type::EventType;
use crate::records::{AuditRecord, Event, unconfirmed};
use crate::state::ApiState;

/// The media type of a content package.
const ZIP: &str = "application/zip";

/// The item versions an export writes at most, the kernel's bound.
const MAX_EXPORTED_ITEMS: usize = 1_000;

/// How long an import waits for those before it to leave room for its bytes,
/// and then asks its client to wait: half of the minute within which a refusal
/// has to arrive (`specs/platform/item-bank` "Package import").
const ROOM_WAIT: Duration = Duration::from_secs(30);

/// The path of a package's manifest, which a diagnostic of the package as a
/// whole concerns.
const MANIFEST: &str = "imsmanifest.xml";

/// The permits of the `length` bytes a body may hold, taken before any is
/// read and kept until what is made of it is stored: what an instance holds
/// of packages, of files of questions, and of photos stays within one
/// package of the greatest length.
///
/// # Errors
///
/// Refuses, once [`ROOM_WAIT`] has passed, a body there is no room for.
pub(crate) async fn room_for(
    state: &ApiState,
    length: usize,
) -> Result<SemaphorePermit<'_>, ApiError> {
    let permits = state
        .held_package_bytes
        .acquire_many(u32::try_from(length).unwrap_or(u32::MAX));
    timeout(ROOM_WAIT, permits)
        .await
        .map_err(|_| {
            ApiError::no_room(
                "other packages and files are being stored, which leave no room for this one; the \
                 request may be repeated",
                ROOM_WAIT,
            )
        })?
        .map_err(|error| {
            ApiError::internal(
                "the permits of package bytes are closed",
                [("error", json!(log::chain(&error)))],
            )
        })
}

/// A content object of an imported package.
#[derive(Debug, Clone, Serialize, ToSchema)]
struct ImportedContent {
    /// Its identifier in the kernel, with the prefix of its kind.
    id: String,
    /// Its kind.
    kind: ContentKind,
    /// The QTI identifier of the version the import stored, or found.
    qti_identifier: String,
    /// The title of that version.
    title: String,
    /// The number of that version, counted from 1.
    version: u32,
    /// What is wrong with the key of that version of an item; absent where
    /// nothing is.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    key_fault: Option<KeyFault>,
    /// The kinds of companion material that version of an item declares,
    /// each once; empty for content of another kind.
    companion_materials: Vec<CompanionMaterialKind>,
    /// Whether the package holds it as its latest version is, so that the
    /// import stored no version of it.
    unchanged: bool,
    /// The number of the earlier version whose document that version has, where
    /// the import put it in place of a later one; absent for any other.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    restored_version: Option<u32>,
}

/// What an imported package holds.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub(crate) struct ImportedPackage {
    /// Each content object of the package: its tests, sections, items, and
    /// stimuli, each kind in order of path.
    content: Vec<ImportedContent>,
}

impl From<Import> for ImportedPackage {
    fn from(import: Import) -> Self {
        let mut content: Vec<ImportedContent> = imported(ContentKind::Test, import.tests)
            .chain(imported(ContentKind::Section, import.sections))
            .chain(imported(ContentKind::Item, import.items))
            .chain(imported(ContentKind::Stimulus, import.stimuli))
            .collect();
        let unchanged: BTreeSet<String> =
            import.unchanged.iter().map(ToString::to_string).collect();
        let restored: BTreeMap<String, u32> = import
            .restored
            .iter()
            .map(|restored| (restored.content.to_string(), restored.version))
            .collect();
        for each in &mut content {
            each.unchanged = unchanged.contains(&each.id);
            each.restored_version = restored.get(&each.id).copied();
        }
        Self { content }
    }
}

/// The content objects of `kind` of an import, as the API writes them, each as
/// if the import had stored it anew.
fn imported<I: fmt::Display>(
    kind: ContentKind,
    content: Vec<ContentObject<I>>,
) -> impl Iterator<Item = ImportedContent> {
    content.into_iter().map(move |imported| ImportedContent {
        id: imported.id.to_string(),
        kind,
        qti_identifier: imported.qti_identifier,
        title: imported.title,
        version: imported.version,
        key_fault: imported.key_fault.map(KeyFault::from),
        companion_materials: imported
            .companion_materials
            .into_iter()
            .flatten()
            .map(CompanionMaterialKind::from)
            .collect(),
        unchanged: false,
        restored_version: None,
    })
}

/// What a package is to the content that has its QTI identifiers, as the query
/// gives it.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct ImportQuery {
    /// With `true`, a document that differs from the content of its kind with
    /// its QTI identifier is a new version of that content. With `false`, or
    /// when omitted, a package with such a document is refused, since it may
    /// be of somebody else, who used the same identifier for another question.
    #[param(value_type = Option<bool>, nullable = false)]
    new_versions: Option<String>,
    /// What to put before the QTI identifier of each test, section, item, and
    /// stimulus of the package, which keeps them apart from others with the
    /// same identifiers, such as `physics-`. A later package of the same
    /// source with the same prefix finds them again.
    #[param(nullable = false, min_length = 1, max_length = 1_024)]
    identifier_prefix: Option<String>,
}

impl ImportQuery {
    /// The relation, as the kernel takes it, or each invalid parameter.
    fn relation(&self) -> Result<Relation<'_>, RequestError> {
        let [new_versions] = imports::flags([("new_versions", self.new_versions.as_deref())])?;
        let prefix = self.identifier_prefix.as_deref();
        if prefix.is_some_and(|prefix| prefix.parse::<Identifier>().is_err()) {
            return Err(RequestError::Invalid(vec![InvalidField::new(
                "identifier_prefix",
                "must be a letter or _, and then letters, digits, and . - _, at most 1,024 bytes",
            )]));
        }
        Ok(Relation {
            new_versions,
            identifier_prefix: prefix,
        })
    }
}

/// What an import that the kernel answered with `error` is refused with.
fn refusal(error: &provatia_kernel_client::RequestError) -> ApiError {
    let Some(problem) = error.problem() else {
        return kernel::failure(error);
    };
    match (&problem.code, &problem.identifiers_in_use) {
        (ProblemCode::InvalidContent, _) => {
            let entries = problem.errors.iter();
            ApiError::new(Code::InvalidContent, problem.detail.clone())
                .with_errors(entries.map(|entry| ProblemEntry::of_kernel(entry, MANIFEST)))
        }
        (ProblemCode::QtiIdentifierInUse, Some(in_use)) => {
            ApiError::identifiers_in_use(problem.detail.clone(), in_use)
        }
        // The kernel's key is derived from this request's, so a repeat
        // with another package that a first, still in progress, did not
        // let the import's own check see is refused here.
        (ProblemCode::IdempotencyKeyReused, _) => reused(),
        _ => kernel::failure(error),
    }
}

#[utoipa::path(
    post,
    path = "/packages",
    operation_id = "import_package",
    tag = "content",
    summary = "Import a content package",
    description = "Imports a QTI 3 content package into the organisation's tenant in the kernel, and returns each \
                   content object of the package. One that the package holds as its latest version is gains no version. \
                   Any other whose QTI identifier is in use becomes a new version with `new_versions`, and the \
                   package is refused without.",
    params(ImportQuery, IdempotencyKey),
    request_body(content = Vec<u8>, content_type = "application/zip", description = "The package, at most 128 MiB"),
    responses(
        (status = 201, description = "The content objects of the package", body = ImportedPackage),
        (status = 409, description = "Content of the organisation has the QTI identifiers of documents that differ from it, which `identifiers_in_use` lists, and `new_versions` is not `true`: `qti_identifier_in_use`"),
        (status = 413, description = "The package is longer than 128 MiB: `body_too_large`; or has not arrived within 10 minutes: `body_too_slow`"),
        (status = 415, description = "The body is not `application/zip`: `unsupported_media_type`"),
        (status = 422, description = "The kernel refused the package, for the whole of an identifier with its prefix among others: `invalid_content`; or a query parameter is invalid: `invalid_request`"),
        KernelProblems,
        (status = 503, description = "The kernel did not answer, or failed: `kernel_unavailable`; or the database was unavailable, or other imports leave no room for the package: `temporarily_unavailable`; the request may be repeated"),
    ),
    security(("staff_session" = ["content:write"]), ("platform_credential" = ["content:write"])),
)]
pub(crate) async fn import(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    query: Result<Query<ImportQuery>, QueryRejection>,
    headers: HeaderMap,
    body: Body,
) -> Result<(StatusCode, Json<ImportedPackage>), ApiError> {
    let query = query?.0;
    let relation = query.relation()?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::ContentWrite).await?;
    require_media_type(&headers, ZIP, "a package is sent as application/zip")?;
    let _held = room_for(&state, held_length(&body, MAX_PACKAGE_BYTES)).await?;
    let archive = read_limited(body, MAX_PACKAGE_BYTES, MAX_BODY_READ_TIME).await?;
    // A package's digest is computed off the asynchronous workers, as
    // hashing large input is.
    let hashed = archive.clone();
    let prefix = query.identifier_prefix.clone().unwrap_or_default();
    let newer = [u8::from(relation.new_versions)];
    let digest = tokio::task::spawn_blocking(move || {
        fingerprint("import package", &[&hashed, prefix.as_bytes(), &newer])
    })
    .await
    .map_err(|error| {
        ApiError::internal(
            "the package's digest was not computed",
            [("error", json!(log::chain(&error)))],
        )
    })?;
    let once = key.of(digest);
    // A repeat with another package is refused before the kernel is asked.
    once.earlier(state.pool(), organization).await?;
    let kernel_key = once.kernel_key(organization, "import package");
    let import = unconfirmed::ask(
        state.pool(),
        organization,
        authenticated.staff_actor(),
        &kernel_key,
        &AuditRecord::new("content.import_unconfirmed", &organization),
        IMPORT_SETTLING_TIME,
        client.import_package(archive, &relation, &kernel_key),
    )
    .await?
    .map_err(|error| refusal(&error))?;
    let root = import.root.to_string();
    let imported = ImportedPackage::from(import);
    let events = imported
        .content
        .iter()
        .filter(|content| !content.unchanged)
        .map(|content| Event {
            kind: EventType::ContentVersioned,
            resource: content.id.clone(),
            state: json!({
                "kind": content.kind,
                "qti_identifier": content.qti_identifier,
                "version": content.version,
            }),
        })
        .collect();
    // The kernel answers a repeat with the import it made first, which the
    // repeat answers with, recording nothing.
    let repeated = imported.clone();
    change_once(
        &state.database,
        organization,
        actor,
        Access::Scope(Scope::ContentWrite),
        &once,
        async |transaction| {
            unconfirmed::delete(transaction, &kernel_key).await?;
            Ok((
                root.clone(),
                Changed::new(
                    (StatusCode::CREATED, Json(imported)),
                    AuditRecord::new("content.import", &root),
                    events,
                ),
            ))
        },
        async |transaction, _| {
            unconfirmed::delete(transaction, &kernel_key).await?;
            Ok((StatusCode::CREATED, Json(repeated)))
        },
    )
    .await
}

/// A request to export a test version, with what it pins, or a set of item
/// versions.
#[derive(Debug)]
enum ExportRequest {
    /// The test, and the number of its version.
    TestVersion(provatia_kernel_client::TestId, u32),
    ItemVersions(Vec<ExportedItem>),
}

impl ExportRequest {
    /// The request `members` hold.
    fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let test = members.optional("test", member::identifier::<TestId>);
        let test_version = members.optional("test_version", version);
        let items = members.optional_each("items", 1..=MAX_EXPORTED_ITEMS, |entry| {
            let item = entry.required("item", member::identifier::<ItemId>);
            let version = entry.required("version", version);
            item.zip(version).map(|(item, version)| ExportedItem {
                item: provatia_kernel_client::ItemId::from(item.to_string()),
                version,
            })
        });
        let request = match (test, test_version, items) {
            (Some(test), Some(version), None) => Some(Self::TestVersion(
                provatia_kernel_client::TestId::from(test.to_string()),
                version,
            )),
            (None, None, Some(items)) => Some(Self::ItemVersions(items)),
            _ if members.has_faults() => None,
            _ => {
                members.fault(
                    "",
                    "names a test and its test_version, or items, and not both",
                );
                None
            }
        };
        members.finish(request)
    }

    /// The content the kernel exports for the request.
    fn content(&self) -> ExportContent {
        match self {
            Self::TestVersion(test, version) => ExportContent {
                test: Some(test.to_string()),
                test_version: Some(*version),
                items: None,
            },
            Self::ItemVersions(items) => ExportContent {
                items: Some(items.clone()),
                ..ExportContent::default()
            },
        }
    }

    /// The content versions the request names, each written as the API
    /// names a content version: the test version, or each item version.
    fn versions(&self) -> Vec<String> {
        match self {
            Self::TestVersion(test, version) => vec![format!("{test}/versions/{version}")],
            Self::ItemVersions(items) => items
                .iter()
                .map(|exported| format!("{}/versions/{}", exported.item, exported.version))
                .collect(),
        }
    }
}

/// The schema is written by hand, since the body is one of two sets of
/// members.
impl utoipa::PartialSchema for ExportRequest {
    fn schema() -> RefOr<Schema> {
        let version = || {
            ObjectBuilder::new()
                .schema_type(Type::Integer)
                .minimum(Some(1))
        };
        let test = ObjectBuilder::new()
            .property("test", <TestId as utoipa::PartialSchema>::schema())
            .required("test")
            .property(
                "test_version",
                version().description(Some("The number of the test version.")),
            )
            .required("test_version")
            .description(Some(
                "A test version, with the sections, items, and stimuli it pins.",
            ));
        let item = ObjectBuilder::new()
            .property("item", <ItemId as utoipa::PartialSchema>::schema())
            .required("item")
            .property(
                "version",
                version().description(Some("The number of the item version.")),
            )
            .required("version");
        let items = ObjectBuilder::new()
            .property(
                "items",
                ArrayBuilder::new()
                    .items(item)
                    .min_items(Some(1))
                    .max_items(Some(MAX_EXPORTED_ITEMS)),
            )
            .required("items")
            .description(Some(
                "A set of item versions, with the stimuli they refer to.",
            ));
        OneOfBuilder::new()
            .item(test)
            .item(items)
            .description(Some(
                "What to export: a test version, or a set of item versions.",
            ))
            .into()
    }
}

impl ToSchema for ExportRequest {}

#[utoipa::path(
    post,
    path = "/exports",
    operation_id = "export_content",
    tag = "content",
    summary = "Export content as a package",
    description = "Writes a test version, with the sections, items, and stimuli it pins, or a set of item \
                   versions, with the stimuli they refer to, as the QTI 3 content package the kernel exports. \
                   Each version the request names is recorded in the audit trail before the package is sent.",
    request_body(content = ExportRequest, content_type = "application/json"),
    responses(
        (status = 200, description = "The content package", body = Vec<u8>, content_type = "application/zip"),
        (status = 422, description = "The body is invalid, names a version the item bank lacks, or names content the kernel cannot write as one package of at most 128 MiB: `invalid_request`"),
        KernelProblems,
    ),
    security(("staff_session" = ["content:read"]), ("platform_credential" = ["content:read"])),
)]
pub(crate) async fn export(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    members: Members<ApiError>,
) -> Result<([(HeaderName, &'static str); 1], Body), ApiError> {
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::ContentRead).await?;
    let request = ExportRequest::read(members)?;
    let package = client
        .export_package(&request.content())
        .await
        .map_err(|error| match error.problem() {
            Some(problem) if problem.code == ProblemCode::InvalidRequest => {
                ApiError::from(RequestError::Invalid(kernel::invalid_fields(problem)))
            }
            _ => kernel::failure(&error),
        })?;
    let records = request
        .versions()
        .iter()
        .map(|version| AuditRecord::new("content.export", version))
        .collect();
    change(
        &state.database,
        organization,
        actor,
        Access::Scope(Scope::ContentRead),
        async |_| {
            Ok(Changed::of_each(
                // Passed on as the kernel sends it, so that the instance
                // holds no package.
                ([(CONTENT_TYPE, ZIP)], Body::new(package.body)),
                records,
                Vec::new(),
            ))
        },
    )
    .await
}
