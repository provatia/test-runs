//! The conformance feature inventory: the features of the QTI 3
//! Conformance Certification Guide that a document uses, read from its
//! model as interpretation INT-024 of the conformance suite reads the
//! guide.

use std::collections::BTreeSet;

use super::{Content, Feature};
use crate::catalog::Support as CardSupport;
use crate::content::{BodyPart, CommonAttributes, HtmlPart, TrackKind, Walk};
use crate::item::{AssessmentItem, AssessmentStimulus};
use crate::pnp::{
    EnvironmentDetail, LanguageSupport, MagnificationScope, OnScreenTool, PnpDocument, PnpEntry,
    ReadingType, SetKind, SetMember, SimpleSupport, SpokenSetting, Support, SupportName,
    TextAppearanceSetting,
};
use crate::processing::{ResponseProcessing, ResponseRule, each_rule};
use crate::simple_types;
use crate::test::{
    AssessmentSection, AssessmentSectionRef, AssessmentTest, Member, SectionAssembly,
    SectionMember, TestPartSection,
};

/// The attributes the QTI 3 Standardized Shared Vocabulary and CSS Classes
/// gives interactions, in section 1.2 "INTERACTION CLASSES". The model reads
/// some into fields of the interactions that declare them, which
/// [`declares_vocabulary`] reads, and keeps the others among an element's
/// extension attributes.
const INTERACTION_VOCABULARY: [&str; 10] = [
    "data-choices-container-width",
    "data-first-column-header",
    "data-max-selections-message",
    "data-min-selections-message",
    "data-patternmask-message",
    "data-prompt",
    "data-qti-media-player-controls",
    "data-qti-media-player-pause-count",
    "data-qti-media-player-pause-delay",
    "data-qti-media-player-pause-duration",
];

/// The ARIA attributes of [`Feature::AriaSubset`].
const ARIA_SUBSET: [&str; 6] = [
    "aria-describedby",
    "aria-hidden",
    "aria-label",
    "aria-labelledby",
    "aria-live",
    "role",
];

impl AssessmentItem {
    /// The features of the QTI 3 Conformance Certification Guide the item
    /// uses, by the constructs of [`Feature`].
    #[must_use]
    pub fn conformance_features(&self) -> BTreeSet<Feature> {
        let mut inventory = Inventory::new(Document::Item);
        inventory.found.insert(Feature::ItemRoot);
        inventory.add_if(
            !self.context_declarations.is_empty(),
            Feature::ContextDeclaration,
        );
        inventory.add_if(
            !self.response_declarations.is_empty(),
            Feature::ResponseDeclaration,
        );
        inventory.add_if(
            !self.outcome_declarations.is_empty(),
            Feature::ItemOutcomeDeclaration,
        );
        inventory.add_if(
            !self.template_declarations.is_empty(),
            Feature::TemplateDeclaration,
        );
        inventory.add_if(
            self.template_processing.is_some(),
            Feature::TemplateProcessing,
        );
        inventory.add_if(!self.stimulus_refs.is_empty(), Feature::StimulusReference);
        inventory.add_if(
            self.companion_materials_info.is_some(),
            Feature::CompanionMaterials,
        );
        inventory.add_if(!self.stylesheets.is_empty(), Feature::ItemStylesheet);
        if let Some(body) = &self.item_body {
            inventory.found.insert(Feature::ItemBody);
            inventory.class(body.class.as_deref(), false);
            inventory.add_if(body.dir.is_some(), Feature::BidirectionalText);
        }
        if let Some(processing) = &self.response_processing {
            inventory.response_processing(processing);
        }
        inventory.add_if(!self.modal_feedbacks.is_empty(), Feature::ModalFeedback);
        inventory.content(self, false);
        inventory.finish()
    }
}

impl AssessmentStimulus {
    /// The features of the QTI 3 Conformance Certification Guide the shared
    /// stimulus uses, by the constructs of [`Feature`]: those of its
    /// stylesheets, its content, and its catalogs.
    #[must_use]
    pub fn conformance_features(&self) -> BTreeSet<Feature> {
        let mut inventory = Inventory::new(Document::Stimulus);
        inventory.add_if(!self.stylesheets.is_empty(), Feature::ItemStylesheet);
        inventory.attributes(&self.stimulus_body.attributes, false);
        inventory.content(self, false);
        inventory.finish()
    }
}

