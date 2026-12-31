//! What a session shows of its item: the template blocks, template inlines,
//! and choices that a template variable shows or hides, the feedback that an
//! outcome shows or hides, and the interactions and choices inside them,
//! which the candidate can operate only while every part around them is
//! shown (QTI 3.0.1 information model, section 5.49: "When an interaction is
//! contained in a hidden feedback element it must also be hidden. The
//! candidate must not be able to set or update the value of the associated
//! response variables.").

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use provatia_qti::content::{BodyPart, Inline, ModalFeedback, ShowHide};
use provatia_qti::{
    AssessmentItem, Identifier, ItemBody, Location, Position, Single, VariableValue,
};

use super::interaction::string_binding;
use super::variables::COMPLETION_STATUS;
use super::{ItemContent, ItemSession, ItemState};

/// When a part of content is shown: by whether the variable `variable`
/// matches, or contains, the identifier `identifier`, a match showing the
/// part when `show` holds and hiding it otherwise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Visibility {
    variable: Identifier,
    identifier: Identifier,
    show: bool,
}

impl Visibility {
    /// The visibility `part` has of its own, when a variable shows or hides
    /// it: a template block, a template inline, a feedback block, an inline
    /// feedback, or a choice that names a template variable. A `show-hide`
    /// left out is `show`.
    pub(crate) fn of(part: BodyPart<'_>) -> Option<Self> {
        let (variable, identifier, show_hide) = match part {
            BodyPart::TemplateBlock(block) => (
                &block.template_identifier,
                &block.identifier,
                block.show_hide,
            ),
            BodyPart::TemplateInline(inline) => (
                &inline.template_identifier,
                &inline.identifier,
                inline.show_hide,
            ),
            BodyPart::FeedbackBlock(block) => (
                &block.outcome_identifier,
                &block.identifier,
                block.show_hide,
            ),
            BodyPart::FeedbackInline(inline) => (
                &inline.outcome_identifier,
                &inline.identifier,
                inline.show_hide,
            ),
            part => {
                let choice = part.choice()?;
                (
                    choice.template_identifier.as_ref()?,
                    &choice.identifier,
                    choice.show_hide,
                )
            }
        };
        Some(Self::new(variable, identifier, show_hide))
    }

    /// The visibility a match of `variable` with `identifier` gives, shown
    /// unless `show_hide` is `hide`.
    pub(crate) fn new(
        variable: &Identifier,
        identifier: &Identifier,
        show_hide: Option<ShowHide>,
    ) -> Self {
        Self {
            variable: variable.clone(),
            identifier: identifier.clone(),
            show: show_hide != Some(ShowHide::Hide),
        }
    }

    /// Whether the part is shown when `value` gives the value of each
    /// variable.
    pub(crate) fn shown<'v>(
        &self,
        value: impl Fn(&Identifier) -> Option<Cow<'v, VariableValue>>,
    ) -> bool {
        let matched = value(&self.variable).is_some_and(|value| {
            value.singles().any(|single| {
                matches!(single, Single::Identifier(identifier) if *identifier == self.identifier)
            })
        });
        matched == self.show
    }
}

/// Whether the body of `item` holds a part that a variable shows or hides.
pub(super) fn varies(item: &AssessmentItem) -> bool {
    let mut varies = false;
    if let Some(body) = &item.item_body {
        body.visit(|part| varies |= Visibility::of(part).is_some());
    }
    varies
}

/// Whether `view`, the candidate view of `item` with its feedback, holds
/// something that an outcome decides: feedback, or a printed outcome, which
/// is feedback too (interpretation INT-029).
pub(super) fn tells_outcomes(item: &AssessmentItem, view: &AssessmentItem) -> bool {
    let mut tells = !view.modal_feedbacks.is_empty();
    if let Some(body) = &view.item_body {
        body.visit(|part| {
            tells |= match part {
                BodyPart::FeedbackBlock(_) | BodyPart::FeedbackInline(_) => true,
                BodyPart::PrintedVariable(printed) => {
                    printed.identifier == *COMPLETION_STATUS
                        || item.outcome_declaration(&printed.identifier).is_some()
                }
                _ => false,
            }
        });
    }
    tells
}

