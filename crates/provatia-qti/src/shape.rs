//! Areas of a graphic: the kind of shape and the coordinates that place it.

use std::fmt;

use crate::read::FromText;
use crate::simple_types::qti_enumeration;

qti_enumeration! {
    /// The kind of shape of an area of a graphic, whose coordinates
    /// [`Coords`] gives in the order the QTI 3.0.1 information model's
    /// description of `coords` states for each.
    Shape {
        /// A circle: centre x, centre y, and radius.
        Circle = "circle",
        /// The entire area of the graphic.
        Default = "default",
        /// An ellipse: centre x, centre y, horizontal radius, and vertical
        /// radius; deprecated by QTI.
        Ellipse = "ellipse",
        /// A polygon: x and y of each vertex in turn.
        Poly = "poly",
        /// A rectangle: left x, top y, right x, and bottom y.
        Rect = "rect",
    }
}

/// The coordinates of an area, as written: lengths separated by commas, each
/// digits with an optional `%`, three or four of them, or an even number of
/// at least six (the binding's `CoordsDType`).
///
/// ```
/// use provatia_qti::{Shape, expression::Expression};
///
/// let item = provatia_qti::AssessmentItem::read(r#"
///     <qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
///         identifier="i" title="t" time-dependent="false">
///       <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="point"/>
///       <qti-outcome-declaration identifier="ON_MARS" cardinality="single" base-type="boolean"/>
///       <qti-response-processing>
///         <qti-set-outcome-value identifier="ON_MARS">
///           <qti-inside shape="circle" coords="120,80,30">
///             <qti-variable identifier="RESPONSE"/>
///           </qti-inside>
///         </qti-set-outcome-value>
///       </qti-response-processing>
///     </qti-assessment-item>"#)?;
/// # let processing = item.response_processing.expect("the item has response processing");
/// # let provatia_qti::ResponseRule::SetOutcomeValue(set) = &processing.rules[0] else {
/// #     panic!("the rule sets ON_MARS")
/// # };
/// // The expression of the item's one rule.
/// let Expression::Inside(inside) = &set.expression else { panic!("a point is tested") };
/// assert_eq!((inside.shape, inside.coords.as_str()), (Shape::Circle, "120,80,30"));
/// # Ok::<(), provatia_qti::DocumentError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Coords(String);

impl Coords {
    /// The coordinates as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Coords {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromText for Coords {
    const EXPECTED: &'static str = "3, 4, or an even number of at least 6 comma-separated \
                                    lengths, each digits of at most 2147483647 with an optional %";

    /// Each length is also at most the greatest 32-bit integer, the
    /// coordinates the runtime resolves (interpretation INT-088 of the
    /// conformance suite).
    fn from_text(text: &str) -> Option<Self> {
        let lengths = text.split(',').all(|length| {
            let digits = length.strip_suffix('%').unwrap_or(length);
            digits.bytes().all(|byte| byte.is_ascii_digit()) && digits.parse::<i32>().is_ok()
        });
        let count = text.split(',').count();
        (lengths && (count == 3 || count == 4 || (count >= 6 && count.is_multiple_of(2))))
            .then(|| Self(text.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The test of interpretation INT-088 of the conformance suite.
    #[test]
    fn coords_read_the_counts_and_lengths_of_the_binding() {
        for text in [
            "1,2,3",
            "0,0,10%,20",
            "1,2,3,4,5,6",
            "1,2,3,4,5,6,7,8",
            "1,2,2147483647",
        ] {
            assert!(Coords::from_text(text).is_some(), "{text}");
        }
        for text in [
            "",
            "1,2",
            "1,2,3,4,5",
            "1,2,3,4,5,6,7",
            "1, 2,3",
            "1,2,%",
            "1,2,3%%",
            "-1,2,3",
            "1,2,2147483648",
            "1,2,2147483648%",
        ] {
            assert!(Coords::from_text(text).is_none(), "{text}");
        }
    }
}
