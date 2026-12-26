//! Where a test session is in its lifecycle.

use provatia_qti::Identifier;

use super::record::RecordedState;
use crate::saved::RestoreError;

/// Where a test session is in its lifecycle. A suspended session, and one
/// awaiting a stage, record whether the session had accepted an input, so
/// that it takes it up again as it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Phase {
    /// The session is created, and has accepted no input.
    Initial,
    /// The candidate is taking the test.
    Interacting,
    /// The session is suspended, awaiting a stage of this adaptive section
    /// when it was suspended while it awaited one.
    Suspended {
        begun: bool,
        awaiting: Option<Identifier>,
    },
    /// The session awaits a stage of this adaptive section.
    Awaiting { section: Identifier, begun: bool },
    /// The test has ended.
    Closed,
}

impl Phase {
    /// The phase of a session that takes up the test again, which had accepted
    /// an input where it is `begun`.
    pub(super) fn taken_up(begun: bool) -> Self {
        if begun {
            Phase::Interacting
        } else {
            Phase::Initial
        }
    }

    /// The phase the test-level part records as its state, its suspension,
    /// and the stage it awaits.
    pub(super) fn recorded_as(
        state: RecordedState,
        suspended: bool,
        awaiting: Option<Identifier>,
    ) -> Result<Self, RestoreError> {
        let begun = state == RecordedState::Interacting;
        match (state, suspended, awaiting) {
            (RecordedState::Closed, false, None) => Ok(Phase::Closed),
            (RecordedState::Closed, ..) => Err(RestoreError::Lifecycle),
            (_, true, awaiting) => Ok(Phase::Suspended { begun, awaiting }),
            (_, false, Some(section)) => Ok(Phase::Awaiting { section, begun }),
            (_, false, None) => Ok(Self::taken_up(begun)),
        }
    }

    /// The state, the suspension, and the stage awaited, that the test-level
    /// part records.
    pub(super) fn recorded(&self) -> (RecordedState, bool, Option<Identifier>) {
        let state = |begun: bool| {
            if begun {
                RecordedState::Interacting
            } else {
                RecordedState::Initial
            }
        };
        match self {
            Phase::Initial => (RecordedState::Initial, false, None),
            Phase::Interacting => (RecordedState::Interacting, false, None),
            Phase::Suspended { begun, awaiting } => (state(*begun), true, awaiting.clone()),
            Phase::Awaiting { section, begun } => (state(*begun), false, Some(section.clone())),
            Phase::Closed => (RecordedState::Closed, false, None),
        }
    }

    /// Whether the session has accepted an input.
    pub(super) fn begun(&self) -> bool {
        match self {
            Phase::Initial => false,
            Phase::Interacting | Phase::Closed => true,
            Phase::Suspended { begun, .. } | Phase::Awaiting { begun, .. } => *begun,
        }
    }

    /// The adaptive section whose stage the session awaits, suspended or
    /// not.
    pub(super) fn awaiting(&self) -> Option<&Identifier> {
        match self {
            Phase::Awaiting { section, .. }
            | Phase::Suspended {
                awaiting: Some(section),
                ..
            } => Some(section),
            Phase::Initial
            | Phase::Interacting
            | Phase::Suspended { awaiting: None, .. }
            | Phase::Closed => None,
        }
    }
}
