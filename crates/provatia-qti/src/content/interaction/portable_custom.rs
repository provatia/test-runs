//! The portable custom interaction: the modules that implement it, the
//! markup handed to them, and the variables and stylesheets bound to it.

use std::collections::{BTreeMap, HashSet};

use super::Prompt;
use crate::catalog::CatalogInfo;
use crate::content::walk::walk_fields;
use crate::content::{CommonAttributes, ContentModel, FlowStatic, Kind, Recognized};
use crate::diagnostics::Location;
use crate::extension::ExtensionElement;
use crate::read::{self, Attributes, Children, Read, Reporter};
use crate::simple_types::Identifier;
use crate::stylesheet::Stylesheet;
use crate::validate::unsafe_markup::Url;
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::xml::{Element, QTI};

/// A `qti-portable-custom-interaction`: an interaction implemented by
/// JavaScript modules, whose properties are its `data-*` attributes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortableCustomInteraction {
    /// The response variable the modules set.
    pub response_identifier: Identifier,
    /// The URI, recommended to be a URN, that names the kind of
    /// interaction.
    pub custom_interaction_type_identifier: String,
    /// The identifier of the module that implements the interaction; absent,
    /// `interaction_modules` names it.
    pub module: Option<Identifier>,
    /// The attributes every content element may carry, the interaction's
    /// properties among them.
    pub attributes: CommonAttributes,
    /// The question the interaction asks.
    pub prompt: Option<Prompt>,
    /// Where the modules are loaded from.
    pub interaction_modules: Option<InteractionModules>,
    /// The markup handed to the modules.
    pub interaction_markup: InteractionMarkup,
    /// The template variables whose values the modules receive.
    pub template_variables: Vec<TemplateVariable>,
    /// The context variables whose values the modules receive.
    pub context_variables: Vec<ContextVariable>,
    /// The stylesheets that apply to the interaction.
    pub stylesheets: Vec<Stylesheet>,
    /// The catalogs of alternative content for the interaction.
    pub catalog_info: Option<CatalogInfo>,
    /// Where it was read from.
    pub location: Location,
}

impl PortableCustomInteraction {
    /// The properties its modules are given: each of its `data-` attributes
    /// whose name holds no ASCII upper-case letter after `data-`, named
    /// without `data-` and with each `-` before an ASCII lower-case letter
    /// removed and the letter upper-cased, as HTML names the members of
    /// `dataset`, with its value as written (QTI 3 Best Practices and
    /// Implementation Guide, section 3.7.12.7.1; HTML Living Standard,
    /// section 3.2.6.6).
    ///
    /// ```
    /// use provatia_qti::AssessmentItem;
    ///
    /// let item = AssessmentItem::read(r#"
    ///     <qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="mars" title="Mars" time-dependent="false">
    ///       <qti-response-declaration identifier="FUEL" cardinality="single" base-type="string"/>
    ///       <qti-item-body>
    ///         <qti-portable-custom-interaction response-identifier="FUEL" custom-interaction-type-identifier="urn:fdc:example.org:pci:fuel-gauge" module="fuelGauge"
    ///             data-max-choices-message="Too Many" data-Unit="litres" data-qti-suppress-tts="all">
    ///           <qti-interaction-markup><div class="gauge"/></qti-interaction-markup>
    ///         </qti-portable-custom-interaction>
    ///       </qti-item-body>
    ///     </qti-assessment-item>"#)?;
    /// let properties = item.portable_custom_interactions()[0].properties();
    /// let expected = [("maxChoicesMessage", "Too Many"), ("qtiSuppressTts", "all")];
    /// assert_eq!(properties, expected.map(|(name, value)| (name.to_owned(), value.to_owned())).into());
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn properties(&self) -> BTreeMap<String, String> {
        self.attributes
            .data_attributes()
            .into_iter()
            .filter_map(|(name, value)| {
                let name = name.strip_prefix("data-")?;
                if name.bytes().any(|byte| byte.is_ascii_uppercase()) {
                    return None;
                }
                Some((dataset_name(name), value))
            })
            .collect()
    }

