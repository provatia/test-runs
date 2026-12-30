#![doc = include_str!("../README.md")]

mod background;
pub mod bundle;
mod command;
mod configuration;
mod database;
pub mod frame_scripts;
pub mod headers;
pub mod health;
pub mod key_replacement;
pub mod log;
pub mod notifications;
pub mod outages;
mod process;
pub mod schema;
pub mod sealing;
pub mod secret_key;
mod serve;
mod service_database;
pub mod telemetry;
pub mod transactions;
mod unread_body;

pub use background::{Background, LONGEST_RETRY_WAIT};
pub use command::{RefusalError, read_secret_line, refused_if, run_command};
pub use configuration::{
    ConfigurationError, ConfigurationFailure, Configured, DatabaseUrl, Variables,
    is_web_url_without_user_information,
};
pub(crate) use database::DATABASE_CONNECT_TIMEOUT;
pub use database::{
    connect_options, is_database_unavailable, lift_statement_timeout, open_pool, pool_attributes,
    pool_options, within,
};
pub use process::{Process, ProcessStartError, Service, app};
pub use serve::{ListenError, SHUTDOWN, Shutdown, TERMINATION_PERIOD};
pub use service_database::ServiceDatabase;

/// The version of the release, which every crate and executable shares.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
