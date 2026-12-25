//! Companion materials: the calculators, rules, protractors, and other
//! materials a candidate may use with an item.

use crate::element::{ChildField, ElementType, NamedChildren, element, elements};
use std::fmt;

use crate::element::read::{self, Attributes, Children, Read, Reporter};
use crate::element::unsafe_markup::Url;
use crate::element::write::{WriteXml, Writer, WrittenAttributes};
use crate::extension::ExtensionElement;
use crate::simple_types::{Decimal, FromText, Lexical, MimeType, qti_enumeration};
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

element!(CompanionMaterialsInfo = "qti-companion-materials-info" [] {
    calculators, rules, protractors, digital_materials = "qti-digital-material",
    physical_materials = "qti-physical-material", extensions
});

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

element!(Calculator = "qti-calculator" [] {
    calculator_type = "qti-calculator-type", description = "qti-description",
    info = "qti-calculator-info"
});

/// A `qti-rule`: a ruler the candidate may use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    /// A description of it.
    pub description: String,
    /// Its scale.
    pub system: RuleSystem,
}

element!(Rule = "qti-rule" [] { description = "qti-description", system });

/// The scale of a rule, in one system of units.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleSystem {
    /// `qti-rule-system-si`: in units of the International System.
    Si(Scale<SiLength>),
    /// `qti-rule-system-us`: in United States customary units.
    Us(Scale<UsLength>),
}

elements!(RuleSystem, "a qti-rule-system-si or a qti-rule-system-us" {
    Si = "qti-rule-system-si",
    Us = "qti-rule-system-us"
});

/// The scale of a rule: its length and its divisions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scale<U> {
    /// Its `qti-minimum-length`, in the unit of its major divisions.
    pub minimum_length: Lexical<i64>,
    /// The distances between its divisions.
    pub increments: Increments<U>,
}

impl<U: FromText + fmt::Display> ElementType for Scale<U> {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        Attributes::new(element).finish(reporter);
        let mut children = Children::new(reporter, element);
        let minimum_length = children.required(reporter, "qti-minimum-length", read::simple_value);
        let increments = ChildField::read_from(reporter, &mut children);
        children.finish(reporter);
        Ok(Self {
            minimum_length: minimum_length?,
            increments: increments?,
        })
    }

    fn write_as(&self, writer: &mut Writer, name: &str) {
        writer.elements(name, WrittenAttributes::new(), |writer| {
            let minimum_length = self.minimum_length.text();
            writer.text_element(
                "qti-minimum-length",
                WrittenAttributes::new(),
                minimum_length,
            );
            self.increments.write(writer);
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

element!(Protractor = "qti-protractor" [] { description = "qti-description", increments });

/// The divisions of a protractor, in one system of units.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProtractorIncrements {
    /// `qti-increment-si`: in units of the International System.
    Si(Increments<SiAngle>),
    /// `qti-increment-us`: in United States customary units.
    Us(Increments<UsAngle>),
}

elements!(ProtractorIncrements, "a qti-increment-si or a qti-increment-us" {
    Si = "qti-increment-si",
    Us = "qti-increment-us"
});

/// The divisions of a rule or a protractor: the length or the angle
/// between two of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Increments<U> {
    /// Between its minor divisions.
    pub minor: Option<Measure<U>>,
    /// Between its major divisions.
    pub major: Measure<U>,
}

impl<U: FromText + fmt::Display> ElementType for Increments<U> {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        Attributes::new(element).finish(reporter);
        let mut children = Children::new(reporter, element);
        let increments = ChildField::read_from(reporter, &mut children);
        children.finish(reporter);
        increments
    }

    fn write_as(&self, writer: &mut Writer, name: &str) {
        writer.children(name, WrittenAttributes::new(), &[self]);
    }
}

/// The divisions as the `qti-minor-increment` and the `qti-major-increment`
/// of the element that holds them.
impl<U: FromText + fmt::Display> ChildField for Increments<U> {
    fn read_from(reporter: &mut Reporter, children: &mut Children<'_>) -> Read<Self> {
        let minor = NamedChildren::read_named(reporter, children, "qti-minor-increment");
        let major = NamedChildren::read_named(reporter, children, "qti-major-increment");
        Ok(Self {
            minor: minor?,
            major: major?,
        })
    }
}

impl<U: FromText + fmt::Display> WriteXml for Increments<U> {
    fn write(&self, writer: &mut Writer) {
        self.minor.write_named(writer, "qti-minor-increment");
        self.major.write_named(writer, "qti-major-increment");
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

impl<U: FromText + fmt::Display> ElementType for Measure<U> {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let unit = attributes.required(reporter, "unit");
        attributes.finish(reporter);
        let value = read::text_value(reporter, element);
        Ok(Self {
            value: value?,
            unit: unit?,
        })
    }

    fn write_as(&self, writer: &mut Writer, name: &str) {
        let attributes = WrittenAttributes::new().with("unit", &self.unit);
        writer.text_element(name, attributes, self.value.as_str());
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

impl ElementType for FileInfo {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let mime_type = attributes.optional(reporter, "mime-type");
        let label = attributes.optional(reporter, "label");
        attributes.finish(reporter);
        let mut children = Children::new(reporter, element);
        let file_href = children.required(reporter, "qti-file-href", read::simple_value);
        let icon = children.read_optional(reporter, "qti-resource-icon", read::simple_value);
        children.finish(reporter);
        Ok(Self {
            mime_type: mime_type?,
            label: label?,
            file_href: file_href.map(|Url(href)| href)?,
            resource_icon: icon?.map(|Url(icon)| icon),
        })
    }

    fn write_as(&self, writer: &mut Writer, name: &str) {
        let attributes = WrittenAttributes::new()
            .with_optional("mime-type", self.mime_type.as_ref())
            .with_optional("label", self.label.as_ref());
        writer.elements(name, attributes, |writer| {
            self.file_href.write_named(writer, "qti-file-href");
            self.resource_icon.write_named(writer, "qti-resource-icon");
        });
    }
}

/// An element that holds a value as its text, and no attribute.
macro_rules! text_element {
    ($type:ty) => {
        impl ElementType for $type {
            fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
                read::simple_value(reporter, element)
            }

            fn write_as(&self, writer: &mut Writer, name: &str) {
                writer.text_element(name, WrittenAttributes::new(), &self.to_string());
            }
        }
    };
}

text_element!(String);
text_element!(CalculatorType);
