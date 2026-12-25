//! Companion materials: the calculators, rules, protractors, and other
//! materials a candidate may use with an item.

use std::fmt;

use crate::extension::ExtensionElement;
use crate::read::{self, Attributes, Children, FromText, Read, Reporter};
use crate::simple_types::{Decimal, Lexical, MimeType, qti_enumeration};
use crate::validate::unsafe_markup::Url;
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::xml::Element;

qti_enumeration! {
    /// A kind of calculator.
    CalculatorType {
        /// A calculator of the four operations.
        Basic = "basic",
        /// A standard calculator.
        Standard = "standard",
        /// A scientific calculator.
        Scientific = "scientific",
        /// A graphing calculator.
        Graphing = "graphing",
    }
}

qti_enumeration! {
    /// A unit of length of the International System of Units.
    SiLength {
        /// The millimetre.
        Millimeter = "Millimeter",
        /// The centimetre.
        Centimeter = "Centimeter",
        /// The metre.
        Meter = "Meter",
        /// The kilometre.
        Kilometer = "Kilometer",
    }
}

qti_enumeration! {
    /// A unit of length of the United States customary system.
    UsLength {
        /// The inch.
        Inch = "Inch",
        /// The foot.
        Foot = "Foot",
        /// The yard.
        Yard = "Yard",
        /// The mile.
        Mile = "Mile",
    }
}

qti_enumeration! {
    /// A unit of angle of the International System of Units.
    SiAngle {
        /// The radian.
        Radian = "Radian",
    }
}

qti_enumeration! {
    /// A unit of angle of the United States customary system.
    UsAngle {
        /// The degree.
        Degree = "Degree",
        /// The minute of arc.
        Minute = "Minute",
        /// The second of arc.
        Second = "Second",
    }
}

/// A `qti-companion-materials-info`: the materials a candidate may use with
/// an item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompanionMaterialsInfo {
    /// Its `qti-calculator` elements.
    pub calculators: Vec<Calculator>,
    /// Its `qti-rule` elements.
    pub rules: Vec<Rule>,
    /// Its `qti-protractor` elements.
    pub protractors: Vec<Protractor>,
    /// Its `qti-digital-material` elements: files the candidate may open.
    pub digital_materials: Vec<FileInfo>,
    /// Its `qti-physical-material` elements: descriptions of materials the
    /// candidate is given.
    pub physical_materials: Vec<String>,
    /// The elements of other namespaces after them, kept as written.
    pub extensions: Vec<ExtensionElement>,
}

impl CompanionMaterialsInfo {
    pub(crate) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        Attributes::new(element).finish(reporter);
        let mut children = Children::new(reporter, element);
        let calculators = children.each(reporter, "qti-calculator", Calculator::read);
        let rules = children.each(reporter, "qti-rule", Rule::read);
        let protractors = children.each(reporter, "qti-protractor", Protractor::read);
        let digital_materials = children.each(reporter, "qti-digital-material", FileInfo::read);
        let physical_materials =
            children.each(reporter, "qti-physical-material", read::simple_value);
        let extensions = ExtensionElement::read_remaining(reporter, children);
        Ok(Self {
            calculators: calculators?,
            rules: rules?,
            protractors: protractors?,
            digital_materials: digital_materials?,
            physical_materials: physical_materials?,
            extensions,
        })
    }
}

impl WriteXml for CompanionMaterialsInfo {
    fn write(&self, writer: &mut Writer) {
        writer.elements(
            "qti-companion-materials-info",
            WrittenAttributes::new(),
            |writer| {
                write::each(writer, &self.calculators);
                write::each(writer, &self.rules);
                write::each(writer, &self.protractors);
                for material in &self.digital_materials {
                    material.write(writer, "qti-digital-material");
                }
                for material in &self.physical_materials {
                    writer.text_element(
                        "qti-physical-material",
                        WrittenAttributes::new(),
                        material,
                    );
                }
                write::each(writer, &self.extensions);
            },
        );
    }
}

/// A `qti-calculator`: a calculator the candidate may use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Calculator {
    /// The kind of calculator.
    pub calculator_type: CalculatorType,
    /// A description of it.
    pub description: String,
    /// A file of the calculator itself, in its `qti-calculator-info`.
    pub info: Option<FileInfo>,
}

impl Calculator {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        Attributes::new(element).finish(reporter);
        let mut children = Children::new(reporter, element);
        let calculator_type =
            children.required(reporter, "qti-calculator-type", read::simple_value);
        let description = children.required(reporter, "qti-description", read::simple_value);
        let info = children.read_optional(reporter, "qti-calculator-info", FileInfo::read);
        children.finish(reporter);
        Ok(Self {
            calculator_type: calculator_type?,
            description: description?,
            info: info?,
        })
    }
}

