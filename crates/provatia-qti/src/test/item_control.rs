//! Item session control: the constraints a test puts on the sessions of its
//! items, declared on a test part, a section, or an item reference, the
//! nearest declaration taking precedence (QTI 3.0.1 information model,
//! section 7.19).

use super::controls::Controls;
use crate::simple_types::Lexical;

/// The item session control in force for an item of a test: what its
/// reference, the sections that hold it, and its test part declare, the
/// nearest declaration of each constraint taking precedence over those
/// further out, and the default of the information model, section 7.19,
/// where none declares it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each constraint is a flag of its own, as the information model declares it"
)]
pub struct ItemControl {
    /// The attempts allowed at an item that is not adaptive, 0 for no
    /// limit; 1 by default.
    pub max_attempts: u32,
    /// Whether feedback is shown after the last attempt; false by default.
    pub show_feedback: bool,
    /// Whether the candidate may review the item after the last attempt;
    /// true by default.
    pub allow_review: bool,
    /// Whether the candidate may be shown the item's solution once its
    /// session is closed; false by default.
    pub show_solution: bool,
    /// Whether the candidate may comment on the item; false by default.
    pub allow_comment: bool,
    /// Whether the candidate may submit the item without a response, or
    /// leave it so in a part navigated in linear mode, where the part
    /// submits its items individually; true by default.
    pub allow_skipping: bool,
    /// Whether an attempt ends only with responses that meet the
    /// constraints of their interactions; false by default.
    pub validate_responses: bool,
}

impl ItemControl {
    /// The control that `controls`, those of a section or an item reference
    /// nearer the item, leave of this one: each constraint they declare
    /// replaces this one's.
    #[must_use]
    pub fn within(self, controls: &Controls) -> Self {
        let Some(declared) = &controls.item_session_control else {
            return self;
        };
        let flag = |value: Option<&Lexical<bool>>, inherited: bool| {
            value.map_or(inherited, |value| *value.value())
        };
        Self {
            // A negative count is no count of attempts; it leaves the
            // inherited one.
            max_attempts: declared
                .max_attempts
                .as_ref()
                .and_then(|count| u32::try_from(*count.value()).ok())
                .unwrap_or(self.max_attempts),
            show_feedback: flag(declared.show_feedback.as_ref(), self.show_feedback),
            allow_review: flag(declared.allow_review.as_ref(), self.allow_review),
            show_solution: flag(declared.show_solution.as_ref(), self.show_solution),
            allow_comment: flag(declared.allow_comment.as_ref(), self.allow_comment),
            allow_skipping: flag(declared.allow_skipping.as_ref(), self.allow_skipping),
            validate_responses: flag(
                declared.validate_responses.as_ref(),
                self.validate_responses,
            ),
        }
    }
}

impl Default for ItemControl {
    fn default() -> Self {
        Self {
            max_attempts: 1,
            show_feedback: false,
            allow_review: true,
            show_solution: false,
            allow_comment: false,
            allow_skipping: true,
            validate_responses: false,
        }
    }
}
