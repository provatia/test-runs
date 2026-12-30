//! Why a test session rejects an input.

use std::time::Duration;

use provatia_qti::Identifier;
use thiserror::Error;

use super::{ItemKey, ItemVersionError, Move};
use crate::item_session::ItemInputError;

/// The rule that an input a test session rejected broke: an open test, the
/// session's own content, the moves of its part, its items, the item
/// sessions restored, and the rules of each item session. The session is left
/// as it was, so a corrected input can follow.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TestInputError {
    /// The test has ended.
    #[error("the test has ended")]
    Closed,
    /// The session is suspended, and accepts no candidate input.
    #[error("the session is suspended")]
    Suspended,
    /// The session awaits a stage of an adaptive section, and accepts no
    /// candidate input.
    #[error("the session awaits a stage of an adaptive section")]
    AwaitingStage,
    /// The session awaits the opening of a scheduled test part, and accepts
    /// no candidate input.
    #[error("the session awaits the opening of a test part")]
    AwaitingOpening,
    /// The stage, or the answer to a last report, is of this adaptive
    /// section, of which the session awaits none.
    #[error("the session awaits no answer of a CAT engine for {0}")]
    NotAwaiting(Identifier),
    /// The stage names this item reference, which the adaptive section does
    /// not hold, or which the session presents already or the stage names
    /// twice.
    #[error("the stage cannot present item {0}")]
    OutsidePool(Identifier),
    /// The stage returns a value of this outcome variable, which the test
    /// declares with another cardinality or base type.
    #[error("the stage returns a value for {0} that does not fit its declaration")]
    StageOutcome(Identifier),
    /// The stage returns a value of an outcome variable of this item, which
    /// the item declares with another cardinality or base type.
    #[error(
        "the stage returns a value for {outcome} of the item {item} that does not fit its declaration"
    )]
    StageItemOutcome {
        /// The identifier of the item's reference.
        item: Identifier,
        /// The outcome variable.
        outcome: Identifier,
    },
    /// The input resumes a session that is not suspended.
    #[error("the session is not suspended")]
    NotSuspended,
    /// The content given is not the one the session was created or restored
    /// with: it has no item at the candidate's position, or lacks the item
    /// reference of an item the input needs, or, where it fixes the plan,
    /// places it elsewhere.
    #[error("the content is not the one the session runs")]
    OtherContent,
    /// The move goes outside the test part or names no item of it.
    #[error("the move {0} is not available")]
    Move(Move),
    /// The move leaves a timed unit before its minimum time has passed,
    /// which it has after this time.
    #[error("the move leaves a timed unit {:.3} seconds before its minimum time", .0.as_secs_f64())]
    MinimumTime(Duration),
    /// The time granted names no test, test part, section, or item
    /// reference of the content by this identifier.
    #[error("the test has no timed unit {0}")]
    UnknownScope(Identifier),
    /// The time granted extends a unit, by its identifier, to which no
    /// maximum time applies.
    #[error("no maximum time applies to {0}")]
    NoMaximum(Identifier),
    /// The time granted extends a unit, by its identifier, that has ended,
    /// that the candidate has left for good, or that the session does not
    /// present.
    #[error("the candidate has no time in {0} any more")]
    UnitEnded(Identifier),
    /// The input submits an item of a test part that submits its items
    /// together, when it ends.
    #[error("the test part submits its items together when it ends")]
    Simultaneous,
    /// The session presents no item of this key.
    #[error("the session presents no item {0}")]
    UnknownItem(ItemKey),
    /// The input submits or leaves this item, which its item session control
    /// does not allow to be skipped, and the candidate has given it no
    /// response.
    #[error("item {0} may not be skipped, and has no response")]
    Skipped(ItemKey),
    /// The input comments on this item, on which its item session control
    /// allows no comment.
    #[error("item {0} takes no comment")]
    Comment(ItemKey),
    /// The input names this item, which the candidate cannot be at: it is not
    /// the current one of a test part navigated in linear mode, or belongs to
    /// another test part.
    #[error("the candidate cannot be at item {0}")]
    NotCurrent(ItemKey),
    /// The item's session rejected the input.
    #[error("the item session rejected the input")]
    Item(#[source] ItemInputError),
    /// The test does not take the version an item is re-evaluated against.
    #[error("the test does not take the version of the item")]
    ItemVersion(#[source] ItemVersionError),
    /// The input needs the session of an item that was not restored.
    #[error("the session of item {0} was not restored")]
    NotRestored(ItemKey),
    /// The input ends a timed unit whose maximum time has elapsed, which
    /// needs every item and the whole plan, in a session restored with only
    /// its items.
    #[error("a time limit has elapsed, and the session was restored without its plan")]
    PlanNotRestored,
    /// The context a session is created with gives a value of this
    /// variable, which neither the test nor an item of it declares as a
    /// context variable, or which does not have the cardinality and base
    /// type of a declaration of it.
    #[error(
        "the context gives a value of {0}, which no context declaration of the test or its items takes"
    )]
    ContextVariable(Identifier),
    /// A test outcome takes an external score once the test has ended.
    #[error("the test has not ended")]
    NotEnded,
    /// The test declares no outcome of this identifier `external-scored`.
    #[error("the test declares no externally scored outcome {0}")]
    NotExternallyScored(Identifier),
    /// The value given the test's outcome does not have its declared
    /// cardinality and base type.
    #[error("the value given {0} does not have its declared cardinality and base type")]
    WrongType(Identifier),
}
