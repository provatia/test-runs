//! Attempts: what a [`candidate`], a client through the [`management`]
//! endpoints, and the kernel in the [`background`] do with one. None of the
//! three needs another. What they share, an attempt and the ways it changes,
//! stands beside them and needs none of them.
//!
//! An attempt is stored in three kinds of row: its record, which every change
//! locks first and whose size does not grow with the test's length; its plan,
//! one row, fixed when the attempt starts, which holds what is kept of each
//! item before it is presented; and one item session row per item once the
//! item is presented, which holds what the plan does of its item. A change
//! reads the record and the item sessions of the items it restores, with the
//! plan where it may go to another item, and writes the record and the item
//! sessions it changes: a save reads and writes one of each, however long the
//! test.

/// The attempts that requests retrieve, as `attempt`, each with the key of
/// the item at its position, as `item_key`, completed by the conditions and
/// order given.
macro_rules! from_attempts_at_position {
    ($rest:literal) => {
        concat!(
            "FROM retrievable_attempts attempt
             LEFT JOIN LATERAL (
                 SELECT item_keys[attempt.position + 1] AS item_key FROM attempt_plans plan
                 WHERE plan.tenant_id = attempt.tenant_id AND plan.attempt_id = attempt.attempt_id
             ) AS planned ON true ",
            $rest
        )
    };
}

pub(crate) mod background;
pub(crate) mod candidate;
pub(crate) mod management;

mod accommodations;
mod breaks;
mod candidate_session_tokens;
mod completion;
mod deadlines;
mod effects;
mod files;
mod interaction_states;
mod plan;
mod presentation;
mod recorded;
mod reevaluation;
mod rejections;
mod responded;
mod result;
mod session;
mod stages;
mod status;
mod timers;
mod trail;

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
