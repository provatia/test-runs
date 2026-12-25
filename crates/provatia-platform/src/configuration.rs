//! Configuration, read from `PROVATIA_PLATFORM_*` environment variables only.
//! Each command reads the variables it uses: `serve` a [`Configuration`],
//! `organization create` and `organization replace-credential` a
//! [`KernelConfiguration`], `replace-key`, `replace-lost-key`, and the
//! commands of report keys a [`KeyConfiguration`], `staff
//! create-administrator` and `staff reset` a [`LinkConfiguration`], and the
//! others a [`DatabaseConfiguration`].
//! `docs/installing.md#configuration` lists every variable.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;

use provatia_kernel_client::KernelUrl;
use provatia_service::sealing::SealingKeys;
use provatia_service::secret_key::SecretKeyVariables;
use provatia_service::{ConfigurationError, Configured, DatabaseUrl, Variables};
use reqwest::Url;

/// The variable naming the assessment platform's PostgreSQL database.
pub const DATABASE_URL: &str = "PROVATIA_PLATFORM_DATABASE_URL";
/// The variable naming the kernel's base URL.
pub const KERNEL_URL: &str = "PROVATIA_PLATFORM_KERNEL_URL";
/// The variable naming the address the assessment platform listens on.
pub const LISTEN_ADDRESS: &str = "PROVATIA_PLATFORM_LISTEN_ADDRESS";
/// The variable naming the staff interface's base URL, as staff members'
/// browsers reach it.
pub const PUBLIC_URL: &str = "PROVATIA_PLATFORM_PUBLIC_URL";
/// The variable holding the key the secrets the assessment platform reads
/// back are sealed under.
pub const SECRET_KEY: &str = "PROVATIA_PLATFORM_SECRET_KEY";
/// The variable holding a second key, whose sealed secrets are read while
/// one key takes the place of the other.
pub const SECOND_SECRET_KEY: &str = "PROVATIA_PLATFORM_SECOND_SECRET_KEY";
/// The variables of the keys.
pub const SECRET_KEYS: SecretKeyVariables = SecretKeyVariables {
    first: SECRET_KEY,
    second: SECOND_SECRET_KEY,
};
/// The variable naming the directory of the staff interface's bundle.
pub const STAFF_INTERFACE_DIRECTORY: &str = "PROVATIA_PLATFORM_STAFF_INTERFACE_DIRECTORY";
/// The variable naming the directory of the candidate interface's bundle.
pub const CANDIDATE_INTERFACE_DIRECTORY: &str = "PROVATIA_PLATFORM_CANDIDATE_INTERFACE_DIRECTORY";
/// The variable naming the directory of the fonts of the documents of
/// score reports.
pub const FONT_DIRECTORY: &str = "PROVATIA_PLATFORM_FONT_DIRECTORY";
/// The variable naming the OpenTelemetry collector that metrics and traces
/// are exported to.
pub const OTLP_ENDPOINT: &str = "PROVATIA_PLATFORM_OTLP_ENDPOINT";

/// The prefix of the variables the assessment platform reads.
const PREFIX: &str = "PROVATIA_PLATFORM_";
/// What [`STAFF_INTERFACE_DIRECTORY`] holds.
const STAFF_INTERFACE_DIRECTORY_VALUE: &str =
    "the absolute path of the staff interface's bundle, packages/staff-interface/dist";
/// What [`CANDIDATE_INTERFACE_DIRECTORY`] holds.
const CANDIDATE_INTERFACE_DIRECTORY_VALUE: &str =
    "the absolute path of the candidate interface's bundle, packages/candidate-interface/dist";
/// What [`FONT_DIRECTORY`] holds.
const FONT_DIRECTORY_VALUE: &str =
    "the absolute path of the fonts that crates/provatia-platform/fonts/fetch-fonts.sh fetches";

