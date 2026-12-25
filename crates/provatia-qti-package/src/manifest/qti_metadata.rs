//! The QTI metadata of a resource, `qtiMetadata` of the QTI metadata
//! schema, `imsqti_metadatav3p0_v1p0.xsd`.

use provatia_qti::xml::{Element, Writer, WrittenAttributes};
use provatia_qti::{CappedList, Diagnostic, enumeration, parse_boolean};

use super::{no_other_attribute, not_allowed, report_text, text, token};

/// The namespace of QTI metadata, that of `imsqti_metadatav3p0_v1p0.xsd`.
pub(crate) const QTI_METADATA_NAMESPACE: &str = "http://www.imsglobal.org/xsd/imsqti_metadata_v3p0";

/// The prefix QTI metadata is written with, the one most manifests of the
/// `qti-examples` corpus use.
const PREFIX: &str = "imsqti";

/// The QTI metadata of a resource, `qtiMetadata`: what an item, a section,
/// or a test is and holds, from `QTIMetadataDType` of the QTI metadata
/// schema.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QtiMetadata {
    /// `itemTemplate`: whether the item is a template.
    pub item_template: Option<bool>,
    /// `timeDependent`: whether the time the candidate takes affects the
    /// outcomes.
    pub time_dependent: Option<bool>,
    /// `composite`: whether the item holds more than one interaction.
    pub composite: Option<bool>,
    /// `interactionType`: the kinds of interaction the item holds.
    pub interaction_types: Vec<InteractionType>,
    /// `portableCustomInteractionContext`: what its portable custom
    /// interactions are.
    pub portable_custom_interaction_context: Option<PortableCustomInteractionContext>,
    /// `feedbackType`: what feedback the item gives.
    pub feedback_type: Option<FeedbackType>,
    /// `solutionAvailable`: whether a model solution is available.
    pub solution_available: Option<bool>,
    /// `scoringMode`: who or what scores the item.
    pub scoring_modes: Vec<ScoringMode>,
    /// `toolName`: the tool that wrote the content, at most 256 characters.
    pub tool_name: Option<String>,
    /// `toolVersion`: the version of that tool, at most 256 characters.
    pub tool_version: Option<String>,
    /// `toolVendor`: who makes that tool, at most 256 characters.
    pub tool_vendor: Option<String>,
}

impl QtiMetadata {
    /// The maximum length, in characters, of `String256DType`, the type of
    /// the tool's name, version, and vendor.
    pub(super) const MAX_TOOL_CHARACTERS: usize = 256;

    /// The QTI metadata `element` holds, or `None` when it is invalid.
    pub(crate) fn read(element: &Element, problems: &mut CappedList<Diagnostic>) -> Option<Self> {
        report_text(element, problems);
        let mut metadata = Self::default();
        let mut valid = no_other_attribute(element, &[], problems);
        let mut last = None;
        for child in element.elements() {
            let place = QtiMetadataElement::ALL
                .iter()
                .copied()
                .find(|place| child.name.is(Some(QTI_METADATA_NAMESPACE), place.token()))
                .filter(|&place| match last {
                    Some(earlier) if earlier == place => place.repeats(),
                    Some(earlier) => earlier < place,
                    None => true,
                });
            let Some(place) = place else {
                problems.push(not_allowed(child, element));
                valid = false;
                continue;
            };
            last = Some(place);
            valid &= metadata.read_child(place, child, problems).is_some();
        }
        valid.then_some(metadata)
    }

    /// Reads `child`, the element `place` of `QTIMetadataDType`, into its
    /// field, or returns `None` when its value is invalid.
    fn read_child(
        &mut self,
        place: QtiMetadataElement,
        child: &Element,
        problems: &mut CappedList<Diagnostic>,
    ) -> Option<()> {
        match place {
            QtiMetadataElement::ItemTemplate => {
                self.item_template = Some(boolean(child, problems)?);
            }
            QtiMetadataElement::TimeDependent => {
                self.time_dependent = Some(boolean(child, problems)?);
            }
            QtiMetadataElement::Composite => self.composite = Some(boolean(child, problems)?),
            QtiMetadataElement::InteractionType => self.interaction_types.push(token(
                child,
                problems,
                InteractionType::from_token,
                "an interaction type of the QTI metadata schema",
            )?),
            QtiMetadataElement::PortableCustomInteractionContext => {
                self.portable_custom_interaction_context =
                    Some(PortableCustomInteractionContext::read(child, problems)?);
            }
            QtiMetadataElement::FeedbackType => {
                self.feedback_type = Some(token(
                    child,
                    problems,
                    FeedbackType::from_token,
                    "adaptive, nonadaptive, or none",
                )?);
            }
            QtiMetadataElement::SolutionAvailable => {
                self.solution_available = Some(boolean(child, problems)?);
            }
            QtiMetadataElement::ScoringMode => self.scoring_modes.push(token(
                child,
                problems,
                ScoringMode::from_token,
                "human, externalmachine, or responseprocessing",
            )?),
            QtiMetadataElement::ToolName => self.tool_name = Some(tool(child, problems)?),
            QtiMetadataElement::ToolVersion => self.tool_version = Some(tool(child, problems)?),
            QtiMetadataElement::ToolVendor => self.tool_vendor = Some(tool(child, problems)?),
        }
        Some(())
    }

