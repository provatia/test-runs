//! The end attempt interaction, through which the candidate ends the
//! attempt.

use crate::content::CommonAttributes;
use crate::diagnostics::Location;
use crate::element::element;
use crate::simple_types::{Identifier, Lexical};

/// A `qti-end-attempt-interaction`: a control, typically asking for a
/// hint, that ends the attempt and sets its response variable to true.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndAttemptInteraction {
    /// The response variable set to true when the candidate ends the
    /// attempt through this control.
    pub response_identifier: Identifier,
    /// The label of the control, such as `Hint`.
    pub title: String,
    /// The `count-attempt` flag, which the XSD types as a boolean and the
    /// QTI 3.0.1 information model describes as limiting the attempts made
    /// through the interaction, such as the number of hints.
    pub count_attempt: Option<Lexical<bool>>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// Where it was read from.
    pub location: Location,
}

element!(part EndAttemptInteraction at location = "qti-end-attempt-interaction" [
    response_identifier, title, count_attempt, ..attributes
] {});