/// The address the assessment platform listens on unless configured
/// otherwise: port 8082 of every interface, beside the kernel's 8080 and
/// the LTI tool's 8081.
const DEFAULT_LISTEN_ADDRESS: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 8082);

/// The configuration of `serve`, from the `PROVATIA_PLATFORM_*` variables.
#[derive(Debug, Clone)]
pub struct Configuration {
    /// The PostgreSQL URL of the assessment platform's database.
    pub database_url: DatabaseUrl,
    /// The base URL of the kernel the assessment platform is a client of.
    pub kernel_url: KernelUrl,
    /// The address the assessment platform listens on.
    pub listen_address: SocketAddr,
    /// The staff interface's base URL, whose origin is the only one a
    /// changing request with a staff session may come from.
    pub(crate) public_url: Url,
    /// The keys the secrets the assessment platform reads back are sealed
    /// under.
    pub secret_keys: SealingKeys,
    /// The directory of the staff interface's bundle, which the assessment
    /// platform serves at the root of its public URL.
    pub staff_interface_directory: PathBuf,
    /// The directory of the candidate interface's bundle, which the
    /// assessment platform serves under `candidate/`.
    pub candidate_interface_directory: PathBuf,
    /// The directory of the fonts the documents of score reports are drawn
    /// in.
    pub font_directory: PathBuf,
    /// The base URL of the OpenTelemetry collector, without a trailing `/`;
    /// `None` exports nothing.
    pub otlp_endpoint: Option<String>,
}

impl Configured for Configuration {
    const PREFIX: &'static str = PREFIX;

    fn from_variables(variables: &Variables) -> Result<Self, ConfigurationError> {
        Ok(Self {
            database_url: variables.postgres_url(DATABASE_URL)?,
            kernel_url: kernel_url(variables)?,
            listen_address: variables.listen_address(LISTEN_ADDRESS, DEFAULT_LISTEN_ADDRESS)?,
            public_url: variables.root_url(PUBLIC_URL)?,
            secret_keys: SECRET_KEYS.read(variables)?,
            staff_interface_directory: variables
                .absolute_path(STAFF_INTERFACE_DIRECTORY, STAFF_INTERFACE_DIRECTORY_VALUE)?,
            candidate_interface_directory: variables.absolute_path(
                CANDIDATE_INTERFACE_DIRECTORY,
                CANDIDATE_INTERFACE_DIRECTORY_VALUE,
            )?,
            font_directory: variables.absolute_path(FONT_DIRECTORY, FONT_DIRECTORY_VALUE)?,
            otlp_endpoint: variables.otlp_endpoint(OTLP_ENDPOINT)?,
        })
    }
}

/// The configuration of `organization create` and `organization
/// replace-credential`, which read the API credential they bind from the
/// kernel and seal it, from the `PROVATIA_PLATFORM_*` variables.
#[derive(Debug)]
pub struct KernelConfiguration {
    /// The PostgreSQL URL of the assessment platform's database.
    pub database_url: DatabaseUrl,
    /// The base URL of the kernel the assessment platform is a client of.
    pub kernel_url: KernelUrl,
    /// The keys the secrets the assessment platform reads back are sealed
    /// under.
    pub secret_keys: SealingKeys,
}

impl Configured for KernelConfiguration {
    const PREFIX: &'static str = PREFIX;

    fn from_variables(variables: &Variables) -> Result<Self, ConfigurationError> {
        Ok(Self {
            database_url: variables.postgres_url(DATABASE_URL)?,
            kernel_url: kernel_url(variables)?,
            secret_keys: SECRET_KEYS.read(variables)?,
        })
    }
}

/// The configuration of `replace-key`, of `replace-lost-key`, and of the
/// commands of report keys, from the `PROVATIA_PLATFORM_*` variables.
#[derive(Debug)]
pub struct KeyConfiguration {
    /// The PostgreSQL URL of the assessment platform's database.
    pub database_url: DatabaseUrl,
    /// The keys: the first is the one a secret is sealed under, or recorded
    /// in the place of a lost one.
    pub secret_keys: SealingKeys,
}

