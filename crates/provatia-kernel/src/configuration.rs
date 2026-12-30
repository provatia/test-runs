//! The kernel's configuration, read from `PROVATIA_*` environment variables;
//! once telemetry export is on, the OpenTelemetry SDK also reads its own.
//! `docs/installing.md#configuration` lists every variable.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};

use provatia_service::sealing::SealingKeys;
use provatia_service::secret_key::SecretKeyVariables;
use provatia_service::{ConfigurationError, Configured, DatabaseUrl, Variables};

/// The prefix of every variable the kernel reads.
const PREFIX: &str = "PROVATIA_";
/// The variable naming the database.
pub const DATABASE_URL: &str = "PROVATIA_DATABASE_URL";
/// The variable naming the address the HTTP API listens on.
pub const LISTEN_ADDRESS: &str = "PROVATIA_LISTEN_ADDRESS";
/// The variable naming the object store that holds binary content.
pub const OBJECT_STORE_URL: &str = "PROVATIA_OBJECT_STORE_URL";
/// The variable naming the S3-compatible service of an `s3://` object
/// store.
pub const S3_ENDPOINT: &str = "PROVATIA_S3_ENDPOINT";
/// The variable naming the region requests to the S3-compatible service are
/// signed for.
const S3_REGION: &str = "PROVATIA_S3_REGION";
/// The variable holding the access key identifier of the S3-compatible
/// service.
pub const S3_ACCESS_KEY_ID: &str = "PROVATIA_S3_ACCESS_KEY_ID";
/// The variable holding the secret access key of the S3-compatible service.
pub const S3_SECRET_ACCESS_KEY: &str = "PROVATIA_S3_SECRET_ACCESS_KEY";
/// The variable setting how many connections each instance keeps to the
/// database.
pub const DATABASE_POOL_SIZE: &str = "PROVATIA_DATABASE_POOL_SIZE";
/// The variable naming the OpenTelemetry collector that metrics and traces
/// are exported to.
pub const OTLP_ENDPOINT: &str = "PROVATIA_OTLP_ENDPOINT";
/// The variable allowing CAT engines and token endpoints at insecure and
/// internal addresses.
pub const ALLOW_INSECURE_CAT_ENGINES: &str = "PROVATIA_ALLOW_INSECURE_CAT_ENGINES";
/// The variable holding the key CAT engine credentials are sealed with.
pub const CAT_CREDENTIAL_KEY: &str = "PROVATIA_CAT_CREDENTIAL_KEY";
/// The variable holding a second key, whose sealed CAT engine credentials
/// are read while one key takes the place of another.
pub const SECOND_CAT_CREDENTIAL_KEY: &str = "PROVATIA_SECOND_CAT_CREDENTIAL_KEY";
/// The variables of the keys.
pub const CAT_CREDENTIAL_KEYS: SecretKeyVariables = SecretKeyVariables {
    first: CAT_CREDENTIAL_KEY,
    second: SECOND_CAT_CREDENTIAL_KEY,
};

/// The address the HTTP API listens on unless configured otherwise: port
/// 8080 of every interface.
const DEFAULT_LISTEN_ADDRESS: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 8080);
/// The connections an instance keeps to the database for requests unless
/// configured otherwise: as many as `performance/` measures the budgets of
/// `specs/kernel/performance` with. Each counts against `max_connections` of
/// the server (`docs/installing.md#databases`).
pub(crate) const DEFAULT_DATABASE_POOL_SIZE: u32 = 32;

/// The configuration of `serve`, which uses every variable.
#[derive(Debug)]
pub struct Configuration {
    /// The database.
    pub database_url: DatabaseUrl,
    /// The maximum number of connections the instance keeps to the
    /// database.
    pub database_pool_size: u32,
    /// The address the HTTP API listens on.
    pub listen_address: SocketAddr,
    /// The object store that holds binary content.
    pub object_store: ObjectStore,
    /// The base URL of the OpenTelemetry collector, without a trailing `/`;
    /// nothing is exported when it is `None`.
    pub otlp_endpoint: Option<String>,
    /// Whether CAT engines and their token endpoints may be called at
    /// insecure and internal addresses.
    pub(crate) allow_insecure_cat_engines: bool,
    /// The keys CAT engine credentials are sealed with; without one, no
    /// delivery that needs them is created.
    pub cat_credential_keys: Option<SealingKeys>,
}

impl Configured for Configuration {
    const PREFIX: &'static str = PREFIX;