/// What a session shows of its item: the values that the content reads, and
/// the parts that they show.
pub(super) struct Shown<'s> {
    session: &'s ItemSession,
    /// The outcomes read with the value they start an attempt with,
    /// `completionStatus` among them, each with that value.
    starting: BTreeMap<Identifier, VariableValue>,
    /// The outcomes that rest on a score nobody has given
    /// ([`ItemSession::unsettled_outcomes`]), so that what rests on them is
    /// shown as at the start of an attempt.
    unsettled: BTreeSet<&'s Identifier>,
    /// Where the feedback of the body that the start of an attempt hides was
    /// read from, found where an outcome is unsettled.
    hidden_at_start: BTreeSet<Position>,
}

impl<'s> Shown<'s> {
    /// What `session`, a session of `content`, shows at the start of an
    /// attempt.
    pub(super) fn at_start(session: &'s ItemSession, content: &ItemContent) -> Self {
        let mut starting = session.outcome_defaults(content);
        starting.insert(
            COMPLETION_STATUS.clone(),
            VariableValue::Single(Single::Identifier(Identifier::from_static(
                session.starting_status().token(),
            ))),
        );
        Self {
            session,
            starting,
            unsettled: BTreeSet::new(),
            hidden_at_start: BTreeSet::new(),
        }
    }

    /// What `session`, a session of `content`, shows with its outcomes as
    /// they are.
    pub(super) fn now(session: &'s ItemSession, content: &'s ItemContent) -> Self {
        let mut unsettled = session.unsettled_outcomes(content);
        if content.item().is_adaptive() {
            // Its outcomes decide what it asks next, and no score comes before
            // it closes. Where a run of its rules stopped, they hold what the
            // runs before gave them, and with it what was asked last.
            let closed = session.state == ItemState::Closed;
            unsettled.retain(|outcome| closed && content.is_externally_scored(outcome));
        }
        if unsettled.is_empty() {
            return Self {
                session,
                starting: BTreeMap::new(),
                unsettled,
                hidden_at_start: BTreeSet::new(),
            };
        }
        let mut shown = Self::at_start(session, content);
        let mut hidden = BTreeSet::new();
        if let Some(body) = &content.view().item_body {
            body.visit(|part| {
                if feedback_of(part).is_some() && !shown.shows(part) {
                    hidden.extend(feedback_position(part));
                    part.visit_content(&mut |inner| hidden.extend(feedback_position(inner)));
                }
            });
        }
        shown
            .starting
            .retain(|outcome, _| unsettled.contains(outcome));
        shown.unsettled = unsettled;
        shown.hidden_at_start = hidden;
        shown
    }

    /// The value of the variable `identifier`.
    pub(super) fn value(&self, identifier: &Identifier) -> Option<Cow<'_, VariableValue>> {
        self.starting
            .get(identifier)
            .map(Cow::Borrowed)
            .or_else(|| self.session.value_of(identifier))
    }

    /// Whether `part`, inside parts that are shown, is shown: the values do
    /// not hide it, and it does not wait for a score.
    pub(super) fn shows(&self, part: BodyPart<'_>) -> bool {
        Visibility::of(part)
            .is_none_or(|visibility| visibility.shown(|identifier| self.value(identifier)))
            && !self.waits(part)
    }

    /// Whether `part` is feedback that the start of an attempt hides, as any
    /// is taken to that was built in code, not read, and that rests on an
    /// unsettled outcome.
    fn waits(&self, part: BodyPart<'_>) -> bool {
        feedback_position(part).is_none_or(|at| self.hidden_at_start.contains(&at))
            && rests_on(part, |outcome| self.unsettled.contains(outcome))
    }

    /// Whether `modal`, which the start of an attempt never shows, is shown:
    /// the values do not hide it, and it neither rests on an unsettled
    /// outcome nor prints one.
    pub(super) fn shows_modal(&self, modal: &ModalFeedback) -> bool {
        let mut settled = !self.unsettled.contains(&modal.outcome_identifier);
        if settled && !self.unsettled.is_empty() {
            modal.clone().visit_inline_mut(|inline| {
                if let Inline::PrintedVariable(printed) = inline {
                    settled &= !self.unsettled.contains(&printed.identifier);
                }
            });
        }
        settled
            && Visibility::new(
                &modal.outcome_identifier,
                &modal.identifier,
                Some(modal.show_hide),
            )
            .shown(|identifier| self.value(identifier))
    }
}

