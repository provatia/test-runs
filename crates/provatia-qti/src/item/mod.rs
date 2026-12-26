//! Assessment items, with the shared stimuli and the companion materials
//! they refer to.

mod companion;
mod stimulus;

pub use companion::{
    Calculator, CalculatorType, CompanionMaterialKind, CompanionMaterialsInfo, FileInfo,
    Increments, Measure, Protractor, ProtractorIncrements, Rule, RuleSystem, Scale, SiAngle,
    SiLength, UsAngle, UsLength,
};
pub use stimulus::{AssessmentStimulus, AssessmentStimulusRef, StimulusBody};

use std::collections::HashSet;

use crate::catalog::CatalogInfo;
use crate::content::{Block, BodyPart, Direction, ModalFeedback, PortableCustomInteraction};
use crate::diagnostics::DocumentError;
use crate::element::read;
use crate::element::write::Writer;
use crate::element::{ElementType, element};
use crate::processing::{ResponseProcessing, TemplateProcessing, TemplateRule, each_rule};
use crate::simple_types::{ExtensionAttribute, Identifier, Language, Lexical};
use crate::stylesheet::Stylesheet;
use crate::variables::{
    ContextDeclaration, OutcomeDeclaration, ResponseDeclaration, TemplateDeclaration,
};
use crate::xml::{self, Element, QTI};

/// A `qti-assessment-item`: one question, with its variables, the content
/// presented to the candidate, and how responses are scored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssessmentItem {
    /// The item's identifier.
    pub identifier: Identifier,
    /// The title that its author gives it, which its candidate view omits.
    pub title: String,
    /// A label for authoring tools.
    pub label: Option<String>,
    /// The language of its content, as `xml:lang`.
    pub xml_lang: Option<Language>,
    /// The tool that wrote it.
    pub tool_name: Option<String>,
    /// The version of that tool.
    pub tool_version: Option<String>,
    /// Whether response processing adapts across attempts; absent means
    /// false.
    pub adaptive: Option<Lexical<bool>>,
    /// Whether the item's outcomes may depend on the time spent on it.
    pub time_dependent: Lexical<bool>,
    /// Further attributes, kept as written.
    pub extensions: Vec<ExtensionAttribute>,
    /// The variables whose values the delivery context gives.
    pub context_declarations: Vec<ContextDeclaration>,
    /// The response variables.
    pub response_declarations: Vec<ResponseDeclaration>,
    /// The outcome variables.
    pub outcome_declarations: Vec<OutcomeDeclaration>,
    /// The template variables.
    pub template_declarations: Vec<TemplateDeclaration>,
    /// How the template variables are given their values.
    pub template_processing: Option<TemplateProcessing>,
    /// The shared stimuli the item presents.
    pub stimulus_refs: Vec<AssessmentStimulusRef>,
    /// The materials the candidate may use with the item.
    pub companion_materials_info: Option<CompanionMaterialsInfo>,
    /// The stylesheets that apply to the item's content.
    pub stylesheets: Vec<Stylesheet>,
    /// The content presented to the candidate.
    pub item_body: Option<ItemBody>,
    /// Alternative content for elements of the body.
    pub catalog_info: Option<CatalogInfo>,
    /// How responses are turned into outcomes.
    pub response_processing: Option<ResponseProcessing>,
    /// The feedback shown after response processing.
    pub modal_feedbacks: Vec<ModalFeedback>,
}

element!(AssessmentItem = "qti-assessment-item" [
    identifier, title with document_title, label, xml_lang = "xml:lang", tool_name, tool_version,
    adaptive, time_dependent, ..extensions
] {
    context_declarations, response_declarations, outcome_declarations, template_declarations,
    template_processing, stimulus_refs, companion_materials_info, stylesheets, item_body,
    catalog_info, response_processing, modal_feedbacks
});

impl AssessmentItem {
    /// Reads an item document, rejecting it with every violation found.
    ///
    /// # Errors
    ///
    /// Returns the diagnostics of a document that is not well-formed XML or
    /// violates the QTI 3.0.1 XSD.
    pub fn read(text: &str) -> Result<Self, DocumentError> {
        Self::read_tree(&xml::parse(text)?)
    }

    /// Reads an item from the tree of its document, which may have changed
    /// since it was parsed, as [`AssessmentItem::read`] reads its text.
    /// Each diagnostic is at the position the tree gives the node it
    /// concerns.
    ///
    /// ```
    /// use provatia_qti::{AssessmentItem, xml};
    ///
    /// let mut root = xml::parse(r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///     identifier="mars" title="Mars" time-dependent="false"/>"#)?;
    /// root.attributes.retain(|attribute| attribute.name.local != "title");
    /// let error = AssessmentItem::read_tree(&root).expect_err("the title is removed");
    /// assert_eq!(error.to_string(), "1:1: qti-assessment-item lacks the required attribute title");
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns the diagnostics of a tree that violates the QTI 3.0.1 XSD.
    pub fn read_tree(root: &Element) -> Result<Self, DocumentError> {
        read::tree(
            root,
            QTI,
            "qti-assessment-item",
            ElementType::read,
            crate::validate::item,
        )
    }

