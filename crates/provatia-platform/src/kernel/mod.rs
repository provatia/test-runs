//! The kernel as the assessment platform reaches it: its base URL and one HTTP
//! client, with which a client of an organisation's tenant is made, and an
//! organisation with its tenant, as work on both reaches them.
//!
//! The assessment platform alone changes the deliveries of an
//! organisation's tenant, each to what its examination holds, so it changes
//! one whatever it holds now, with [`ANY_TAG`](provatia_kernel_client::ANY_TAG),
//! but where it decides the change on the delivery as it read it.

pub(crate) mod descriptions;
pub(crate) mod numbering;
pub(crate) mod open_attempts;

use provatia_kernel_client::{
    Client, Cursor, Delivery, DeliveryQuery, HttpClient, KernelUrl, RequestError, TestId,
};
use provatia_service::log;
use provatia_service::sealing::SealingKeys;
use provatia_service::transactions::Transaction;
use serde_json::json;
use sqlx::PgConnection;
use thiserror::Error;
use tokio::sync::OnceCell;

use crate::database::{Database, organization_transaction};
use crate::id::OrganizationId;
use crate::organizations::{self, CredentialError};
use crate::queue::Kind;

/// How long after a request of the assessment platform began no request to
/// the kernel it made is still at work: more than the 30 seconds
/// [`HttpClient::REQUEST_TIMEOUT`] bounds each, with time for the kernel to
/// finish one whose answer was given up. What such a request may still
/// create is looked for again after it. Chosen, not measured.
pub(crate) const SETTLING_TIME: time::Duration = time::Duration::minutes(2);

/// The requests to the kernel one request or piece of work makes at once,
/// where the kernel takes one attempt, item, or entry a request: a room of
/// 30 is served in a few round trips without filling the 32 connections an
/// instance of the kernel holds to its database by default. Chosen, not
/// measured.
pub(crate) const REQUESTS_AT_ONCE: usize = 8;

/// The attempts whose results one request to the kernel names at most, as
/// many as it takes.
pub(crate) const ATTEMPTS_A_REQUEST: usize = 100;

/// The scores of one attempt that a request to the kernel supplies at most,
/// all taken or none.
pub(crate) const SCORES_A_REQUEST: usize = 100;

/// An identifier that the kernel gave out, or none, as a `text` holds it.
#[derive(Debug, sqlx::Type)]
#[sqlx(transparent)]
pub(crate) struct HeldIdentifier(Option<String>);

impl<I: From<String>> From<HeldIdentifier> for Option<I> {
    fn from(HeldIdentifier(held): HeldIdentifier) -> Self {
        held.map(I::from)
    }
}

/// The kernel the assessment platform is a client of, with the keys that open
/// the API credentials it presents. Copies share the HTTP client and its
/// connections.
#[derive(Debug, Clone)]
pub struct Kernel {
    url: KernelUrl,
    http: HttpClient,
    keys: SealingKeys,
}

impl Kernel {
    /// The kernel at `url`, to which each organisation's API credential,
    /// sealed under one of `keys`, is presented.
    #[must_use]
    pub fn new(url: KernelUrl, keys: SealingKeys) -> Self {
        Self {
            url,
            // `specs/platform/api-conventions` "Kernel failures".
            http: HttpClient::new().repeating(),
            keys,
        }
    }

    /// The kernel's base URL.
    pub(crate) fn url(&self) -> &KernelUrl {
        &self.url
    }

    /// A client of the tenant of `organization`, which `transaction` acts for,
    /// with its API credential, read there.
    ///
    /// # Errors
    ///
    /// Returns the database's error, or that the credential stored does not
    /// open or is not an API credential.
    pub(crate) async fn client_in(
        &self,
        transaction: &mut PgConnection,
        organization: OrganizationId,
    ) -> Result<Client, CredentialError> {
        let credential =
            organizations::api_credential(transaction, &self.keys, organization).await?;
        Ok(Client::with_http_client(
            self.http.clone(),
            self.url.clone(),
            credential,
        ))
    }
}

