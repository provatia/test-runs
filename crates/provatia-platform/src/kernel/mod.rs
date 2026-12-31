//! The kernel as the assessment platform reaches it: its base URL and one HTTP
//! client, with which a client of an organisation's tenant is made, and an
//! organisation with its tenant, as work on both reaches them.
//!
//! The assessment platform alone changes the deliveries of an
//! organisation's tenant, each to what its examination holds, so it changes
//! one whatever it holds now, with [`ANY_TAG`](provatia_kernel_client::ANY_TAG),
//! but where it decides the change on the delivery as it read it.

pub(crate) mod dependence;
pub(crate) mod descriptions;
pub(crate) mod numbering;
pub(crate) mod open_attempts;
mod version_cache;

use std::panic::AssertUnwindSafe;
use std::sync::Arc;

use futures_util::FutureExt;
use provatia_api::fingerprint;
use provatia_kernel_client::{
    AttemptId, AttemptResult, Client, Cursor, Delivery, DeliveryQuery, HttpClient, KernelUrl, Page,
    ProblemCode, RequestError, ScoredItem, SuppliedScore, SupplyScores, TestId,
};
use provatia_service::log;
use provatia_service::sealing::SealingKeys;
use provatia_service::transactions::Transaction;
use serde_json::json;
use sqlx::PgConnection;
use thiserror::Error;
use tokio::sync::OnceCell;

use self::dependence::Dependences;
use self::descriptions::Descriptions;
use crate::database::{Database, organization_transaction};
use crate::id::OrganizationId;
use crate::metrics;
use crate::organizations::{self, CredentialError};
use crate::queue::Kind;
use crate::results::Rules;

/// How long after a request of the assessment platform began no request to
/// the kernel it made is still at work, but for one that carries a package or
/// a file: more than the minute each takes at most with its repeats, with time
/// for the kernel to finish one whose answer was given up. What such a request
/// may still create is looked for again after it. Chosen, not measured.
pub(crate) const SETTLING_TIME: time::Duration = time::Duration::minutes(2);

/// [`SETTLING_TIME`] for the import of a package, which has
/// [`HttpClient::UPLOAD_TIMEOUT`]. Nothing is looked for after a file.
pub(crate) const IMPORT_SETTLING_TIME: time::Duration = time::Duration::minutes(12);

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
const SCORES_A_REQUEST: usize = 100;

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
/// the API credentials it presents, and what the instance keeps of the content
/// it has given. Copies share these, the HTTP client, and its connections.
#[derive(Debug, Clone)]
pub struct Kernel {
    url: KernelUrl,
    http: HttpClient,
    keys: SealingKeys,
    pub(crate) descriptions: Arc<Descriptions>,
    dependences: Arc<Dependences>,
}

impl Kernel {
    /// The kernel at `url`, to which each organisation's API credential,
    /// sealed under one of `keys`, is presented.
    #[must_use]
    pub fn new(url: KernelUrl, keys: SealingKeys) -> Self {
        Self {
            url,
            // `specs/platform/api-conventions` "Requests the kernel is too
            // busy for" and "Kernel's answer lost on its way".
            http: HttpClient::new().repeating(),
            keys,
            descriptions: Arc::default(),
            dependences: Arc::default(),
        }
    }

    /// Where the rules of the tests of `organization` are read, whose tenant
    /// `client` asks.
    pub(crate) fn rules<'r>(
        &'r self,
        client: &'r Client,
        organization: OrganizationId,
    ) -> Rules<'r> {
        Rules {
            client,
            organization,
            kept: &self.dependences,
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

    /// The descriptions of content that the instance keeps.
    pub(crate) fn descriptions(&self) -> &Descriptions {
        &self.kernel.descriptions
    }

    /// Where the rules of the organisation's tests are read, as its results are.
    pub(crate) async fn rules(&self) -> Result<Rules<'_>, TenantError> {
        let client = self.client().await?;
        Ok(self.kernel.rules(client, self.organization))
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
    /// refuses it, or fails, is logged by its identifier, `named`, counted as a
    /// failure of its kind, and left for the next run, so that it keeps no other
    /// from its turn.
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
                Err(error) if error.is_of_one_resource() => {
                    metrics::record_queue_failure(kind.name());
                    log::warning(
                        "the kernel did not do the work due on a resource",
                        [
                            ("organization", json!(self.organization)),
                            ("kind", json!(kind)),
                            ("resource", json!(named(&one))),
                            ("error", json!(log::chain(&error))),
                        ],
                    );
                }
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
    let mut titled = every_page(|cursor| async move {
        let query = DeliveryQuery {
            test: Some(test),
            cursor: cursor.as_ref(),
            ..DeliveryQuery::default()
        };
        client.list_deliveries(&query).await
    })
    .await?;
    titled.retain(|delivery| delivery.title == title);
    Ok(titled)
}

/// The resources of every page of a list of the kernel, of which `read` gives
/// the first page, or the one after a cursor.
pub(crate) async fn every_page<T, Read>(
    read: impl Fn(Option<Cursor>) -> Read,
) -> Result<Vec<T>, RequestError>
where
    Read: Future<Output = Result<Page<T>, RequestError>>,
{
    let mut resources = Vec::new();
    let mut cursor = None;
    loop {
        let page = read(cursor).await?;
        resources.extend(page.data);
        cursor = page.next_cursor;
        if cursor.is_none() {
            return Ok(resources);
        }
    }
}