impl Configured for KeyConfiguration {
    const PREFIX: &'static str = PREFIX;

    fn from_variables(variables: &Variables) -> Result<Self, ConfigurationError> {
        Ok(Self {
            database_url: variables.postgres_url(DATABASE_URL)?,
            secret_keys: SECRET_KEYS.read(variables)?,
        })
    }
}

/// The configuration of `staff create-administrator` and `staff reset`,
/// which print a sign-in link of the staff interface, from the
/// `PROVATIA_PLATFORM_*` variables.
#[derive(Debug)]
pub struct LinkConfiguration {
    /// The PostgreSQL URL of the assessment platform's database.
    pub database_url: DatabaseUrl,
    /// The staff interface's base URL, which a sign-in link is under.
    pub public_url: Url,
}

impl Configured for LinkConfiguration {
    const PREFIX: &'static str = PREFIX;

    fn from_variables(variables: &Variables) -> Result<Self, ConfigurationError> {
        Ok(Self {
            database_url: variables.postgres_url(DATABASE_URL)?,
            public_url: variables.root_url(PUBLIC_URL)?,
        })
    }
}

/// The configuration of `migrate`, `organization list`, and `organization
/// remove`, which use the assessment platform's database alone, from the
/// `PROVATIA_PLATFORM_*` variables.
#[derive(Debug)]
pub struct DatabaseConfiguration {
    /// The PostgreSQL URL of the assessment platform's database.
    pub database_url: DatabaseUrl,
}

impl Configured for DatabaseConfiguration {
    const PREFIX: &'static str = PREFIX;

    fn from_variables(variables: &Variables) -> Result<Self, ConfigurationError> {
        Ok(Self {
            database_url: variables.postgres_url(DATABASE_URL)?,
        })
    }
}

/// The kernel's base URL, which [`KERNEL_URL`] holds. The player asks for the
/// kernel's paths at the root of its origin.
fn kernel_url(variables: &Variables) -> Result<KernelUrl, ConfigurationError> {
    KernelUrl::new(variables.root_url(KERNEL_URL)?)
        .map_err(|_| ConfigurationError::invalid(KERNEL_URL, "the base URL of a kernel"))
}

#[cfg(test)]
mod tests {
    use super::*;

    use provatia_service::ConfigurationFailure;

    fn complete() -> Vec<(&'static str, &'static str)> {
        vec![
            (DATABASE_URL, "postgres://platform@127.0.0.1/platform"),
            (KERNEL_URL, "https://kernel.example"),
            (PUBLIC_URL, "https://platform.example/"),
            (SECRET_KEY, "D2xNGhl0J3JAGzCYUbQ7sR3pM1cTmfB6V7l9b2Kj0aE="),
            (STAFF_INTERFACE_DIRECTORY, "/srv/provatia-staff"),
            (CANDIDATE_INTERFACE_DIRECTORY, "/srv/provatia-candidate"),
            (FONT_DIRECTORY, "/usr/share/provatia-platform/fonts"),
        ]
    }

    fn read(
        variables: Vec<(&'static str, &'static str)>,
    ) -> Result<Configuration, ConfigurationError> {
        Configuration::from_variables(&variables.into_iter().collect())
    }

    #[test]
    fn a_complete_configuration_is_read_with_the_default_address() {
        let configuration = read(complete()).expect("a configuration");
        assert_eq!(
            configuration.listen_address,
            "0.0.0.0:8082".parse().expect("an address")
        );
        assert_eq!(
            configuration.kernel_url.as_url().as_str(),
            "https://kernel.example/"
        );
    }

