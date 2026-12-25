//! The QTI metadata that the document of an item states, and its place
//! beside what a manifest already says of the item. The CAT 1.0 information
//! model, section 7.1.11 "`QTIMetadata` Class Description", says what each
//! element means.

use provatia_qti::content::BodyPart;
use provatia_qti::{AssessmentItem, ExternalScored, InteractionKind};

use super::qti_metadata::{FeedbackType, InteractionType, QtiMetadata, ScoringMode};

impl QtiMetadata {
    /// The metadata that can be read from `item`: every element but the
    /// context of its portable custom interactions and the vendor of its
    /// tool, which no document states.
    pub(crate) fn of(item: &AssessmentItem) -> Self {
        let mut interactions = 0_usize;
        let mut interaction_types = Vec::new();
        let mut gives_feedback = !item.modal_feedbacks.is_empty();
        if let Some(body) = &item.item_body {
            body.visit(|part| {
                gives_feedback |= matches!(
                    part,
                    BodyPart::FeedbackBlock(_) | BodyPart::FeedbackInline(_)
                );
                if let Some(kind) = part.interaction_kind() {
                    interactions += 1;
                    let interaction_type = InteractionType::from(kind);
                    if !interaction_types.contains(&interaction_type) {
                        interaction_types.push(interaction_type);
                    }
                }
            });
        }
        let feedback_type = match (gives_feedback, item.is_adaptive()) {
            (false, _) => FeedbackType::None,
            (true, false) => FeedbackType::Nonadaptive,
            (true, true) => FeedbackType::Adaptive,
        };
        let responses = &item.response_declarations;
        let solution_available = !responses.is_empty()
            && responses
                .iter()
                .all(|response| item.gives_correct_response(&response.identifier));
        let scored_by = |scorer| {
            let outcomes = &item.outcome_declarations;
            outcomes
                .iter()
                .any(|outcome| outcome.external_scored == Some(scorer))
        };
        let scoring_modes = [
            (scored_by(ExternalScored::Human), ScoringMode::Human),
            (
                scored_by(ExternalScored::ExternalMachine),
                ScoringMode::ExternalMachine,
            ),
            (
                item.response_processing.is_some(),
                ScoringMode::ResponseProcessing,
            ),
        ]
        .into_iter()
        .filter_map(|(scores, mode)| scores.then_some(mode))
        .collect();
        Self {
            item_template: Some(item.template_processing.is_some()),
            time_dependent: Some(*item.time_dependent.value()),
            composite: Some(interactions > 1),
            interaction_types,
            portable_custom_interaction_context: None,
            feedback_type: Some(feedback_type),
            solution_available: Some(solution_available),
            scoring_modes,
            tool_name: tool(item.tool_name.as_deref()),
            tool_version: tool(item.tool_version.as_deref()),
            tool_vendor: None,
        }
    }

    /// Adds each element of `computed` that neither this metadata nor any of
    /// `elsewhere`, which describes the same item, has.
    pub(crate) fn complete(&mut self, computed: &Self, elsewhere: &[&Self]) {
        macro_rules! complete {
            ($($field:ident $lacks:ident),+ $(,)?) => {
                $(if self.$field.$lacks()
                    && elsewhere.iter().all(|metadata| metadata.$field.$lacks())
                {
                    self.$field.clone_from(&computed.$field);
                })+
            };
        }
        complete!(
            item_template is_none,
            time_dependent is_none,
            composite is_none,
            interaction_types is_empty,
            feedback_type is_none,
            solution_available is_none,
            scoring_modes is_empty,
            tool_name is_none,
            tool_version is_none,
        );
    }
}

/// `stated`, the name or the version of a tool, when the metadata schema
/// admits it, which limits its length where the schema of items does not.
fn tool(stated: Option<&str>) -> Option<String> {
    stated
        .filter(|text| text.chars().count() <= QtiMetadata::MAX_TOOL_CHARACTERS)
        .map(str::to_owned)
}

impl From<InteractionKind> for InteractionType {
    fn from(kind: InteractionKind) -> Self {
        match kind {
            InteractionKind::Associate => Self::Associate,
            InteractionKind::Choice => Self::Choice,
            InteractionKind::Custom => Self::Custom,
            InteractionKind::Drawing => Self::Drawing,
            InteractionKind::EndAttempt => Self::EndAttempt,
            InteractionKind::ExtendedText => Self::ExtendedText,
            InteractionKind::GapMatch => Self::GapMatch,
            InteractionKind::GraphicAssociate => Self::GraphicAssociate,
            InteractionKind::GraphicGapMatch => Self::GraphicGapMatch,
            InteractionKind::GraphicOrder => Self::GraphicOrder,
            InteractionKind::Hotspot => Self::Hotspot,
            InteractionKind::Hottext => Self::Hottext,
            InteractionKind::InlineChoice => Self::InlineChoice,
            InteractionKind::Match => Self::Match,
            InteractionKind::Media => Self::Media,
            InteractionKind::Order => Self::Order,
            InteractionKind::PortableCustom => Self::PortableCustom,
            InteractionKind::PositionObject => Self::PositionObject,
            InteractionKind::SelectPoint => Self::SelectPoint,
            InteractionKind::Slider => Self::Slider,
            InteractionKind::TextEntry => Self::TextEntry,
            InteractionKind::Upload => Self::Upload,
        }
    }
}
