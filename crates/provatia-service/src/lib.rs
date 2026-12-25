#![doc = include_str!("../README.md")]

pub mod bundle;
mod command;
mod configuration;
mod database;
pub mod frame_scripts;
pub mod headers;
pub mod key_replacement;
pub mod log;
pub mod notifications;
pub mod schema;
pub mod sealing;
pub mod secret_key;
mod serve;
pub mod telemetry;
pub mod transactions;

pub use command::{RefusalError, read_secret_line, refused_if, run_command};
pub use configuration::{
    ConfigurationError, ConfigurationFailure, Configured, DatabaseUrl, Variables,
    is_host_without_user_information, is_web_url_without_user_information,
};
pub use database::{
    DATABASE_CONNECT_TIMEOUT, connect_options, is_database_unavailable, pool_attributes,
    pool_options, report_pool_use, within,
};
pub use serve::{EXIT_MARGIN, ListenError, Listener, SHUTDOWN, Shutdown, TERMINATION_PERIOD};

/// The version of the release, which every crate and executable shares.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