    fn from_variables(variables: &Variables) -> Result<Self, ConfigurationError> {
        Ok(Self {
            database_url: variables.postgres_url(DATABASE_URL)?,
            database_pool_size: database_pool_size(variables.value(DATABASE_POOL_SIZE))?,
            object_store: object_store(variables)?,
            listen_address: variables.listen_address(LISTEN_ADDRESS, DEFAULT_LISTEN_ADDRESS)?,
            otlp_endpoint: variables.otlp_endpoint(OTLP_ENDPOINT)?,
            allow_insecure_cat_engines: allow_insecure_cat_engines(
                variables.value(ALLOW_INSECURE_CAT_ENGINES),
            )?,
            cat_credential_keys: CAT_CREDENTIAL_KEYS.read_if_set(variables)?,
        })
    }
}

/// The configuration of `tenant delete`, which uses the database and the object
/// store.
#[derive(Debug)]
pub struct StoresConfiguration {
    /// The database.
    pub database_url: DatabaseUrl,
    /// The object store that holds binary content.
    pub object_store: ObjectStore,
}

impl Configured for StoresConfiguration {
    const PREFIX: &'static str = PREFIX;

    fn from_variables(variables: &Variables) -> Result<Self, ConfigurationError> {
        Ok(Self {
            database_url: variables.postgres_url(DATABASE_URL)?,
            object_store: object_store(variables)?,
        })
    }
}

/// The configuration of `replace-key` and `replace-lost-key`, which use the
/// database and the keys of CAT engine credentials.
#[derive(Debug)]
pub struct KeyConfiguration {
    /// The database.
    pub database_url: DatabaseUrl,
    /// The keys CAT engine credentials are sealed with.
    pub cat_credential_keys: SealingKeys,
}

impl Configured for KeyConfiguration {
    const PREFIX: &'static str = PREFIX;

    fn from_variables(variables: &Variables) -> Result<Self, ConfigurationError> {
        Ok(Self {
            database_url: variables.postgres_url(DATABASE_URL)?,
            cat_credential_keys: CAT_CREDENTIAL_KEYS.read(variables)?,
        })
    }
}

/// The configuration of `migrate`, `credential`, and the other commands of
/// `tenant`, which use the database alone.
#[derive(Debug)]
pub struct DatabaseConfiguration {
    /// The database.
    pub url: DatabaseUrl,
}

impl Configured for DatabaseConfiguration {
    const PREFIX: &'static str = PREFIX;

    fn from_variables(variables: &Variables) -> Result<Self, ConfigurationError> {
        Ok(Self {
            url: variables.postgres_url(DATABASE_URL)?,
        })
    }
}

/// Where binary content is stored.
#[derive(Debug, PartialEq, Eq)]
pub enum ObjectStore {
    /// A directory of the local filesystem, by its absolute path.
    Filesystem(PathBuf),
    /// A bucket of an S3-compatible service.
    S3(S3Bucket),
}

/// A bucket of an S3-compatible service, and how to reach it.
#[derive(PartialEq, Eq)]
pub struct S3Bucket {
    /// The bucket's name.
    pub(crate) bucket: String,
    /// The `http://` or `https://` base URL of the service.
    pub(crate) endpoint: String,
    /// The region requests are signed for, when configured.
    pub(crate) region: Option<String>,
    pub(crate) access_key_id: String,
    pub(crate) secret_access_key: String,
}

impl fmt::Debug for S3Bucket {
    /// Names the bucket and the service without the secret access key.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("S3Bucket")
            .field("bucket", &self.bucket)
            .field("endpoint", &self.endpoint)
            .field("region", &self.region)
            .finish_non_exhaustive()
    }
}

fn database_pool_size(size: Option<&str>) -> Result<u32, ConfigurationError> {
    let Some(size) = size else {
        return Ok(DEFAULT_DATABASE_POOL_SIZE);
    };
    size.parse().ok().filter(|size| *size > 0).ok_or_else(|| {
        ConfigurationError::invalid(DATABASE_POOL_SIZE, "a number of connections, 1 or more")
    })
}

fn object_store(variables: &Variables) -> Result<ObjectStore, ConfigurationError> {
    const REQUIREMENT: &str = "file:// and the absolute path of a directory, such as \
        file:///var/lib/provatia, or s3:// and the name of a bucket, such as s3://provatia";
    let url = variables
        .value(OBJECT_STORE_URL)
        .ok_or_else(|| ConfigurationError::missing(OBJECT_STORE_URL, REQUIREMENT))?;
    if let Some(path) = url.strip_prefix("file://").map(Path::new) {
        return path
            .is_absolute()
            .then(|| ObjectStore::Filesystem(path.to_owned()))
            .ok_or_else(|| ConfigurationError::invalid(OBJECT_STORE_URL, REQUIREMENT));
    }
    let bucket = url
        .strip_prefix("s3://")
        .filter(|bucket| {
            !bucket.is_empty()
                && bucket
                    .bytes()
                    .all(|byte| byte.is_ascii_graphic() && byte != b'/')
        })
        .ok_or_else(|| ConfigurationError::invalid(OBJECT_STORE_URL, REQUIREMENT))?;
    let requirement = "with an s3:// object store, a credential of the S3-compatible service";
    Ok(ObjectStore::S3(S3Bucket {
        bucket: bucket.to_owned(),
        endpoint: variables
            .base_url(S3_ENDPOINT)?
            .as_str()
            .trim_end_matches('/')
            .to_owned(),
        region: variables.value(S3_REGION).map(str::to_owned),
        access_key_id: variables
            .required(S3_ACCESS_KEY_ID, requirement)?
            .to_owned(),
        secret_access_key: variables
            .required(S3_SECRET_ACCESS_KEY, requirement)?
            .to_owned(),
    }))
}

