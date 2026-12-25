//! A `provatia-kernel serve` process beside a stand-in OpenTelemetry collector,
//! which records every OTLP/HTTP export it receives.

use std::sync::Arc;

use opentelemetry_proto::tonic::metrics::v1::metric::Data;
use provatia_kernel::configuration::{self, DatabaseName};
use provatia_service_testing::StandIn;
use reqwest::{StatusCode, Url};
use sqlx::PgPool;
use tokio::net::TcpListener;

use super::installation::KernelProcess;
use super::{Installation, TenantClient};

/// The media type of an OTLP/HTTP export's answer, which the stand-in
/// collector answers with.
const COLLECTOR_MEDIA_TYPE: &str = "application/x-protobuf";

/// A kernel process beside a stand-in collector, and a client of a tenant of
/// its installation.
pub(crate) struct ObservedKernel {
    /// The client authenticated as the tenant, which tasks the test spawns
    /// share.
    pub(crate) client: Arc<TenantClient>,
    /// The stand-in collector.
    pub(crate) collector: StandIn,
    // Declared before the installation, so that the process stops before
    // the databases are dropped.
    kernel: KernelProcess,
    installation: Installation,
    /// The variables the kernel was started with.
    variables: Vec<(String, String)>,
}

impl ObservedKernel {
    /// Starts a kernel with the collector's URL in the variable `endpoint`,
    /// and issues a credential with `scopes` to a new tenant.
    pub(crate) async fn start(endpoint: &str, scopes: &[&str]) -> Self {
        let collector = StandIn::start(StatusCode::OK, COLLECTOR_MEDIA_TYPE, Vec::new()).await;
        let url = collector.url().to_string();
        let installation = Installation::new().await;
        Self::beside(collector, installation, &[(endpoint, &url)], scopes).await
    }

    /// Starts a kernel that exports to the collector every second, configured
    /// with `variables` too, and issues a credential with `scopes` to a new
    /// tenant.
    pub(crate) async fn exporting_every_second(
        scopes: &[&str],
        variables: &[(&str, &str)],
    ) -> Self {
        Self::exporting_every_second_of(Installation::new().await, scopes, variables).await
    }

    /// [`Self::exporting_every_second`], of `installation`.
    pub(crate) async fn exporting_every_second_of(
        installation: Installation,
        scopes: &[&str],
        variables: &[(&str, &str)],
    ) -> Self {
        let collector = StandIn::start(StatusCode::OK, COLLECTOR_MEDIA_TYPE, Vec::new()).await;
        let url = collector.url().to_string();
        let mut configured = vec![
            (configuration::OTLP_ENDPOINT, url.as_str()),
            ("OTEL_METRIC_EXPORT_INTERVAL", "1000"),
        ];
        configured.extend_from_slice(variables);
        Self::beside(collector, installation, &configured, scopes).await
    }

    /// Starts a kernel that is told of no collector, beside a collector on
    /// `listener`, and issues a credential with `scopes` to a new tenant.
    pub(crate) async fn start_unconfigured(listener: TcpListener, scopes: &[&str]) -> Self {
        let collector = StandIn::serve(listener, StatusCode::OK, COLLECTOR_MEDIA_TYPE, Vec::new())
            .await
            .expect("the collector serves its listener");
        Self::beside(collector, Installation::new().await, &[], scopes).await
    }

    /// The base URL of the kernel's API.
    pub(crate) fn url(&self) -> &Url {
        &self.kernel.url
    }

    /// Runs the kernel's command line with `arguments` on the installation's
    /// databases, returning its standard output.
    pub(crate) fn run(&self, arguments: &[&str]) -> String {
        self.installation.run(arguments)
    }

    /// A pool of connections to the database `main`, as the test server's
    /// user, whom row-level security does not limit.
    pub(crate) fn database(&self) -> PgPool {
        self.installation.pool(&DatabaseName::main())
    }

    /// The data of the metric `name` in every metric export the collector
    /// has received, in the order received.
    pub(crate) fn metric_data(&self, name: &str) -> Vec<Data> {
        provatia_service_testing::metric_data(&self.collector, name)
    }

    /// Whether `text` is registered as what the kernel's records may not
    /// hold, which stopping it scans them for.
    pub(crate) fn registers(&self, text: &str) -> bool {
        self.kernel.registers(text)
    }

    /// Interrupts the kernel, waits for it to exit, and returns every line
    /// of its standard output, failing if a line or an export the collector
    /// received holds what it may not.
    pub(crate) async fn stop(&mut self) -> Vec<String> {
        let lines = self.kernel.stop().await;
        let exports: Vec<_> = ["/v1/traces", "/v1/metrics"]
            .into_iter()
            .flat_map(|path| self.collector.bodies(path))
            .collect();
        self.kernel
            .assert_undisclosed(&exports.iter().map(AsRef::as_ref).collect::<Vec<_>>());
        lines
    }

    /// Starts another instance of the kernel's installation, configured as
    /// the kernel is, and so exporting to the same collector.
    pub(crate) async fn spawn_another(&self) -> KernelProcess {
        let variables: Vec<(&str, &str)> = self
            .variables
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        self.installation.spawn(&variables).await
    }

    /// Starts a kernel of `installation` configured with `variables` beside
    /// `collector`, and issues a credential with `scopes` to a new tenant.
    async fn beside(
        collector: StandIn,
        installation: Installation,
        variables: &[(&str, &str)],
        scopes: &[&str],
    ) -> Self {
        let credential = installation.credential(scopes);
        let kernel = installation.spawn(variables).await;
        Self {
            client: Arc::new(TenantClient::new(&kernel.url, credential).await),
            collector,
            kernel,
            installation,
            variables: variables
                .iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                .collect(),
        }
    }
}