    /// The modules it names, each once: its `module`, then the `id` of each
    /// `qti-interaction-module` it declares (QTI 3 Best Practices and
    /// Implementation Guide, section 3.7.12.4).
    ///
    /// ```
    /// use provatia_qti::AssessmentItem;
    ///
    /// let item = AssessmentItem::read(r#"
    ///     <qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="mars" title="Mars" time-dependent="false">
    ///       <qti-response-declaration identifier="FUEL" cardinality="single" base-type="string"/>
    ///       <qti-item-body>
    ///         <qti-portable-custom-interaction response-identifier="FUEL" custom-interaction-type-identifier="urn:fdc:example.org:pci:fuel-gauge" module="fuelGauge">
    ///           <qti-interaction-modules>
    ///             <qti-interaction-module id="fuelGauge" primary-path="modules/fuel-gauge"/>
    ///             <qti-interaction-module id="gaugeLib" primary-path="modules/gauge-lib"/>
    ///           </qti-interaction-modules>
    ///           <qti-interaction-markup><div class="gauge"/></qti-interaction-markup>
    ///         </qti-portable-custom-interaction>
    ///       </qti-item-body>
    ///     </qti-assessment-item>"#)?;
    /// let interaction = item.portable_custom_interactions()[0];
    /// let names: Vec<&str> = interaction.module_names().into_iter().map(|name| name.as_str()).collect();
    /// assert_eq!(names, ["fuelGauge", "gaugeLib"]);
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn module_names(&self) -> Vec<&Identifier> {
        let declared = self
            .interaction_modules
            .iter()
            .flat_map(|declarations| &declarations.modules)
            .map(|declared| &declared.id);
        let mut met = HashSet::new();
        self.module
            .iter()
            .chain(declared)
            .filter(|name| met.insert(*name))
            .collect()
    }

    pub(super) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let response_identifier = attributes.required(reporter, "response-identifier");
        let custom_interaction_type_identifier =
            attributes.required(reporter, "custom-interaction-type-identifier");
        let module = attributes.optional(reporter, "module");
        let common = CommonAttributes::read(reporter, attributes);
        let mut children = Children::new(reporter, element);
        let prompt = children.read_optional(reporter, "qti-prompt", Prompt::read);
        let interaction_modules = children.read_optional(
            reporter,
            "qti-interaction-modules",
            InteractionModules::read,
        );
        let interaction_markup =
            children.required(reporter, "qti-interaction-markup", InteractionMarkup::read);
        let template_variables =
            children.each(reporter, "qti-template-variable", TemplateVariable::read);
        let context_variables =
            children.each(reporter, "qti-context-variable", ContextVariable::read);
        let stylesheets = children.each(reporter, "qti-stylesheet", Stylesheet::read);
        let catalog_info = children.read_optional(reporter, "qti-catalog-info", CatalogInfo::read);
        children.finish(reporter);
        Ok(Self {
            response_identifier: response_identifier?,
            custom_interaction_type_identifier: custom_interaction_type_identifier?,
            module: module?,
            attributes: common?,
            prompt: prompt?,
            interaction_modules: interaction_modules?,
            interaction_markup: interaction_markup?,
            template_variables: template_variables?,
            context_variables: context_variables?,
            stylesheets: stylesheets?,
            catalog_info: catalog_info?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for PortableCustomInteraction {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("response-identifier", &self.response_identifier)
            .with(
                "custom-interaction-type-identifier",
                &self.custom_interaction_type_identifier,
            )
            .with_optional("module", self.module.as_ref());
        writer.elements(
            "qti-portable-custom-interaction",
            self.attributes.written(attributes),
            |writer| {
                write::each(writer, self.prompt.as_slice());
                write::each(writer, self.interaction_modules.as_slice());
                self.interaction_markup.write(writer);
                write::each(writer, &self.template_variables);
                write::each(writer, &self.context_variables);
                write::each(writer, &self.stylesheets);
                write::each(writer, self.catalog_info.as_slice());
            },
        );
    }
}

walk_fields!(part PortableCustomInteraction {
    prompt,
    interaction_modules,
    interaction_markup,
    stylesheets,
    catalog_info
});

/// A `qti-interaction-modules`: where the modules of a portable custom
/// interaction are loaded from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InteractionModules {
    /// The URL, relative to the package, of the module configuration used
    /// first; absent means `modules/module_resolution.js`.
    pub primary_configuration: Option<String>,
    /// The URL, relative to the package, of the module configuration used
    /// when loading from the first fails; absent means
    /// `modules/fallback_module_resolution.js`.
    pub secondary_configuration: Option<String>,
    /// The modules, each of which may override the configurations.
    pub modules: Vec<InteractionModule>,
}

impl InteractionModules {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let primary_configuration = attributes.optional(reporter, "primary-configuration");
        let secondary_configuration = attributes.optional(reporter, "secondary-configuration");
        attributes.finish(reporter);
        let mut children = Children::new(reporter, element);
        let modules =
            children.at_least_one(reporter, "qti-interaction-module", InteractionModule::read);
        children.finish(reporter);
        Ok(Self {
            primary_configuration: primary_configuration?.map(|Url(url)| url),
            secondary_configuration: secondary_configuration?.map(|Url(url)| url),
            modules: modules?,
        })
    }
}

impl WriteXml for InteractionModules {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with_optional("primary-configuration", self.primary_configuration.as_ref())
            .with_optional(
                "secondary-configuration",
                self.secondary_configuration.as_ref(),
            );
        writer.elements("qti-interaction-modules", attributes, |writer| {
            write::each(writer, &self.modules);
        });
    }
}

walk_fields!(part InteractionModules {});