/// `values`, or `None` where there are none: a request to the kernel leaves out
/// what it says nothing of.
pub(crate) fn unless_empty<T, C>(values: impl IntoIterator<Item = T>) -> Option<C>
where
    C: FromIterator<T>,
{
    let mut values = values.into_iter().peekable();
    values.peek().is_some().then(|| values.collect())
}

/// What the kernel answered, or `None` when it does not hold what it was asked
/// for, as after an erasure or a deletion.
pub(crate) fn if_held<T>(answered: Result<T, RequestError>) -> Result<Option<T>, RequestError> {
    match answered {
        Ok(held) => Ok(Some(held)),
        Err(error) if error.is_refused_with(&ProblemCode::NotFound) => Ok(None),
        Err(error) => Err(error),
    }
}

/// Has the kernel take `scores` of the completed `attempt`, given by the scorer
/// `by`, who may say `why`, and returns the result that they leave; `None`
/// where `scores` are none, and of an attempt that the kernel has erased. The
/// key of each request is drawn from what it says and from `cause`, what the
/// scores follow from: a request sent twice, as after a lost answer, adds one
/// revision. Scores computed from the result are taken on the revision of the
/// entity tag `read` alone, so that one that arrives late replaces none
/// computed since.
///
/// # Errors
///
/// Returns the kernel's refusal, `precondition_failed` where the result has
/// another revision than `read`, or the failure of a request to it.
pub(crate) async fn supply_scores(
    client: &Client,
    attempt: &AttemptId,
    cause: &[u8],
    (by, why): (&str, Option<&str>),
    scores: &[SuppliedScore],
    read: Option<&str>,
) -> Result<Option<AttemptResult<Vec<ScoredItem>>>, RequestError> {
    let mut result: Option<AttemptResult<_>> = None;
    for scores in scores.chunks(SCORES_A_REQUEST) {
        let supplied = SupplyScores {
            scorer: by.to_owned(),
            explanation: why.map(str::to_owned),
            scores: scores.to_vec(),
        };
        let written = serde_json::to_vec(&supplied).expect("scores are written as JSON");
        let parts = [attempt.as_str().as_bytes(), cause, &written];
        let key = base16ct::lower::encode_string(&fingerprint("supply scores", &parts));
        let on = match (read, &result) {
            (Some(_), Some(revised)) => Some(revised.etag.clone()),
            (read, _) => read.map(str::to_owned),
        };
        result = if_held(match on {
            Some(tag) => (client.supply_external_scores_on(attempt, &supplied, &key, &tag)).await,
            None => (client.supply_external_scores(attempt, &supplied, &key)).await,
        })?;
        if result.is_none() {
            break;
        }
    }
    Ok(result)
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
    /// Whether the kernel refused what was asked of one resource, or failed on
    /// it, so that the same work on another may succeed, unlike a failure of the
    /// database or of the kernel itself, or a suspension of the tenant.
    pub(crate) fn is_of_one_resource(&self) -> bool {
        matches!(self, Self::Kernel(error) if error.is_of_one_request() && !error.is_suspension())
    }

    /// Whether the kernel refused every request since the operator has
    /// suspended the tenant, so that the work waits until it is reinstated.
    pub(crate) fn is_suspension(&self) -> bool {
        matches!(self, Self::Kernel(error) if error.is_suspension())
    }
}

/// Carries out `work`, which a task repeats until it succeeds, and returns why
/// it failed, in the words of the log, or `None` in place of a cause when the
/// kernel refused it since the organisation is suspended. A panic is a failure.
pub(crate) async fn with_cause<T>(
    work: impl Future<Output = Result<T, TenantError>>,
) -> Result<T, Option<String>> {
    match AssertUnwindSafe(work).catch_unwind().await {
        Ok(Ok(done)) => Ok(done),
        Ok(Err(error)) if error.is_suspension() => Err(None),
        Ok(Err(error)) => Err(Some(log::chain(&error))),
        // The panic has printed why.
        Err(_) => Err(Some("it ended in a panic".to_owned())),
    }
}

#[cfg(test)]
mod tests {
    use std::future::poll_fn;

    use super::*;

    #[tokio::test]
    async fn work_that_panics_fails_as_any_other() {
        let work = poll_fn(|_| panic!("a defect"));

        let cause = with_cause::<()>(work).await.expect_err("the work panics");

        assert_eq!(cause.as_deref(), Some("it ended in a panic"));
    }

    #[tokio::test]
    async fn a_list_is_read_to_its_last_page() {
        let read = every_page(|cursor| async move {
            let (resource, next) = match cursor.as_ref().map(Cursor::as_str) {
                None => ("first", Some("after-first")),
                Some("after-first") => ("second", None),
                Some(other) => panic!("no page gave the cursor {other}"),
            };
            Ok(Page {
                data: vec![resource],
                next_cursor: next.map(|next| Cursor::from(next.to_owned())),
            })
        });
        assert_eq!(read.await.expect("every page"), ["first", "second"]);
    }
}
