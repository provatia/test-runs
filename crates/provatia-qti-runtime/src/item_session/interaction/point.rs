//! Interactions whose responses are points of a graphic: the select point
//! and position object interactions.

use provatia_qti::content::{PositionObjectInteraction, SelectPointInteraction};
use provatia_qti::{Identifier, VariableValue};

use super::{Bound, Interaction, InvalidResponse, Limit};

/// Points of a graphic, within the limit `max`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Points {
    max: Limit,
}

impl Points {
    /// Checks a response: at most the maximum of points, wherever each
    /// lies (interpretation INT-056).
    pub(super) fn validate(&self, value: &VariableValue) -> Result<(), InvalidResponse> {
        if !self.max.admits(value.singles().count()) {
            return Err(InvalidResponse::TooManyPoints(self.max.most()));
        }
        Ok(())
    }
}

impl Bound for SelectPointInteraction {
    fn bound(&self) -> (&Identifier, Interaction) {
        let points = Points {
            max: Limit::of(self.max_choices()),
        };
        (&self.response_identifier, Interaction::Points(points))
    }
}

impl Bound for PositionObjectInteraction {
    fn bound(&self) -> (&Identifier, Interaction) {
        let points = Points {
            max: Limit::of(self.max_choices()),
        };
        (&self.response_identifier, Interaction::Points(points))
    }
}

#[cfg(test)]
mod tests {
    use provatia_qti::{Point, Single};

    use super::*;
    use crate::item_session::interaction::{checked, interactions_of};

    #[test]
    fn a_select_point_interaction_takes_at_most_max_choices_points() {
        let craters = Identifier::from_static("CRATERS");
        let interactions = interactions_of(
            r#"<qti-response-declaration identifier="CRATERS" cardinality="multiple" base-type="point"/>"#,
            r#"<qti-select-point-interaction response-identifier="CRATERS" max-choices="2">
                 <img src="moon.png" width="400" height="400" alt="The near side of the Moon"/>
               </qti-select-point-interaction>"#,
        );
        let points = |count: i64| {
            VariableValue::Multiple(
                (0..count)
                    .map(|x| Single::Point(Point { x, y: 10 }))
                    .collect(),
            )
        };
        let select = &interactions[&craters];
        assert_eq!(checked(select, &points(2)), Ok(()));
        assert_eq!(
            checked(select, &points(3)),
            Err(InvalidResponse::TooManyPoints(2))
        );
    }

    /// The test of interpretation INT-056 of the conformance suite.
    #[test]
    fn a_point_outside_the_image_is_accepted() {
        let crater = Identifier::from_static("CRATER");
        let interactions = interactions_of(
            r#"<qti-response-declaration identifier="CRATER" cardinality="single" base-type="point"/>"#,
            r#"<qti-select-point-interaction response-identifier="CRATER" max-choices="1">
                 <img src="moon.png" width="400" height="400" alt="The near side of the Moon"/>
               </qti-select-point-interaction>"#,
        );
        let outside = VariableValue::Single(Single::Point(Point { x: 500, y: -20 }));
        assert_eq!(checked(&interactions[&crater], &outside), Ok(()));
    }
}