/// An organisation as work on it reaches it: its rows in the database, and its
/// tenant in the kernel, so that no work takes the one of an organisation and
/// the other of another.
#[derive(Debug)]
pub struct Tenant {
    pub(crate) database: Database,
    pub(crate) organization: OrganizationId,
    kernel: Kernel,
    client: OnceCell<Client>,
}

impl Tenant {
    /// The organisation `organization` of `database`, whose tenant `kernel`
    /// holds.
    #[must_use]
    pub fn new(database: Database, kernel: Kernel, organization: OrganizationId) -> Self {
        Self {
            database,
            organization,
            kernel,
            client: OnceCell::new(),
        }
    }

    /// The keys the organisation's secrets are sealed under.
    pub(crate) const fn keys(&self) -> &SealingKeys {
        &self.kernel.keys
    }

    /// A transaction that acts for the organisation.
    pub(crate) async fn begin(&self) -> Result<Transaction, sqlx::Error> {
        organization_transaction(self.database.pool(), self.organization).await
    }

    /// What `load` reads in a transaction of its own.
    pub(crate) async fn read<T>(
        &self,
        load: impl AsyncFnOnce(&mut PgConnection) -> Result<T, sqlx::Error>,
    ) -> Result<T, sqlx::Error> {
        let mut transaction = self.begin().await?;
        let read = load(&mut transaction).await?;
        transaction.commit().await?;
        Ok(read)
    }

    /// A client of the tenant, whose API credential the first call reads, in a
    /// transaction of its own.
    ///
    /// # Errors
    ///
    /// As [`Kernel::client_in`].
    pub(crate) async fn client(&self) -> Result<&Client, CredentialError> {
        if let Some(client) = self.client.get() {
            return Ok(client);
        }
        let mut transaction = self.begin().await?;
        let client = self.client_in(&mut transaction).await?;
        transaction.commit().await?;
        Ok(client)
    }

    /// As [`Self::client`], the credential read in `transaction`, which acts
    /// for the organisation, so that a request that reads there anyway opens
    /// no other for it.
    ///
    /// # Errors
    ///
    /// As [`Kernel::client_in`].
    pub(crate) async fn client_in(
        &self,
        transaction: &mut PgConnection,
    ) -> Result<&Client, CredentialError> {
        self.client
            .get_or_try_init(|| self.kernel.client_in(transaction, self.organization))
            .await
    }

    /// Does `act`, the work `kind`, on each of `due`. One on which the kernel
    /// refuses it is logged by its identifier, `named`, and left for the next
    /// run, so that it keeps no other from its turn.
    ///
    /// # Errors
    ///
    /// Returns the failure of the database, of the credential, or of the
    /// kernel itself, which would fail the work on every one.
    pub(crate) async fn each<T>(
        &self,
        kind: Kind,
        due: impl IntoIterator<Item = T>,
        named: impl Fn(&T) -> String,
        act: impl AsyncFn(&Self, &T) -> Result<(), TenantError>,
    ) -> Result<(), TenantError> {
        for one in due {
            match act(self, &one).await {
                Err(error) if error.is_refusal() => log::warning(
                    "the kernel refused due work, which the next run tries again",
                    [
                        ("organization", json!(self.organization)),
                        ("kind", json!(kind)),
                        ("resource", json!(named(&one))),
                        ("error", json!(log::chain(&error))),
                    ],
                ),
                done => done?,
            }
        }
        Ok(())
    }
}

/// The deliveries of `test` titled `title`, read with `client`: what the
/// assessment platform creates in the kernel bears a name it finds it by.
pub(crate) async fn deliveries_titled(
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
    pub(crate) fn is_refusal(&self) -> bool {
        matches!(self, Self::Kernel(error) if error.is_refusal() && !error.is_suspension())
    }

    /// Whether the kernel refused every request since the operator has
    /// suspended the tenant, so that the work waits until it is reinstated.
    pub(crate) fn is_suspension(&self) -> bool {
        matches!(self, Self::Kernel(error) if error.is_suspension())
    }
}
