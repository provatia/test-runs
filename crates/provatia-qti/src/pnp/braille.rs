//! The support `braille`: the braille devices a candidate uses.

use super::support::AccessMode;
use super::vocabulary::{BrailleGrade, BrailleType, DeliveryMode, Extensible, MathType};
use super::{choice, unordered};
use crate::element::read::{Children, Read, Reporter};
use crate::element::{ChildField, element};
use crate::simple_types::Language;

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

element!(Braille = "braille" [xml_lang = "xml:lang"] { replaces, settings });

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

choice!(BrailleSetting {
    DeliveryMode(mode) = "delivery-mode",
    Grade(grade) = "grade",
    BrailleType(code) = "braille-type",
    MathType(code) = "math-type",
});

impl ChildField for Vec<BrailleSetting> {
    fn read_from(reporter: &mut Reporter, children: &mut Children<'_>) -> Read<Self> {
        unordered(reporter, children, &[], &[], BrailleSetting::read)
    }
}
