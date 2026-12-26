//! The tenants of an installation: which database holds the data of each,
//! what authenticates as one, and what it used.

pub(crate) mod authentication;
pub mod credentials;
mod directory;
pub mod scope;
pub mod tenants;
pub mod usage;

pub use self::directory::{Directory, TenantLookupError};
pub(crate) use self::tenants::{load_asset_key, load_event_key};