impl WriteXml for Calculator {
    fn write(&self, writer: &mut Writer) {
        writer.elements("qti-calculator", WrittenAttributes::new(), |writer| {
            writer.text_element(
                "qti-calculator-type",
                WrittenAttributes::new(),
                self.calculator_type.token(),
            );
            writer.text_element(
                "qti-description",
                WrittenAttributes::new(),
                &self.description,
            );
            if let Some(info) = &self.info {
                info.write(writer, "qti-calculator-info");
            }
        });
    }
}

/// A `qti-rule`: a ruler the candidate may use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    /// A description of it.
    pub description: String,
    /// Its scale.
    pub system: RuleSystem,
}

impl Rule {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        Attributes::new(element).finish(reporter);
        let mut children = Children::new(reporter, element);
        let description = children.required(reporter, "qti-description", read::simple_value);
        let system = if let Some(si) = children.optional("qti-rule-system-si") {
            read_scale(reporter, si).map(RuleSystem::Si)
        } else if let Some(us) = children.optional("qti-rule-system-us") {
            read_scale(reporter, us).map(RuleSystem::Us)
        } else {
            reporter.reject(
                element.position,
                format!(
                    "{} needs a qti-rule-system-si or a qti-rule-system-us",
                    element.qualified
                ),
            )
        };
        children.finish(reporter);
        Ok(Self {
            description: description?,
            system: system?,
        })
    }
}

impl WriteXml for Rule {
    fn write(&self, writer: &mut Writer) {
        writer.elements("qti-rule", WrittenAttributes::new(), |writer| {
            writer.text_element(
                "qti-description",
                WrittenAttributes::new(),
                &self.description,
            );
            match &self.system {
                RuleSystem::Si(scale) => scale.write(writer, "qti-rule-system-si"),
                RuleSystem::Us(scale) => scale.write(writer, "qti-rule-system-us"),
            }
        });
    }
}

/// The scale of a rule, in one system of units.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleSystem {
    /// `qti-rule-system-si`: in units of the International System.
    Si(Scale<SiLength>),
    /// `qti-rule-system-us`: in United States customary units.
    Us(Scale<UsLength>),
}

/// The scale of a rule: its length and its divisions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scale<U> {
    /// Its `qti-minimum-length`, in the unit of its major divisions.
    pub minimum_length: Lexical<i64>,
    /// The distances between its divisions.
    pub increments: Increments<U>,
}

impl<U: fmt::Display> Scale<U> {
    fn write(&self, writer: &mut Writer, name: &str) {
        writer.elements(name, WrittenAttributes::new(), |writer| {
            writer.text_element(
                "qti-minimum-length",
                WrittenAttributes::new(),
                self.minimum_length.text(),
            );
            self.increments.write_children(writer);
        });
    }
}

/// A `qti-protractor`: a protractor the candidate may use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Protractor {
    /// A description of it.
    pub description: String,
    /// Its divisions.
    pub increments: ProtractorIncrements,
}

impl Protractor {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        Attributes::new(element).finish(reporter);
        let mut children = Children::new(reporter, element);
        let description = children.required(reporter, "qti-description", read::simple_value);
        let increments = if let Some(si) = children.optional("qti-increment-si") {
            read_increments(reporter, si).map(ProtractorIncrements::Si)
        } else if let Some(us) = children.optional("qti-increment-us") {
            read_increments(reporter, us).map(ProtractorIncrements::Us)
        } else {
            reporter.reject(
                element.position,
                format!(
                    "{} needs a qti-increment-si or a qti-increment-us",
                    element.qualified
                ),
            )
        };
        children.finish(reporter);
        Ok(Self {
            description: description?,
            increments: increments?,
        })
    }
}

impl WriteXml for Protractor {
    fn write(&self, writer: &mut Writer) {
        writer.elements("qti-protractor", WrittenAttributes::new(), |writer| {
            writer.text_element(
                "qti-description",
                WrittenAttributes::new(),
                &self.description,
            );
            match &self.increments {
                ProtractorIncrements::Si(increments) => {
                    increments.write(writer, "qti-increment-si");
                }
                ProtractorIncrements::Us(increments) => {
                    increments.write(writer, "qti-increment-us");
                }
            }
        });
    }
}

/// The divisions of a protractor, in one system of units.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProtractorIncrements {
    /// `qti-increment-si`: in units of the International System.
    Si(Increments<SiAngle>),
    /// `qti-increment-us`: in United States customary units.
    Us(Increments<UsAngle>),
}

