//! The assessment platform: organisations, staff, candidate records,
//! examinations, admission, marking, results, cohort scores, and score
//! boards, on the kernel's public API.
//!
//! The executable `provatia-platform` is the assessment platform; this
//! library holds its parts, which its tests use. `docs/platform.md`
//! describes its configuration and commands, and `docs/platform-api/` its
//! HTTP API.
//!
//! A subject is a module, whose storage, rules, and endpoints stand together:
//! in one file, or, where that would be long, with the endpoints in a module
//! `endpoints` beside them. `endpoints` of the crate is the list of them all,
//! `state` what they share while an instance serves, and `api` what they are
//! written with. The modules without endpoints serve several subjects.

pub mod access;
pub mod access_needs;
pub mod admission;
pub mod api;
pub mod candidates;
pub mod cohort_scoring;
pub mod configuration;
pub mod content;
pub mod csv;
pub mod database;
pub mod decimals;
pub mod endpoints;
pub mod examinations;
pub mod expiry;
pub mod following;
pub mod id;
pub mod imports;
pub mod invigilation;
pub mod kernel;
pub mod key_replacement;
pub mod marking;
pub mod metrics;
pub mod notifications;
pub mod organization_settings;
pub mod organizations;
pub mod pages;
pub mod pictures;
pub mod platform_credentials;
pub mod queue;
pub mod records;
pub mod results;
pub mod safe_exam_browser;
pub mod score_board;
pub mod score_reports;
pub mod serve;
pub mod staff;
pub mod state;
pub mod text;
pub mod turns;
