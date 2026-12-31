//! The assessment platform on a database of its own.

// The longest are named to begin first (docs/testing.md, "In CI").
mod a_vanished_server;
mod access_codes;
mod api;
mod assembled_tests;
mod assignments;
mod audit;
mod bounds;
mod candidate_import;
mod candidates;
mod clocks;
mod cohort_scores;
mod computed_scores;
mod configuration;
mod confirmation;
mod cross_origin;
mod database;
mod device_cookies;
mod entries;
mod entry;
mod entry_refusals;
mod entry_states;
mod events;
mod examination_deletion;
mod examinations;
mod expiry;
mod following;
mod groups;
mod growth;
mod health;
mod idempotency;
#[path = "../instance/mod.rs"]
#[allow(
    dead_code,
    unused_imports,
    reason = "each test binary uses a part of them"
)]
mod instance;
mod kernel;
mod kernel_refusals;
mod key_replacement;
mod lists;
mod markers;
mod marking;
mod observation;
mod openapi;
mod operations;
mod organization_removal;
mod outages;
mod own;
mod pages;
mod photos;
mod plans;
mod platform_credentials;
mod preconditions;
mod promised_refusals;
mod question_changes;
mod question_files;
mod questions;
mod queue;
mod quit_passwords;
mod report_keys;
mod request_records;
mod rescoring_changes;
mod rescorings;
mod results;
mod retention;
mod right_answers;
mod roles;
mod rooms;
mod score_board;
mod score_reports;
mod scores_out_of_100;
mod secrets;
mod sessions;
mod shared_refusals;
mod staff;
mod staff_import;
mod staff_members;
mod start_codes;
mod stopping;
mod support;
mod test_templates;
mod text;
mod told_results;
mod withdrawals;
