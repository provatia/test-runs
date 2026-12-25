//! Configuration, read from `PROVATIA_LTI_*` environment variables only.
//! Each command reads the variables it uses: `serve` a [`Configuration`],
//! `platform` and `link bind` a [`KernelConfiguration`], `migrate` a
//! [`DatabaseConfiguration`], and the others a [`KeyConfiguration`].
//! `docs/installing.md#configuration` lists every variable.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;

use provatia_kernel_client::KernelUrl;
use provatia_service::sealing::SealingKeys;
use provatia_service::secret_key::SecretKeyVariables;
use provatia_service::{ConfigurationError, Configured, DatabaseUrl, Variables};
use reqwest::Url;

use crate::paths;

/// The variable naming the tool's PostgreSQL database.
pub const DATABASE_URL: &str = "PROVATIA_LTI_DATABASE_URL";
/// The variable naming the tool's base URL, as learning platforms and
/// browsers reach it.
pub const PUBLIC_URL: &str = "PROVATIA_LTI_PUBLIC_URL";
/// The variable naming the kernel's base URL.
pub const KERNEL_URL: &str = "PROVATIA_LTI_KERNEL_URL";
/// The variable naming the address the tool listens on.
pub const LISTEN_ADDRESS: &str = "PROVATIA_LTI_LISTEN_ADDRESS";
/// The variable naming the directory of the built player bundle.
pub const PLAYER_DIRECTORY: &str = "PROVATIA_LTI_PLAYER_DIRECTORY";
/// The variable naming the OpenTelemetry collector that metrics and traces
/// are exported to.
pub const OTLP_ENDPOINT: &str = "PROVATIA_LTI_OTLP_ENDPOINT";

/// The variable holding the key the tool's secrets are sealed under.
pub const SECRET_KEY: &str = "PROVATIA_LTI_SECRET_KEY";
/// The variable holding a second key, whose sealed secrets are read while
/// one key takes the place of the other.
pub const SECOND_SECRET_KEY: &str = "PROVATIA_LTI_SECOND_SECRET_KEY";
/// The variables of the keys.
pub const SECRET_KEYS: SecretKeyVariables = SecretKeyVariables {
    first: SECRET_KEY,
    second: SECOND_SECRET_KEY,
};

/// The prefix of the variables the tool reads.
const PREFIX: &str = "PROVATIA_LTI_";
/// What [`PLAYER_DIRECTORY`] holds.
const PLAYER_DIRECTORY_VALUE: &str =
    "the absolute path of the built player bundle, packages/player/dist/bundle";

/// The address the tool listens on unless configured otherwise: port 8081
/// of every interface, beside the kernel's 8080.
const DEFAULT_LISTEN_ADDRESS: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 8081);

/// The URLs of the tool's endpoints, as learning platforms and browsers
/// reach them: those of `crate::paths` under the public URL.
#[derive(Debug, Clone)]
pub struct PublicUrls {
    /// The login initiation endpoint, `login` under the public URL.
    pub login: Url,
    /// The launch endpoint: the target link URI and redirect URI.
    pub launch: Url,
    /// The key set, `jwks` under the public URL.
    pub key_set: Url,
    /// The values a learning platform registers the tool with.
    pub configuration: Url,
    /// The player bundle's entry module.
    pub player: Url,
    /// The stylesheet of the player's tokens, which the player bundle
    /// holds beside its entry module.
    pub(crate) tokens_stylesheet: Url,
    /// The stylesheet of the tool's pages.
    pub(crate) pages_stylesheet: Url,
    /// The script that submits a deep linking response's form.
    pub(crate) submit_script: Url,
    /// The script that keeps a login's state in the learning platform's
    /// postMessage storage and reads it back.
    pub(crate) platform_storage_script: Url,
    /// The script that says on the player's page that the learner's session
    /// has ended.
    pub(crate) session_end_script: Url,
    /// The pickers of deep linking sessions, each under its identifier.
    deep_linking: Url,
}

