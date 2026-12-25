//! Assessment items, with the shared stimuli and the companion materials
//! they refer to.

mod companion;
mod stimulus;

pub use companion::{
    Calculator, CalculatorType, CompanionMaterialsInfo, FileInfo, Increments, Measure, Protractor,
    ProtractorIncrements, Rule, RuleSystem, Scale, SiAngle, SiLength, UsAngle, UsLength,
};
pub use stimulus::{AssessmentStimulus, AssessmentStimulusRef, StimulusBody};

use crate::catalog::CatalogInfo;
use crate::content::{
    self, Block, BodyPart, ContentModel, Direction, ModalFeedback, PortableCustomInteraction,
};
use crate::diagnostics::DocumentError;
use crate::processing::{ResponseProcessing, TemplateProcessing, TemplateRule, each_rule};
use crate::read::{self, Attributes, Children, Read, Reporter};
use crate::simple_types::{ExtensionAttribute, Identifier, Language, Lexical};
use crate::stylesheet::Stylesheet;
use crate::variables::{
    ContextDeclaration, OutcomeDeclaration, ResponseDeclaration, TemplateDeclaration,
};
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::xml::{self, Element, QTI};

/// A `qti-assessment-item`: one question, with its variables, the content
/// presented to the candidate, and how responses are scored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssessmentItem {
    /// The item's identifier.
    pub identifier: Identifier,
    /// The title shown to the candidate.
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

impl AssessmentItem {
    /// Reads an item document, rejecting it with every violation found.
    ///
    /// # Errors
    ///
    /// Returns the diagnostics of a document that is not well-formed XML or
    /// violates the QTI 3.0.1 binding.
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
    /// Returns the diagnostics of a tree that violates the QTI 3.0.1
    /// binding.
    pub fn read_tree(root: &Element) -> Result<Self, DocumentError> {
        read::tree(
            root,
            QTI,
            "qti-assessment-item",
            Self::read_element,
            crate::validate::item,
        )
    }

    /// Writes the item as a document. Written from a model that
    /// [`AssessmentItem::read`] returned, the document validates against the
    /// QTI 3.0.1 XSD and reads back to an equal model; a model built or
    /// changed in code is written as it is, unchecked.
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
        let mut given = self
            .response_declaration(identifier)
            .is_some_and(|declaration| declaration.correct_response.is_some());
        if let Some(processing) = &self.template_processing {
            each_rule(&processing.rules, &mut |rule| {
                given |= matches!(
                    rule,
                    TemplateRule::SetCorrectResponse(set) if set.identifier == *identifier
                );
            });
        }
        given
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