    /// Writes the QTI metadata where `writer` is.
    pub(super) fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new().binding(Some(PREFIX), QTI_METADATA_NAMESPACE);
        writer.elements(&qualified("qtiMetadata"), attributes, |writer| {
            write_boolean(writer, "itemTemplate", self.item_template);
            write_boolean(writer, "timeDependent", self.time_dependent);
            write_boolean(writer, "composite", self.composite);
            for interaction_type in &self.interaction_types {
                write_text(writer, "interactionType", interaction_type.token());
            }
            if let Some(context) = &self.portable_custom_interaction_context {
                context.write(writer);
            }
            if let Some(feedback_type) = self.feedback_type {
                write_text(writer, "feedbackType", feedback_type.token());
            }
            write_boolean(writer, "solutionAvailable", self.solution_available);
            for scoring_mode in &self.scoring_modes {
                write_text(writer, "scoringMode", scoring_mode.token());
            }
            for (name, value) in [
                ("toolName", &self.tool_name),
                ("toolVersion", &self.tool_version),
                ("toolVendor", &self.tool_vendor),
            ] {
                if let Some(value) = value {
                    write_text(writer, name, value);
                }
            }
        });
    }
}

/// What the portable custom interactions of an item are,
/// `portableCustomInteractionContext`: each member an `xs:normalizedString`,
/// whose tabs and line breaks reading replaces with spaces.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PortableCustomInteractionContext {
    /// `customTypeIdentifier`: the `custom-interaction-type-identifier` of
    /// the interactions.
    pub custom_type_identifier: Option<String>,
    /// `interactionKind`: the kind of interaction they are.
    pub interaction_kind: Option<String>,
}

impl PortableCustomInteractionContext {
    /// The context `element` holds, or `None` when it holds an element
    /// `PCIContextDType` does not admit where it is.
    fn read(element: &Element, problems: &mut CappedList<Diagnostic>) -> Option<Self> {
        report_text(element, problems);
        if !no_other_attribute(element, &[], problems) {
            return None;
        }
        let mut context = Self::default();
        let mut children = element.elements().peekable();
        for (name, field) in [
            ("customTypeIdentifier", &mut context.custom_type_identifier),
            ("interactionKind", &mut context.interaction_kind),
        ] {
            if let Some(child) =
                children.next_if(|child| child.name.is(Some(QTI_METADATA_NAMESPACE), name))
            {
                *field = Some(text(child, problems)?.replace(['\t', '\n', '\r'], " "));
            }
        }
        if let Some(child) = children.next() {
            problems.push(not_allowed(child, element));
            return None;
        }
        Some(context)
    }

    /// Writes the context where `writer` is.
    fn write(&self, writer: &mut Writer) {
        let name = qualified("portableCustomInteractionContext");
        writer.elements(&name, WrittenAttributes::new(), |writer| {
            if let Some(identifier) = &self.custom_type_identifier {
                write_text(writer, "customTypeIdentifier", identifier);
            }
            if let Some(kind) = &self.interaction_kind {
                write_text(writer, "interactionKind", kind);
            }
        });
    }
}