impl PublicUrls {
    /// The URLs under `base`, an `http://` or `https://` URL.
    pub(crate) fn under(base: &Url) -> Self {
        let path = |segments: &[&str]| {
            let mut url = base.clone();
            url.path_segments_mut()
                .expect("an http:// or https:// URL has a path")
                .pop_if_empty()
                .extend(segments);
            url
        };
        Self {
            login: path(&[paths::LOGIN]),
            launch: path(&[paths::LAUNCH]),
            key_set: path(&[paths::KEY_SET]),
            configuration: path(&[paths::CONFIGURATION]),
            player: path(&[paths::PLAYER, paths::PLAYER_ENTRY]),
            tokens_stylesheet: path(&[paths::PLAYER, paths::TOKENS_STYLESHEET]),
            pages_stylesheet: path(&[paths::PAGES_STYLESHEET]),
            submit_script: path(&[paths::SUBMIT_SCRIPT]),
            platform_storage_script: path(&[paths::PLATFORM_STORAGE_SCRIPT]),
            session_end_script: path(&[paths::SESSION_END_SCRIPT]),
            deep_linking: path(&[paths::DEEP_LINKING]),
        }
    }

    /// The picker of the deep linking session `session`.
    pub(crate) fn picker(&self, session: &str) -> Url {
        below(&self.deep_linking, session)
    }

    /// Where the page that asks a learner posts their choice `choice`.
    pub(crate) fn launch_choice(&self, choice: &str) -> Url {
        below(&self.launch, choice)
    }
}

/// `url` with `segment` at the end of its path.
fn below(url: &Url, segment: &str) -> Url {
    let mut url = url.clone();
    url.path_segments_mut()
        .expect("an http:// or https:// URL has a path")
        .push(segment);
    url
}

/// The configuration of `serve`, from the `PROVATIA_LTI_*` variables.
#[derive(Debug, Clone)]
pub struct Configuration {
    /// The PostgreSQL URL of the tool's database.
    pub database_url: DatabaseUrl,
    /// The URLs of the tool's endpoints.
    pub public_urls: PublicUrls,
    /// The base URL of the kernel the tool is a client of.
    pub kernel_url: KernelUrl,
    /// The address the tool listens on.
    pub listen_address: SocketAddr,
    /// The directory of the built `@provatia/player` bundle, which the
    /// tool serves to the browsers it shows the player in.
    pub player_directory: PathBuf,
    /// The base URL of the OpenTelemetry collector, without a trailing `/`;
    /// `None` exports nothing.
    pub otlp_endpoint: Option<String>,
    /// The keys the tool's secrets are sealed under.
    pub secret_keys: SealingKeys,
}

impl Configured for Configuration {
    const PREFIX: &'static str = PREFIX;

    fn from_variables(variables: &Variables) -> Result<Self, ConfigurationError> {
        Ok(Self {
            database_url: variables.postgres_url(DATABASE_URL)?,
            public_urls: PublicUrls::under(&variables.base_url(PUBLIC_URL)?),
            kernel_url: kernel_url(variables)?,
            listen_address: variables.listen_address(LISTEN_ADDRESS, DEFAULT_LISTEN_ADDRESS)?,
            player_directory: variables.absolute_path(PLAYER_DIRECTORY, PLAYER_DIRECTORY_VALUE)?,
            otlp_endpoint: variables.otlp_endpoint(OTLP_ENDPOINT)?,
            secret_keys: SECRET_KEYS.read(variables)?,
        })
    }
}