impl AssessmentTest {
    /// The features of the QTI 3 Conformance Certification Guide the test
    /// uses, by the constructs of [`Feature`]. Those of its items and of
    /// the section documents its references name are theirs.
    #[must_use]
    pub fn conformance_features(&self) -> BTreeSet<Feature> {
        let mut inventory = Inventory::new(Document::Test);
        inventory
            .found
            .extend([Feature::TestPart, Feature::SectionsInTestPart]);
        inventory.class(self.class.as_deref(), false);
        inventory.add_if(
            !self.context_declarations.is_empty(),
            Feature::ContextDeclaration,
        );
        inventory.add_if(
            !self.outcome_declarations.is_empty(),
            Feature::TestOutcomeDeclaration,
        );
        inventory.add_if(self.time_limits.is_some(), Feature::TestTimeLimits);
        inventory.add_if(!self.stylesheets.is_empty(), Feature::TestStylesheet);
        inventory.add_if(!self.rubric_blocks.is_empty(), Feature::TestRubricBlock);
        inventory.add_if(self.test_parts.len() > 1, Feature::MultipleTestParts);
        for part in &self.test_parts {
            inventory.class(part.class.as_deref(), false);
            inventory.add_if(
                part.controls.item_session_control.is_some(),
                Feature::TestPartItemSessionControl,
            );
            inventory.add_if(
                part.controls.time_limits.is_some(),
                Feature::TestPartTimeLimits,
            );
            inventory.add_if(!part.rubric_blocks.is_empty(), Feature::TestRubricBlock);
            inventory.add_if(part.sections.len() > 1, Feature::MultipleSectionsInTestPart);
            inventory.add_if(!part.test_feedbacks.is_empty(), Feature::TestPartFeedback);
            for section in &part.sections {
                match section {
                    TestPartSection::Section(section) => inventory.section(section, false),
                    TestPartSection::SectionRef(section_ref) => {
                        inventory.section_ref(section_ref);
                    }
                }
            }
        }
        inventory.add_if(
            self.outcome_processing.is_some(),
            Feature::TestOutcomeProcessing,
        );
        inventory.add_if(!self.test_feedbacks.is_empty(), Feature::TestFeedback);
        inventory.content(&OutsideSections(self), false);
        for part in &self.test_parts {
            for section in part.inline_sections() {
                inventory.content(section, true);
            }
        }
        inventory.finish()
    }
}

/// The content of a test outside its sections: the rubric blocks and test
/// feedback of the test and its parts.
struct OutsideSections<'t>(&'t AssessmentTest);

impl Content for OutsideSections<'_> {
    fn visit_parts<'a>(&'a self, visit: &mut impl FnMut(BodyPart<'a>)) {
        let test = self.0;
        test.rubric_blocks.walk(visit);
        for part in &test.test_parts {
            part.rubric_blocks.walk(visit);
            part.test_feedbacks.walk(visit);
        }
        test.test_feedbacks.walk(visit);
    }
}

impl AssessmentSection {
    /// The features of the QTI 3 Conformance Certification Guide the
    /// section document uses, by the constructs of [`Feature`].
    #[must_use]
    pub fn conformance_features(&self) -> BTreeSet<Feature> {
        let mut inventory = Inventory::new(Document::Section);
        inventory.found.insert(Feature::SectionRoot);
        inventory.section(self, false);
        inventory.content(self, true);
        inventory.finish()
    }
}

