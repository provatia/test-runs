//! Candidate files: a file a candidate uploads as the response to an upload
//! or drawing interaction, or a recording of the recording interaction,
//! stored under the attempt, and downloaded only by the attempt's candidate
//! and by clients holding `results:read`.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use axum::Json;
use axum::body::Body;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, header};
use axum::response::{IntoResponse, Response};
use provatia_api::parameter;
use provatia_qti::{BaseType, File, Identifier, MimeType, Single, VariableValue};
use provatia_qti_runtime::{HeldKeys, ItemKey};
use provatia_service::log;
use serde::Deserialize;
use serde_json::json;
use time::OffsetDateTime;
use uuid::Uuid;

use super::AttemptState;
use super::changes::{Change, ItemPath, SavedResponses, applies, path_item_key, record};
use super::rejections::{Input, input_rejected};
use super::session::{AttemptSession, Following, suspended};
use super::trail::TrailKind;
use crate::api::problem::{
    ApiCredentialProblems, ApiError, CandidateSessionTokenProblems, Code, Invalid, Problem,
};
use crate::attempts::authentication::Candidate;
use crate::content::assets::{self, declared_media_type};
use crate::content::cache::ContentCache;
use crate::database::{Opening, Transaction, tenant_transaction};
use crate::id::{AttemptId, FileId, TenantId};
use crate::storage::Storage;
use crate::storage::{Naming, StoredAsset};
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;
use crate::timestamps::timestamp;

/// The largest candidate file, in bytes: 20 MB, which the 750 kbit/s upload
/// of `specs/player/performance` "Reference device" sends in 3.6 minutes
/// (`specs/kernel/candidate-session` "Candidate files").
pub(crate) const MAX_FILE_BYTES: usize = 20_000_000;
/// How much of a refused upload's body is read and dropped before the
/// answer is sent, in bytes: twice [`MAX_FILE_BYTES`], so that a candidate
/// whose file is up to twice the limit reads the refusal, at the cost of
/// reading once more what the limit allows.
const MAX_DISCARDED_BYTES: usize = 2 * MAX_FILE_BYTES;

/// A candidate file to record with the save that makes it a response.
#[derive(Debug)]
pub(super) struct NewFile<'a> {
    pub(super) id: FileId,
    /// The media type the upload declared.
    pub(super) media_type: &'a str,
    /// The length of its bytes.
    pub(super) size: i64,
}

/// What an upload records besides its bytes, as query parameters.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct UploadQuery {
    /// The identifier of the response the upload or drawing interaction is
    /// bound to.
    #[param(value_type = String)]
    response: Option<String>,
    /// An identifier the sender chooses for the upload, from 1 to 255
    /// characters, as for a save.
    #[param(value_type = String)]
    save: Option<String>,
    /// The revision of the item session the upload is based on.
    #[param(value_type = u32, minimum = 0)]
    revision: Option<String>,
    /// The file's name, as the candidate's device gives it, from 1 to 255
    /// characters.
    #[param(value_type = Option<String>, nullable = false)]
    name: Option<String>,
}

impl UploadQuery {
    /// The query, or a problem naming each parameter missing or invalid.
    fn validate(self) -> Result<Upload, ApiError> {
        let mut errors = Vec::new();
        let response = required("response", self.response).and_then(|response| {
            response
                .parse::<Identifier>()
                .map_err(|_| Invalid::field("response", "must be a QTI identifier"))
        });
        let response = kept(&mut errors, response);
        let save = required("save", self.save)
            .and_then(|save| parameter::short_string("save", &save).map_err(Invalid::from));
        let save = kept(&mut errors, save);
        let revision = required("revision", self.revision).and_then(|revision| {
            parameter::non_negative_integer("revision", &revision).map_err(Invalid::from)
        });
        let revision = kept(&mut errors, revision);
        let name = self
            .name
            .map(|name| parameter::short_string("name", &name).map_err(Invalid::from))
            .transpose();
        let name = kept(&mut errors, name);
        match (response, save, revision, name) {
            (Some(response), Some(save), Some(revision), Some(name)) => Ok(Upload {
                response,
                save,
                revision,
                name,
            }),
            _ => Err(ApiError::invalid_request(errors)),
        }
    }
}

/// An upload's parameters, validated.
struct Upload {
    response: Identifier,
    save: String,
    revision: i32,
    name: Option<String>,
}

