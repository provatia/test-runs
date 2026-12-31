//! The assessment platform: organisations, staff, candidate records,
//! examinations, admission, marking, results, cohort scores, and score
//! boards, on the kernel's public API.
//!
//! The executable `provatia-platform` is the assessment platform; this
//! library holds its parts, which its tests use. `docs/platform.md`
//! describes how it works, and `docs/platform-api/` its HTTP API.
//!
//! A subject is a module, whose storage, rules, and endpoints stand together:
//! in one file, or, where that would be long, with the endpoints in a module
//! `endpoints` beside them. `endpoints` of the crate is the list of them all,
//! `state` what they share while an instance serves, and `api` what they are
//! written with. The modules without endpoints serve several subjects.
//!
//! What is `pub` is what the executable and the tests name.

#![cfg_attr(not(test), warn(clippy::disallowed_methods))]
#![expect(
    rustdoc::private_intra_doc_links,
    reason = "the library's documentation is read beside its source, private items included"
)]

pub mod access;
mod access_needs;
pub mod admission;
pub mod api;
mod archive;
pub mod candidates;
pub mod cohort_scoring;
pub mod configuration;
pub mod content;
pub mod csv;
pub mod database;
mod decimals;
pub mod endpoints;
pub mod examinations;
pub mod expiry;
pub mod following;
pub mod id;
mod imports;
pub mod instance;
pub mod invigilation;
pub mod kernel;
pub mod key_replacement;
pub mod marking;
pub mod metrics;
mod notifications;
mod organization_settings;
pub mod organizations;
mod outages;
pub mod pages;
mod pictures;
mod platform_credentials;
pub mod queue;
pub mod records;
pub mod results;
mod safe_exam_browser;
mod score_board;
pub mod score_reports;
pub mod staff;
pub mod state;
mod text;
mod turns;
pub mod worker;
