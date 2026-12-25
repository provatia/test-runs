//! What a test part, a section, or an item reference declares about how its
//! items are delivered: pre-conditions, branch rules, item session control,
//! and time limits.

use crate::diagnostics::Location;
use crate::element::read::{Children, Read, Reporter};
use crate::element::write::{WriteXml, Writer};
use crate::element::{ChildField, element};
use crate::expression::Expression;
use crate::simple_types::{Identifier, Lexical, NonNegative};

/// The pre-conditions, branch rules, item session control, and time limits
/// of a test part, a section, or an item reference, each of which may be
/// absent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Controls {
    /// The conditions that decide whether it is presented or skipped, in
    /// order, which is significant.
    pub pre_conditions: Vec<PreCondition>,
    /// The rules that may set what is presented after it, in order.
    pub branch_rules: Vec<BranchRule>,
    /// The constraints on the item sessions it holds.
    pub item_session_control: Option<ItemSessionControl>,
    /// The time the candidate is allowed for it.
    pub time_limits: Option<TimeLimits>,
}

impl ChildField for Controls {
    fn read_from(reporter: &mut Reporter, children: &mut Children<'_>) -> Read<Self> {
        let pre_conditions = ChildField::read_from(reporter, children);
        let branch_rules = ChildField::read_from(reporter, children);
        let item_session_control = ChildField::read_from(reporter, children);
        let time_limits = ChildField::read_from(reporter, children);
        Ok(Self {
            pre_conditions: pre_conditions?,
            branch_rules: branch_rules?,
            item_session_control: item_session_control?,
            time_limits: time_limits?,
        })
    }
}

impl WriteXml for Controls {
    fn write(&self, writer: &mut Writer) {
        self.pre_conditions.write(writer);
        self.branch_rules.write(writer);
        self.item_session_control.write(writer);
        self.time_limits.write(writer);
    }
}

/// A `qti-pre-condition`: a condition evaluated during the test that decides
/// whether a test part, a section, or an item is presented or skipped. In a
/// nonlinear test part, the pre-conditions of sections and items are
/// ignored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreCondition {
    /// The expression, whose value is a single boolean: false skips what it
    /// guards.
    pub expression: Expression,
}

element!(PreCondition = "qti-pre-condition" [] { expression });

/// A `qti-branch-rule`: a condition evaluated once its test part, section,
/// or item has been presented, which jumps forward to its target when true.
/// In a nonlinear test part, the branch rules of sections and items are
/// ignored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchRule {
    /// The item reference, section, or test part jumped to, or one of the
    /// reserved targets: `EXIT_SECTION` jumps past the rest of the current
    /// section, `EXIT_TESTPART` ends the current test part, and `EXIT_TEST`
    /// ends the test.
    pub target: Identifier,
    /// The expression, whose value is a single boolean: true jumps to the
    /// target.
    pub expression: Expression,
    /// Where the rule was read from.
    pub location: Location,
}

element!(BranchRule at location = "qti-branch-rule" [target] { expression });

/// A `qti-item-session-control`: constraints on the item sessions of a test
/// part, a section, or an item reference. A constraint declared nearer the
/// item overrides one declared further out, and an absent one takes the
/// default stated for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemSessionControl {
    /// The number of attempts allowed at a non-adaptive item, 0 for no limit;
    /// absent means 1. An adaptive item ignores it.
    pub max_attempts: Option<Lexical<i32>>,
    /// Whether feedback is shown after the last attempt; absent means false.
    pub show_feedback: Option<Lexical<bool>>,
    /// Whether the candidate may review the item after the last attempt;
    /// absent means true.
    pub allow_review: Option<Lexical<bool>>,
    /// Whether the candidate may be shown the item's solution; absent means
    /// false.
    pub show_solution: Option<Lexical<bool>>,
    /// Whether the candidate may comment on the item; absent means false.
    pub allow_comment: Option<Lexical<bool>>,
    /// Whether the candidate may submit the item without a response, in a
    /// test part with individual submission; absent means true.
    pub allow_skipping: Option<Lexical<bool>>,
    /// Whether a response that breaks its interaction's constraints is
    /// refused, in a test part with individual submission; absent means
    /// false.
    pub validate_responses: Option<Lexical<bool>>,
}

element!(ItemSessionControl = "qti-item-session-control" [
    max_attempts, show_feedback, allow_review, show_solution, allow_comment, allow_skipping,
    validate_responses
] {});

/// A `qti-time-limits`: the time a candidate is allowed for a test, a test
/// part, a section, or an item. An item's time is the duration of its
/// session; that of the others includes the time spent navigating them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeLimits {
    /// The time, in seconds, the candidate must spend before moving on; for
    /// a section or an item, it applies only in a linear test part.
    pub min_time: Option<Lexical<f64>>,
    /// The time limit, in seconds.
    pub max_time: Option<Lexical<f64>>,
    /// Whether a response submitted after the time limit is accepted; absent
    /// means false.
    pub allow_late_submission: Option<Lexical<bool>>,
}

element!(TimeLimits = "qti-time-limits" [
    min_time as NonNegative, max_time as NonNegative, allow_late_submission
] {});
