//! The Provatia LTI 1.3 tool, a client of the kernel's public API.
//!
//! The executable `provatia-lti-tool` is the tool; this library holds its
//! parts, which its tests use. `docs/lti-tool.md` describes how it works.

#![cfg_attr(not(test), warn(clippy::disallowed_methods))]

mod attempts;
pub mod binding;
pub mod configuration;
pub mod database;
mod deep_linking;
pub mod deep_links;
pub mod endpoints;
pub mod expiry;
pub mod export;
pub mod id;
pub mod key_replacement;
mod launch;
pub mod links;
pub mod metrics;
mod pages;
mod paths;
mod published_score;
pub mod registrations;
pub mod score_publication;
pub mod signing_keys;
mod starts;
pub mod state;
