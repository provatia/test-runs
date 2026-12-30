//! Helpers for the tests of more than one crate, which `README.md` lists.

mod collector;
mod commands;
pub mod content;
mod cutting_proxy;
mod description;
mod exchange;
mod foreign_keys;
mod freezing_proxy;
mod http;
mod local_server;
mod log_capture;
mod owned_rows;
mod port;
mod process;
mod proxy;
mod removal;
mod schema;
mod stand_in;
mod statement_log;
mod test_database;
mod test_run;
mod time;

pub use collector::metric_data;
pub use commands::assert_commands_told;
pub use cutting_proxy::{Cut, CuttingProxy};
pub use description::Description;
pub use exchange::Exchange;
pub use foreign_keys::foreign_keys_without_an_index;
pub use freezing_proxy::FreezingProxy;
pub use http::{http_client, http_client_builder};
pub use local_server::LocalServer;
pub use log_capture::LogCapture;
pub use owned_rows::{refuse_limited_deletions, rows_by_table};
pub use port::free_address;
pub use process::{output, output_with_input, output_within, stops_while_it_starts};
pub use removal::remove_on_drop;
pub use schema::{validate_against_schema, validate_all_against_schema};
pub use stand_in::StandIn;
pub use statement_log::{LoggedStatement, StatementLog};
pub use test_database::{
    TestDatabase, database_now, end_waiting_connections, pass_time, server_url, wait_for_locks,
};
pub use time::seconds_since_epoch;

use std::time::Duration;

/// The connect timeout of a test's request to a service, the database
/// included.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// The total timeout of a test's request to a service, of one statement, or
/// of a child process.
pub const TOTAL_TIMEOUT: Duration = Duration::from_mins(1);