/// What a session keeps from the candidate of its item.
#[derive(Debug, Default)]
pub(super) struct Hidden {
    /// The response variables of the interactions inside hidden content.
    pub(super) responses: BTreeSet<Identifier>,
    /// The hidden choices of each interaction, by the response variable it is
    /// bound to.
    pub(super) choices: BTreeMap<Identifier, BTreeSet<Identifier>>,
}

impl Hidden {
    /// What `session`, a session of `content`, keeps from the candidate: what
    /// the body pruned of the parts that are not [`Shown`] no longer holds. A
    /// list the XSD requires to hold one choice or more keeps its choices
    /// when the variables hide them all (interpretation INT-087), and an
    /// interaction pruned with the content around it offers none.
    pub(super) fn of(session: &ItemSession, content: &ItemContent) -> Self {
        let mut hidden = Self::default();
        let Some(body) = &content.view().item_body else {
            return hidden;
        };
        let shown = Shown::now(session, content);
        let mut pruned = body.clone();
        pruned.retain(|part| shown.shows(part));
        let pruned = offered(&pruned);
        for (response, mut choices) in offered(body) {
            if let Some(shown) = pruned.get(&response) {
                choices.retain(|choice| !shown.contains(choice));
            } else {
                hidden.responses.insert(response.clone());
            }
            hidden.choices.insert(response, choices);
        }
        hidden
    }
}

/// The choices of each interaction of `body`, by each response variable it
/// binds: the one it is bound to, and, for a text entry or extended text
/// interaction, the one its `string-identifier` names, which has none.
fn offered(body: &ItemBody) -> BTreeMap<Identifier, BTreeSet<Identifier>> {
    let mut offered: BTreeMap<Identifier, BTreeSet<Identifier>> = BTreeMap::new();
    body.visit(|part| {
        if let Some((typed, _)) = string_binding(part) {
            offered.entry(typed.clone()).or_default();
        }
        if let Some(response) = part.response_identifier() {
            let choices = offered.entry(response.clone()).or_default();
            part.visit_content(&mut |inner| {
                if let Some(choice) = inner.choice() {
                    choices.insert(choice.identifier.clone());
                }
            });
        }
    });
    offered
}

/// Whether `part` is feedback in content that rests on an outcome that
/// `is_unsettled` accepts: one shows or hides it, or is printed in it, outside
/// the feedback inside it, which is asked by itself.
pub(crate) fn rests_on(part: BodyPart<'_>, is_unsettled: impl Fn(&Identifier) -> bool) -> bool {
    let Some((outcome, _)) = feedback_of(part) else {
        return false;
    };
    let mut rests = is_unsettled(outcome);
    // How many of the parts visited next are inside feedback inside it.
    let mut nested = 0_usize;
    part.visit_content(&mut |inner| match inner {
        _ if nested > 0 => nested -= 1,
        BodyPart::FeedbackBlock(_) | BodyPart::FeedbackInline(_) => {
            inner.visit_content(&mut |_| nested += 1);
        }
        BodyPart::PrintedVariable(printed) => rests |= is_unsettled(&printed.identifier),
        _ => {}
    });
    rests
}

/// The outcome that shows or hides `part`, and where the part was read from,
/// when it is feedback in content.
fn feedback_of(part: BodyPart<'_>) -> Option<(&Identifier, Location)> {
    match part {
        BodyPart::FeedbackBlock(block) => Some((&block.outcome_identifier, block.location)),
        BodyPart::FeedbackInline(inline) => Some((&inline.outcome_identifier, inline.location)),
        _ => None,
    }
}

/// The position that `part` was read from, when it is feedback in the body of
/// an item that was read.
fn feedback_position(part: BodyPart<'_>) -> Option<Position> {
    feedback_of(part).and_then(|(_, location)| location.position())
}