impl PnpDocument {
    /// The features of the QTI 3 Conformance Certification Guide the PNP
    /// document uses, by the constructs of [`Feature`]: those of each
    /// support it assigns or names in an activation set, and of its sets. A
    /// support it names in its prohibit set alone uses only
    /// [`Feature::ProhibitSet`].
    #[must_use]
    pub fn conformance_features(&self) -> BTreeSet<Feature> {
        let mut found = BTreeSet::new();
        let spoken_assigned = self
            .content
            .iter()
            .any(|entry| matches!(entry, PnpEntry::Support(Support::Spoken(_))));
        for entry in &self.content {
            match entry {
                PnpEntry::Support(support) => found.extend(assigned_features(support)),
                PnpEntry::Set(set) => {
                    found.insert(match set.kind {
                        SetKind::ActivateAtInitialization => Feature::ActivateAtInitialization,
                        SetKind::ActivateAsOption => Feature::ActivateAsOption,
                        SetKind::Prohibit => Feature::ProhibitSet,
                    });
                    if set.kind == SetKind::Prohibit {
                        continue;
                    }
                    for member in &set.members {
                        match member {
                            SetMember::Support(SupportName::Spoken) if !spoken_assigned => {
                                found.insert(Feature::SpokenScreenReader);
                            }
                            SetMember::Support(name) => found.extend(support_feature(*name)),
                            SetMember::Extension(_) => {}
                        }
                    }
                }
                PnpEntry::Extension(_) => {}
            }
        }
        found
    }
}

/// A QTI document whose features are inventoried, which decides the
/// feature of a construct several kinds of document hold.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Document {
    Item,
    Stimulus,
    Test,
    Section,
}

/// The features found in a QTI document.
struct Inventory {
    document: Document,
    found: BTreeSet<Feature>,
    /// The number of interactions met.
    interactions: usize,
}

impl Inventory {
    fn new(document: Document) -> Self {
        Self {
            document,
            found: BTreeSet::new(),
            interactions: 0,
        }
    }

    /// The features found, [`Feature::CompositeItem`] among them when more
    /// than one interaction was met.
    fn finish(mut self) -> BTreeSet<Feature> {
        self.add_if(self.interactions > 1, Feature::CompositeItem);
        self.found
    }

    /// Adds `feature` when `used` holds.
    fn add_if(&mut self, used: bool, feature: Feature) {
        if used {
            self.found.insert(feature);
        }
    }

    /// Adds the feature of `processing`: of the full rules when it holds
    /// any, and of a template when it holds none and names one; and that of
    /// an inclusion among its rules.
    fn response_processing(&mut self, processing: &ResponseProcessing) {
        let names_template = [&processing.template, &processing.template_location]
            .into_iter()
            .flatten()
            .any(|location| !simple_types::trimmed(location).is_empty());
        if !processing.rules.is_empty() {
            self.found.insert(Feature::ResponseProcessingRules);
        } else if names_template {
            self.found.insert(Feature::ResponseProcessingTemplate);
        }
        let mut includes = false;
        each_rule(&processing.rules, &mut |rule| {
            includes |= matches!(rule, ResponseRule::Include(_));
        });
        self.add_if(includes, Feature::ItemInclude);
    }

    /// Adds the features of `section`, which a section holds when `nested`
    /// is set, of its members, and of the sections inside it.
    fn section(&mut self, section: &AssessmentSection, nested: bool) {
        self.add_if(nested, Feature::NestedSection);
        self.class(section.class.as_deref(), false);
        let controls = &section.controls;
        self.add_if(
            controls.item_session_control.is_some(),
            Feature::SectionItemSessionControl,
        );
        self.add_if(controls.time_limits.is_some(), Feature::SectionTimeLimits);
        if let SectionAssembly::Rules {
            selection,
            ordering,
        } = &section.assembly
        {
            self.add_if(selection.is_some(), Feature::Selection);
            self.add_if(ordering.is_some(), Feature::Ordering);
        }
        self.add_if(
            !section.rubric_blocks.is_empty(),
            Feature::SectionRubricBlock,
        );
        let includes = section
            .members
            .iter()
            .any(|member| matches!(member, SectionMember::Include(_)));
        self.add_if(includes, Feature::SectionInclude);
        for member in section.members_with_fallbacks() {
            match member {
                Member::ItemRef(item_ref) => {
                    self.found.insert(Feature::ItemReference);
                    self.class(item_ref.class.as_deref(), false);
                    self.add_if(
                        item_ref.controls.time_limits.is_some(),
                        Feature::ItemTimeLimits,
                    );
                }
                Member::Section(section) => self.section(section, true),
                Member::SectionRef(section_ref) => self.section_ref(section_ref),
            }
        }
    }

    /// Adds the features of `section_ref`.
    fn section_ref(&mut self, section_ref: &AssessmentSectionRef) {
        self.found.insert(Feature::SectionReference);
        self.class(section_ref.class.as_deref(), false);
    }

