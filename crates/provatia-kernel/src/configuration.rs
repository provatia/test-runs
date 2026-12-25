//! The kernel's configuration, read from `PROVATIA_*` environment variables;
//! once telemetry export is on, the OpenTelemetry SDK also reads its own.
//! `docs/kernel.md` lists every variable.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::time::Duration;

use provatia_service::sealing::{KEY_BYTES, SealingKey, SealingKeys};
use provatia_service::{
    ConfigurationError, Configured, DatabaseUrl, Variables, is_host_without_user_information,
};
use serde::Serialize;
use thiserror::Error;

use crate::secret;

/// The prefix of every variable the kernel reads.
const PREFIX: &str = "PROVATIA_";
/// The variable naming the database that holds the tenant directory.
pub const DATABASE_URL: &str = "PROVATIA_DATABASE_URL";
/// The prefix of the variables naming further tenant databases.
pub const DATABASE_URL_PREFIX: &str = "PROVATIA_DATABASE_URL_";
/// The variable naming the address the HTTP API listens on.
pub const LISTEN_ADDRESS: &str = "PROVATIA_LISTEN_ADDRESS";
/// The variable setting how long a window of asset URL validity lasts, in
/// seconds.
const ASSET_URL_WINDOW: &str = "PROVATIA_ASSET_URL_WINDOW";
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
/// The variable setting how many connections each instance keeps to each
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
/// The variable holding the operator credential.
pub const OPERATOR_CREDENTIAL: &str = "PROVATIA_OPERATOR_CREDENTIAL";

/// What [`CAT_CREDENTIAL_KEY`] holds.
const CREDENTIAL_KEY_VALUE: &str = "a key of 32 bytes in 64 hexadecimal digits";
/// What [`SECOND_CAT_CREDENTIAL_KEY`] holds.
const SECOND_CREDENTIAL_KEY_VALUE: &str =
    "a key of 32 bytes in 64 hexadecimal digits, other than that of PROVATIA_CAT_CREDENTIAL_KEY";

/// The name of the database that holds the tenant directory.
const MAIN: &str = "main";
/// The address the HTTP API listens on unless configured otherwise: port
/// 8080 of every interface.
const DEFAULT_LISTEN_ADDRESS: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 8080);
/// The connections an instance keeps to each database unless configured
/// otherwise; `docs/kernel.md#limits` gives the reason.
pub(crate) const DEFAULT_DATABASE_POOL_SIZE: u32 = 32;
/// An hour, the length of a window of asset URL validity unless configured
/// otherwise.
const DEFAULT_ASSET_URL_WINDOW: Duration = Duration::from_hours(1);
/// Minimum window of asset URL validity: half of it, the least time
/// an item view's URLs remain valid once the attempt controller is due to
/// retrieve the item again, holds the retries `specs/player/attempt-controller`
/// "Asset URLs renewed before expiry" needs.
const MIN_ASSET_URL_WINDOW: Duration = Duration::from_mins(10);
/// Minimum length of an operator credential, in characters: 32 random bytes in
/// base64 (RFC 4648, section 4) without padding, as many random bytes as an
/// API credential holds.
const MIN_OPERATOR_CREDENTIAL_LENGTH: usize = 43;

/// The configuration of `serve`, which uses every variable.
#[derive(Debug)]
pub struct Configuration {
    /// The configured databases.
    pub databases: DatabaseConfiguration,
    /// The maximum number of connections the instance keeps to each
    /// database.
    pub database_pool_size: u32,
    /// The address the HTTP API listens on.
    pub(crate) listen_address: SocketAddr,
    /// The object store that holds binary content.
    pub object_store: ObjectStore,
    /// How long a window of asset URL validity lasts; an asset URL is valid
    /// for the window it was issued in and the next.
    pub asset_url_window: Duration,
    /// The base URL of the OpenTelemetry collector, without a trailing `/`;
    /// nothing is exported when it is `None`.
    pub(crate) otlp_endpoint: Option<String>,
    /// Whether CAT engines and their token endpoints may be called at
    /// insecure and internal addresses.
    pub(crate) allow_insecure_cat_engines: bool,
    /// The keys CAT engine credentials are sealed with; without one, no
    /// delivery that needs them is created.
    pub(crate) cat_credential_keys: Option<SealingKeys>,
    /// The credential of the operator endpoints, which refuse every request
    /// when it is `None`.
    pub operator_credential: Option<OperatorCredential>,
}

impl Configured for Configuration {
    const PREFIX: &'static str = PREFIX;

