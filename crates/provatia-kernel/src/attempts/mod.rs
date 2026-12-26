//! Attempts: what a candidate, an invigilator, and a client do with one, a
//! module each.
//!
//! An attempt is stored in three kinds of row: one plan row per item, fixed
//! when the attempt starts, which holds what is kept of the item before it
//! is presented; its record, which every change locks first and whose size
//! does not grow with the test's length; and one item session row per item
//! once the item is presented. A change reads the record and the rows of
//! the items it restores, and writes the record and the rows of the items it
//! changes, so neither grows with the test's length.

/// The attempts that requests retrieve, as `attempt`, each joined with the
/// plan row of the item at its position, as `planned`, completed by the
/// conditions and order given.
macro_rules! from_attempts_at_position {
    ($rest:literal) => {
        concat!(
            "FROM retrievable_attempts attempt
             LEFT JOIN attempt_plans planned ON planned.tenant_id = attempt.tenant_id
                 AND planned.attempt_id = attempt.attempt_id AND planned.plan_index = attempt.position ",
            $rest
        )
    };
}

mod accommodations;
pub(crate) mod annulment;
pub(crate) mod authentication;
pub(crate) mod breaks;
pub(crate) mod bulk_jobs;
pub(crate) mod candidate;
pub(crate) mod candidate_session_tokens;
mod changes;
pub(crate) mod comments;
pub(crate) mod completion;
pub(crate) mod corrected_content;
pub(crate) mod deadlines;
pub(crate) mod engine_calls;
pub(crate) mod erasure;
pub(crate) mod files;
pub(crate) mod following;
mod interaction_states;
pub(crate) mod interventions;
pub(crate) mod moves;
pub(crate) mod observation;
mod plan;
pub(crate) mod portable;
mod presentation;
mod recorded;
mod rejections;
pub(crate) mod removal;
pub(crate) mod rescoring;
mod responded;
pub(crate) mod responses;
pub(crate) mod result;
pub(crate) mod review;
mod session;
pub(crate) mod stages;
pub(crate) mod starting;
pub(crate) mod submission;
mod timers;
pub(crate) mod trail;

use provatia_api::member;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::api::problem::ApiError;
use crate::database::Transaction;
use crate::id::{AttemptId, TenantId};

/// Where an attempt stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
enum AttemptState {
    /// The candidate is taking it.
    InProgress,
    /// A client, the kernel, or its candidate for a break suspended it: its
    /// time stands still, and the candidate can only read its state, and
    /// return from the break.
    Suspended,
    /// It has ended, and can never be opened again.
    Completed,
}

impl member::Enumeration for AttemptState {}

/// Locks the record of the attempt `id` until `transaction` ends, as every
/// change to an attempt does first, and returns its tenant.
///
/// # Errors
///
/// Returns `not_found` for an attempt no request retrieves.
async fn lock(transaction: &mut Transaction, id: AttemptId) -> Result<TenantId, ApiError> {
    let tenant = sqlx::query_scalar(
        "SELECT tenant_id FROM retrievable_attempts WHERE attempt_id = $1 FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut **transaction)
    .await?;
    tenant.ok_or_else(|| not_found(id))
}

/// The problem of an attempt identifier that names no attempt.
fn not_found(id: AttemptId) -> ApiError {
    ApiError::not_found(format!("no attempt has the identifier {id}"))
}
