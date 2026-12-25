//! The Provatia LTI 1.3 tool, a client of the kernel's public API.
//!
//! The executable `provatia-lti-tool` is the tool; this library holds its
//! parts, which its tests use. `docs/lti-tool.md` describes its
//! configuration, commands, and endpoints.

pub mod binding;
pub mod configuration;
pub mod database;
mod deep_linking;
pub mod deep_links;
pub mod endpoints;
mod health;
pub mod id;
pub mod key_replacement;
mod launch;
pub mod links;
mod metrics;
mod pages;
mod paths;
mod published_score;
pub mod registrations;
pub mod score_publication;
pub mod serve;
pub mod signing_keys;
pub mod state;
