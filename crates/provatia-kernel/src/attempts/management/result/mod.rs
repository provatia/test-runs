//! Retrieving the result of a completed attempt, by clients with
//! `results:read`.

use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use provatia_api::Tagged;
use serde::Deserialize;

pub(crate) mod answers;
pub(crate) mod listing;
pub(crate) mod scoring;
pub(crate) mod views;

use crate::api::problem::{ApiCredentialProblems, ApiError, Problem};
use crate::attempts::result::{self, AttemptResult};
use crate::attempts::session::begin_reading;
use crate::content::cache::ContentCache;
use crate::id::AttemptId;
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;

#[utoipa::path(
    get,
    path = "/attempts/{attempt}/result",
    operation_id = "get_result",
    tag = "results",
    summary = "Retrieve an attempt's result",
    description = "The result of a completed attempt, as of its current revision: the test's outcomes and, for each \
                   item presented, its outcomes, the candidate's responses and comment, its template values, the \
                   number of attempts, and the duration; the outcomes of each item given and never opened; and the \
                   PNP document the attempt was started with.",
    params(("attempt" = AttemptId, Path, description = "The attempt")),
    responses(
        (status = 200, description = "The result", body = AttemptResult, headers(
            ("ETag" = String, description = "The entity tag of the result's revision, on which scores are supplied"),
        )),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such attempt, an identifier of another type, or an attempt not completed: `not_found`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["results:read"])),
)]
pub(crate) async fn get(
    credential: Credential,
    State(cache): State<Arc<ContentCache>>,
    attempt: Result<Path<String>, PathRejection>,
) -> Result<Tagged<AttemptResult>, ApiError> {
    credential.require(Scope::ResultsRead)?;
    let id: AttemptId = provatia_api::from_path(&attempt?.0)?;
    let (mut transaction, _) =
        begin_reading(&credential.database, &cache, (credential.tenant, id)).await?;
    let result = result::load(&mut transaction, id, None).await?;
    transaction.commit().await?;
    Ok(result.ok_or_else(|| result::not_found(id))?.tagged())
}

/// The path of a revision of an attempt's result.
#[derive(Debug, Deserialize)]
pub(crate) struct RevisionPath {
    attempt: String,
    revision: String,
}

#[utoipa::path(
    get,
    path = "/attempts/{attempt}/result/revisions/{revision}",
    operation_id = "get_result_revision",
    tag = "results",
    summary = "Retrieve a revision of an attempt's result",
    description = "The result of a completed attempt as of one of its revisions, from the first, written at \
                   completion, to the current one, which the result gives. A revision never changes.",
    params(
        ("attempt" = AttemptId, Path, description = "The attempt"),
        ("revision" = u32, Path, minimum = 1, description = "The revision's number, counted from 1")
    ),
    responses(
        (status = 200, description = "The result as of the revision", body = AttemptResult),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such attempt or revision, an identifier of another type, or an attempt not completed: `not_found`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["results:read"])),
)]
pub(crate) async fn get_revision(
    credential: Credential,
    State(cache): State<Arc<ContentCache>>,
    path: Result<Path<RevisionPath>, PathRejection>,
) -> Result<Json<AttemptResult>, ApiError> {
    credential.require(Scope::ResultsRead)?;
    let Path(RevisionPath { attempt, revision }) = path?;
    let id: AttemptId = provatia_api::from_path(&attempt)?;
    let missing = || {
        ApiError::not_found(format!(
            "the result of the attempt {id} has no revision {revision}"
        ))
    };
    let number: i32 = revision
        .parse()
        .ok()
        .filter(|number| *number > 0)
        .ok_or_else(missing)?;
    let (mut transaction, _) =
        begin_reading(&credential.database, &cache, (credential.tenant, id)).await?;
    let result = result::load(&mut transaction, id, Some(number)).await?;
    transaction.commit().await?;
    Ok(Json(result.ok_or_else(missing)?))
}