    #[test]
    fn each_required_variable_is_named_when_missing() {
        for missing in [
            DATABASE_URL,
            KERNEL_URL,
            PUBLIC_URL,
            SECRET_KEY,
            STAFF_INTERFACE_DIRECTORY,
            CANDIDATE_INTERFACE_DIRECTORY,
            FONT_DIRECTORY,
        ] {
            let mut variables = complete();
            variables.retain(|(name, _)| *name != missing);
            let error = read(variables).expect_err("a missing variable");
            assert_eq!(error.variable, missing);
            assert!(
                matches!(error.failure, ConfigurationFailure::Missing { .. }),
                "{error}"
            );
        }
    }

    #[test]
    fn the_database_commands_read_the_database_url_alone() {
        let variables = vec![(DATABASE_URL, "postgres://platform@127.0.0.1/platform")];
        DatabaseConfiguration::from_variables(&variables.iter().copied().collect())
            .expect("a configuration of the database alone");
        let error = KernelConfiguration::from_variables(&variables.iter().copied().collect())
            .expect_err("a missing kernel URL");
        assert_eq!(error.variable, KERNEL_URL);
        let error = read(variables).expect_err("a missing kernel URL");
        assert_eq!(error.variable, KERNEL_URL);
    }

    #[test]
    fn create_administrator_reads_the_database_and_public_urls() {
        let variables = vec![
            (DATABASE_URL, "postgres://platform@127.0.0.1/platform"),
            (PUBLIC_URL, "https://platform.example"),
        ];
        let configuration = LinkConfiguration::from_variables(&variables.into_iter().collect())
            .expect("a configuration");
        assert_eq!(
            configuration.public_url.as_str(),
            "https://platform.example/"
        );
        for value in ["platform.example", "https://platform.example/?staff"] {
            let variables = vec![
                (DATABASE_URL, "postgres://platform@127.0.0.1/platform"),
                (PUBLIC_URL, value),
            ];
            let error = LinkConfiguration::from_variables(&variables.into_iter().collect())
                .expect_err("an invalid public URL");
            assert_eq!(error.variable, PUBLIC_URL, "{value}");
        }
    }

    #[test]
    fn an_invalid_value_is_named() {
        for (variable, value) in [
            (LISTEN_ADDRESS, "port 80"),
            (DATABASE_URL, "mysql://platform@127.0.0.1/platform"),
            (KERNEL_URL, "kernel.example"),
            (KERNEL_URL, "mailto:kernel@example.org"),
            (KERNEL_URL, "https://kernel.example/?tenant=7"),
            (KERNEL_URL, "https://kernel.example/#v1"),
            (KERNEL_URL, "https://kernel.example/provatia/"),
            (KERNEL_URL, "https://platform:secret@kernel.example/"),
            (KERNEL_URL, "https://platform@kernel.example/"),
            (PUBLIC_URL, "https://platform:secret@platform.example/"),
            (PUBLIC_URL, "https://platform.example/staff/"),
            (SECRET_KEY, "c2hvcnQ="),
            (SECRET_KEY, "not base64 at all, 44 characters long, padded"),
            (
                SECRET_KEY,
                "0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f",
            ),
            (SECOND_SECRET_KEY, "c2hvcnQ="),
            (
                SECOND_SECRET_KEY,
                "D2xNGhl0J3JAGzCYUbQ7sR3pM1cTmfB6V7l9b2Kj0aE=",
            ),
            (STAFF_INTERFACE_DIRECTORY, "packages/staff-interface/dist"),
            (CANDIDATE_INTERFACE_DIRECTORY, "dist"),
            (FONT_DIRECTORY, "fonts/fetched"),
        ] {
            let mut variables = complete();
            variables.retain(|(name, _)| *name != variable);
            variables.push((variable, value));
            let error = read(variables).expect_err("an invalid value");
            assert_eq!(error.variable, variable, "{value}");
            assert!(
                matches!(error.failure, ConfigurationFailure::Invalid { .. }),
                "{error}"
            );
        }
    }
}
