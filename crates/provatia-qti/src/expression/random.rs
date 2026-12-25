//! The expressions that draw a random number, with which template processing
//! gives template variables their values.

use crate::diagnostics::Location;
use crate::element::element;
use crate::simple_types::NumberOrVariable;

/// `qti-random-integer`: an integer drawn at random from `min` to `max`,
/// both included, among those `min` plus a multiple of `step`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RandomInteger {
    /// The lower bound of the integers drawn; absent means 0.
    pub min: Option<NumberOrVariable<i64>>,
    /// The upper bound of the integers drawn.
    pub max: NumberOrVariable<i64>,
    /// The distance between the integers that may be drawn; absent means 1.
    pub step: Option<NumberOrVariable<i64>>,
    /// Where it was read from.
    pub location: Location,
}

element!(RandomInteger at location [min, max, step] {});

/// `qti-random-float`: a float drawn at random from `min` to `max`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RandomFloat {
    /// The lower bound of the floats drawn; absent means 0.
    pub min: Option<NumberOrVariable<f64>>,
    /// The upper bound of the floats drawn.
    pub max: NumberOrVariable<f64>,
    /// Where it was read from.
    pub location: Location,
}

element!(RandomFloat at location [min, max] {});
