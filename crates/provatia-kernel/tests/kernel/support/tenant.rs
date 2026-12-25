//! A tenant of a new installation that the test serves, with a client
//! authenticated as it.

use std::time::Duration;

use provatia_kernel::configuration::{self, DatabaseName};
use provatia_service_testing::{LocalServer, LoggedStatement, StatementLog};
use sqlx::PgPool;

use super::object_requests::ObjectRequests;
use super::statements::in_tenant_transactions;
use super::{Backend, Installation, OperatorClient, TenantClient};

/// A tenant of a served installation of its own, and a client of the
/// installation's API with an API credential of the tenant.
pub(crate) struct Tenant {
    /// The client authenticated as the tenant.
    pub(crate) client: TenantClient,
    // Declared before the installation, so that the server stops before
    // the databases are dropped.
    server: LocalServer,
    installation: Installation,
    /// Where the server's log stood when the tenant began logging its
    /// statements, if it logs them.
    statements: Option<StatementLog>,
    /// The requests its kernel sends the object store, if it counts them.
    object_requests: Option<ObjectRequests>,
}

impl Tenant {
    /// Serves a new installation and issues a credential with `scopes` to a
    /// new tenant.
    pub(crate) async fn new(scopes: &[&str]) -> Self {
        let installation = Installation::new().await;
        let server = installation.serve().await;
        Self::serving(installation, server, scopes).await
    }

    /// [`Self::new`], with the installation storing on `backend`.
    pub(crate) async fn on_backend(backend: Backend, scopes: &[&str]) -> Self {
        let installation = Installation::on_backend(backend).await;
        let server = installation.serve().await;
        Self::serving(installation, server, scopes).await
    }

    /// [`Self::new`], of an [`Installation::with_clock_off`] by `shift`.
    pub(crate) async fn with_clock_off(scopes: &[&str], shift: &str) -> Self {
        let installation = Installation::with_clock_off(shift).await;
        let server = installation.serve().await;
        Self::serving(installation, server, scopes).await
    }

    /// [`Self::new`], with the kernel configured by `variables` besides the
    /// installation's own.
    pub(crate) async fn with_variables(scopes: &[&str], variables: &[(&str, &str)]) -> Self {
        let installation = Installation::new().await;
        let server = installation.serve_with(variables).await;
        Self::serving(installation, server, scopes).await
    }

    /// [`Self::new`], with asset URLs valid for windows of `window`.
    pub(crate) async fn with_asset_url_window(scopes: &[&str], window: Duration) -> Self {
        let installation = Installation::new().await;
        let server = installation.serve_with_asset_url_window(window).await;
        Self::serving(installation, server, scopes).await
    }

    /// [`Self::new`], with every statement of the kernel's sessions on
    /// `main` logged.
    pub(crate) async fn logging_statements(scopes: &[&str]) -> Self {
        Self::logging_statements_with_variables(scopes, &[]).await
    }

    /// [`Self::logging_statements`], with the plan of each statement logged
    /// once it has run, from which [`pages_read`] counts.
    ///
    /// [`pages_read`]: super::statements::pages_read
    pub(crate) async fn logging_plans(scopes: &[&str]) -> Self {
        let installation = Installation::new().await;
        let database = installation.database(&DatabaseName::main());
        let log = StatementLog::start(database).await;
        for (setting, value) in [
            ("session_preload_libraries", "auto_explain"),
            ("auto_explain.log_min_duration", "0"),
            ("auto_explain.log_analyze", "on"),
            ("auto_explain.log_buffers", "on"),
            ("auto_explain.log_timing", "off"),
            ("auto_explain.log_format", "json"),
        ] {
            // The name, the settings, and their values are fixed text.
            sqlx::query(sqlx::AssertSqlSafe(format!(
                "ALTER DATABASE {} SET {setting} = '{value}'",
                database.name()
            )))
            .execute(&mut database.connect_to_server().await)
            .await
            .expect("the plans are logged");
        }
        // The first statement of a kind on a connection reads the system
        // tables too, so every request takes the one connection.
        let server = installation
            .serve_with(&[(configuration::DATABASE_POOL_SIZE, "1")])
            .await;
        Self {
            statements: Some(log),
            ..Self::serving(installation, server, scopes).await
        }
    }

    /// [`Self::logging_statements`], with the kernel configured by
    /// `variables` besides the installation's own.
    pub(crate) async fn logging_statements_with_variables(
        scopes: &[&str],
        variables: &[(&str, &str)],
    ) -> Self {
        let installation = Installation::new().await;
        let log = StatementLog::start(installation.database(&DatabaseName::main())).await;
        let server = installation.serve_with(variables).await;
        Self {
            statements: Some(log),
            ..Self::serving(installation, server, scopes).await
        }
    }