    pub(crate) fn read_element(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let identifier = attributes.required(reporter, "identifier");
        let title = attributes.title(reporter);
        let label = attributes.optional(reporter, "label");
        let xml_lang = attributes.optional_xml(reporter, "lang");
        let tool_name = attributes.optional(reporter, "tool-name");
        let tool_version = attributes.optional(reporter, "tool-version");
        let adaptive = attributes.optional(reporter, "adaptive");
        let time_dependent = attributes.required(reporter, "time-dependent");
        let extensions = attributes.finish_with_extensions(reporter);

        let mut children = Children::new(reporter, element);
        let context_declarations = children.each(
            reporter,
            "qti-context-declaration",
            ContextDeclaration::read,
        );
        let response_declarations = children.each(
            reporter,
            "qti-response-declaration",
            ResponseDeclaration::read,
        );
        let outcome_declarations = children.each(
            reporter,
            "qti-outcome-declaration",
            OutcomeDeclaration::read,
        );
        let template_declarations = children.each(
            reporter,
            "qti-template-declaration",
            TemplateDeclaration::read,
        );
        let template_processing = children.read_optional(
            reporter,
            "qti-template-processing",
            TemplateProcessing::read,
        );
        let stimulus_refs = children.each(
            reporter,
            "qti-assessment-stimulus-ref",
            AssessmentStimulusRef::read,
        );
        let companion_materials_info = children.read_optional(
            reporter,
            "qti-companion-materials-info",
            CompanionMaterialsInfo::read,
        );
        let stylesheets = children.each(reporter, "qti-stylesheet", Stylesheet::read);
        let item_body = children.read_optional(reporter, "qti-item-body", ItemBody::read);
        let catalog_info = children.read_optional(reporter, "qti-catalog-info", CatalogInfo::read);
        let response_processing = children.read_optional(
            reporter,
            "qti-response-processing",
            ResponseProcessing::read_element,
        );
        let modal_feedbacks = children.each(reporter, "qti-modal-feedback", ModalFeedback::read);
        children.finish(reporter);

        Ok(Self {
            identifier: identifier?,
            title: title?,
            label: label?,
            xml_lang: xml_lang?,
            tool_name: tool_name?,
            tool_version: tool_version?,
            adaptive: adaptive?,
            time_dependent: time_dependent?,
            extensions,
            context_declarations: context_declarations?,
            response_declarations: response_declarations?,
            outcome_declarations: outcome_declarations?,
            template_declarations: template_declarations?,
            template_processing: template_processing?,
            stimulus_refs: stimulus_refs?,
            companion_materials_info: companion_materials_info?,
            stylesheets: stylesheets?,
            item_body: item_body?,
            catalog_info: catalog_info?,
            response_processing: response_processing?,
            modal_feedbacks: modal_feedbacks?,
        })
    }
}

impl WriteXml for AssessmentItem {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("identifier", &self.identifier)
            .with("title", &self.title)
            .with_optional("label", self.label.as_ref())
            .with_optional("xml:lang", self.xml_lang.as_ref())
            .with_optional("tool-name", self.tool_name.as_ref())
            .with_optional("tool-version", self.tool_version.as_ref())
            .with_optional("adaptive", self.adaptive.as_ref())
            .with("time-dependent", &self.time_dependent)
            .with_extensions(&self.extensions);
        writer.elements("qti-assessment-item", attributes, |writer| {
            write::each(writer, &self.context_declarations);
            write::each(writer, &self.response_declarations);
            write::each(writer, &self.outcome_declarations);
            write::each(writer, &self.template_declarations);
            if let Some(template_processing) = &self.template_processing {
                template_processing.write(writer);
            }
            write::each(writer, &self.stimulus_refs);
            if let Some(companion_materials_info) = &self.companion_materials_info {
                companion_materials_info.write(writer);
            }
            write::each(writer, &self.stylesheets);
            if let Some(item_body) = &self.item_body {
                item_body.write(writer);
            }
            if let Some(catalog_info) = &self.catalog_info {
                catalog_info.write(writer);
            }
            if let Some(response_processing) = &self.response_processing {
                response_processing.write(writer);
            }
            write::each(writer, &self.modal_feedbacks);
        });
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

impl ItemBody {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let id = attributes.optional(reporter, "id");
        let class = attributes.optional(reporter, "class");
        let xml_lang = attributes.optional_xml(reporter, "lang");
        let label = attributes.optional(reporter, "label");
        let dir = attributes.optional(reporter, "dir");
        let data_catalog_idref = attributes.optional(reporter, "data-catalog-idref");
        attributes.finish(reporter);
        let content = content::read_non_empty_elements(reporter, element, ContentModel::ITEM_BODY);
        Ok(Self {
            id: id?,
            class: class?,
            xml_lang: xml_lang?,
            label: label?,
            dir: dir?,
            data_catalog_idref: data_catalog_idref?,
            content: content?,
        })
    }
}

impl WriteXml for ItemBody {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with_optional("id", self.id.as_ref())
            .with_optional("class", self.class.as_ref())
            .with_optional("xml:lang", self.xml_lang.as_ref())
            .with_optional("label", self.label.as_ref())
            .with_optional("dir", self.dir)
            .with_optional("data-catalog-idref", self.data_catalog_idref.as_ref());
        writer.elements("qti-item-body", attributes, |writer| {
            write::each(writer, &self.content);
        });
    }
}
