//! The slider interaction, through which the candidate selects a number
//! between two bounds.

use super::Prompt;
use crate::content::CommonAttributes;
use crate::content::Orientation;
use crate::diagnostics::Location;
use crate::element::element;
use crate::simple_types::{Identifier, Lexical, NonNegative, Positive};

/// A `qti-slider-interaction`: the candidate moves a control to a number
/// between two bounds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SliderInteraction {
    /// The response variable that holds the number the slider is set to.
    pub response_identifier: Identifier,
    /// The least number, at least 0, rounded down for an integer response.
    pub lower_bound: Lexical<f64>,
    /// The greatest number, at least 0, rounded up for an integer response.
    pub upper_bound: Lexical<f64>,
    /// The steps the control moves in, greater than 0 (interpretation
    /// INT-089 of the conformance suite); absent means 1 for an integer
    /// response and a scale taken as continuous for a float response
    /// (interpretation INT-021 of the conformance suite).
    pub step: Option<Lexical<f64>>,
    /// Whether each step is labelled, not only the ends; absent means false.
    pub step_label: Option<Lexical<bool>>,
    /// Whether the slider runs horizontally or vertically.
    pub orientation: Option<Orientation>,
    /// Whether the bounds are presented the other way round, as for a depth
    /// below sea level.
    pub reverse: Option<Lexical<bool>>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The question the number answers.
    pub prompt: Option<Prompt>,
    /// Where it was read from.
    pub location: Location,
}

element!(part SliderInteraction at location = "qti-slider-interaction" [
    response_identifier, lower_bound as NonNegative, upper_bound as NonNegative, step as Positive,
    step_label, orientation, reverse, ..attributes
] { prompt });