/// The configuration of `platform`, which reads the scopes of an API
/// credential from the kernel, and of `link bind`, which reads the delivery
/// it binds a link to, from the `PROVATIA_LTI_*` variables.
#[derive(Debug)]
pub struct KernelConfiguration {
    /// The PostgreSQL URL of the tool's database.
    pub database_url: DatabaseUrl,
    /// The base URL of the kernel the tool is a client of.
    pub kernel_url: KernelUrl,
    /// The keys the tool's secrets are sealed under.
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

/// The configuration of `key rotate`, `replace-key`, and
/// `replace-lost-key`, from the `PROVATIA_LTI_*` variables.
#[derive(Debug)]
pub struct KeyConfiguration {
    /// The PostgreSQL URL of the tool's database.
    pub database_url: DatabaseUrl,
    /// The keys the tool's secrets are sealed under.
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

/// The configuration of `migrate`, which uses the tool's database alone,
/// from the `PROVATIA_LTI_*` variables.
#[derive(Debug)]
pub struct DatabaseConfiguration {
    /// The PostgreSQL URL of the tool's database.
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

    /// 32 bytes of 7, in base64.
    const KEY: &str = "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc=";

    fn complete() -> Vec<(&'static str, &'static str)> {
        vec![
            (DATABASE_URL, "postgres://tool@127.0.0.1/tool"),
            (PUBLIC_URL, "https://tool.example/lti/"),
            (KERNEL_URL, "https://kernel.example"),
            (PLAYER_DIRECTORY, "/srv/provatia-player"),
            (SECRET_KEY, KEY),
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
            "0.0.0.0:8081".parse().expect("an address")
        );
        assert_eq!(
            configuration.public_urls.key_set.as_str(),
            "https://tool.example/lti/jwks"
        );
    }

    #[test]
    fn each_required_variable_is_named_when_missing() {
        for missing in [
            DATABASE_URL,
            PUBLIC_URL,
            KERNEL_URL,
            PLAYER_DIRECTORY,
            SECRET_KEY,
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
    fn a_command_reads_the_variables_it_uses_alone() {
        let read = |variables: &[(&str, &str)]| variables.iter().copied().collect::<Variables>();
        let database = (DATABASE_URL, "postgres://tool@127.0.0.1/tool");
        DatabaseConfiguration::from_variables(&read(&[database])).expect("the database alone");
        KeyConfiguration::from_variables(&read(&[database, (SECRET_KEY, KEY)]))
            .expect("the database and the key");
        for (error, named) in [
            (
                KeyConfiguration::from_variables(&read(&[database])).err(),
                SECRET_KEY,
            ),
            (
                KernelConfiguration::from_variables(&read(&[database, (SECRET_KEY, KEY)])).err(),
                KERNEL_URL,
            ),
            (
                KernelConfiguration::from_variables(&read(&[
                    database,
                    (KERNEL_URL, "https://kernel.example"),
                ]))
                .err(),
                SECRET_KEY,
            ),
        ] {
            assert_eq!(error.expect("a missing variable").variable, named);
        }
    }

    #[test]
    fn an_invalid_value_is_named() {
        let mut variables = complete();
        variables.push((LISTEN_ADDRESS, "port 80"));
        let error = read(variables).expect_err("an invalid address");
        assert_eq!(error.variable, LISTEN_ADDRESS);
        assert!(
            matches!(error.failure, ConfigurationFailure::Invalid { .. }),
            "{error}"
        );
    }

    #[test]
    fn a_url_variable_that_is_not_an_http_base_url_is_named() {
        for (variable, value) in [
            (PUBLIC_URL, "mailto:tool@example.org"),
            (PUBLIC_URL, "https://tool.example/?tenant=7"),
            (PUBLIC_URL, "https://tool.example/#lti"),
            (KERNEL_URL, "mailto:kernel@example.org"),
            (KERNEL_URL, "https://kernel.example/#v1"),
            (KERNEL_URL, "https://kernel.example/provatia/"),
            (KERNEL_URL, "https://tool:secret@kernel.example"),
            (PUBLIC_URL, "https://tool:secret@tool.example/"),
        ] {
            let mut variables = complete();
            variables.retain(|(name, _)| *name != variable);
            variables.push((variable, value));
            let error = read(variables).expect_err("an invalid URL");
            assert_eq!(error.variable, variable, "{value}");
            assert!(!format!("{error:?}").contains("secret"), "{error:?}");
        }
    }
}
