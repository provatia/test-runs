//! The slider interaction, whose response is a number between two bounds
//! on its steps.

use provatia_qti::content::SliderInteraction;
use provatia_qti::{Identifier, Single, VariableValue, decimal};

use super::{Interaction, InvalidResponse};
use crate::expression::Number;
use crate::unsupported::ItemSupportError;

/// A number from `lower` to `upper`, on `step` from `lower` when there is
/// one.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Slider {
    lower: f64,
    upper: f64,
    step: Option<f64>,
}

impl Slider {
    /// The slider `interaction`, bound to the response variable it names,
    /// or why the runtime does not run it: a step of 0 moves its control by
    /// no amount, so it allows no number but its lower bound, which no
    /// document describes.
    pub(super) fn bound(
        interaction: &SliderInteraction,
    ) -> Result<(&Identifier, Interaction), ItemSupportError> {
        let step = interaction.step.as_ref().map(|step| *step.value());
        if step == Some(0.0) {
            return Err(ItemSupportError::SliderStep(
                interaction.response_identifier.clone(),
            ));
        }
        let slider = Slider {
            lower: *interaction.lower_bound.value(),
            upper: *interaction.upper_bound.value(),
            step,
        };
        Ok((
            &interaction.response_identifier,
            Interaction::Slider(slider),
        ))
    }

    /// Checks a response: a number within the bounds, on the step. For an
    /// integer, the bounds are rounded outward to integers and the step is 1
    /// when none is declared; a float is on a continuous scale when none is
    /// declared (QTI 3.0.1 information model, section 5.134, and
    /// interpretation INT-021).
    pub(super) fn validate(&self, value: &VariableValue) -> Result<(), InvalidResponse> {
        let (number, lower, upper, step) = match value {
            VariableValue::Single(Single::Integer(integer)) => (
                Number::Integer(*integer).as_float(),
                self.lower.floor(),
                self.upper.ceil(),
                Some(self.step.unwrap_or(1.0)),
            ),
            VariableValue::Single(Single::Float(float)) => {
                (*float, self.lower, self.upper, self.step)
            }
            _ => return Ok(()),
        };
        if !(lower..=upper).contains(&number) {
            return Err(InvalidResponse::OutsideBounds);
        }
        if step.is_some_and(|step| !on_step(number, lower, step)) {
            return Err(InvalidResponse::OffStep);
        }
        Ok(())
    }
}

/// Whether `number` lies a whole number of steps `step` above `lower`.
fn on_step(number: f64, lower: f64, step: f64) -> bool {
    decimal::quotient(decimal::difference(number, lower), step).fract() == 0.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item_session::interaction::{checked, interactions_of};

    /// The slider bound to `RESPONSE`, of base type `base_type`, with the
    /// attributes `attributes`.
    fn slider(base_type: &str, attributes: &str) -> Interaction {
        interactions_of(
            &format!(
                r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="{base_type}"/>"#
            ),
            &format!(r#"<qti-slider-interaction response-identifier="RESPONSE" {attributes}/>"#),
        )
        .remove(&Identifier::from_static("RESPONSE"))
        .expect("the slider is bound to RESPONSE")
    }

    fn integer(value: i64) -> VariableValue {
        VariableValue::Single(Single::Integer(value))
    }

    fn float(value: f64) -> VariableValue {
        VariableValue::Single(Single::Float(value))
    }

    /// The test of interpretation INT-021 of the conformance suite.
    #[test]
    fn a_slider_without_a_step_moves_by_one_for_an_integer_and_continuously_for_a_float() {
        let integers = slider("integer", r#"lower-bound="0.5" upper-bound="9.5""#);
        let outside = Err(InvalidResponse::OutsideBounds);
        for (value, outcome) in [
            (0, Ok(())),
            (10, Ok(())),
            (4, Ok(())),
            (-1, outside.clone()),
            (11, outside.clone()),
        ] {
            assert_eq!(
                checked(&integers, &integer(value)),
                outcome,
                "the integer bounds round outward to 0 and 10: {value}"
            );
        }
        let floats = slider("float", r#"lower-bound="0" upper-bound="1""#);
        for (value, outcome) in [
            (0.37, Ok(())),
            (1.0, Ok(())),
            (1.5, outside.clone()),
            (f64::NAN, outside),
        ] {
            assert_eq!(checked(&floats, &float(value)), outcome, "{value}");
        }
    }

    /// qti/item-processing#Slider value off the step
    #[test]
    fn a_slider_with_a_step_takes_its_multiples_from_the_lower_bound() {
        let long = slider(
            "float",
            r#"lower-bound="0" upper-bound="1000000000" step="1""#,
        );
        assert_eq!(
            checked(&long, &VariableValue::Single(Single::Float(600_000_000.4))),
            Err(InvalidResponse::OffStep)
        );
        let tenths = slider("float", r#"lower-bound="0.2" upper-bound="1" step="0.1""#);
        assert_eq!(checked(&tenths, &float(0.7)), Ok(()));
        assert_eq!(
            checked(&tenths, &float(0.75)),
            Err(InvalidResponse::OffStep)
        );
        let thirds = slider("integer", r#"lower-bound="1" upper-bound="10" step="3""#);
        assert_eq!(checked(&thirds, &integer(4)), Ok(()));
        assert_eq!(checked(&thirds, &integer(5)), Err(InvalidResponse::OffStep));
        let high = slider(
            "float",
            r#"lower-bound="100.7" upper-bound="200" step="0.1""#,
        );
        assert_eq!(checked(&high, &float(100.8)), Ok(()));
        let evens = slider("integer", r#"lower-bound="0" upper-bound="10" step="2""#);
        assert_eq!(checked(&evens, &integer(7)), Err(InvalidResponse::OffStep));
        assert_eq!(
            checked(&evens, &integer(12)),
            Err(InvalidResponse::OutsideBounds)
        );
    }
}