    fn from_variables(variables: &Variables) -> Result<Self, ConfigurationError> {
        Ok(Self {
            databases: DatabaseConfiguration::from_variables(variables)?,
            database_pool_size: database_pool_size(variables.value(DATABASE_POOL_SIZE))?,
            object_store: object_store(variables)?,
            asset_url_window: asset_url_window(variables.value(ASSET_URL_WINDOW))?,
            listen_address: variables.listen_address(LISTEN_ADDRESS, DEFAULT_LISTEN_ADDRESS)?,
            otlp_endpoint: variables.otlp_endpoint(OTLP_ENDPOINT)?,
            allow_insecure_cat_engines: allow_insecure_cat_engines(
                variables.value(ALLOW_INSECURE_CAT_ENGINES),
            )?,
            cat_credential_keys: cat_credential_keys(variables)?,
            operator_credential: operator_credential(variables.value(OPERATOR_CREDENTIAL))?,
        })
    }
}

/// The configuration of `tenant delete`, which uses the configured databases
/// and the object store.
#[derive(Debug)]
pub struct StoresConfiguration {
    /// The configured databases.
    pub databases: DatabaseConfiguration,
    /// The object store that holds binary content.
    pub object_store: ObjectStore,
}

impl Configured for StoresConfiguration {
    const PREFIX: &'static str = PREFIX;

    fn from_variables(variables: &Variables) -> Result<Self, ConfigurationError> {
        Ok(Self {
            databases: DatabaseConfiguration::from_variables(variables)?,
            object_store: object_store(variables)?,
        })
    }
}

/// The configuration of `replace-key`, which uses the configured databases
/// and the two keys of CAT engine credentials.
#[derive(Debug)]
pub struct KeyConfiguration {
    /// The configured databases.
    pub databases: DatabaseConfiguration,
    /// The keys, two of them: the first takes the place of the second.
    pub(crate) cat_credential_keys: SealingKeys,
}

impl Configured for KeyConfiguration {
    const PREFIX: &'static str = PREFIX;

    fn from_variables(variables: &Variables) -> Result<Self, ConfigurationError> {
        variables.required(SECOND_CAT_CREDENTIAL_KEY, SECOND_CREDENTIAL_KEY_VALUE)?;
        Ok(Self {
            databases: DatabaseConfiguration::from_variables(variables)?,
            cat_credential_keys: cat_credential_keys(variables)?.ok_or_else(|| {
                ConfigurationError::missing(CAT_CREDENTIAL_KEY, CREDENTIAL_KEY_VALUE)
            })?,
        })
    }
}

/// The configuration of `migrate`, `credential`, and the other commands of
/// `tenant`, which use the configured databases alone, from the `PROVATIA_DATABASE_URL` variables.
#[derive(Debug)]
pub struct DatabaseConfiguration {
    /// The database `main`, which holds the tenant directory.
    pub(crate) main_database: ConfiguredDatabase,
    /// The further databases, in order of name.
    pub(crate) further_databases: Vec<ConfiguredDatabase>,
}

impl Configured for DatabaseConfiguration {
    const PREFIX: &'static str = PREFIX;

    fn from_variables(variables: &Variables) -> Result<Self, ConfigurationError> {
        Ok(Self {
            main_database: ConfiguredDatabase {
                name: DatabaseName::main(),
                url: variables.postgres_url(DATABASE_URL)?,
            },
            further_databases: further_databases(variables)?,
        })
    }
}

/// The operator credential, which authorises the operator endpoints, held
/// as its SHA-256 digest, so that the configuration holds nothing that
/// authenticates. Comparing digests reveals, by its timing, nothing of the
/// credential.
#[derive(Debug, Clone)]
pub struct OperatorCredential(Vec<u8>);

impl OperatorCredential {
    /// Whether `secret`, a request's bearer token, is the operator
    /// credential.
    #[must_use]
    pub(crate) fn authenticates(&self, secret: &str) -> bool {
        provatia_api::secret_digest(secret) == self.0
    }
}

/// A configured database: the name an operator places tenants by, and its
/// URL.
#[derive(Debug)]
pub(crate) struct ConfiguredDatabase {
    /// The name tenants are placed by.
    pub(crate) name: DatabaseName,
    /// The PostgreSQL URL.
    pub(crate) url: DatabaseUrl,
}

/// The configured name of a database, which an operator places tenants by:
/// `main` for the database that holds the tenant directory, and lowercase
/// letters, digits, and underscores for any other.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct DatabaseName(String);

impl DatabaseName {
    /// `main`, the name of the database that holds the tenant directory.
    #[must_use]
    pub fn main() -> Self {
        Self(MAIN.to_owned())
    }

