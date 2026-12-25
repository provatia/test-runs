//! The slider interaction, through which the candidate selects a number
//! between two bounds.

use super::Prompt;
use crate::content::CommonAttributes;
use crate::content::Orientation;
use crate::content::walk::walk_fields;
use crate::diagnostics::Location;
use crate::read::{Attributes, Children, Read, Reporter};
use crate::simple_types::{Identifier, Lexical, NonNegative, Positive};
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::xml::Element;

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

impl SliderInteraction {
    pub(super) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let response_identifier = attributes.required(reporter, "response-identifier");
        let lower_bound = attributes
            .required(reporter, "lower-bound")
            .map(|NonNegative(bound)| bound);
        let upper_bound = attributes
            .required(reporter, "upper-bound")
            .map(|NonNegative(bound)| bound);
        let step = attributes
            .optional(reporter, "step")
            .map(|step| step.map(|Positive(step)| step));
        let step_label = attributes.optional(reporter, "step-label");
        let orientation = attributes.optional(reporter, "orientation");
        let reverse = attributes.optional(reporter, "reverse");
        let common = CommonAttributes::read(reporter, attributes);
        let mut children = Children::new(reporter, element);
        let prompt = children.read_optional(reporter, "qti-prompt", Prompt::read);
        children.finish(reporter);
        Ok(Self {
            response_identifier: response_identifier?,
            lower_bound: lower_bound?,
            upper_bound: upper_bound?,
            step: step?,
            step_label: step_label?,
            orientation: orientation?,
            reverse: reverse?,
            attributes: common?,
            prompt: prompt?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for SliderInteraction {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("response-identifier", &self.response_identifier)
            .with("lower-bound", &self.lower_bound)
            .with("upper-bound", &self.upper_bound)
            .with_optional("step", self.step.as_ref())
            .with_optional("step-label", self.step_label.as_ref())
            .with_optional("orientation", self.orientation)
            .with_optional("reverse", self.reverse.as_ref());
        writer.elements(
            "qti-slider-interaction",
            self.attributes.written(attributes),
            |writer| write::each(writer, self.prompt.as_slice()),
        );
    }
}

walk_fields!(part SliderInteraction { prompt });
