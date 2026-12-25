//! The drawing interaction, through which the candidate draws on an image.

use super::{Graphic, Prompt};
use crate::content::CommonAttributes;
use crate::content::walk::walk_fields;
use crate::diagnostics::Location;
use crate::read::{Attributes, Children, Read, Reporter};
use crate::simple_types::Identifier;
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::xml::Element;

/// A `qti-drawing-interaction`: the candidate draws on an image, and the
/// response is a file of the image's format.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrawingInteraction {
    /// The response variable that holds the file of the drawing.
    pub response_identifier: Identifier,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The instruction on what to draw.
    pub prompt: Option<Prompt>,
    /// The image drawn on.
    pub graphic: Graphic,
    /// Where it was read from.
    pub location: Location,
}

impl DrawingInteraction {
    pub(super) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let response_identifier = attributes.required(reporter, "response-identifier");
        let common = CommonAttributes::read(reporter, attributes);
        let mut children = Children::new(reporter, element);
        let prompt = children.read_optional(reporter, "qti-prompt", Prompt::read);
        let graphic = Graphic::read(reporter, &mut children, element);
        children.finish(reporter);
        Ok(Self {
            response_identifier: response_identifier?,
            attributes: common?,
            prompt: prompt?,
            graphic: graphic?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for DrawingInteraction {
    fn write(&self, writer: &mut Writer) {
        let attributes =
            WrittenAttributes::new().with("response-identifier", &self.response_identifier);
        writer.elements(
            "qti-drawing-interaction",
            self.attributes.written(attributes),
            |writer| {
                write::each(writer, self.prompt.as_slice());
                self.graphic.write(writer);
            },
        );
    }
}

walk_fields!(part DrawingInteraction { prompt, graphic });