/// The value of the required query parameter `name`.
fn required(name: &str, value: Option<String>) -> Result<String, Invalid> {
    value.ok_or_else(|| Invalid::field(name, "is required"))
}

/// The value `checked` holds, or `None` with its problem added to
/// `errors`.
fn kept<T>(errors: &mut Vec<Invalid>, checked: Result<T, Invalid>) -> Option<T> {
    checked.map_err(|invalid| errors.push(invalid)).ok()
}

#[utoipa::path(
    post,
    path = "/attempts/{attempt}/items/{item_key}/files",
    operation_id = "upload_file",
    tag = "candidate",
    summary = "Upload a file",
    description = "Records the body, a file in the media type the request declares, as the response to an upload or \
                   drawing interaction, or a recording of type `audio` of the recording interaction \
                   `urn:provatia:interaction:recording`, of a presented item that is not closed, as a save records responses: the \
                   upload states the revision of the item session it is based on and carries an identifier. The \
                   file is kept under the attempt, and the response names it by its identifier.",
    params(
        ("attempt" = AttemptId, Path, description = "The attempt the candidate session token is for"),
        ("item_key" = String, Path, description = "The item's key, as the item view gives it"),
        UploadQuery,
    ),
    request_body(content = Vec<u8>, content_type = "*/*", description = "The file, at most 20 MB, declared in its media type"),
    responses(
        (status = 200, description = "The upload is recorded, or was recorded before", body = SavedResponses),
        (status = 400, description = "The path or query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Not the attempt of the candidate session token, an identifier of another type, or no item the attempt presents: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The revision is not current, the item is not presented or is closed, or the attempt is suspended or completed, or the attempt awaits a stage of an adaptive section or the opening of a test part: `stale_revision`, `item_not_open`, `attempt_suspended`, `attempt_not_in_progress`, `awaiting_stage`, `awaiting_opening`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than 20 MB: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not declared in a media type: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "A query parameter is invalid, or the interaction bound to the response does not accept the file's media type: `invalid_request`, `invalid_response`", body = Problem, content_type = "application/problem+json"),
        CandidateSessionTokenProblems,
    ),
    security(("candidate_session_token" = [])),
)]
pub(crate) async fn upload(
    candidate: Candidate,
    State(cache): State<Arc<ContentCache>>,
    State(storage): State<Storage>,
    path: Result<Path<ItemPath>, PathRejection>,
    query: Result<Query<UploadQuery>, QueryRejection>,
    headers: HeaderMap,
    mut body: Body,
) -> Result<Json<SavedResponses>, ApiError> {
    let answer = async {
        let Path(ItemPath {
            attempt,
            item_key: item,
        }) = path?;
        let verified = candidate.verify(&cache).await?;
        let target = (verified.attempt(&attempt)?, path_item_key(&item)?);
        let upload = query?.0.validate()?;
        let opening = verified.opening;
        receive(
            &candidate,
            (&cache, &storage),
            (opening, target),
            upload,
            &headers,
            &mut body,
        )
        .await
    }
    .await;
    provatia_api::discard_rest(&mut body, MAX_DISCARDED_BYTES).await;
    answer.map(Json)
}

