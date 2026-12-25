//! The support `braille`: the braille devices a candidate uses.

use super::support::{AccessMode, read_access_modes, write_access_modes};
use super::vocabulary::{BrailleGrade, BrailleType, DeliveryMode, Extensible, MathType};
use super::{defaulted, pnp_local, unordered, write_defaulted, write_value};
use crate::element::read::{self, Attributes, Children, Read, Reporter};
use crate::element::write::{WriteXml, Writer, WrittenAttributes};
use crate::simple_types::Language;
use crate::xml::Element;

/// `braille`: braille devices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Braille {
    /// The language of the braille, as `xml:lang`.
    pub xml_lang: Option<Language>,
    /// The access modes the support replaces, in the order written.
    pub replaces: Vec<AccessMode>,
    /// The settings, in the order written, at most one of each.
    pub settings: Vec<BrailleSetting>,
}

impl Braille {
    pub(super) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let xml_lang = attributes.optional(reporter, "xml:lang");
        attributes.finish(reporter);
        let mut children = Children::new(reporter, element);
        let replaces = read_access_modes(reporter, element, &mut children);
        let settings = unordered(reporter, element, children, &[], &[], |reporter, child| {
            Some(match pnp_local(&child.name)? {
                "delivery-mode" => defaulted(reporter, child).map(BrailleSetting::DeliveryMode),
                "grade" => defaulted(reporter, child).map(BrailleSetting::Grade),
                "braille-type" => {
                    read::simple_value(reporter, child).map(BrailleSetting::BrailleType)
                }
                "math-type" => read::simple_value(reporter, child).map(BrailleSetting::MathType),
                _ => return None,
            })
        });
        Ok(Self {
            xml_lang: xml_lang?,
            replaces,
            settings: settings?,
        })
    }
}

impl WriteXml for Braille {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new().with_optional("xml:lang", self.xml_lang.as_ref());
        writer.elements("braille", attributes, |writer| {
            write_access_modes(writer, &self.replaces);
            for setting in &self.settings {
                match setting {
                    BrailleSetting::DeliveryMode(mode) => {
                        write_defaulted(writer, "delivery-mode", mode.as_ref());
                    }
                    BrailleSetting::Grade(grade) => {
                        write_defaulted(writer, "grade", grade.as_ref());
                    }
                    BrailleSetting::BrailleType(code) => write_value(writer, "braille-type", code),
                    BrailleSetting::MathType(code) => write_value(writer, "math-type", code),
                }
            }
        });
    }
}

/// A setting of `braille`. A setting whose element the profile gives a
/// default holds `None` when its element is empty, which stands for the
/// default: `refreshable` for `delivery-mode` and `2` for `grade`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BrailleSetting {
    /// `delivery-mode`: the kind of braille device.
    DeliveryMode(Option<DeliveryMode>),
    /// `grade`: the braille grade of the encoding.
    Grade(Option<BrailleGrade>),
    /// `braille-type`: the code for text.
    BrailleType(Extensible<BrailleType>),
    /// `math-type`: the code for mathematics.
    MathType(Extensible<MathType>),
}