    /// Writes the item as a document. Written from a model that
    /// [`AssessmentItem::read`] returned, it is as valid as the document read
    /// and reads back to an equal model; a model built or changed in code is
    /// written as it is, unchecked.
    #[must_use]
    pub fn to_xml(&self) -> String {
        Writer::document(self)
    }

    /// Whether response processing adapts across attempts.
    ///
    /// ```
    /// let item = provatia_qti::AssessmentItem::read(r#"
    ///     <qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="example" title="Example" adaptive="true" time-dependent="false"/>"#)?;
    /// assert!(item.is_adaptive());
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn is_adaptive(&self) -> bool {
        self.adaptive.as_ref().is_some_and(|value| *value.value())
    }

    /// How many questions the item stands for: the number of 0 to 999 its
    /// `data-questions` states, or one (interpretation INT-124).
    ///
    /// ```
    /// let item = provatia_qti::AssessmentItem::read(r#"
    ///     <qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="notes" title="Notes" time-dependent="false" data-questions="10"/>"#)?;
    /// assert_eq!(item.questions(), 10);
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn questions(&self) -> usize {
        self.extensions
            .iter()
            .find(|attribute| attribute.namespace.is_none() && attribute.name == "data-questions")
            .map(|attribute| attribute.value.as_str())
            .filter(|value| value.bytes().all(|byte| byte.is_ascii_digit()))
            .and_then(|value| value.parse().ok())
            .filter(|questions| *questions <= 999)
            .unwrap_or(1)
    }

    /// The declaration of the response variable `identifier`.
    ///
    /// ```
    /// use provatia_qti::{AssessmentItem, Cardinality, Identifier};
    ///
    /// let item = AssessmentItem::read(r#"
    ///     <qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="planets" title="Planets" time-dependent="false">
    ///       <qti-response-declaration identifier="RESPONSE" cardinality="multiple"
    ///           base-type="identifier"/>
    ///     </qti-assessment-item>"#)?;
    /// let response = item.response_declaration(&Identifier::from_static("RESPONSE"));
    /// let cardinality = response.map(|declaration| declaration.cardinality);
    /// assert_eq!(cardinality, Some(Cardinality::Multiple));
    /// assert!(item.response_declaration(&Identifier::from_static("SCORE")).is_none());
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn response_declaration(&self, identifier: &Identifier) -> Option<&ResponseDeclaration> {
        self.response_declarations
            .iter()
            .find(|declaration| &declaration.identifier == identifier)
    }

    /// Whether the item gives the response variable `identifier` a correct
    /// response: its declaration, or a rule of template processing.
    ///
    /// ```
    /// use provatia_qti::{AssessmentItem, Identifier};
    ///
    /// let item = AssessmentItem::read(r#"
    ///     <qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="sum" title="Sum" time-dependent="false">
    ///       <qti-response-declaration identifier="SUM" cardinality="single" base-type="integer"/>
    ///       <qti-response-declaration identifier="WHY" cardinality="single" base-type="string"/>
    ///       <qti-template-processing>
    ///         <qti-set-correct-response identifier="SUM">
    ///           <qti-random-integer min="1" max="9"/>
    ///         </qti-set-correct-response>
    ///       </qti-template-processing>
    ///     </qti-assessment-item>"#)?;
    /// assert!(item.gives_correct_response(&Identifier::from_static("SUM")));
    /// assert!(!item.gives_correct_response(&Identifier::from_static("WHY")));
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn gives_correct_response(&self, identifier: &Identifier) -> bool {
        self.response_declaration(identifier)
            .is_some_and(|declaration| declaration.correct_response.is_some())
            || self.corrected_by_template().contains(identifier)
    }

    /// The response variables whose correct response a rule of template
    /// processing sets.
    pub(crate) fn corrected_by_template(&self) -> HashSet<&Identifier> {
        let mut corrected = HashSet::new();
        if let Some(processing) = &self.template_processing {
            each_rule(&processing.rules, &mut |rule| {
                if let TemplateRule::SetCorrectResponse(set) = rule {
                    corrected.insert(&set.identifier);
                }
            });
        }
        corrected
    }