#[utoipa::path(
    get,
    path = "/attempts/{attempt}/files/{file}",
    operation_id = "get_candidate_file",
    tag = "candidate",
    summary = "Download a candidate file",
    description = "A file uploaded in the attempt, as a download in the media type its upload declared.",
    params(
        ("attempt" = AttemptId, Path, description = "The attempt the candidate session token is for"),
        ("file" = FileId, Path, description = "The candidate file"),
    ),
    responses(
        (
            status = 200,
            description = "The file, as a download",
            content(("*/*")),
            headers(
                ("Content-Disposition" = String, description = "`attachment`"),
                ("X-Content-Type-Options" = String, description = "`nosniff`"),
                ("Content-Security-Policy" = String, description = "`sandbox`"),
            ),
        ),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Not the attempt of the candidate session token, no file of the attempt, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The attempt is suspended: `attempt_suspended`", body = Problem, content_type = "application/problem+json"),
        CandidateSessionTokenProblems,
    ),
    security(("candidate_session_token" = [])),
)]
pub(crate) async fn download_by_candidate(
    candidate: Candidate,
    State(cache): State<Arc<ContentCache>>,
    State(storage): State<Storage>,
    path: Result<Path<(String, String)>, PathRejection>,
) -> Result<Response, ApiError> {
    let verified = candidate.verify(&cache).await?;
    let Path((attempt, file)) = path?;
    let attempt = verified.attempt(&attempt)?;
    let file: FileId = provatia_api::from_path(&file)?;
    let (mut transaction, _) = verified.opening.begin(candidate.tenant).await?;
    let stored = load(&mut transaction, file)
        .await?
        .filter(|stored| stored.attempt == attempt)
        .ok_or_else(|| not_found(file))?;
    // The delivery's end completes a suspended attempt, also before a worker
    // has applied it.
    let is_suspended: bool = sqlx::query_scalar(
        "SELECT attempt.state = $2 AND coalesce(delivery.ends_at > now(), true)
         FROM attempts attempt JOIN deliveries delivery USING (delivery_id)
         WHERE attempt.attempt_id = $1",
    )
    .bind(attempt.uuid())
    .bind(AttemptState::Suspended)
    .fetch_one(&mut *transaction)
    .await?;
    transaction.commit().await?;
    if is_suspended {
        return Err(suspended());
    }
    downloaded(&storage, candidate.tenant, file, stored).await
}

#[utoipa::path(
    get,
    path = "/files/{file}",
    operation_id = "get_file",
    tag = "results",
    summary = "Download a candidate file",
    description = "A file a candidate of the tenant uploaded, as a download in the media type its upload declared.",
    params(("file" = FileId, Path, description = "The candidate file")),
    responses(
        (
            status = 200,
            description = "The file, as a download",
            content(("*/*")),
            headers(
                ("Content-Disposition" = String, description = "`attachment`"),
                ("X-Content-Type-Options" = String, description = "`nosniff`"),
                ("Content-Security-Policy" = String, description = "`sandbox`"),
            ),
        ),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such file, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["results:read"])),
)]
pub(crate) async fn download(
    credential: Credential,
    State(storage): State<Storage>,
    file: Result<Path<String>, PathRejection>,
) -> Result<Response, ApiError> {
    credential.require(Scope::ResultsRead)?;
    let file: FileId = provatia_api::from_path(&file?.0)?;
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    let stored = load(&mut transaction, file)
        .await?
        .ok_or_else(|| not_found(file))?;
    transaction.commit().await?;
    downloaded(&storage, credential.tenant, file, stored).await
}