    /// The name as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for DatabaseName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for DatabaseName {
    type Err = DatabaseNameError;

    fn from_str(text: &str) -> Result<Self, DatabaseNameError> {
        if !text.is_empty()
            && text
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
        {
            Ok(Self(text.to_owned()))
        } else {
            Err(DatabaseNameError {
                name: text.to_owned(),
            })
        }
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
    /// The access key identifier.
    pub(crate) access_key_id: String,
    /// The secret access key.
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

/// The text is not the name of a database.
#[derive(Debug, PartialEq, Eq, Error)]
#[error(
    "{name:?} is not a database name, which is written in lowercase letters, digits, and underscores"
)]
pub struct DatabaseNameError {
    /// The text read as a database's name.
    pub name: String,
}

/// The further databases, in order of name.
fn further_databases(variables: &Variables) -> Result<Vec<ConfiguredDatabase>, ConfigurationError> {
    let mut databases = Vec::new();
    for (variable, _) in variables.with_prefix(DATABASE_URL_PREFIX) {
        let name = variable[DATABASE_URL_PREFIX.len()..]
            .to_ascii_lowercase()
            .parse::<DatabaseName>()
            .ok()
            .filter(|name| *name != DatabaseName::main())
            .ok_or_else(|| {
                ConfigurationError::invalid(
                    variable,
                    "named after a database other than main, in letters, digits, and underscores",
                )
            })?;
        if databases
            .iter()
            .any(|database: &ConfiguredDatabase| database.name == name)
        {
            return Err(ConfigurationError::invalid(
                variable,
                "named after a database that no other variable names in another case",
            ));
        }
        databases.push(ConfiguredDatabase {
            name,
            url: variables.postgres_url(variable)?,
        });
    }
    Ok(databases)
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
    let endpoint = variables.required(
        S3_ENDPOINT,
        "with an s3:// object store, the http:// or https:// base URL of the S3-compatible service",
    )?;
    if !["http://", "https://"].iter().any(|scheme| {
        endpoint
            .strip_prefix(scheme)
            .is_some_and(is_host_without_user_information)
    }) {
        return Err(ConfigurationError::invalid(
            S3_ENDPOINT,
            "the http:// or https:// base URL of the S3-compatible service, without a user name or password",
        ));
    }
    let requirement = "with an s3:// object store, a credential of the S3-compatible service";
    Ok(ObjectStore::S3(S3Bucket {
        bucket: bucket.to_owned(),
        endpoint: endpoint.trim_end_matches('/').to_owned(),
        region: variables.value(S3_REGION).map(str::to_owned),
        access_key_id: variables
            .required(S3_ACCESS_KEY_ID, requirement)?
            .to_owned(),
        secret_access_key: variables
            .required(S3_SECRET_ACCESS_KEY, requirement)?
            .to_owned(),
    }))
}

fn asset_url_window(seconds: Option<&str>) -> Result<Duration, ConfigurationError> {
    let Some(seconds) = seconds else {
        return Ok(DEFAULT_ASSET_URL_WINDOW);
    };
    seconds
        .parse::<u64>()
        .ok()
        .map(Duration::from_secs)
        .filter(|window| *window >= MIN_ASSET_URL_WINDOW)
        .ok_or_else(|| {
            ConfigurationError::invalid(
                ASSET_URL_WINDOW,
                "a whole number of seconds from 600, such as 3600",
            )
        })
}

/// The operator credential: at least [`MIN_OPERATOR_CREDENTIAL_LENGTH`]
/// characters a bearer token may hold (RFC 6750, section 2.1), which no API
/// credential or candidate session token can equal, since it does not have
/// the form of either.
fn operator_credential(
    credential: Option<&str>,
) -> Result<Option<OperatorCredential>, ConfigurationError> {
    credential
        .map(|credential| {
            let (token, padding) = credential.split_at(credential.trim_end_matches('=').len());
            let valid = token.len() >= MIN_OPERATOR_CREDENTIAL_LENGTH
                && token
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"-._~+/".contains(&byte))
                && padding.bytes().all(|byte| byte == b'=')
                && secret::credential_tenant(credential).is_none()
                && secret::candidate_session_token_tenant(credential).is_none();
            valid
                .then(|| OperatorCredential(provatia_api::secret_digest(credential)))
                .ok_or_else(|| {
                    ConfigurationError::invalid(
                        OPERATOR_CREDENTIAL,
                        "at least 43 letters, digits, and characters of -._~+/, followed by any \
                         number of =, such as 32 random bytes in base64, and not of the form of \
                         an API credential or a candidate session token",
                    )
                })
        })
        .transpose()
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