    /// [`Self::logging_statements`], with the requests of the kernel to the
    /// object store, a bucket, counted as well.
    pub(crate) async fn counting_object_requests(scopes: &[&str]) -> Self {
        let installation = Installation::on_backend(Backend::S3).await;
        let log = StatementLog::start(installation.database(&DatabaseName::main())).await;
        let requests = ObjectRequests::start().await;
        let endpoint = [(configuration::S3_ENDPOINT, requests.endpoint())];
        let server = installation.serve_with(&endpoint).await;
        // It lists the objects, which no request of a test may count.
        installation
            .first_run_ended("object_store_collection")
            .await;
        Self {
            statements: Some(log),
            object_requests: Some(requests),
            ..Self::serving(installation, server, scopes).await
        }
    }

    /// What `operation` returns, and the method and path of each request
    /// the kernel sent the object store while it ran, after
    /// [`Self::counting_object_requests`].
    pub(crate) async fn object_requests_of<T>(
        &self,
        operation: impl Future<Output = T>,
    ) -> (T, Vec<String>) {
        self.object_requests
            .as_ref()
            .expect("the tenant counts them, as Tenant::counting_object_requests makes it")
            .of(operation)
            .await
    }

    /// The objects of the installation's object store, as
    /// [`Installation::stored_objects`] lists them.
    pub(crate) async fn stored_objects(&self) -> Vec<String> {
        self.installation.stored_objects().await
    }

    /// Stores an object no row names, as [`Installation::store_object`]
    /// does.
    pub(crate) async fn store_object(&self, key: &str, bytes: &[u8]) {
        self.installation.store_object(key, bytes).await;
    }

    /// Removes an object, as [`Installation::delete_object`] does.
    pub(crate) async fn delete_object(&self, key: &str) {
        self.installation.delete_object(key).await;
    }

    /// Serves the tenant's installation a second time, as a second kernel
    /// instance whose workers process the same queues, until the returned
    /// server is dropped.
    pub(crate) async fn serve_again(&self) -> LocalServer {
        self.installation.serve().await
    }

    /// The statements logged on `main` once `ready` holds for them, after
    /// [`Self::logging_statements`].
    pub(crate) async fn statements_once(
        &self,
        ready: impl Fn(&[LoggedStatement]) -> bool,
    ) -> Vec<LoggedStatement> {
        let log = self
            .statements
            .as_ref()
            .expect("the tenant logs its statements, as Tenant::logging_statements makes it");
        log.statements_once(self.installation.database(&DatabaseName::main()), ready)
            .await
    }

    /// What `operation` returns, and the statements that transactions
    /// acting for a tenant sent to `main` while it ran, after
    /// [`Self::logging_statements`].
    pub(crate) async fn statements_of<T>(
        &self,
        operation: impl Future<Output = T>,
    ) -> (T, Vec<LoggedStatement>) {
        let log = self
            .statements
            .as_ref()
            .expect("the tenant logs its statements, as Tenant::logging_statements makes it");
        let (returned, statements) = log
            .statements_of(self.installation.database(&DatabaseName::main()), operation)
            .await;
        (returned, in_tenant_transactions(statements))
    }

    /// A client of the operator endpoints of the tenant's installation.
    pub(crate) async fn operator(&self) -> OperatorClient {
        OperatorClient::new(self.server.url()).await
    }

    /// A client of the tenant, authenticated with another credential, of
    /// `scopes`.
    pub(crate) async fn client_with(&self, scopes: &[&str]) -> TenantClient {
        let credential = self
            .installation
            .issue_another_credential(self.client.tenant(), scopes);
        TenantClient::new(self.server.url(), credential).await
    }

    /// A client of another tenant of the installation, authenticated with a
    /// credential of `scopes`.
    pub(crate) async fn other_tenant(&self, scopes: &[&str]) -> TenantClient {
        let tenant = self.installation.create_tenant(&DatabaseName::main());
        let credential = self.installation.issue_credential(&tenant, scopes);
        TenantClient::new(self.server.url(), credential).await
    }

    /// The tenant's installation, on which the kernel's commands run.
    pub(crate) fn installation(&self) -> &Installation {
        &self.installation
    }

    /// A connection pool to the tenant's database, as the test server's
    /// user, whom row-level security does not limit.
    pub(crate) fn database(&self) -> PgPool {
        self.installation.pool(&DatabaseName::main())
    }

    /// A tenant of `installation`, served by `server`, with a credential of
    /// `scopes`.
    async fn serving(installation: Installation, server: LocalServer, scopes: &[&str]) -> Self {
        let credential = installation.credential(scopes);
        Self {
            client: TenantClient::new(server.url(), credential).await,
            server,
            installation,
            statements: None,
            object_requests: None,
        }
    }
}
