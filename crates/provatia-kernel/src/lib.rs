//! The Provatia kernel: the content, deliveries, attempts, results, and
//! event log of every tenant, behind a public HTTP API.
//!
//! The binary `provatia-kernel` runs it; this library holds its parts so that
//! its tests can reach them.

#![cfg_attr(not(test), warn(clippy::disallowed_methods))]

mod api;
pub mod asset_urls;
mod attempts;
mod cat_engines;
pub mod collection;
pub mod configuration;
mod content;
pub mod database;
mod deliveries;
pub mod endpoints;
mod events;
pub mod expiry;
pub mod id;
pub mod instance;
mod jobs;
pub mod key_replacement;
pub mod leases;
mod metrics;
mod outages;
mod queue;
mod secret;
pub mod storage;
pub mod tenancy;
pub mod tenant_deletion;
mod timestamps;
mod turns;