enumeration! {
    /// A kind of interaction, as `interactionType` of the QTI metadata
    /// schema names it.
    pub InteractionType {
        /// `associateInteraction`.
        Associate = "associateInteraction",
        /// `choiceInteraction`.
        Choice = "choiceInteraction",
        /// `customInteraction`.
        Custom = "customInteraction",
        /// `drawingInteraction`.
        Drawing = "drawingInteraction",
        /// `endAttemptInteraction`.
        EndAttempt = "endAttemptInteraction",
        /// `extendedTextInteraction`.
        ExtendedText = "extendedTextInteraction",
        /// `gapMatchInteraction`.
        GapMatch = "gapMatchInteraction",
        /// `graphicAssociateInteraction`.
        GraphicAssociate = "graphicAssociateInteraction",
        /// `graphicGapMatchInteraction`.
        GraphicGapMatch = "graphicGapMatchInteraction",
        /// `graphicOrderInteraction`.
        GraphicOrder = "graphicOrderInteraction",
        /// `hotspotInteraction`.
        Hotspot = "hotspotInteraction",
        /// `hottextInteraction`.
        Hottext = "hottextInteraction",
        /// `inlineChoiceInteraction`.
        InlineChoice = "inlineChoiceInteraction",
        /// `matchInteraction`.
        Match = "matchInteraction",
        /// `mediaInteraction`.
        Media = "mediaInteraction",
        /// `orderInteraction`.
        Order = "orderInteraction",
        /// `portableCustomInteraction`.
        PortableCustom = "portableCustomInteraction",
        /// `positionObjectInteraction`.
        PositionObject = "positionObjectInteraction",
        /// `selectPointInteraction`.
        SelectPoint = "selectPointInteraction",
        /// `sliderInteraction`.
        Slider = "sliderInteraction",
        /// `textEntryInteraction`.
        TextEntry = "textEntryInteraction",
        /// `uploadInteraction`.
        Upload = "uploadInteraction",
    }
}

enumeration! {
    /// The feedback an item gives, as `feedbackType` of the QTI metadata
    /// schema names it.
    pub FeedbackType {
        /// `adaptive`: the item adapts its feedback across attempts.
        Adaptive = "adaptive",
        /// `nonadaptive`: the item gives feedback that does not adapt.
        Nonadaptive = "nonadaptive",
        /// `none`: the item gives no feedback.
        None = "none",
    }
}

enumeration! {
    /// Who or what scores an item, as `scoringMode` of the QTI metadata
    /// schema names it.
    pub ScoringMode {
        /// `human`: a person.
        Human = "human",
        /// `externalmachine`: a system other than the delivery system.
        ExternalMachine = "externalmachine",
        /// `responseprocessing`: the item's response processing.
        ResponseProcessing = "responseprocessing",
    }
}

enumeration! {
    /// An element of `QTIMetadataDType`, in the order of its sequence.
    QtiMetadataElement {
        ItemTemplate = "itemTemplate",
        TimeDependent = "timeDependent",
        Composite = "composite",
        InteractionType = "interactionType",
        PortableCustomInteractionContext = "portableCustomInteractionContext",
        FeedbackType = "feedbackType",
        SolutionAvailable = "solutionAvailable",
        ScoringMode = "scoringMode",
        ToolName = "toolName",
        ToolVersion = "toolVersion",
        ToolVendor = "toolVendor",
    }
}

impl QtiMetadataElement {
    /// Whether the sequence admits the element more than once.
    fn repeats(self) -> bool {
        match self {
            QtiMetadataElement::InteractionType | QtiMetadataElement::ScoringMode => true,
            QtiMetadataElement::ItemTemplate
            | QtiMetadataElement::TimeDependent
            | QtiMetadataElement::Composite
            | QtiMetadataElement::PortableCustomInteractionContext
            | QtiMetadataElement::FeedbackType
            | QtiMetadataElement::SolutionAvailable
            | QtiMetadataElement::ToolName
            | QtiMetadataElement::ToolVersion
            | QtiMetadataElement::ToolVendor => false,
        }
    }
}

/// The `xs:boolean` `element` holds.
fn boolean(element: &Element, problems: &mut CappedList<Diagnostic>) -> Option<bool> {
    token(element, problems, parse_boolean, "true, false, 1, or 0")
}

/// The `String256DType` `element` holds: text of at most 256 characters.
fn tool(element: &Element, problems: &mut CappedList<Diagnostic>) -> Option<String> {
    let text = text(element, problems)?;
    if text.chars().count() > QtiMetadata::MAX_TOOL_CHARACTERS {
        problems.push(Diagnostic::new(
            element.position,
            format!(
                "{} holds more than {} characters",
                element.qualified,
                QtiMetadata::MAX_TOOL_CHARACTERS
            ),
        ));
        return None;
    }
    Some(text)
}

/// The name `local` of QTI metadata with the prefix it is written with.
fn qualified(local: &str) -> String {
    format!("{PREFIX}:{local}")
}

/// Writes the element `local` of QTI metadata holding `text`.
fn write_text(writer: &mut Writer, local: &str, text: &str) {
    writer.text_element(&qualified(local), WrittenAttributes::new(), text);
}

/// Writes the element `local` of QTI metadata holding `value`, when given.
fn write_boolean(writer: &mut Writer, local: &str, value: Option<bool>) {
    if let Some(value) = value {
        write_text(writer, local, if value { "true" } else { "false" });
    }
}