    /// The declaration of the outcome variable `identifier`.
    ///
    /// ```
    /// use provatia_qti::{AssessmentItem, BaseType, Identifier};
    ///
    /// let item = AssessmentItem::read(r#"
    ///     <qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="planets" title="Planets" time-dependent="false">
    ///       <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
    ///     </qti-assessment-item>"#)?;
    /// let score = item.outcome_declaration(&Identifier::from_static("SCORE"));
    /// assert_eq!(score.and_then(|declaration| declaration.base_type), Some(BaseType::Float));
    /// assert!(item.outcome_declaration(&Identifier::from_static("RESPONSE")).is_none());
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn outcome_declaration(&self, identifier: &Identifier) -> Option<&OutcomeDeclaration> {
        self.outcome_declarations
            .iter()
            .find(|declaration| &declaration.identifier == identifier)
    }

    /// The declaration of the template variable `identifier`.
    ///
    /// ```
    /// use provatia_qti::{AssessmentItem, BaseType, Identifier};
    ///
    /// let item = AssessmentItem::read(r#"
    ///     <qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="sum" title="Sum" time-dependent="false">
    ///       <qti-template-declaration identifier="A" cardinality="single" base-type="integer"/>
    ///     </qti-assessment-item>"#)?;
    /// let a = item.template_declaration(&Identifier::from_static("A"));
    /// assert_eq!(a.and_then(|declaration| declaration.base_type), Some(BaseType::Integer));
    /// assert!(item.template_declaration(&Identifier::from_static("B")).is_none());
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn template_declaration(&self, identifier: &Identifier) -> Option<&TemplateDeclaration> {
        self.template_declarations
            .iter()
            .find(|declaration| &declaration.identifier == identifier)
    }

    /// The declaration of the context variable `identifier`.
    ///
    /// ```
    /// use provatia_qti::{AssessmentItem, Cardinality, Identifier};
    ///
    /// let item = AssessmentItem::read(r#"
    ///     <qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="levels" title="Levels" time-dependent="false">
    ///       <qti-context-declaration identifier="LEVEL" cardinality="single" base-type="integer"/>
    ///     </qti-assessment-item>"#)?;
    /// let level = item.context_declaration(&Identifier::from_static("LEVEL"));
    /// assert_eq!(level.map(|declaration| declaration.cardinality), Some(Cardinality::Single));
    /// assert!(item.context_declaration(&Identifier::from_static("A")).is_none());
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn context_declaration(&self, identifier: &Identifier) -> Option<&ContextDeclaration> {
        self.context_declarations
            .iter()
            .find(|declaration| &declaration.identifier == identifier)
    }

    /// The portable custom interactions of the item's body, in document
    /// order.
    ///
    /// ```
    /// use provatia_qti::AssessmentItem;
    ///
    /// let item = AssessmentItem::read(r#"
    ///     <qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="mars" title="Mars" time-dependent="false">
    ///       <qti-response-declaration identifier="FUEL" cardinality="single" base-type="string"/>
    ///       <qti-item-body>
    ///         <div><qti-portable-custom-interaction response-identifier="FUEL" custom-interaction-type-identifier="urn:fdc:example.org:pci:fuel-gauge" module="fuelGauge">
    ///           <qti-interaction-markup><div class="gauge"/></qti-interaction-markup>
    ///         </qti-portable-custom-interaction></div>
    ///       </qti-item-body>
    ///     </qti-assessment-item>"#)?;
    /// let bound: Vec<&str> = item
    ///     .portable_custom_interactions()
    ///     .iter()
    ///     .map(|interaction| interaction.response_identifier.as_str())
    ///     .collect();
    /// assert_eq!(bound, ["FUEL"]);
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn portable_custom_interactions(&self) -> Vec<&PortableCustomInteraction> {
        let mut interactions = Vec::new();
        if let Some(body) = &self.item_body {
            body.visit(|part| {
                if let BodyPart::PortableCustomInteraction(interaction) = part {
                    interactions.push(interaction);
                }
            });
        }
        interactions
    }
}

/// A `qti-item-body`: the content presented to the candidate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemBody {
    /// Its identifier, unique in the document.
    pub id: Option<Identifier>,
    /// Its classes, as written.
    pub class: Option<String>,
    /// Its language, as `xml:lang`.
    pub xml_lang: Option<Language>,
    /// A label for authoring tools.
    pub label: Option<String>,
    /// The direction of its text.
    pub dir: Option<Direction>,
    /// The catalog that holds alternative content for it.
    pub data_catalog_idref: Option<Identifier>,
    /// The blocks presented, in document order.
    pub content: Vec<Block>,
}

element!(ItemBody = "qti-item-body" [
    id, class, xml_lang = "xml:lang", label, dir, data_catalog_idref
] { #[non_empty] content of ITEM_BODY });
