//! A binary's configuration: the environment variables whose names begin
//! with its prefix, and why one of them is missing or invalid.

use std::fmt;
use std::net::{IpAddr, SocketAddr};
use std::ops::Deref;
use std::path::PathBuf;
use std::str::FromStr;

use reqwest::Url;
use sqlx::postgres::{PgConnectOptions, PgSslMode};
use thiserror::Error;

/// What a PostgreSQL URL must be.
const POSTGRES_URL: &str = "a PostgreSQL URL, postgres://user:password@host:port/database, which for a host other than this machine ends in ?sslmode=verify-full, or in ?sslmode=disable for plain text inside a private network";
/// What a listen address must be.
const LISTEN_ADDRESS: &str = "an address and port, such as 127.0.0.1:8080";
/// What a collector's endpoint must be.
const OTLP_ENDPOINT: &str = "the http:// base URL of an OpenTelemetry collector, without a user name, a password, a query, or a fragment, such as http://127.0.0.1:4318";

/// What a base URL must be. Paths are appended to it, so it has no query or
/// fragment, and it is logged and shown to browsers, so it has no password.
const BASE_URL: &str =
    "an http:// or https:// URL without a user name, a password, a query, or a fragment";
/// What the base URL of a service must be whose paths a browser asks for at
/// the root of its origin.
const ROOT_URL: &str =
    "an http:// or https:// URL without a user name, a password, a path, a query, or a fragment";

/// The configuration of a command, read from the environment variables of its
/// binary that it uses.
pub trait Configured: Sized {
    /// What the names of the binary's variables begin with.
    const PREFIX: &'static str;

    /// Reads the configuration from `variables`.
    ///
    /// # Errors
    ///
    /// Returns the variable that is missing or holds an invalid value.
    fn from_variables(variables: &Variables) -> Result<Self, ConfigurationError>;

    /// Reads the configuration from the process's environment.
    ///
    /// # Errors
    ///
    /// Returns the variable that is missing or holds an invalid value,
    /// including one of the binary's that is not valid Unicode.
    fn from_environment() -> Result<Self, ConfigurationError> {
        Self::from_variables(&Variables::from_environment(Self::PREFIX)?)
    }
}

/// The PostgreSQL URL of a database, whose `Debug` leaves it out, since it
/// can hold a password.
#[derive(Clone, PartialEq, Eq)]
pub struct DatabaseUrl(String);

impl Deref for DatabaseUrl {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for DatabaseUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("DatabaseUrl").finish_non_exhaustive()
    }
}

/// The variables of a binary's prefix, as name and value.
pub struct Variables {
    variables: Vec<(String, String)>,
}

