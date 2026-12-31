//! Where a test session is in its lifecycle.

use provatia_qti::Identifier;
use serde::{Deserialize, Serialize};

/// Where a test session is in its lifecycle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Phase {
    /// The candidate is taking the test.
    Interacting,
    /// The session awaits a stage of this adaptive section.
    Awaiting { section: Identifier },
    /// The session is suspended, awaiting a stage of this adaptive section
    /// when it was suspended while it awaited one.
    Suspended {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        awaiting: Option<Identifier>,
    },
    /// The test has ended.
    Closed,
}

impl Phase {
    /// The adaptive section whose stage the session awaits, suspended or
    /// not.
    pub(super) fn awaiting(&self) -> Option<&Identifier> {
        match self {
            Phase::Awaiting { section } => Some(section),
            Phase::Suspended { awaiting } => awaiting.as_ref(),
            Phase::Interacting | Phase::Closed => None,
        }
    }
}