/// A `qti-interaction-module`: one module a portable custom interaction
/// loads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InteractionModule {
    /// The identifier by which the module is loaded and other modules refer
    /// to it.
    pub id: Identifier,
    /// The URL the module is loaded from, overriding the configurations.
    pub primary_path: Option<String>,
    /// The URL the module is loaded from when loading from `primary_path`
    /// fails.
    pub fallback_path: Option<String>,
}

impl InteractionModule {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let id = attributes.required(reporter, "id");
        let primary_path = attributes.optional(reporter, "primary-path");
        let fallback_path = attributes.optional(reporter, "fallback-path");
        attributes.finish(reporter);
        Children::new(reporter, element).finish(reporter);
        Ok(Self {
            id: id?,
            primary_path: primary_path?.map(|Url(url)| url),
            fallback_path: fallback_path?.map(|Url(url)| url),
        })
    }
}

impl WriteXml for InteractionModule {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("id", &self.id)
            .with_optional("primary-path", self.primary_path.as_ref())
            .with_optional("fallback-path", self.fallback_path.as_ref());
        writer.empty("qti-interaction-module", attributes);
    }
}

/// A `qti-interaction-markup`: the markup a portable custom interaction's
/// modules may render.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InteractionMarkup {
    /// The blocks and inline elements, in document order.
    pub content: Vec<FlowStatic>,
    /// The templates that follow them, whose markup the modules activate.
    pub templates: Vec<Template>,
}

impl InteractionMarkup {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        Attributes::new(element).finish(reporter);
        let mut children = Children::new(reporter, element);
        let mut content = Vec::new();
        while let Some(child) = children.next_if(|name| !name.is(Some(QTI), "template")) {
            content.push(
                match FlowStatic::recognize(reporter, child, ContentModel::CHOICE) {
                    Recognized::Read(read) => read,
                    Recognized::Other => read::not_allowed(reporter, child, element),
                },
            );
        }
        let templates = children
            .repeated("template")
            .into_iter()
            .map(|template| Template::read(reporter, template))
            .collect();
        children.finish(reporter);
        Ok(Self {
            content: read::all(content)?,
            templates,
        })
    }
}

impl WriteXml for InteractionMarkup {
    fn write(&self, writer: &mut Writer) {
        writer.elements(
            "qti-interaction-markup",
            WrittenAttributes::new(),
            |writer| {
                write::each(writer, &self.content);
                write::each(writer, &self.templates);
            },
        );
    }
}

walk_fields!(InteractionMarkup { content, templates });

/// A `template`: markup a browser does not render until a module activates
/// it, kept as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    /// The elements, in document order.
    pub content: Vec<ExtensionElement>,
}

impl Template {
    fn read(reporter: &mut Reporter, element: &Element) -> Self {
        Attributes::new(element).finish(reporter);
        Self {
            content: ExtensionElement::read_any_children(reporter, element),
        }
    }
}

impl WriteXml for Template {
    fn write(&self, writer: &mut Writer) {
        writer.elements("template", WrittenAttributes::new(), |writer| {
            write::each(writer, &self.content);
        });
    }
}

walk_fields!(Template { content });

/// A `qti-template-variable`: a template variable whose value the modules
/// of a portable custom interaction receive when they start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateVariable {
    /// The template variable.
    pub template_identifier: Identifier,
    /// Where the element was read from.
    pub location: Location,
}

impl TemplateVariable {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let template_identifier = attributes.required(reporter, "template-identifier");
        attributes.finish(reporter);
        Children::new(reporter, element).finish(reporter);
        Ok(Self {
            template_identifier: template_identifier?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for TemplateVariable {
    fn write(&self, writer: &mut Writer) {
        let attributes =
            WrittenAttributes::new().with("template-identifier", &self.template_identifier);
        writer.empty("qti-template-variable", attributes);
    }
}

/// A `qti-context-variable`: a context variable whose value the modules of
/// a portable custom interaction receive when they start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextVariable {
    /// The context variable.
    pub identifier: Identifier,
    /// Where the element was read from.
    pub location: Location,
}

impl ContextVariable {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let identifier = attributes.required(reporter, "identifier");
        attributes.finish(reporter);
        Children::new(reporter, element).finish(reporter);
        Ok(Self {
            identifier: identifier?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for ContextVariable {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new().with("identifier", &self.identifier);
        writer.empty("qti-context-variable", attributes);
    }
}

/// The name of the member of HTML's `dataset` for the attribute named
/// `data-` and `name`: each `-` followed by an ASCII lower-case letter
/// removed and the letter upper-cased.
fn dataset_name(name: &str) -> String {
    let mut member = String::with_capacity(name.len());
    let mut characters = name.chars().peekable();
    while let Some(character) = characters.next() {
        match characters.peek() {
            Some(next) if character == '-' && next.is_ascii_lowercase() => {
                member.push(next.to_ascii_uppercase());
                characters.next();
            }
            _ => member.push(character),
        }
    }
    member
}
