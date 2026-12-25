//! The position object interaction and the stage it places images on.

use super::Graphic;
use crate::content::CommonAttributes;
use crate::content::walk::walk_fields;
use crate::diagnostics::Location;
use crate::read::{Attributes, Children, Read, Reporter};
use crate::simple_types::{ExtensionAttribute, Identifier, Lexical};
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::xml::Element;

/// A `qti-position-object-stage`: an image on which the candidate places
/// the images of its position object interactions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PositionObjectStage {
    /// Its identifier, unique in the document.
    pub id: Option<Identifier>,
    /// Its further attributes, such as `data-*` attributes, kept as written.
    pub extensions: Vec<ExtensionAttribute>,
    /// The image the images are placed on.
    pub graphic: Graphic,
    /// The interactions whose images are placed on the stage.
    pub interactions: Vec<PositionObjectInteraction>,
}

impl PositionObjectStage {
    pub(crate) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let id = attributes.optional(reporter, "id");
        let extensions = attributes.finish_with_extensions(reporter);
        let mut children = Children::new(reporter, element);
        let graphic = Graphic::read(reporter, &mut children, element);
        let interactions = children.at_least_one(
            reporter,
            "qti-position-object-interaction",
            PositionObjectInteraction::read,
        );
        children.finish(reporter);
        Ok(Self {
            id: id?,
            extensions,
            graphic: graphic?,
            interactions: interactions?,
        })
    }
}

impl WriteXml for PositionObjectStage {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with_optional("id", self.id.as_ref())
            .with_extensions(&self.extensions);
        writer.elements("qti-position-object-stage", attributes, |writer| {
            self.graphic.write(writer);
            write::each(writer, &self.interactions);
        });
    }
}

walk_fields!(part PositionObjectStage {
    graphic,
    interactions
});

/// A `qti-position-object-interaction`: the candidate places an image on
/// the image of its stage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PositionObjectInteraction {
    /// The response variable the interaction sets, to the points of the
    /// stage where the image's centre is placed.
    pub response_identifier: Identifier,
    /// The point of the image treated as its centre, as horizontal and
    /// vertical offsets from its top left corner; absent means the centre of
    /// its bounding rectangle.
    pub center_point: Option<Lexical<Vec<i32>>>,
    /// The number of places a valid response needs; absent means 0.
    pub min_choices: Option<Lexical<u64>>,
    /// The number of places the image may be put, 0 meaning no limit; absent
    /// means 1.
    pub max_choices: Option<Lexical<u64>>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The image the candidate places.
    pub graphic: Graphic,
    /// Where it was read from.
    pub location: Location,
}

impl PositionObjectInteraction {
    /// The number of places the image may be put, 0 meaning no limit.
    #[must_use]
    pub fn max_choices(&self) -> u64 {
        self.max_choices.as_ref().map_or(1, |value| *value.value())
    }

    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let response_identifier = attributes.required(reporter, "response-identifier");
        let center_point = attributes.optional(reporter, "center-point");
        let min_choices = attributes.optional(reporter, "min-choices");
        let max_choices = attributes.optional(reporter, "max-choices");
        let common = CommonAttributes::read(reporter, attributes);
        let mut children = Children::new(reporter, element);
        let graphic = Graphic::read(reporter, &mut children, element);
        children.finish(reporter);
        Ok(Self {
            response_identifier: response_identifier?,
            center_point: center_point?,
            min_choices: min_choices?,
            max_choices: max_choices?,
            attributes: common?,
            graphic: graphic?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for PositionObjectInteraction {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("response-identifier", &self.response_identifier)
            .with_optional("center-point", self.center_point.as_ref())
            .with_optional("min-choices", self.min_choices.as_ref())
            .with_optional("max-choices", self.max_choices.as_ref());
        writer.elements(
            "qti-position-object-interaction",
            self.attributes.written(attributes),
            |writer| self.graphic.write(writer),
        );
    }
}

walk_fields!(part PositionObjectInteraction { graphic });