    /// Adds the features of the parts of `document`'s content, which a
    /// section holds when `in_section` is set.
    fn content(&mut self, document: &impl Content, in_section: bool) {
        // The parts inside an interaction follow it in the walk, which meets
        // a part before the parts inside it: `inside` counts those of the
        // last interaction met that the walk has still to meet.
        let mut inside = 0_usize;
        document.visit_parts(&mut |part| {
            let mut in_interaction = inside > 0;
            inside = inside.saturating_sub(1);
            if let Some(interaction) = part.interaction() {
                self.found.insert(interaction.kind.feature());
                self.interactions += 1;
                let mut held = 0;
                part.visit_content(&mut |_| held += 1);
                inside = inside.max(held);
                in_interaction = true;
            }
            self.part(part, in_interaction, in_section);
        });
    }

    /// Adds the features of `part`, which is or stands in an interaction
    /// when `in_interaction` is set, and in a section when `in_section` is.
    fn part(&mut self, part: BodyPart<'_>, in_interaction: bool, in_section: bool) {
        if let Some(attributes) = part.attributes() {
            self.attributes(attributes, in_interaction);
        }
        self.add_if(
            declares_vocabulary(part),
            Feature::SharedInteractionVocabulary,
        );
        self.add_if(part.is_html(), Feature::Html);
        let item_level = matches!(self.document, Document::Item | Document::Stimulus);
        match part {
            BodyPart::Html(HtmlPart::Bdo(_) | HtmlPart::Bdi(_)) => {
                self.found.insert(Feature::BidirectionalText);
            }
            BodyPart::Html(HtmlPart::Ruby(_)) => {
                self.found.insert(Feature::Ruby);
            }
            BodyPart::Img(img) => self.add_if(
                !simple_types::trimmed(&img.alt).is_empty(),
                Feature::AlternativeTextForGraphics,
            ),
            BodyPart::Track(track) => {
                self.add_if(
                    track.kind == Some(TrackKind::Captions),
                    Feature::CaptionsTrack,
                );
            }
            BodyPart::Math(_) => {
                self.found.insert(Feature::MathMl);
            }
            BodyPart::Ssml(_) => {
                self.found.insert(Feature::NamespacedSsml);
            }
            BodyPart::Include(_) if item_level => {
                self.found.insert(Feature::ItemInclude);
            }
            BodyPart::Include(_) => self.add_if(in_section, Feature::SectionInclude),
            BodyPart::Stylesheet(_) => {
                self.found.insert(if item_level {
                    Feature::ItemStylesheet
                } else {
                    Feature::TestStylesheet
                });
            }
            BodyPart::RubricBlock(_) => {
                self.found.insert(Feature::ItemRubricBlock);
            }
            BodyPart::PrintedVariable(printed) => {
                self.class(printed.class.as_deref(), in_interaction);
            }
            BodyPart::CatalogInfo(_) => {
                self.found.insert(Feature::CatalogResources);
            }
            BodyPart::Card(card) => {
                if let CardSupport::Defined(support) = card.support {
                    self.found.extend(support_feature(support.pnp_support()));
                }
            }
            _ => {}
        }
    }

    /// Adds the features of the common attributes `attributes` of an
    /// element, which is or stands in an interaction when `in_interaction`
    /// is set.
    fn attributes(&mut self, attributes: &CommonAttributes, in_interaction: bool) {
        self.class(attributes.class.as_deref(), in_interaction);
        self.add_if(attributes.dir.is_some(), Feature::BidirectionalText);
        self.add_if(attributes.data_ssml.is_some(), Feature::JsonSsml);
        self.add_if(
            attributes.data_qti_suppress_tts.is_some(),
            Feature::TextToSpeechSuppression,
        );
        for name in attributes.aria.iter().flat_map(|aria| aria.names()) {
            self.found.insert(if ARIA_SUBSET.contains(&name) {
                Feature::AriaSubset
            } else {
                Feature::AriaFull
            });
        }
        let vocabulary = attributes.extensions.iter().any(|extension| {
            extension.namespace.is_none()
                && INTERACTION_VOCABULARY.contains(&extension.name.as_str())
        });
        self.add_if(
            in_interaction && vocabulary,
            Feature::SharedInteractionVocabulary,
        );
    }

