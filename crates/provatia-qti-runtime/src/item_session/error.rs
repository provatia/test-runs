//! The inputs of an item session, and why it rejects one.

use std::fmt;

use provatia_qti::{BaseType, Cardinality, Identifier};
use thiserror::Error;

use super::{InvalidResponse, ItemState, Violation};

/// An input to an item session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemInput {
    /// Beginning an attempt.
    Begin,
    /// Recording responses.
    Respond,
    /// Ending an attempt.
    Submit,
    /// Suspending an attempt.
    Suspend,
    /// Resuming a suspended attempt.
    Resume,
    /// Supplying an external score.
    ExternalScore,
    /// Playing the media of a media interaction.
    Play,
    /// Re-evaluating against another version of the item.
    Reevaluate,
}

impl fmt::Display for ItemInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ItemInput::Begin => "beginning an attempt",
            ItemInput::Respond => "responding",
            ItemInput::Submit => "ending an attempt",
            ItemInput::Suspend => "suspending an attempt",
            ItemInput::Resume => "resuming an attempt",
            ItemInput::ExternalScore => "supplying an external score",
            ItemInput::Play => "playing media",
            ItemInput::Reevaluate => "re-evaluating against another version",
        })
    }
}

/// The rule that an input an item session rejected broke: the session's own
/// content, the state it needs, and the responses its interactions can
/// produce. The session is left as it was, so a corrected input can follow.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ItemInputError {
    /// The content given is not that of the item the session was created or
    /// restored with: its item has another identifier, or declares other
    /// response, outcome, template, or context variables.
    #[error("the content is not that of the session's item")]
    OtherContent,
    /// The input needs the session in a state it is not in.
    #[error("{input} is not possible while the item session is {state}")]
    WrongState {
        /// The input rejected.
        input: ItemInput,
        /// The session's state.
        state: ItemState,
    },
    /// A response names a variable the item does not declare as a response.
    #[error("the item declares no response variable {0}")]
    UnknownResponse(Identifier),
    /// A response names a response variable no interaction of the item is
    /// bound to, so no response to it can be given.
    #[error("no interaction of the item is bound to {0}")]
    Unbound(Identifier),
    /// A response, a play, or the end of an attempt names the response
    /// variable of an interaction inside feedback or template content the
    /// session's variables hide, which the candidate cannot operate.
    #[error("the interaction bound to {0} is hidden")]
    Hidden(Identifier),
    /// An external score names an outcome the item does not declare
    /// `external-scored`.
    #[error("the item declares no externally scored outcome {0}")]
    NotExternallyScored(Identifier),
    /// An external score of this outcome is NULL, which supplies no value.
    #[error("the external score of {0} is NULL")]
    NullExternalScore(Identifier),
    /// A value given for a variable, a response, an external score, a
    /// template default, or a context value, does not have the cardinality
    /// and base type the variable is declared with.
    #[error(
        "a value of {variable} must have {cardinality} cardinality and base type {}",
        .base_type.map_or_else(|| "none".to_owned(), |base_type| base_type.to_string())
    )]
    WrongType {
        /// The variable the value is for.
        variable: Identifier,
        /// Its declared cardinality.
        cardinality: Cardinality,
        /// Its declared base type.
        base_type: Option<BaseType>,
    },
    /// A template default names a variable the item does not declare as a
    /// template variable.
    #[error("the item declares no template variable {0}")]
    NotATemplate(Identifier),
    /// A context value names a variable the item does not declare as a
    /// context variable.
    #[error("the item declares no context variable {0}")]
    NotAContextVariable(Identifier),
    /// A play names a response variable no media interaction is bound to.
    #[error("no media interaction of the item is bound to {0}")]
    NoMedia(Identifier),
    /// The end of an attempt names a response variable no end-attempt
    /// interaction is bound to.
    #[error("no end-attempt interaction of the item is bound to {0}")]
    NoEndAttempt(Identifier),
    /// The version a session is re-evaluated against declares this
    /// response variable with another cardinality or base type, or only
    /// one of the version and the session's content declares it.
    #[error("the version does not declare the response variable {0} as the item does")]
    DifferentResponse(Identifier),
    /// The responses of the session that is re-evaluated are lost, so that
    /// the version would score them as none given.
    #[error("the responses to the item are lost, and only its annulment scores it")]
    LostResponses,
    /// The version a session is re-evaluated against is adaptive, and the
    /// candidate made several attempts: its outcomes build on those of each
    /// attempt, whose responses the session keeps for the last one alone.
    #[error(
        "the outcomes of an adaptive item depend on earlier attempts, whose responses are not kept"
    )]
    EarlierAttempts,
    /// The version a session is re-evaluated against shows the candidate
    /// other values than they received, so that it would score their answer
    /// against a question they never saw.
    #[error("the version gives the candidate other values than those they were shown")]
    OtherValues,
    /// A play goes beyond the `max-plays` of the media interaction bound to
    /// the response variable.
    #[error(
        "the media of the interaction bound to {variable} may be played at most {allowed} times"
    )]
    PlayLimit {
        /// The response variable that counts the plays.
        variable: Identifier,
        /// The interaction's `max-plays`.
        allowed: u64,
    },
    /// The attempt does not end: the session validates responses, and these
    /// break constraints of their interactions, each constraint broken
    /// named, in the order of the response variables and of the
    /// constraints.
    #[error("{}", joined(.0))]
    Constraints(Vec<BrokenConstraint>),
    /// Responses are not ones the interactions bound to their variables can
    /// produce: each response refused, in the order of the response
    /// variables.
    #[error("{}", joined(.0))]
    Responses(Vec<RefusedResponse>),
}

/// A response that breaks a constraint its interaction declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrokenConstraint {
    /// The response variable of the interaction.
    pub variable: Identifier,
    /// The constraint broken.
    pub violation: Violation,
}

impl fmt::Display for BrokenConstraint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the response to {} {}", self.variable, self.violation)
    }
}

/// A response that is not one the interaction bound to its variable can
/// produce.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusedResponse {
    /// The response variable the response is for.
    pub variable: Identifier,
    /// Why the interaction cannot produce it.
    pub invalid: InvalidResponse,
}

impl fmt::Display for RefusedResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the response to {} {}", self.variable, self.invalid)
    }
}

/// `items`, separated by semicolons.
fn joined(items: &[impl fmt::Display]) -> String {
    let items: Vec<String> = items.iter().map(ToString::to_string).collect();
    items.join("; ")
}