fn allow_insecure_cat_engines(allowed: Option<&str>) -> Result<bool, ConfigurationError> {
    match allowed {
        None | Some("false") => Ok(false),
        Some("true") => Ok(true),
        Some(_) => Err(ConfigurationError::invalid(
            ALLOW_INSECURE_CAT_ENGINES,
            "true or false",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use provatia_service::ConfigurationFailure;

    fn owned(variables: &[(&str, &str)]) -> Variables {
        variables.iter().copied().collect()
    }

    /// Reads `variables`, with a valid object store unless they set one.
    fn read(variables: &[(&str, &str)]) -> Result<Configuration, ConfigurationError> {
        let mut variables = variables.to_vec();
        if !variables.iter().any(|(name, _)| *name == OBJECT_STORE_URL) {
            variables.push((OBJECT_STORE_URL, "file:///var/lib/provatia"));
        }
        Configuration::from_variables(&owned(&variables))
    }

    /// The configuration `variables` give, with a valid object store unless
    /// they set one.
    fn valid(variables: &[(&str, &str)]) -> Configuration {
        read(variables).expect("the configuration is valid")
    }

    /// Why `variables`, with a valid object store unless they set one, give
    /// no configuration.
    fn refused(variables: &[(&str, &str)]) -> ConfigurationError {
        read(variables).expect_err("the configuration is refused")
    }

    #[test]
    fn the_object_store_is_a_directory_named_by_a_file_url() {
        let database = ("PROVATIA_DATABASE_URL", "postgres://localhost/d");
        assert_eq!(
            valid(&[database]).object_store,
            ObjectStore::Filesystem(PathBuf::from("/var/lib/provatia"))
        );
        let missing = Configuration::from_variables(&owned(&[database]))
            .expect_err("the configuration is refused");
        assert_eq!(missing.variable, "PROVATIA_OBJECT_STORE_URL");
        for url in [
            "file://relative/path",
            "/var/lib/provatia",
            "s3://",
            "s3://bucket/path",
        ] {
            let error = refused(&[database, ("PROVATIA_OBJECT_STORE_URL", url)]);
            assert_eq!(error.variable, "PROVATIA_OBJECT_STORE_URL", "{url}");
        }
    }

    #[test]
    fn an_s3_object_store_is_a_bucket_with_its_service_and_credential() {
        let variables = [
            ("PROVATIA_DATABASE_URL", "postgres://localhost/d"),
            ("PROVATIA_OBJECT_STORE_URL", "s3://provatia"),
            ("PROVATIA_S3_ENDPOINT", "http://127.0.0.1:8334/"),
            ("PROVATIA_S3_ACCESS_KEY_ID", "provatia"),
            ("PROVATIA_S3_SECRET_ACCESS_KEY", "secret-key"),
        ];
        let config = valid(&variables);
        assert_eq!(
            config.object_store,
            ObjectStore::S3(S3Bucket {
                bucket: "provatia".to_owned(),
                endpoint: "http://127.0.0.1:8334".to_owned(),
                region: None,
                access_key_id: "provatia".to_owned(),
                secret_access_key: "secret-key".to_owned(),
            })
        );
        assert!(!format!("{config:?}").contains("secret-key"));
        for omitted in [
            "PROVATIA_S3_ENDPOINT",
            "PROVATIA_S3_ACCESS_KEY_ID",
            "PROVATIA_S3_SECRET_ACCESS_KEY",
        ] {
            let kept: Vec<(&str, &str)> = variables
                .iter()
                .copied()
                .filter(|(name, _)| *name != omitted)
                .collect();
            assert_eq!(refused(&kept).variable, omitted);
        }
        let mut invalid = variables.to_vec();
        for endpoint in [
            "ftp://127.0.0.1",
            "http://user:secret@127.0.0.1:8334",
            "http://127.0.0.1:8334?bucket=provatia",
        ] {
            invalid[2] = ("PROVATIA_S3_ENDPOINT", endpoint);
            assert_eq!(refused(&invalid).variable, "PROVATIA_S3_ENDPOINT");
        }
    }

    #[test]
    fn the_commands_on_the_database_read_its_url_alone() {
        let database = DatabaseConfiguration::from_variables(&owned(&[
            ("PROVATIA_DATABASE_URL", "postgres://u@localhost/d"),
            ("PROVATIA_OBJECT_STORE_URL", "s3://"),
            ("PROVATIA_LISTEN_ADDRESS", "nowhere"),
        ]))
        .expect("the configuration is valid");
        assert_eq!(&*database.url, "postgres://u@localhost/d");
        let missing = DatabaseConfiguration::from_variables(&owned(&[]))
            .expect_err("the configuration is refused");
        assert_eq!(missing.variable, "PROVATIA_DATABASE_URL");
    }

    #[test]
    fn the_kernel_listens_on_port_8080_of_every_interface_unless_configured() {
        assert_eq!(
            valid(&[("PROVATIA_DATABASE_URL", "postgres://u@localhost/d")]).listen_address,
            "0.0.0.0:8080".parse().expect("an address")
        );
    }

    #[test]
    fn a_missing_or_invalid_variable_is_named() {
        assert_eq!(refused(&[]).variable, "PROVATIA_DATABASE_URL");
        assert_eq!(
            refused(&[("PROVATIA_DATABASE_URL", "mysql://localhost/d")]).variable,
            "PROVATIA_DATABASE_URL"
        );
        let error = refused(&[
            ("PROVATIA_DATABASE_URL", "postgres://localhost/d"),
            ("PROVATIA_LISTEN_ADDRESS", "port eight"),
        ]);
        assert_eq!(error.variable, "PROVATIA_LISTEN_ADDRESS");
        assert!(matches!(
            error.failure,
            ConfigurationFailure::Invalid { .. }
        ));
    }

    #[test]
    fn the_collector_is_optional_and_reached_over_http() {
        let base = ("PROVATIA_DATABASE_URL", "postgres://localhost/d");
        assert_eq!(valid(&[base]).otlp_endpoint, None);
        let config = valid(&[base, ("PROVATIA_OTLP_ENDPOINT", "http://collector:4318/")]);
        assert_eq!(
            config.otlp_endpoint.as_deref(),
            Some("http://collector:4318")
        );
        for endpoint in ["https://collector:4318", "collector:4318", "http://"] {
            let error = refused(&[base, ("PROVATIA_OTLP_ENDPOINT", endpoint)]);
            assert_eq!(error.variable, "PROVATIA_OTLP_ENDPOINT", "{endpoint}");
        }
    }

    #[test]
    fn a_pool_holds_32_connections_unless_configured() {
        let database = ("PROVATIA_DATABASE_URL", "postgres://localhost/d");
        assert_eq!(valid(&[database]).database_pool_size, 32);
        let config = valid(&[database, ("PROVATIA_DATABASE_POOL_SIZE", "8")]);
        assert_eq!(config.database_pool_size, 8);
        for size in ["0", "-1", "eight", ""] {
            let error = refused(&[database, ("PROVATIA_DATABASE_POOL_SIZE", size)]);
            assert_eq!(error.variable, "PROVATIA_DATABASE_POOL_SIZE", "{size}");
        }
    }

    #[test]
    fn debug_output_omits_database_urls() {
        let config = valid(&[("PROVATIA_DATABASE_URL", "postgres://u:secret@localhost/d")]);
        assert!(!format!("{config:?}").contains("secret"));
    }

    #[test]
    fn cat_engines_are_called_securely_unless_insecure_addresses_are_allowed() {
        let database = ("PROVATIA_DATABASE_URL", "postgres://localhost/d");
        assert!(!valid(&[database]).allow_insecure_cat_engines);
        let allowed = valid(&[database, ("PROVATIA_ALLOW_INSECURE_CAT_ENGINES", "true")]);
        assert!(allowed.allow_insecure_cat_engines);
        let error = refused(&[database, ("PROVATIA_ALLOW_INSECURE_CAT_ENGINES", "yes")]);
        assert_eq!(error.variable, "PROVATIA_ALLOW_INSECURE_CAT_ENGINES");
    }

    #[test]
    fn a_key_of_cat_engine_credentials_is_optional() {
        let database = ("PROVATIA_DATABASE_URL", "postgres://localhost/d");
        assert!(valid(&[database]).cat_credential_keys.is_none());
        let key = "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc=";
        let config = valid(&[database, ("PROVATIA_CAT_CREDENTIAL_KEY", key)]);
        assert!(config.cat_credential_keys.is_some());
    }
}
