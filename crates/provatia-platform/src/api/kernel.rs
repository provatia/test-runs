//! The kernel as an endpoint reaches it: a client that carries the API
//! credential of the request's organisation, what is passed on of an item as
//! the kernel sends it, and the answer to a request the kernel did not serve
//! or refused.

use std::path::Path;

use axum::body::Body;
use axum::http::header;
use axum::response::IntoResponse;
use provatia_api::InvalidField;
use provatia_kernel_client::{
    Client, FileId, PresentedStimulus, Problem, ProblemCode, RequestError,
};
use provatia_service::log;
use provatia_service::transactions::Transaction;
use serde::Serialize;
use serde_json::json;
use sqlx::PgConnection;
use utoipa::ToSchema;

use super::change;
use super::idempotency::reused;
use super::problem::{ApiError, Code, ProblemEntry};
use crate::access::Scope;
use crate::database::organization_transaction;
use crate::id::OrganizationId;
use crate::kernel::{self, TenantError};
use crate::organizations::CredentialError;
use crate::records::Actor;
use crate::state::ApiState;

/// A client of the kernel with the API credential of `organization`.
///
/// # Errors
///
/// Returns the database's error, or the assessment platform's failure when
/// the credential stored does not open.
pub(crate) async fn client(
    state: &ApiState,
    organization: OrganizationId,
) -> Result<Client, ApiError> {
    let transaction = organization_transaction(state.pool(), organization).await?;
    committed_client(state, transaction, organization).await
}

/// As [`client`], the credential read in `transaction`, which acts for
/// `organization`.
///
/// # Errors
///
/// As [`client`].
pub(crate) async fn client_in(
    state: &ApiState,
    transaction: &mut PgConnection,
    organization: OrganizationId,
) -> Result<Client, ApiError> {
    Ok(state.kernel.client_in(transaction, organization).await?)
}

/// As [`client`], once the roles of `actor` give `scope`, the credential
/// read in the transaction that reads them.
///
/// # Errors
///
/// Returns 403 and `missing_scope`, or as [`client`].
pub(crate) async fn authorized(
    state: &ApiState,
    organization: OrganizationId,
    actor: Actor,
    scope: Scope,
) -> Result<Client, ApiError> {
    let (transaction, _) = change::authorized(state.pool(), organization, actor, scope).await?;
    committed_client(state, transaction, organization).await
}

/// As [`authorized`], once the roles of `actor` give either of `scopes`.
///
/// # Errors
///
/// As [`authorized`], naming the first scope.
pub(crate) async fn authorized_either(
    state: &ApiState,
    organization: OrganizationId,
    actor: Actor,
    scopes: [Scope; 2],
) -> Result<Client, ApiError> {
    let transaction = change::authorized_either(state.pool(), organization, actor, scopes).await?;
    committed_client(state, transaction, organization).await
}

/// As [`client`], the credential read in `transaction`, which it commits.
async fn committed_client(
    state: &ApiState,
    mut transaction: Transaction,
    organization: OrganizationId,
) -> Result<Client, ApiError> {
    let client = client_in(state, &mut transaction, organization).await?;
    transaction.commit().await?;
    Ok(client)
}

/// A shared stimulus an item presents.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ShownStimulus {
    /// The identifier of the item's stimulus reference that names it.
    identifier: String,
    /// The stimulus, as QTI XML.
    markup: String,
}

impl From<PresentedStimulus> for ShownStimulus {
    fn from(stimulus: PresentedStimulus) -> Self {
        Self {
            identifier: stimulus.identifier.to_string(),
            markup: stimulus.markup,
        }
    }
}

/// The file `file` as a download, which a browser does not show, passed on
/// as the kernel sends it.
pub(crate) async fn download(
    client: &Client,
    file: &FileId,
) -> Result<impl IntoResponse + use<>, ApiError> {
    let held = client
        .get_file(file)
        .await
        .map_err(|error| failure(&error))?;
    Ok((
        [
            (header::CONTENT_TYPE, held.media_type),
            (header::CONTENT_DISPOSITION, "attachment".to_owned()),
        ],
        Body::new(held.body),
    ))
}

/// The extension of the file name `name`, by which a device finds the program
/// that opens the file, in lower case, when it is of 1 to 10 ASCII letters
/// and digits.
pub(crate) fn extension(name: &str) -> Option<String> {
    let extension = Path::new(name).extension()?.to_str()?;
    let is_plain = (1..=10).contains(&extension.len())
        && extension.bytes().all(|byte| byte.is_ascii_alphanumeric());
    is_plain.then(|| extension.to_ascii_lowercase())
}

/// The answer to a request the kernel did not serve: the suspension of the
/// organisation, for the operator to end, is `organization_suspended`; a
/// refusal of what the assessment platform sent is its own failure, reported
/// to the operator; no answer, or a failure of the kernel's, is
/// `kernel_unavailable`, and the request may be repeated.
pub(crate) fn failure(error: &RequestError) -> ApiError {
    match error.problem() {
        _ if error.is_suspension() => ApiError::new(
            Code::OrganizationSuspended,
            "the operator of the installation has suspended the organisation; ask them when its \
             service goes on",
        ),
        Some(problem) if problem.status.is_client_error() => ApiError::internal(
            "the kernel refused a request of the assessment platform",
            [("error", json!(log::chain(error)))],
        ),
        _ => {
            log::warning(
                "the kernel did not serve a request",
                [("error", json!(log::chain(error)))],
            );
            ApiError::new(
                Code::KernelUnavailable,
                "the kernel did not answer, or failed; the request may be repeated",
            )
        }
    }
}