/// The divisions of a rule or a protractor: the length or the angle
/// between two of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Increments<U> {
    /// Between its minor divisions.
    pub minor: Option<Measure<U>>,
    /// Between its major divisions.
    pub major: Measure<U>,
}

impl<U: fmt::Display> Increments<U> {
    fn write(&self, writer: &mut Writer, name: &str) {
        writer.elements(name, WrittenAttributes::new(), |writer| {
            self.write_children(writer);
        });
    }

    /// Writes the `qti-minor-increment` and the `qti-major-increment`.
    fn write_children(&self, writer: &mut Writer) {
        if let Some(minor) = &self.minor {
            minor.write(writer, "qti-minor-increment");
        }
        self.major.write(writer, "qti-major-increment");
    }
}

/// A length or an angle: a decimal number and its unit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Measure<U> {
    /// The number.
    pub value: Decimal,
    /// The unit.
    pub unit: U,
}

impl<U: fmt::Display> Measure<U> {
    fn write(&self, writer: &mut Writer, name: &str) {
        writer.text_element(
            name,
            WrittenAttributes::new().with("unit", &self.unit),
            self.value.as_str(),
        );
    }
}

/// A file, as a calculator's `qti-calculator-info` or a
/// `qti-digital-material` gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileInfo {
    /// The file's media type.
    pub mime_type: Option<MimeType>,
    /// A label for the file.
    pub label: Option<String>,
    /// The URI of the file, its `qti-file-href`.
    pub file_href: String,
    /// The URL of an icon that stands for the file, its
    /// `qti-resource-icon`.
    pub resource_icon: Option<String>,
}

impl FileInfo {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let mime_type = attributes.optional(reporter, "mime-type");
        let label = attributes.optional(reporter, "label");
        attributes.finish(reporter);
        let mut children = Children::new(reporter, element);
        let file_href = children
            .required(reporter, "qti-file-href", read::simple_value)
            .map(|Url(href)| href);
        let resource_icon = children
            .optional("qti-resource-icon")
            .map(|icon| read::simple_value(reporter, icon).map(|Url(icon)| icon));
        children.finish(reporter);
        Ok(Self {
            mime_type: mime_type?,
            label: label?,
            file_href: file_href?,
            resource_icon: resource_icon.transpose()?,
        })
    }

    fn write(&self, writer: &mut Writer, name: &str) {
        let attributes = WrittenAttributes::new()
            .with_optional("mime-type", self.mime_type.as_ref())
            .with_optional("label", self.label.as_ref());
        writer.elements(name, attributes, |writer| {
            writer.text_element("qti-file-href", WrittenAttributes::new(), &self.file_href);
            if let Some(icon) = &self.resource_icon {
                writer.text_element("qti-resource-icon", WrittenAttributes::new(), icon);
            }
        });
    }
}

/// Reads the scale of a rule in the units `U`.
fn read_scale<U: FromText>(reporter: &mut Reporter, element: &Element) -> Read<Scale<U>> {
    Attributes::new(element).finish(reporter);
    let mut children = Children::new(reporter, element);
    let minimum_length = children.required(reporter, "qti-minimum-length", read::simple_value);
    let increments = read_increment_children(reporter, &mut children);
    children.finish(reporter);
    Ok(Scale {
        minimum_length: minimum_length?,
        increments: increments?,
    })
}

/// Reads the divisions of a protractor in the units `U`.
fn read_increments<U: FromText>(reporter: &mut Reporter, element: &Element) -> Read<Increments<U>> {
    Attributes::new(element).finish(reporter);
    let mut children = Children::new(reporter, element);
    let increments = read_increment_children(reporter, &mut children);
    children.finish(reporter);
    increments
}

/// Reads the `qti-minor-increment` and `qti-major-increment` that
/// `children` holds next.
fn read_increment_children<U: FromText>(
    reporter: &mut Reporter,
    children: &mut Children<'_>,
) -> Read<Increments<U>> {
    let minor = children
        .optional("qti-minor-increment")
        .map(|minor| read_measure(reporter, minor));
    let major = children.required(reporter, "qti-major-increment", read_measure);
    Ok(Increments {
        minor: minor.transpose()?,
        major: major?,
    })
}

/// Reads a length or an angle in the units `U`.
fn read_measure<U: FromText>(reporter: &mut Reporter, element: &Element) -> Read<Measure<U>> {
    let mut attributes = Attributes::new(element);
    let unit = attributes.required(reporter, "unit");
    attributes.finish(reporter);
    let value = read::text_value(reporter, element);
    Ok(Measure {
        value: value?,
        unit: unit?,
    })
}
