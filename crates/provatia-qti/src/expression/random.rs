//! The expressions that draw a random number, with which template processing
//! gives template variables their values.

use crate::diagnostics::Location;
use crate::read::{Attributes, Children, Read, Reporter};
use crate::simple_types::NumberOrVariable;
use crate::write::WrittenAttributes;
use crate::xml::Element;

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

impl RandomInteger {
    pub(super) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let min = attributes.optional(reporter, "min");
        let max = attributes.required(reporter, "max");
        let step = attributes.optional(reporter, "step");
        attributes.finish(reporter);
        Children::new(reporter, element).finish(reporter);
        Ok(Self {
            min: min?,
            max: max?,
            step: step?,
            location: Location::of(element),
        })
    }

    pub(super) fn attributes(&self) -> WrittenAttributes<'_> {
        WrittenAttributes::new()
            .with_optional("min", self.min.as_ref())
            .with("max", &self.max)
            .with_optional("step", self.step.as_ref())
    }
}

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

impl RandomFloat {
    pub(super) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let min = attributes.optional(reporter, "min");
        let max = attributes.required(reporter, "max");
        attributes.finish(reporter);
        Children::new(reporter, element).finish(reporter);
        Ok(Self {
            min: min?,
            max: max?,
            location: Location::of(element),
        })
    }

    pub(super) fn attributes(&self) -> WrittenAttributes<'_> {
        WrittenAttributes::new()
            .with_optional("min", self.min.as_ref())
            .with("max", &self.max)
    }
}
