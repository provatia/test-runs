//! The download of a candidate file by a client with `results:read`.

use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::response::Response;

use crate::api::problem::{ApiCredentialProblems, ApiError, Problem};
use crate::attempts::files;
use crate::database::tenant_transaction;
use crate::id::FileId;
use crate::storage::Storage;
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;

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
    let stored = files::load(&mut transaction, file)
        .await?
        .ok_or_else(|| files::not_found(file))?;
    transaction.commit().await?;
    files::downloaded(&storage, credential.tenant, file, stored).await
}