impl Variables {
    /// The variables of the process's environment whose names begin with
    /// `prefix`.
    ///
    /// # Errors
    ///
    /// Returns the first such variable whose value is not Unicode.
    pub fn from_environment(prefix: &str) -> Result<Self, ConfigurationError> {
        let variables = std::env::vars_os()
            .filter_map(|(name, value)| {
                // The prefix is ASCII, so a name that is not Unicode cannot
                // begin with it.
                let name = name
                    .into_string()
                    .ok()
                    .filter(|name| name.starts_with(prefix))?;
                Some(match value.into_string() {
                    Ok(value) => Ok((name, value)),
                    Err(_) => Err(ConfigurationError {
                        variable: name,
                        failure: ConfigurationFailure::NotUnicode,
                    }),
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self { variables })
    }

    /// The value of the variable `name`, if it is set.
    #[must_use]
    pub fn value(&self, name: &str) -> Option<&str> {
        self.variables
            .iter()
            .find(|(variable, _)| variable == name)
            .map(|(_, value)| value.as_str())
    }

    /// The variables whose names begin with `prefix`, in order of name.
    #[must_use]
    pub fn with_prefix(&self, prefix: &str) -> Vec<(&str, &str)> {
        let mut found: Vec<(&str, &str)> = self
            .variables
            .iter()
            .filter(|(name, _)| name.starts_with(prefix))
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        found.sort_unstable();
        found
    }

    /// The value of the variable `name`, which must be `requirement`.
    ///
    /// # Errors
    ///
    /// Returns that the variable is missing.
    pub fn required(
        &self,
        name: &str,
        requirement: &'static str,
    ) -> Result<&str, ConfigurationError> {
        self.value(name)
            .ok_or_else(|| ConfigurationError::missing(name, requirement))
    }

    /// The PostgreSQL URL the variable `name` holds.
    ///
    /// # Errors
    ///
    /// Returns that the variable is missing, holds no `postgres://` or
    /// `postgresql://` URL, or one that names another machine and states
    /// neither `sslmode=verify-full` nor `sslmode=disable`.
    pub fn postgres_url(&self, name: &str) -> Result<DatabaseUrl, ConfigurationError> {
        let url = self.required(name, POSTGRES_URL)?;
        if is_safe_postgres_url(url) {
            Ok(DatabaseUrl(url.to_owned()))
        } else {
            Err(ConfigurationError::invalid(name, POSTGRES_URL))
        }
    }

    /// The base URL the variable `name` holds.
    ///
    /// # Errors
    ///
    /// Returns that the variable is missing or holds no `http://` or
    /// `https://` URL, or one with a user name, a password, a query, or a
    /// fragment.
    pub fn base_url(&self, name: &str) -> Result<Url, ConfigurationError> {
        base_url(self.required(name, BASE_URL)?)
            .ok_or_else(|| ConfigurationError::invalid(name, BASE_URL))
    }

    /// The base URL the variable `name` holds, of a service whose paths a
    /// browser asks for at the root of its origin, so that it has no path.
    ///
    /// # Errors
    ///
    /// Returns that the variable is missing or holds no base URL, as
    /// [`Variables::base_url`] does, or one with a path.
    pub fn root_url(&self, name: &str) -> Result<Url, ConfigurationError> {
        base_url(self.required(name, ROOT_URL)?)
            .filter(|url| url.path() == "/")
            .ok_or_else(|| ConfigurationError::invalid(name, ROOT_URL))
    }

    /// The absolute path the variable `name` holds, which must be
    /// `requirement`.
    ///
    /// # Errors
    ///
    /// Returns that the variable is missing or holds a relative path.
    pub fn absolute_path(
        &self,
        name: &str,
        requirement: &'static str,
    ) -> Result<PathBuf, ConfigurationError> {
        Some(PathBuf::from(self.required(name, requirement)?))
            .filter(|path| path.is_absolute())
            .ok_or_else(|| ConfigurationError::invalid(name, requirement))
    }

    /// The address and port the variable `name` holds, or `default` when it
    /// is not set.
    ///
    /// # Errors
    ///
    /// Returns that the value is not an address and port.
    pub fn listen_address(
        &self,
        name: &str,
        default: SocketAddr,
    ) -> Result<SocketAddr, ConfigurationError> {
        self.value(name).map_or(Ok(default), |address| {
            address
                .parse()
                .map_err(|_| ConfigurationError::invalid(name, LISTEN_ADDRESS))
        })
    }

    /// The `http://` base URL of an OpenTelemetry collector's OTLP/HTTP
    /// receiver the variable `name` holds, without a trailing `/`, or `None`
    /// when it is not set.
    ///
    /// # Errors
    ///
    /// Returns that the value is no base URL, as [`Variables::base_url`] says,
    /// or one of another scheme.
    pub fn otlp_endpoint(&self, name: &str) -> Result<Option<String>, ConfigurationError> {
        self.value(name)
            .map(|endpoint| {
                base_url(endpoint)
                    .filter(|url| url.scheme() == "http")
                    .map(|url| url.as_str().trim_end_matches('/').to_owned())
                    .ok_or_else(|| ConfigurationError::invalid(name, OTLP_ENDPOINT))
            })
            .transpose()
    }
}

impl<N: Into<String>, V: Into<String>> FromIterator<(N, V)> for Variables {
    fn from_iter<I: IntoIterator<Item = (N, V)>>(variables: I) -> Self {
        Self {
            variables: variables
                .into_iter()
                .map(|(name, value)| (name.into(), value.into()))
                .collect(),
        }
    }
}

impl fmt::Debug for Variables {
    /// Names the variables without their values, which can hold passwords.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list()
            .entries(self.variables.iter().map(|(name, _)| name))
            .finish()
    }
}

/// A variable that is missing or holds an invalid value: the binary cannot
/// start until the operator corrects it.
#[derive(Debug, PartialEq, Error)]
#[error("{variable}")]
pub struct ConfigurationError {
    /// The variable's name.
    pub variable: String,
    /// Whether the variable is missing or its value invalid, and what it
    /// must be.
    #[source]
    pub failure: ConfigurationFailure,
}

/// Why a variable's value cannot be used.
#[derive(Debug, PartialEq, Error)]
pub enum ConfigurationFailure {
    /// It is not set, and must be `requirement`.
    #[error("is not set; it must be {requirement}")]
    Missing {
        /// What its value must be.
        requirement: &'static str,
    },
    /// Its value is not `requirement`.
    #[error("must be {requirement}")]
    Invalid {
        /// What its value must be.
        requirement: &'static str,
    },
    /// Its value is not Unicode.
    #[error("is not valid Unicode")]
    NotUnicode,
}

impl ConfigurationError {
    /// The error of `variable`, which is not set and must be `requirement`.
    #[must_use]
    pub fn missing(variable: &str, requirement: &'static str) -> Self {
        Self {
            variable: variable.to_owned(),
            failure: ConfigurationFailure::Missing { requirement },
        }
    }

    /// The error of `variable`, whose value is not `requirement`.
    #[must_use]
    pub fn invalid(variable: &str, requirement: &'static str) -> Self {
        Self {
            variable: variable.to_owned(),
            failure: ConfigurationFailure::Invalid { requirement },
        }
    }
}

/// Whether `url` is an `http://` or `https://` URL that carries no user name
/// or password, which a log of the URL would show.
#[must_use]
pub fn is_web_url_without_user_information(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
        && url.username().is_empty()
        && url.password().is_none()
}

/// The URL `text` is, when it is an `http://` or `https://` URL without a
/// user name, a password, a query, or a fragment.
fn base_url(text: &str) -> Option<Url> {
    Url::parse(text).ok().filter(|url| {
        is_web_url_without_user_information(url)
            && url.query().is_none()
            && url.fragment().is_none()
    })
}

/// Whether `text` is a PostgreSQL URL whose connections stay on this machine,
/// or go on over a network as the operator has written. Every other mode of
/// TLS lets in whoever answers: `sqlx` goes on in plain text for `allow`, and
/// for `prefer` when the server offers no TLS; `require` takes any
/// certificate; and `verify-ca` takes one for any name that an authority of
/// the machine has signed, since the file of `sslrootcert` only adds to them.
fn is_safe_postgres_url(text: &str) -> bool {
    let (Ok(url), Ok(options)) = (Url::parse(text), PgConnectOptions::from_str(text)) else {
        return false;
    };
    matches!(url.scheme(), "postgres" | "postgresql")
        && (matches!(
            options.get_ssl_mode(),
            PgSslMode::VerifyFull | PgSslMode::Disable
        ) || is_on_this_machine(&url, &options))
}

/// Whether the server of `url`, which `sqlx` reads as `options`, is on this
/// machine: behind a socket, or at a loopback address. The options do not
/// show a `hostaddr`, which takes the place of the host.
fn is_on_this_machine(url: &Url, options: &PgConnectOptions) -> bool {
    let host = options.get_host();
    let address = host.trim_matches(['[', ']']);
    let is_loopback = address.eq_ignore_ascii_case("localhost")
        || address
            .parse::<IpAddr>()
            .is_ok_and(|address| address.is_loopback());
    options.get_socket().is_some()
        || host.starts_with('/')
        || is_loopback && !url.query_pairs().any(|(name, _)| name == "hostaddr")
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::net::Ipv4Addr;

    const DEFAULT: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 8080);

    #[test]
    fn a_postgresql_url_is_read_and_anything_else_is_named() {
        let variables: Variables = [
            ("A_URL", "postgres://u:secret@localhost/d"),
            ("B_URL", "postgresql://u@localhost/d"),
            ("C_URL", "mysql://u:secret@localhost/d"),
        ]
        .into_iter()
        .collect();
        assert_eq!(
            variables.postgres_url("A_URL").as_deref(),
            Ok("postgres://u:secret@localhost/d")
        );
        assert_eq!(
            variables.postgres_url("B_URL").as_deref(),
            Ok("postgresql://u@localhost/d")
        );
        let shown = format!("{:?}", variables.postgres_url("A_URL"));
        assert!(!shown.contains("secret"), "{shown}");
        let invalid = variables.postgres_url("C_URL").expect_err("not PostgreSQL");
        assert_eq!(
            crate::log::chain(&invalid),
            format!("C_URL: must be {POSTGRES_URL}")
        );
        let missing = variables.postgres_url("D_URL").expect_err("not set");
        assert_eq!(
            crate::log::chain(&missing),
            format!("D_URL: is not set; it must be {POSTGRES_URL}")
        );
    }

    /// services/operations#Database on another machine
    #[test]
    fn a_database_on_another_machine_is_refused_unless_its_url_verifies_it_or_disables_tls() {
        let read = |url: &str| {
            let variables: Variables = [("A_URL", url)].into_iter().collect();
            variables.postgres_url("A_URL")
        };
        for accepted in [
            "postgres://u@localhost/d",
            "postgres://u@127.0.0.1:5433/d?sslmode=prefer",
            "postgres://u@[::1]/d",
            "postgres:///d",
            "postgres://u@%2Fvar%2Frun%2Fpostgresql/d",
            "postgres://u@db.example/d?host=/var/run/postgresql",
            "postgres://u@db.example/d?sslmode=verify-full",
            "postgres://u@db.example/d?application_name=a&ssl-mode=disable",
        ] {
            assert_eq!(read(accepted).as_deref(), Ok(accepted));
        }
        for refused in [
            "postgres://u:secret@db.example/d",
            "postgres://u:secret@db.example/d?application_name=sslmode",
            "postgres://u:secret@10.0.0.5/d",
            "postgres://u:secret@[fd00::5]/d",
            "postgres://u:secret@localhost.example/d",
            "postgres://u:secret@localhost/d?host=db.example",
            "postgres://u:secret@localhost/d?hostaddr=10.0.0.5",
            "postgres://u:secret@db.example/d?sslmode=allow",
            "postgres://u:secret@db.example/d?sslmode=prefer",
            "postgres://u:secret@db.example/d?sslmode=require",
            "postgres://u:secret@db.example/d?sslmode=verify-ca&sslrootcert=/ca.pem",
            "postgres://u:secret@db.example/d?sslmode=verify_full",
            "postgres://u:secret@db.example/d?sslmode=verify-full&sslmode=require",
        ] {
            let error = read(refused).expect_err(refused);
            assert_eq!(error, ConfigurationError::invalid("A_URL", POSTGRES_URL));
        }
    }

    #[test]
    fn a_base_url_has_no_password_that_a_log_could_show() {
        let variables: Variables = [
            ("A_URL", "https://kernel.example/provatia/"),
            ("B_URL", "mailto:kernel@example.org"),
            ("C_URL", "https://kernel.example/?tenant=7"),
            ("D_URL", "https://kernel.example/#v1"),
            ("E_URL", "https://operator:secret@kernel.example"),
            ("F_URL", "https://operator@kernel.example"),
            ("G_URL", "https://kernel.example"),
        ]
        .into_iter()
        .collect();
        let base = variables.base_url("A_URL").expect("a base URL");
        assert_eq!(base.as_str(), "https://kernel.example/provatia/");
        for refused in ["B_URL", "C_URL", "D_URL", "E_URL", "F_URL"] {
            let error = variables.base_url(refused).expect_err("no base URL");
            assert_eq!(error, ConfigurationError::invalid(refused, BASE_URL));
        }
        let root = variables.root_url("G_URL").expect("a base URL");
        assert_eq!(root.as_str(), "https://kernel.example/");
        for refused in ["A_URL", "B_URL", "C_URL", "D_URL", "E_URL", "F_URL"] {
            let error = variables.root_url(refused).expect_err("no root");
            assert_eq!(error, ConfigurationError::invalid(refused, ROOT_URL));
        }
    }

    #[test]
    fn a_listen_address_is_the_default_unless_set() {
        let unset: Variables = std::iter::empty::<(String, String)>().collect();
        assert_eq!(unset.listen_address("ADDRESS", DEFAULT), Ok(DEFAULT));
        let set: Variables = [("ADDRESS", "127.0.0.1:9000")].into_iter().collect();
        assert_eq!(
            set.listen_address("ADDRESS", DEFAULT),
            Ok("127.0.0.1:9000".parse().expect("an address"))
        );
        let invalid: Variables = [("ADDRESS", "port eight")].into_iter().collect();
        assert_eq!(
            invalid.listen_address("ADDRESS", DEFAULT),
            Err(ConfigurationError::invalid(
                "ADDRESS",
                "an address and port, such as 127.0.0.1:8080"
            ))
        );
    }

    #[test]
    fn variables_of_a_prefix_are_listed_in_order_of_name() {
        let variables: Variables = [("P_B", "2"), ("Q_A", "0"), ("P_A", "1")]
            .into_iter()
            .collect();
        assert_eq!(variables.with_prefix("P_"), [("P_A", "1"), ("P_B", "2")]);
    }

    #[test]
    fn debug_output_omits_the_values() {
        let variables: Variables = [("A_URL", "postgres://u:secret@localhost/d")]
            .into_iter()
            .collect();
        assert_eq!(format!("{variables:?}"), r#"["A_URL"]"#);
    }

    #[test]
    fn an_otlp_endpoint_is_an_http_url_without_its_trailing_slash() {
        let variables: Variables = [
            ("A_ENDPOINT", "http://collector:4318/"),
            ("B_ENDPOINT", "https://collector:4318"),
            ("C_ENDPOINT", "http://"),
            ("E_ENDPOINT", "http://user:secret@collector:4318"),
            ("F_ENDPOINT", "http://collector:4318?tenant=1"),
        ]
        .into_iter()
        .collect();
        assert_eq!(
            variables.otlp_endpoint("A_ENDPOINT"),
            Ok(Some("http://collector:4318".to_owned()))
        );
        for refused in ["B_ENDPOINT", "C_ENDPOINT", "E_ENDPOINT", "F_ENDPOINT"] {
            let error = variables.otlp_endpoint(refused).expect_err("not http://");
            assert_eq!(error, ConfigurationError::invalid(refused, OTLP_ENDPOINT));
        }
        assert_eq!(variables.otlp_endpoint("D_ENDPOINT"), Ok(None));
    }
}
