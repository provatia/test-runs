//! What a test part, a section, or an item reference declares about how its
//! items are delivered: pre-conditions, branch rules, item session control,
//! and time limits.

use crate::diagnostics::Location;
use crate::expression::Expression;
use crate::read::{Attributes, Children, Read, Reporter};
use crate::simple_types::{Identifier, Lexical, NonNegative};
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::xml::Element;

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

impl Controls {
    /// Reads the controls from the children that may declare them, which
    /// come next in `children`.
    pub(crate) fn read(reporter: &mut Reporter, children: &mut Children<'_>) -> Read<Self> {
        let pre_conditions = children.each(reporter, "qti-pre-condition", PreCondition::read);
        let branch_rules = children.each(reporter, "qti-branch-rule", BranchRule::read);
        let item_session_control = children.read_optional(
            reporter,
            "qti-item-session-control",
            ItemSessionControl::read,
        );
        let time_limits = children.read_optional(reporter, "qti-time-limits", TimeLimits::read);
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
        write::each(writer, &self.pre_conditions);
        write::each(writer, &self.branch_rules);
        if let Some(item_session_control) = &self.item_session_control {
            item_session_control.write(writer);
        }
        if let Some(time_limits) = &self.time_limits {
            time_limits.write(writer);
        }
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

impl PreCondition {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        Attributes::new(element).finish(reporter);
        let expression = Expression::read_content_of(reporter, element);
        Ok(Self {
            expression: expression?,
        })
    }
}

impl WriteXml for PreCondition {
    fn write(&self, writer: &mut Writer) {
        writer.elements("qti-pre-condition", WrittenAttributes::new(), |writer| {
            self.expression.write(writer);
        });
    }
}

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

impl BranchRule {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let target = attributes.required(reporter, "target");
        attributes.finish(reporter);
        let expression = Expression::read_content_of(reporter, element);
        Ok(Self {
            target: target?,
            expression: expression?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for BranchRule {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new().with("target", &self.target);
        writer.elements("qti-branch-rule", attributes, |writer| {
            self.expression.write(writer);
        });
    }
}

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

impl ItemSessionControl {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let max_attempts = attributes.optional(reporter, "max-attempts");
        let show_feedback = attributes.optional(reporter, "show-feedback");
        let allow_review = attributes.optional(reporter, "allow-review");
        let show_solution = attributes.optional(reporter, "show-solution");
        let allow_comment = attributes.optional(reporter, "allow-comment");
        let allow_skipping = attributes.optional(reporter, "allow-skipping");
        let validate_responses = attributes.optional(reporter, "validate-responses");
        attributes.finish(reporter);
        Children::new(reporter, element).finish(reporter);
        Ok(Self {
            max_attempts: max_attempts?,
            show_feedback: show_feedback?,
            allow_review: allow_review?,
            show_solution: show_solution?,
            allow_comment: allow_comment?,
            allow_skipping: allow_skipping?,
            validate_responses: validate_responses?,
        })
    }
}

impl WriteXml for ItemSessionControl {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with_optional("max-attempts", self.max_attempts.as_ref())
            .with_optional("show-feedback", self.show_feedback.as_ref())
            .with_optional("allow-review", self.allow_review.as_ref())
            .with_optional("show-solution", self.show_solution.as_ref())
            .with_optional("allow-comment", self.allow_comment.as_ref())
            .with_optional("allow-skipping", self.allow_skipping.as_ref())
            .with_optional("validate-responses", self.validate_responses.as_ref());
        writer.empty("qti-item-session-control", attributes);
    }
}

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

impl TimeLimits {
    pub(crate) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let min_time = attributes
            .optional(reporter, "min-time")
            .map(|time| time.map(|NonNegative(time)| time));
        let max_time = attributes
            .optional(reporter, "max-time")
            .map(|time| time.map(|NonNegative(time)| time));
        let allow_late_submission = attributes.optional(reporter, "allow-late-submission");
        attributes.finish(reporter);
        Children::new(reporter, element).finish(reporter);
        Ok(Self {
            min_time: min_time?,
            max_time: max_time?,
            allow_late_submission: allow_late_submission?,
        })
    }
}

impl WriteXml for TimeLimits {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with_optional("min-time", self.min_time.as_ref())
            .with_optional("max-time", self.max_time.as_ref())
            .with_optional("allow-late-submission", self.allow_late_submission.as_ref());
        writer.empty("qti-time-limits", attributes);
    }
}