    /// Adds the features of the classes `class` of an element, which is or
    /// stands in an interaction when `in_interaction` is set.
    fn class(&mut self, class: Option<&str>, in_interaction: bool) {
        for class in class.into_iter().flat_map(simple_types::tokens) {
            if class.starts_with("qti-") {
                self.found.insert(if in_interaction {
                    Feature::SharedInteractionVocabulary
                } else {
                    Feature::SharedCssClasses
                });
            }
            self.add_if(class == "qti-keyword-emphasis", Feature::KeywordEmphasis);
        }
    }
}

/// Whether the interaction `part` declares one of the attributes of
/// [`INTERACTION_VOCABULARY`] that the model reads into fields of its own.
fn declares_vocabulary(part: BodyPart<'_>) -> bool {
    let messages =
        |minimum: &Option<String>, maximum: &Option<String>| minimum.is_some() || maximum.is_some();
    match part {
        BodyPart::ChoiceInteraction(interaction) => messages(
            &interaction.data_min_selections_message,
            &interaction.data_max_selections_message,
        ),
        BodyPart::OrderInteraction(interaction) => {
            messages(
                &interaction.data_min_selections_message,
                &interaction.data_max_selections_message,
            ) || interaction.data_choices_container_width.is_some()
        }
        BodyPart::MatchInteraction(interaction) => {
            messages(
                &interaction.data_min_selections_message,
                &interaction.data_max_selections_message,
            ) || interaction.data_first_column_header.is_some()
        }
        BodyPart::GapMatchInteraction(interaction) => {
            messages(
                &interaction.data_min_selections_message,
                &interaction.data_max_selections_message,
            ) || interaction.data_choices_container_width.is_some()
        }
        BodyPart::HotspotInteraction(interaction) => messages(
            &interaction.data_min_selections_message,
            &interaction.data_max_selections_message,
        ),
        BodyPart::GraphicGapMatchInteraction(interaction) => {
            messages(
                &interaction.data_min_selections_message,
                &interaction.data_max_selections_message,
            ) || interaction.data_choices_container_width.is_some()
        }
        BodyPart::HottextInteraction(interaction) => messages(
            &interaction.data_min_selections_message,
            &interaction.data_max_selections_message,
        ),
        BodyPart::InlineChoiceInteraction(interaction) => messages(
            &interaction.data_min_selections_message,
            &interaction.data_prompt,
        ),
        BodyPart::TextEntryInteraction(interaction) => {
            interaction.data_patternmask_message.is_some()
        }
        BodyPart::ExtendedTextInteraction(interaction) => {
            interaction.data_patternmask_message.is_some()
        }
        _ => false,
    }
}

/// The feature a support of a PNP document, or a card that serves it,
/// uses, by the support's name; `None` for one the guide names no feature
/// for, and for `spoken`, whose reading type decides its feature.
fn support_feature(name: SupportName) -> Option<Feature> {
    Some(match name {
        SupportName::InputRequirements => Feature::InputRequirements,
        SupportName::AdditionalTestingTime => Feature::AdditionalTestingTime,
        SupportName::LineReader => Feature::LineReader,
        SupportName::InvertDisplayPolarity => Feature::InvertDisplayPolarity,
        SupportName::Magnification => Feature::Magnification,
        SupportName::Braille => Feature::Braille,
        SupportName::LongDescription => Feature::LongDescription,
        SupportName::TextAppearance => Feature::TextAppearanceColors,
        SupportName::CalculatorOnScreen => Feature::CalculatorOnScreen,
        SupportName::Language(support) => match support {
            LanguageSupport::LanguageOfInterface => Feature::LanguageOfInterface,
            LanguageSupport::KeywordTranslation => Feature::KeywordTranslation,
            LanguageSupport::ItemTranslation => Feature::ItemTranslation,
            LanguageSupport::SignLanguage => Feature::SignLanguage,
        },
        SupportName::Simple(support) => match support {
            SimpleSupport::LinguisticGuidance => Feature::LinguisticGuidance,
            SimpleSupport::KeywordEmphasis => Feature::KeywordEmphasis,
            SimpleSupport::SimplifiedLanguagePortions => Feature::SimplifiedLanguagePortions,
            SimpleSupport::SimplifiedGraphics => Feature::SimplifiedGraphics,
            SimpleSupport::Tactile => Feature::Tactile,
            SimpleSupport::AnswerMasking => Feature::AnswerMasking,
            SimpleSupport::KeyboardDirections => Feature::KeyboardDirections,
            SimpleSupport::AdditionalDirections => Feature::AdditionalDirections,
            SimpleSupport::Captions => Feature::CaptionsPreference,
            SimpleSupport::Transcript => Feature::Transcript,
            SimpleSupport::AlternativeText => Feature::AlternativeText,
            SimpleSupport::AudioDescription => Feature::AudioDescription,
            SimpleSupport::HighContrast => Feature::HighContrast,
            SimpleSupport::LayoutSingleColumn => Feature::LayoutSingleColumn,
            SimpleSupport::Encouragement => return None,
        },
        SupportName::OnScreenTool(tool) => match tool {
            OnScreenTool::Glossary => Feature::GlossaryOnScreen,
            OnScreenTool::Thesaurus => Feature::Thesaurus,
            OnScreenTool::HomophoneChecker => Feature::HomophoneChecker,
            OnScreenTool::NoteTaking => Feature::NoteTaking,
            OnScreenTool::VisualOrganizer => Feature::VisualOrganizer,
            OnScreenTool::Outliner => Feature::Outliner,
            OnScreenTool::PeerInteraction => Feature::PeerInteraction,
            OnScreenTool::SpellChecker => Feature::SpellChecker,
            OnScreenTool::Dictionary => return None,
        },
        SupportName::Spoken => return None,
    })
}

