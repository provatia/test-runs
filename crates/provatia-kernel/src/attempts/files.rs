//! The files candidates uploaded, as the kernel stores them: a row of each
//! under its attempt, and an object that the row names.

use std::collections::BTreeSet;

use axum::http::header;
use axum::response::{IntoResponse, Response};
use provatia_qti::{BaseType, Single};
use provatia_qti_runtime::ItemKey;

use super::AttemptState;
use super::session::{AttemptSession, Following};
use crate::api::problem::ApiError;
use crate::database::Transaction;
use crate::id::{AttemptId, FileId, TenantId};
use crate::storage::{Storage, StoredAsset};

/// A candidate file to record with the save that makes it a response.
#[derive(Debug)]
pub(super) struct NewFile<'a> {
    pub(super) id: FileId,
    /// The media type the upload declared.
    pub(super) media_type: &'a str,
    /// The length of its bytes.
    pub(super) size: i64,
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
    .bind(tenant)
    .bind(file.id)
    .bind(attempt)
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
    let replaced: Vec<FileId> = replaced.iter().copied().collect();
    sqlx::query("DELETE FROM candidate_files WHERE attempt_id = $1 AND file_id = ANY($2)")
        .bind(attempt)
        .bind(replaced)
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

/// A candidate file as stored.
#[derive(sqlx::FromRow)]
pub(super) struct StoredFile {
    pub(super) attempt: AttemptId,
    /// Where the attempt stands.
    pub(super) state: AttemptState,
    media_type: String,
}

pub(super) async fn load(
    transaction: &mut Transaction,
    file: FileId,
) -> Result<Option<StoredFile>, sqlx::Error> {
    sqlx::query_as(
        "SELECT file.attempt_id AS attempt, attempt.state, file.media_type
         FROM candidate_files file
             JOIN retrievable_attempts attempt USING (tenant_id, attempt_id)
         WHERE file.file_id = $1",
    )
    .bind(file)
    .fetch_optional(&mut **transaction)
    .await
}

/// The problem of a file identifier that names no file the request reaches.
pub(super) fn not_found(file: FileId) -> ApiError {
    ApiError::not_found(format!("no candidate file has the identifier {file}"))
}

/// The answer with the candidate file `file` of `tenant`, `stored`, as a
/// download, in the media type its upload declared: a browser saves it
/// rather than showing it as a page of the kernel's origin, and one that
/// opens it all the same runs it sandboxed, with no access to that origin.
pub(super) async fn downloaded(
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
