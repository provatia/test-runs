//! The custom interaction, whose content and behaviour a vendor defines.

use crate::content::CommonAttributes;
use crate::content::walk::walk_fields;
use crate::diagnostics::Location;
use crate::element::AttributeGroup;
use crate::element::read::{Attributes, Read, Reporter};
use crate::element::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::extension::ExtensionElement;
use crate::simple_types::Identifier;
use crate::xml::Element;

/// A `qti-custom-interaction`: an interaction a vendor defines, kept with
/// its content as written. QTI 3.0.1 deprecates it for the portable custom
/// interaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomInteraction {
    /// The response variable the vendor's interaction sets.
    pub response_identifier: Identifier,
    /// The attributes every content element may carry, the vendor's among
    /// them.
    pub attributes: CommonAttributes,
    /// The vendor-defined elements, in document order.
    pub content: Vec<ExtensionElement>,
    /// Where it was read from.
    pub location: Location,
}

impl CustomInteraction {
    pub(super) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let response_identifier = attributes.required(reporter, "response-identifier");
        let common = CommonAttributes::read(reporter, &mut attributes);
        let content = ExtensionElement::read_any_children(reporter, element);
        Ok(Self {
            response_identifier: response_identifier?,
            attributes: common?,
            content,
            location: Location::of(element),
        })
    }
}

impl WriteXml for CustomInteraction {
    fn write(&self, writer: &mut Writer) {
        let attributes =
            WrittenAttributes::new().with("response-identifier", &self.response_identifier);
        writer.elements(
            "qti-custom-interaction",
            self.attributes.written(attributes),
            |writer| write::each(writer, &self.content),
        );
    }
}

walk_fields!(part CustomInteraction { content });