/// The keys that [`CAT_CREDENTIAL_KEY`] and, when set,
/// [`SECOND_CAT_CREDENTIAL_KEY`] hold.
fn cat_credential_keys(variables: &Variables) -> Result<Option<SealingKeys>, ConfigurationError> {
    let key = |variable, requirement| {
        variables
            .value(variable)
            .map(|hex| {
                sealing_key(hex).ok_or_else(|| ConfigurationError::invalid(variable, requirement))
            })
            .transpose()
    };
    let second = key(SECOND_CAT_CREDENTIAL_KEY, SECOND_CREDENTIAL_KEY_VALUE)?;
    let Some(first) = key(CAT_CREDENTIAL_KEY, CREDENTIAL_KEY_VALUE)? else {
        return match second {
            Some(_) => Err(ConfigurationError::missing(
                CAT_CREDENTIAL_KEY,
                CREDENTIAL_KEY_VALUE,
            )),
            None => Ok(None),
        };
    };
    let keys = SealingKeys::new(first, second).ok_or_else(|| {
        ConfigurationError::invalid(SECOND_CAT_CREDENTIAL_KEY, SECOND_CREDENTIAL_KEY_VALUE)
    })?;
    Ok(Some(keys))
}

/// The key `hex` writes in hexadecimal digits, if it writes one.
fn sealing_key(hex: &str) -> Option<SealingKey> {
    let mut key = [0; KEY_BYTES];
    let decoded = base16ct::mixed::decode(hex, &mut key).ok()?;
    (decoded.len() == KEY_BYTES).then_some(SealingKey::new(key))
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
        for endpoint in ["ftp://127.0.0.1", "http://user:secret@127.0.0.1:8334"] {
            invalid[2] = ("PROVATIA_S3_ENDPOINT", endpoint);
            assert_eq!(refused(&invalid).variable, "PROVATIA_S3_ENDPOINT");
        }
    }

    #[test]
    fn databases_are_main_then_the_further_ones_by_name() {
        let config = valid(&[
            ("PROVATIA_DATABASE_URL_EU2", "postgres://u@localhost/eu2"),
            ("PROVATIA_DATABASE_URL", "postgres://u@localhost/main"),
            ("PROVATIA_DATABASE_URL_AP1", "postgresql://u@localhost/ap1"),
            ("HOME", "/home/someone"),
        ]);
        let names: Vec<&str> = std::iter::once(&config.databases.main_database)
            .chain(&config.databases.further_databases)
            .map(|database| database.name.as_str())
            .collect();
        assert_eq!(names, ["main", "ap1", "eu2"]);
    }

    #[test]
    fn two_variables_naming_one_database_in_two_cases_are_refused() {
        let error = refused(&[
            ("PROVATIA_DATABASE_URL", "postgres://u@localhost/main"),
            ("PROVATIA_DATABASE_URL_EU", "postgres://u@localhost/eu"),
            (
                "PROVATIA_DATABASE_URL_eu",
                "postgres://u@localhost/eu-again",
            ),
        ]);
        assert!(
            error
                .variable
                .eq_ignore_ascii_case("PROVATIA_DATABASE_URL_EU")
        );
        assert!(matches!(
            error.failure,
            ConfigurationFailure::Invalid { .. }
        ));
    }

    #[test]
    fn the_commands_on_the_databases_read_their_urls_alone() {
        let databases = DatabaseConfiguration::from_variables(&owned(&[
            ("PROVATIA_DATABASE_URL", "postgres://u@localhost/main"),
            ("PROVATIA_DATABASE_URL_EU2", "postgres://u@localhost/eu2"),
            ("PROVATIA_OBJECT_STORE_URL", "s3://"),
            ("PROVATIA_LISTEN_ADDRESS", "nowhere"),
        ]))
        .expect("the configuration is valid");
        assert_eq!(databases.further_databases[0].name.as_str(), "eu2");
        let missing = DatabaseConfiguration::from_variables(&owned(&[]))
            .expect_err("the configuration is refused");
        assert_eq!(missing.variable, "PROVATIA_DATABASE_URL");
    }

    #[test]
    fn the_kernel_listens_on_port_8080_of_every_interface_unless_configured() {
        assert_eq!(
            valid(&[("PROVATIA_DATABASE_URL", "postgres://u@localhost/main")]).listen_address,
            "0.0.0.0:8080".parse().expect("an address")
        );
    }

    #[test]
    fn a_database_name_is_lowercase_letters_digits_and_underscores() {
        for name in ["main", "eu_2", "9"] {
            assert_eq!(
                name.parse::<DatabaseName>()
                    .expect("the text is a database name")
                    .as_str(),
                name
            );
        }
        for name in ["", "EU2", "eu-2", "eu 2", "é"] {
            assert_eq!(
                name.parse::<DatabaseName>(),
                Err(DatabaseNameError {
                    name: name.to_owned()
                })
            );
        }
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
        let error = refused(&[
            ("PROVATIA_DATABASE_URL", "postgres://localhost/d"),
            ("PROVATIA_DATABASE_URL_MAIN", "postgres://localhost/e"),
        ]);
        assert_eq!(error.variable, "PROVATIA_DATABASE_URL_MAIN");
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

    /// kernel/candidate-session#Validity window too short
    #[test]
    fn an_asset_url_window_is_an_hour_unless_configured_from_10_minutes() {
        let database = ("PROVATIA_DATABASE_URL", "postgres://localhost/d");
        assert_eq!(valid(&[database]).asset_url_window.as_secs(), 3600);
        let config = valid(&[database, ("PROVATIA_ASSET_URL_WINDOW", "600")]);
        assert_eq!(config.asset_url_window.as_secs(), 600);
        for seconds in ["599", "0", "-5", "an hour"] {
            let error = refused(&[database, ("PROVATIA_ASSET_URL_WINDOW", seconds)]);
            assert_eq!(error.variable, "PROVATIA_ASSET_URL_WINDOW", "{seconds}");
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
    fn the_operator_credential_is_a_long_bearer_token_of_no_other_secret_s_form() {
        let database = ("PROVATIA_DATABASE_URL", "postgres://localhost/d");
        assert!(valid(&[database]).operator_credential.is_none());
        let credential = format!("{}c7J+/=", "kq0X".repeat(10));
        let credential = credential.as_str();
        let config = valid(&[database, ("PROVATIA_OPERATOR_CREDENTIAL", credential)]);
        let configured = config
            .operator_credential
            .as_ref()
            .expect("the operator credential is configured");
        assert!(configured.authenticates(credential));
        assert!(!configured.authenticates(&credential[1..]));
        assert!(!format!("{config:?}").contains(credential));
        let tenant = crate::id::TenantId::generate();
        let random = "0".repeat(64);
        for credential in [
            String::new(),
            "too-short".to_owned(),
            format!("{} {}", "a".repeat(40), "b".repeat(40)),
            format!("{}=a", "a".repeat(43)),
            format!("pvk_{tenant}_{random}"),
            format!("{tenant}_{random}"),
        ] {
            let error = refused(&[database, ("PROVATIA_OPERATOR_CREDENTIAL", &credential)]);
            assert_eq!(
                error.variable, "PROVATIA_OPERATOR_CREDENTIAL",
                "{credential}"
            );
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
    fn a_cat_credential_key_is_optional_and_32_bytes_in_hexadecimal() {
        let database = ("PROVATIA_DATABASE_URL", "postgres://localhost/d");
        assert!(valid(&[database]).cat_credential_keys.is_none());
        let key = "4f".repeat(32);
        let config = valid(&[database, ("PROVATIA_CAT_CREDENTIAL_KEY", &key)]);
        assert!(config.cat_credential_keys.is_some());
        assert!(!format!("{config:?}").contains(&key));
        for invalid in [&key[..62], &"zz".repeat(32)] {
            let error = refused(&[database, ("PROVATIA_CAT_CREDENTIAL_KEY", invalid)]);
            assert_eq!(error.variable, "PROVATIA_CAT_CREDENTIAL_KEY");
        }
    }

    #[test]
    fn a_second_cat_credential_key_is_another_beside_the_first() {
        const SECOND: &str = "PROVATIA_SECOND_CAT_CREDENTIAL_KEY";
        let database = ("PROVATIA_DATABASE_URL", "postgres://localhost/d");
        let [key, other] = ["4f", "a0"].map(|byte| byte.repeat(32));
        let first = ("PROVATIA_CAT_CREDENTIAL_KEY", key.as_str());
        let config = valid(&[database, first, (SECOND, &other)]);
        assert!(config.cat_credential_keys.is_some());
        for invalid in [key.as_str(), &other[..62]] {
            let error = refused(&[database, first, (SECOND, invalid)]);
            assert_eq!(error.variable, SECOND);
        }
        let error = refused(&[database, (SECOND, &other)]);
        assert_eq!(error.variable, "PROVATIA_CAT_CREDENTIAL_KEY");
    }
}
