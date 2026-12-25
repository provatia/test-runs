//! When a part of an item's content is shown: the template blocks, template
//! inlines, and choices a template variable shows or hides, the feedback an
//! outcome shows or hides, and the interactions and choices inside them,
//! which the candidate can operate only while every part around them is
//! shown (QTI 3.0.1 information model, section 5.49: "When an interaction is
//! contained in a hidden feedback element it must also be hidden. The
//! candidate must not be able to set or update the value of the associated
//! response variables.").

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use provatia_qti::content::{BodyPart, ShowHide};
use provatia_qti::{AssessmentItem, Identifier, ItemBody, Single, VariableValue};

use super::interaction::string_binding;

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

/// Whether `part` is shown when `value` gives the value of each variable:
/// a template block, a template inline, a choice, or a feedback block or
/// inline the values hide is not.
pub(crate) fn shows<'v>(
    part: BodyPart<'_>,
    value: impl Fn(&Identifier) -> Option<Cow<'v, VariableValue>>,
) -> bool {
    Visibility::of(part).is_none_or(|visibility| visibility.shown(value))
}

/// The choices of each interaction of `view`, by the response variable it
/// is bound to, that the candidate is not offered when `value` gives the
/// value of each variable: those the body pruned of the parts [`shows`]
/// refuses, as the candidate is shown it, no longer holds. A list the XSD
/// requires to hold one choice or more keeps its choices when the variables
/// hide them all (interpretation INT-087), and an interaction pruned with
/// the content around it offers none.
pub(crate) fn hidden_choices<'v>(
    view: &AssessmentItem,
    value: impl Fn(&Identifier) -> Option<Cow<'v, VariableValue>> + Copy,
) -> BTreeMap<Identifier, BTreeSet<Identifier>> {
    let Some(body) = &view.item_body else {
        return BTreeMap::new();
    };
    let mut hidden = choices(body);
    let mut pruned = body.clone();
    pruned.retain(|part| shows(part, value));
    for (response, shown) in choices(&pruned) {
        if let Some(choices) = hidden.get_mut(&response) {
            choices.retain(|choice| !shown.contains(choice));
        }
    }
    hidden
}

/// The choices of each interaction of `body`, by the response variable it
/// is bound to.
fn choices(body: &ItemBody) -> BTreeMap<Identifier, BTreeSet<Identifier>> {
    let mut choices: BTreeMap<Identifier, BTreeSet<Identifier>> = BTreeMap::new();
    body.visit(|part| {
        if let Some(response) = part.response_identifier() {
            let choices = choices.entry(response.clone()).or_default();
            part.visit_content(&mut |inner| {
                if let Some(choice) = inner.choice() {
                    choices.insert(choice.identifier.clone());
                }
            });
        }
    });
    choices
}

/// What a variable shows or hides of an item, found once, when the item's
/// content is built.
#[derive(Debug, Clone, Default)]
pub(crate) struct Visibilities {
    /// The visibilities of the parts around each interaction, which decide
    /// whether the candidate can operate it, by each response variable it
    /// binds.
    around: BTreeMap<Identifier, Vec<Visibility>>,
    /// Whether the body holds a part that a variable shows or hides.
    any: bool,
}

impl Visibilities {
    /// The visibilities of the interactions of `item`.
    pub(crate) fn of(item: &AssessmentItem) -> Self {
        let mut visibilities = Self::default();
        let Some(body) = &item.item_body else {
            return visibilities;
        };
        body.visit(|part| {
            let Some(visibility) = Visibility::of(part) else {
                return;
            };
            visibilities.any = true;
            part.visit_content(&mut |inner| {
                for response in bound(inner) {
                    visibilities
                        .around
                        .entry(response.clone())
                        .or_default()
                        .push(visibility.clone());
                }
            });
        });
        visibilities
    }

    /// Whether a variable shows or hides a part of the item.
    pub(crate) fn any(&self) -> bool {
        self.any
    }

    /// Whether the candidate can operate the interaction bound to
    /// `response` when `value` gives the value of each variable: no part
    /// around it is hidden.
    pub(crate) fn interaction_shown<'v>(
        &self,
        response: &Identifier,
        value: impl Fn(&Identifier) -> Option<Cow<'v, VariableValue>> + Copy,
    ) -> bool {
        self.around
            .get(response)
            .into_iter()
            .flatten()
            .all(|visibility| visibility.shown(value))
    }
}

/// The response variables `part` binds when it is an interaction: the one
/// it is bound to, and, for a text entry or extended text interaction, the
/// one its `string-identifier` names.
fn bound(part: BodyPart<'_>) -> impl Iterator<Item = &Identifier> {
    let typed = string_binding(part).map(|(typed, _)| typed);
    part.response_identifier().into_iter().chain(typed)
}