/// What the kernel answered, or `None` when it does not hold what it was asked
/// for, as [`kernel::if_held`] tells.
///
/// # Errors
///
/// As [`failure`] answers.
pub(crate) fn if_held<T>(answered: Result<T, RequestError>) -> Result<Option<T>, ApiError> {
    kernel::if_held(answered).map_err(|error| failure(&error))
}

/// The answer to work on the organisation and its tenant that failed: the
/// database's error, or as [`failure`] answers.
impl From<TenantError> for ApiError {
    fn from(error: TenantError) -> Self {
        match error {
            TenantError::Database(error) => error.into(),
            TenantError::Credential(error) => error.into(),
            TenantError::Kernel(error) => failure(&error),
            TenantError::ReportKey(error) => Self::internal(
                "no report key signs",
                [("error", json!(log::chain(error.as_ref())))],
            ),
        }
    }
}

/// The answer to a request the kernel refused for what the client asked, with
/// the kernel's code, detail, and invalid fields or places in the content,
/// when the client's request named what the kernel's did by the same members:
/// a context for which the test presents nothing, the content the kernel does
/// not deliver, a CAT engine it does not call or that failed, a section's item
/// pool, or an invalid field; and otherwise as [`failure`] answers.
pub(crate) fn refusal(error: &RequestError) -> ApiError {
    let Some(problem) = error.problem() else {
        return failure(error);
    };
    let code = match problem.code {
        ProblemCode::InvalidRequest => {
            return provatia_api::RequestError::Invalid(invalid_fields(problem)).into();
        }
        ProblemCode::NothingPresented => Code::NothingPresented,
        ProblemCode::ContentNotDeliverable => Code::ContentNotDeliverable,
        ProblemCode::CatEngineRefused => Code::CatEngineRefused,
        ProblemCode::ItemPoolMismatch => Code::ItemPoolMismatch,
        ProblemCode::CatEngineFailed => Code::CatEngineFailed,
        _ => return failure(error),
    };
    let of_files = problem
        .errors
        .iter()
        .filter_map(|entry| Some(ProblemEntry::of_kernel(entry, entry.file.as_deref()?)));
    ApiError::new(code, problem.detail.clone()).with_errors(
        invalid_fields(problem)
            .into_iter()
            .map(Into::into)
            .chain(of_files),
    )
}

/// The answer to a document at `path` of its root that the kernel did not
/// store: its code and its diagnostics, where it refused the document, and
/// otherwise as [`failure`] answers.
pub(crate) fn document_refusal(error: &RequestError, path: &str) -> ApiError {
    let Some(problem) = error.problem() else {
        return failure(error);
    };
    match problem.code {
        ProblemCode::InvalidContent => ApiError::new(Code::InvalidContent, problem.detail.clone())
            .with_errors(
                problem
                    .errors
                    .iter()
                    .map(|entry| ProblemEntry::of_kernel(entry, path)),
            ),
        ProblemCode::QtiIdentifierInUse => {
            ApiError::new(Code::QtiIdentifierInUse, problem.detail.clone())
        }
        ProblemCode::StaleVersion => ApiError::new(
            Code::TestChanged,
            "the test has a later version than the one the request names; read it again",
        ),
        // The kernel's keys are derived from this request's, so a repeat
        // that states something else than a first still in progress, which
        // the check of the key did not see, is refused here.
        ProblemCode::IdempotencyKeyReused => reused(),
        _ => failure(error),
    }
}

/// The invalid fields of the kernel's refusal `problem`, of a request whose
/// body has the members of the client's, so each pointer names a member
/// the client sent.
pub(crate) fn invalid_fields(problem: &Problem) -> Vec<InvalidField> {
    problem
        .errors
        .iter()
        .filter_map(|entry| {
            entry
                .field
                .as_ref()
                .map(|field| InvalidField::new(field.clone(), entry.detail.clone()))
        })
        .collect()
}

/// The answer to a request whose organisation's API credential cannot be
/// read.
impl From<CredentialError> for ApiError {
    fn from(error: CredentialError) -> Self {
        match error {
            CredentialError::Database(error) => error.into(),
            CredentialError::Sealed(_) | CredentialError::Unreadable => {
                Self::internal(&error.to_string(), [("error", json!(log::chain(&error)))])
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::extension;

    #[test]
    fn an_extension_is_the_short_plain_end_of_a_name() {
        for (name, expected) in [
            ("Budi Santoso.IPYNB", Some("ipynb")),
            ("proof.tar.gz", Some("gz")),
            ("take.mp4", Some("mp4")),
            ("essay", None),
            ("essay.", None),
            (".docx", None),
            ("Dr. Budi Santoso", None),
            ("essay.doc\u{fc}ment", None),
            ("essay.abcdefghijk", None),
        ] {
            assert_eq!(extension(name).as_deref(), expected, "{name}");
        }
    }
}
