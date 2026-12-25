//! The kernel as the assessment platform reaches it: its base URL and one
//! HTTP client, with which a client of an organisation's tenant is made,
//! and the failure of work on a tenant.
//!
//! The assessment platform alone changes the deliveries of an
//! organisation's tenant, each to what its examination holds, so it changes
//! one whatever it holds now, with [`ANY_TAG`](provatia_kernel_client::ANY_TAG),
//! but where it decides the change on the delivery as it read it.

pub mod descriptions;
pub mod numbering;
pub mod open_attempts;

use provatia_kernel_client::{
    Client, Cursor, Delivery, DeliveryQuery, HttpClient, KernelUrl, RequestError, TestId,
};
use provatia_service::log;
use provatia_service::sealing::SealingKeys;
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};
use thiserror::Error;

use crate::database::organization_transaction;
use crate::id::OrganizationId;
use crate::organizations::{self, CredentialError};

/// How long after a request of the assessment platform began no request to
/// the kernel it made is still at work: more than the 30 seconds
/// [`HttpClient::REQUEST_TIMEOUT`] bounds each, with time for the kernel to
/// finish one whose answer was given up. What such a request may still
/// create is looked for again after it. Chosen, not measured.
pub const SETTLING_TIME: time::Duration = time::Duration::minutes(2);

/// The requests to the kernel one request or piece of work makes at once,
/// where the kernel takes one attempt, item, or entry a request: a room of
/// 30 is served in a few round trips without filling the 32 connections an
/// instance of the kernel holds to its database by default. Chosen, not
/// measured.
pub const REQUESTS_AT_ONCE: usize = 8;

/// The attempts whose results one request to the kernel names at most, as
/// many as it takes.
pub const ATTEMPTS_A_REQUEST: usize = 100;

/// The scores of one attempt that a request to the kernel supplies at most,
/// all taken or none.
pub const SCORES_A_REQUEST: usize = 100;

/// The kernel the assessment platform is a client of. Copies share the
/// HTTP client and its connections.
#[derive(Debug, Clone)]
pub struct Kernel {
    url: KernelUrl,
    http: HttpClient,
}

impl Kernel {
    /// The kernel at `url`.
    #[must_use]
    pub fn new(url: KernelUrl) -> Self {
        Self {
            url,
            // `specs/platform/api-conventions` "Kernel failures".
            http: HttpClient::new().repeating(),
        }
    }

    /// The kernel's base URL.
    #[must_use]
    pub fn url(&self) -> &KernelUrl {
        &self.url
    }

    /// A client of the tenant of `organization`, with its API credential,
    /// stored in the database of `pool` and opened with `key`.
    ///
    /// # Errors
    ///
    /// Returns the database's error, or that the credential stored does
    /// not open with `key` or is not an API credential.
    pub async fn client(
        &self,
        pool: &PgPool,
        key: &SealingKeys,
        organization: OrganizationId,
    ) -> Result<Client, CredentialError> {
        let database = |error| CredentialError::Database(error);
        let mut transaction = organization_transaction(pool, organization)
            .await
            .map_err(database)?;
        let client = self.client_in(&mut transaction, key, organization).await?;
        transaction.commit().await.map_err(database)?;
        Ok(client)
    }

    /// As [`Self::client`], the credential read in `transaction`, which
    /// acts for `organization`.
    ///
    /// # Errors
    ///
    /// As [`Self::client`], but for the transaction's own failures.
    pub async fn client_in(
        &self,
        transaction: &mut PgConnection,
        key: &SealingKeys,
        organization: OrganizationId,
    ) -> Result<Client, CredentialError> {
        let credential = organizations::api_credential(transaction, key, organization).await?;
        Ok(Client::with_http_client(
            self.http.clone(),
            self.url.clone(),
            credential,
        ))
    }
}

/// The deliveries of `test` titled `title`, read with `client`: what the
/// assessment platform creates in the kernel bears a name it finds it by.
///
/// # Errors
///
/// Returns the kernel's refusal, or the failure of a request to it.
pub async fn deliveries_titled(
    client: &Client,
    test: &TestId,
    title: &str,
) -> Result<Vec<Delivery>, RequestError> {
    let mut titled = Vec::new();
    let mut cursor: Option<Cursor> = None;
    loop {
        let page = client
            .list_deliveries(&DeliveryQuery {
                test: Some(test),
                cursor: cursor.as_ref(),
                ..DeliveryQuery::default()
            })
            .await?;
        titled.extend(
            page.data
                .into_iter()
                .filter(|delivery| delivery.title == title),
        );
        cursor = page.next_cursor;
        if cursor.is_none() {
            return Ok(titled);
        }
    }
}

/// Work on an organisation and its tenant in the kernel that failed, as a
/// task repeats it: following its events, or removing what it holds.
#[derive(Debug, Error)]
pub enum TenantError {
    /// The database failed.
    #[error("the database failed")]
    Database(#[from] sqlx::Error),
    /// The organisation's API credential cannot be read.
    #[error("the organisation's API credential cannot be read")]
    Credential(#[from] CredentialError),
    /// The kernel did not answer, or refused.
    #[error("the kernel did not serve a request")]
    Kernel(#[from] RequestError),
    /// No report key of the organisation signs.
    #[error("no report key of the organisation signs")]
    ReportKey(#[source] Box<dyn std::error::Error + Send + Sync>),
}

impl TenantError {
    /// Whether the kernel refused what was asked of it, so that the same
    /// work on another resource may succeed, unlike a failure of the
    /// database or of the kernel itself, or a suspension of the tenant.
    #[must_use]
    pub fn is_refusal(&self) -> bool {
        matches!(self, Self::Kernel(error) if error.is_refusal() && !error.is_suspension())
    }

    /// Whether the kernel refused every request since the operator has
    /// suspended the tenant, so that the work waits until it is reinstated.
    #[must_use]
    pub fn is_suspension(&self) -> bool {
        matches!(self, Self::Kernel(error) if error.is_suspension())
    }
}

/// `done`, the outcome of a background worker's work on one of several
/// resources, unless the kernel refused it: a refusal is logged as `message`,
/// with the resource, `named`, and leaves the worker to go on with the next.
///
/// # Errors
///
/// Returns any other failure, which would fail the work on every resource.
pub(crate) fn unless_refused(
    done: Result<(), TenantError>,
    message: &str,
    named: (&'static str, Value),
) -> Result<(), TenantError> {
    match done {
        Err(error) if error.is_refusal() => {
            log::warning(message, [named, ("error", json!(log::chain(&error)))]);
            Ok(())
        }
        done => done,
    }
}