/// The features a PNP document uses by assigning `support`: that of its
/// name, and those of its parameters.
fn assigned_features(support: &Support) -> Vec<Feature> {
    let mut found: Vec<Feature> = support
        .name()
        .and_then(support_feature)
        .into_iter()
        .collect();
    match support {
        Support::HazardAvoidance(_) => found.push(Feature::HazardAvoidance),
        Support::Environment(environment) => {
            let breaks = environment.details.iter().any(
                |detail| matches!(detail, EnvironmentDetail::Breaks(breaks) if *breaks.value()),
            );
            if breaks {
                found.push(Feature::Breaks);
            }
        }
        Support::Braille(braille) => {
            if !braille.settings.is_empty() {
                found.push(Feature::BraillePreferences);
            }
        }
        Support::Magnification(magnification) => {
            let amounts = match &magnification.scope {
                MagnificationScope::AllContent(amount) => vec![amount],
                MagnificationScope::Separately { text, non_text } => {
                    text.iter().chain(non_text).collect()
                }
            };
            if amounts.iter().any(|amount| amount.zoom_amount.is_some()) {
                found.push(Feature::MagnificationZoomAmount);
            }
        }
        Support::Spoken(spoken) => {
            found.extend(spoken.settings.iter().map(|setting| match setting {
                SpokenSetting::ReadingType(Some(ReadingType::ComputerReadAloud)) => {
                    Feature::SpokenComputerReadAloud
                }
                SpokenSetting::ReadingType(Some(ReadingType::ScreenReader) | None) => {
                    Feature::SpokenScreenReader
                }
                SpokenSetting::RestrictionType(_) => Feature::SpokenRestriction,
                SpokenSetting::SpeechRate(_)
                | SpokenSetting::Pitch(_)
                | SpokenSetting::Volume(_)
                | SpokenSetting::LinkIndication(_) => Feature::SpokenPreferences,
                SpokenSetting::TypingEcho(_) => Feature::TypingEcho,
            }));
        }
        Support::TextAppearance(appearance) => {
            let other = appearance.settings.iter().any(|setting| {
                !matches!(
                    setting,
                    TextAppearanceSetting::FontColor(_) | TextAppearanceSetting::BackgroundColor(_)
                )
            });
            if other {
                found.push(Feature::TextAppearanceOther);
            }
        }
        Support::InputRequirements(_)
        | Support::Language(..)
        | Support::Simple(..)
        | Support::AdditionalTestingTime(_)
        | Support::LineReader(_)
        | Support::InvertDisplayPolarity(_)
        | Support::LongDescription(_)
        | Support::CalculatorOnScreen(_)
        | Support::OnScreenTool(_) => {}
    }
    found
}
