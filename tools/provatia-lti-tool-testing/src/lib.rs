//! Helpers for the tests of the LTI tool, which both of its test binaries
//! use: the tool's database, created for the test and migrated; the tool,
//! served on a local port; the test learning platform, registered with the
//! tool; an instructor's deep linking through the two; and a delivery as the
//! kernel serves it.

mod database;
mod deep_linking;
mod delivery;
mod executable;
mod installation;
mod registration;

pub use database::{SECRET_KEY, ToolDatabase, secret_keys};
pub use deep_linking::DeepLinking;
pub use delivery::served_delivery;
pub use installation::{Installation, player_directory};
pub use registration::{DEPLOYMENT_ID, SECOND_CLIENT_ID};