/// Stores `file`, a candidate file of `attempt`, whose bytes are in the
/// object store.
pub(super) async fn insert(
    transaction: &mut Transaction,
    tenant: TenantId,
    attempt: AttemptId,
    file: &NewFile<'_>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO candidate_files (tenant_id, file_id, attempt_id, media_type, size) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(tenant.uuid())
    .bind(file.id.uuid())
    .bind(attempt.uuid())
    .bind(file.media_type)
    .bind(file.size)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

/// The candidate files the responses of the item session of `key` of
/// `attempt` name; none before the item is presented.
pub(super) fn named<P: Following>(attempt: &AttemptSession<P>, key: &ItemKey) -> BTreeSet<FileId> {
    let (Some(item), Some(session)) = (
        attempt.record.content.item(&key.reference),
        attempt.session.item_session(&attempt.record.content, key),
    ) else {
        return BTreeSet::new();
    };
    item.item()
        .response_declarations
        .iter()
        .filter(|declaration| declaration.base_type == Some(BaseType::File))
        .filter_map(|declaration| session.variable(&declaration.identifier))
        .flat_map(|value| {
            // Every file value of a response is one `receive` made, whose
            // reference is a file identifier, so no file is left out.
            value
                .singles()
                .filter_map(|single| match single {
                    Single::File(file) => file.reference.parse().ok(),
                    _ => None,
                })
                .collect::<Vec<FileId>>()
        })
        .collect()
}

/// Deletes the rows of the candidate files `replaced` of `attempt`, which
/// no response names any more; the collection removes their bytes.
pub(super) async fn delete_replaced(
    transaction: &mut Transaction,
    attempt: AttemptId,
    replaced: &BTreeSet<FileId>,
) -> Result<(), sqlx::Error> {
    if replaced.is_empty() {
        return Ok(());
    }
    let ids: Vec<Uuid> = replaced.iter().map(|file| file.uuid()).collect();
    sqlx::query("DELETE FROM candidate_files WHERE attempt_id = $1 AND file_id = ANY($2)")
        .bind(attempt.uuid())
        .bind(ids)
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

/// Deletes the rows of the candidate files of `attempts`, whose bytes the
/// object store no longer holds.
pub(super) async fn delete(
    transaction: &mut Transaction,
    attempts: &[AttemptId],
) -> Result<(), sqlx::Error> {
    let attempts: Vec<Uuid> = attempts.iter().map(|attempt| attempt.uuid()).collect();
    sqlx::query("DELETE FROM candidate_files WHERE attempt_id = ANY ($1)")
        .bind(&attempts)
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

/// The answer to `upload`, of the file `body` declared by `headers`, to the
/// item of the key `item` of the attempt `id`, checked in the transaction
/// `opening` begins, which is rolled back: the attempt, the item, its
/// revision, and the media type are checked before a byte of the body is
/// read, and the file is written under the attempt as it arrives, then
/// recorded as the response, as a save is; a file the save does not
/// record is removed.
async fn receive(
    candidate: &Candidate,
    (cache, storage): (&Arc<ContentCache>, &Storage),
    (opening, (id, item)): (Opening<'_>, (AttemptId, ItemKey)),
    upload: Upload,
    headers: &HeaderMap,
    body: &mut Body,
) -> Result<SavedResponses, ApiError> {
    let (media_type, mime_type) = declared_type(headers)?;
    provatia_api::require_length(body, MAX_FILE_BYTES)?;
    let file = FileId::generate();
    let value = VariableValue::Single(Single::File(File {
        reference: file.to_string(),
        media_type: mime_type,
        name: upload.name.clone(),
    }));
    let respond = |attempt: &mut AttemptSession<HeldKeys>, item: &ItemKey, at: OffsetDateTime| {
        attempt
            .session
            .respond(
                &attempt.record.content,
                timestamp(at),
                item,
                BTreeMap::from([(upload.response.clone(), value.clone())]),
            )
            .map_err(|rejection| input_rejected(Input::Save(item), &rejection))
    };
    let mut change = Change {
        save: &upload.save,
        revision: upload.revision,
        file: None,
    };
    if !check(candidate, cache, (opening, id), &item, &change, respond).await? {
        // An upload sent again is acknowledged without its file, which the
        // first stored.
        let target = (Opening::from(&candidate.database), id);
        let (acknowledgment, _) = record(candidate, cache, target, item, change, respond).await?;
        return Ok(acknowledgment);
    }
    mark_uploaded(candidate, id).await?;
    let naming = Naming::begin();
    let written = storage.begin_file(candidate.tenant, id, file).await?;
    let size = assets::write(written, body, MAX_FILE_BYTES, |_| {}).await?;
    change.file = Some(NewFile {
        id: file,
        media_type: &media_type,
        size,
    });
    let recorded = naming
        .within(Box::pin(record(
            candidate,
            cache,
            (Opening::from(&candidate.database), id),
            item,
            change,
            respond,
        )))
        .await;
    // A failure of the database leaves unknown whether the save committed,
    // so the file is left to the collection, which removes it once no row
    // names it.
    let unrecorded = match &recorded {
        Ok((_, recorded)) => !recorded,
        Err(problem) => !problem.is_service_failure(),
    };
    if unrecorded {
        discard(storage, candidate.tenant, id, file).await;
    }
    Ok(recorded?.0)
}

/// Records that an upload to the attempt `id` begins, before an object is
/// written under it, so that its removal looks for what the object store
/// holds, such as a file replaced or one whose save was refused, which no
/// row names. An upload begun before the attempt's removal is asked for is
/// recorded when the removal finds the attempt, since each locks its record.
///
/// # Errors
///
/// Answers 404 when a client asked for the attempt's removal.
async fn mark_uploaded(candidate: &Candidate, id: AttemptId) -> Result<(), ApiError> {
    let mut transaction = tenant_transaction(&candidate.database, candidate.tenant).await?;
    let uploaded: Option<bool> = sqlx::query_scalar(
        "SELECT uploaded FROM attempts WHERE attempt_id = $1 AND removal IS NULL FOR UPDATE",
    )
    .bind(id.uuid())
    .fetch_optional(&mut *transaction)
    .await?;
    if !uploaded.ok_or_else(|| super::not_found(id))? {
        sqlx::query("UPDATE attempts SET uploaded = true WHERE attempt_id = $1")
            .bind(id.uuid())
            .execute(&mut *transaction)
            .await?;
    }
    transaction.commit().await?;
    Ok(())
}

/// The media type `headers` declare for a file, which the file keeps for
/// its download, and its essence, without parameters, by which an
/// interaction accepts a file.
fn declared_type(headers: &HeaderMap) -> Result<(String, MimeType), ApiError> {
    let media_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(declared_media_type)
        .ok_or_else(|| {
            ApiError::new(
                Code::UnsupportedMediaType,
                "a file is sent with its media type as Content-Type",
            )
        })?;
    let essence = media_type
        .split_once(';')
        .map_or(media_type.as_str(), |(essence, _)| essence);
    let mime_type = essence.trim_end().parse().map_err(|_| {
        ApiError::new(
            Code::UnsupportedMediaType,
            "the media type is not one QTI writes",
        )
    })?;
    Ok((media_type, mime_type))
}

/// Whether `change`, which `respond` applies, applies to the item of `item`
/// of the attempt `id`, refused as the save that records it would refuse
/// it, in the transaction `opening` begins, which is rolled back, so that an
/// upload is refused before its body is read. The save checks it again under
/// the attempt's lock.
async fn check(
    candidate: &Candidate,
    cache: &Arc<ContentCache>,
    (opening, id): (Opening<'_>, AttemptId),
    item: &ItemKey,
    change: &Change<'_>,
    respond: impl FnOnce(
        &mut AttemptSession<HeldKeys>,
        &ItemKey,
        OffsetDateTime,
    ) -> Result<(), ApiError>,
) -> Result<bool, ApiError> {
    let (mut transaction, mut attempt) =
        AttemptSession::begin_item(opening, cache, (candidate.tenant, id), item).await?;
    let (_, applied) = applies(
        &mut transaction,
        &attempt,
        (TrailKind::ResponseSaved, item),
        (change.save, change.revision),
    )
    .await?;
    if applied {
        let now = attempt.record.now;
        respond(&mut attempt, item, now)?;
    }
    // The transaction is dropped uncommitted, which rolls it back.
    Ok(applied)
}

/// Removes the bytes of `file`, an upload of `attempt` that no row names
/// since the save that would have recorded it refused it, or found it
/// applied by a concurrent repeat.
async fn discard(storage: &Storage, tenant: TenantId, attempt: AttemptId, file: FileId) {
    if let Err(error) = storage.delete_file(tenant, attempt, file).await {
        // The object stays, which no row names.
        log::error(
            "a refused upload's file was not removed",
            [("error", json!(log::chain(&error)))],
        );
    }
}

/// A candidate file as stored.
#[derive(sqlx::FromRow)]
struct StoredFile {
    #[sqlx(try_from = "Uuid")]
    attempt: AttemptId,
    media_type: String,
}

async fn load(
    transaction: &mut Transaction,
    file: FileId,
) -> Result<Option<StoredFile>, sqlx::Error> {
    sqlx::query_as(
        "SELECT file.attempt_id AS attempt, file.media_type FROM candidate_files file
             JOIN retrievable_attempts USING (tenant_id, attempt_id)
         WHERE file.file_id = $1",
    )
    .bind(file.uuid())
    .fetch_optional(&mut **transaction)
    .await
}

/// The problem of a file identifier that names no file the request reaches.
fn not_found(file: FileId) -> ApiError {
    ApiError::not_found(format!("no candidate file has the identifier {file}"))
}

/// The answer with the candidate file `file` of `tenant`, `stored`, as a
/// download, in the media type its upload declared: a browser saves it
/// rather than showing it as a page of the kernel's origin, and one that
/// opens it all the same runs it sandboxed, with no access to that origin.
async fn downloaded(
    storage: &Storage,
    tenant: TenantId,
    file: FileId,
    stored: StoredFile,
) -> Result<Response, ApiError> {
    let StoredAsset { size, body } = storage.load_file(tenant, stored.attempt, file).await?;
    Ok((
        [
            (header::CONTENT_TYPE, stored.media_type),
            (header::CONTENT_LENGTH, size.to_string()),
            (header::CONTENT_DISPOSITION, "attachment".to_owned()),
            (header::CONTENT_SECURITY_POLICY, "sandbox".to_owned()),
        ],
        body,
    )
        .into_response())
}
