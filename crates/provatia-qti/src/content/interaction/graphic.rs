//! The graphic interactions, the image each presents, and the hotspots they
//! define on it.

use super::{AssociableAttributes, ChoiceAttributes, GapChoice, Prompt, html_alternatives};
use crate::content::walk::walk_fields;
use crate::content::{CommonAttributes, Img, Object, Picture};
use crate::diagnostics::Location;
use crate::read::{Attributes, Children, Read, Reporter};
use crate::shape::{Coords, Shape};
use crate::simple_types::{Identifier, Lexical};
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::xml::Element;

html_alternatives! {
    /// The image a graphic interaction, a drawing interaction, a select point
    /// interaction, a position object interaction or stage, or an image that
    /// fills a gap presents, given by one of three HTML elements; QTI 3.0.1
    /// deprecates `object` for it.
    Graphic needs "an img, an object, or a picture" {
        Img(Img) = "img",
        Object(Object) = "object",
        Picture(Picture) = "picture",
    }
}

/// A `qti-hotspot-interaction`: the candidate selects areas of an image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotspotInteraction {
    /// The response variable that holds the identifiers of the areas
    /// selected.
    pub response_identifier: Identifier,
    /// The number of areas a valid response needs; absent means 0.
    pub min_choices: Option<Lexical<u64>>,
    /// The number of areas the candidate may select, 0 meaning no limit; absent
    /// means 1.
    pub max_choices: Option<Lexical<u64>>,
    /// The message shown when fewer than `min_choices` areas are selected.
    pub data_min_selections_message: Option<String>,
    /// The message shown when more than `max_choices` areas are selected.
    pub data_max_selections_message: Option<String>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The question the areas answer.
    pub prompt: Option<Prompt>,
    /// The image the areas lie on.
    pub graphic: Graphic,
    /// The areas, in the order a candidate without a pointer is offered
    /// them; an earlier area hides a later one it overlaps.
    pub choices: Vec<HotspotChoice>,
    /// Where it was read from.
    pub location: Location,
}

impl HotspotInteraction {
    /// The number of hotspots the candidate may select, 0 meaning no limit.
    #[must_use]
    pub fn max_choices(&self) -> u64 {
        self.max_choices.as_ref().map_or(1, |value| *value.value())
    }

    pub(super) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let response_identifier = attributes.required(reporter, "response-identifier");
        let min_choices = attributes.optional(reporter, "min-choices");
        let max_choices = attributes.optional(reporter, "max-choices");
        let data_min_selections_message =
            attributes.optional(reporter, "data-min-selections-message");
        let data_max_selections_message =
            attributes.optional(reporter, "data-max-selections-message");
        let common = CommonAttributes::read(reporter, attributes);
        let mut children = Children::new(reporter, element);
        let prompt = children.read_optional(reporter, "qti-prompt", Prompt::read);
        let graphic = Graphic::read(reporter, &mut children, element);
        let choices = children.at_least_one(reporter, "qti-hotspot-choice", HotspotChoice::read);
        children.finish(reporter);
        Ok(Self {
            response_identifier: response_identifier?,
            min_choices: min_choices?,
            max_choices: max_choices?,
            data_min_selections_message: data_min_selections_message?,
            data_max_selections_message: data_max_selections_message?,
            attributes: common?,
            prompt: prompt?,
            graphic: graphic?,
            choices: choices?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for HotspotInteraction {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("response-identifier", &self.response_identifier)
            .with_optional("min-choices", self.min_choices.as_ref())
            .with_optional("max-choices", self.max_choices.as_ref())
            .with_optional(
                "data-min-selections-message",
                self.data_min_selections_message.as_ref(),
            )
            .with_optional(
                "data-max-selections-message",
                self.data_max_selections_message.as_ref(),
            );
        writer.elements(
            "qti-hotspot-interaction",
            self.attributes.written(attributes),
            |writer| {
                write::each(writer, self.prompt.as_slice());
                self.graphic.write(writer);
                write::each(writer, &self.choices);
            },
        );
    }
}

walk_fields!(part HotspotInteraction { prompt, graphic, #[non_empty] choices });

/// A `qti-select-point-interaction`: the candidate selects points on an
/// image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectPointInteraction {
    /// The response variable that holds the points selected.
    pub response_identifier: Identifier,
    /// The number of points a valid response needs; absent means 0.
    pub min_choices: Option<Lexical<u64>>,
    /// The number of points the candidate may select, 0 meaning no limit;
    /// absent means 0.
    pub max_choices: Option<Lexical<u64>>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The instruction on what to select on the image.
    pub prompt: Option<Prompt>,
    /// The image the points are selected on.
    pub graphic: Graphic,
    /// Where it was read from.
    pub location: Location,
}

impl SelectPointInteraction {
    /// The number of points the candidate may select, 0 meaning no limit.
    #[must_use]
    pub fn max_choices(&self) -> u64 {
        self.max_choices.as_ref().map_or(0, |value| *value.value())
    }

    pub(super) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let response_identifier = attributes.required(reporter, "response-identifier");
        let min_choices = attributes.optional(reporter, "min-choices");
        let max_choices = attributes.optional(reporter, "max-choices");
        let common = CommonAttributes::read(reporter, attributes);
        let mut children = Children::new(reporter, element);
        let prompt = children.read_optional(reporter, "qti-prompt", Prompt::read);
        let graphic = Graphic::read(reporter, &mut children, element);
        children.finish(reporter);
        Ok(Self {
            response_identifier: response_identifier?,
            min_choices: min_choices?,
            max_choices: max_choices?,
            attributes: common?,
            prompt: prompt?,
            graphic: graphic?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for SelectPointInteraction {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("response-identifier", &self.response_identifier)
            .with_optional("min-choices", self.min_choices.as_ref())
            .with_optional("max-choices", self.max_choices.as_ref());
        writer.elements(
            "qti-select-point-interaction",
            self.attributes.written(attributes),
            |writer| {
                write::each(writer, self.prompt.as_slice());
                self.graphic.write(writer);
            },
        );
    }
}

walk_fields!(part SelectPointInteraction { prompt, graphic });

/// A `qti-graphic-order-interaction`: the candidate puts areas of an image
/// in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphicOrderInteraction {
    /// The response variable that holds the identifiers of the areas in
    /// the order the candidate gives them.
    pub response_identifier: Identifier,
    /// The number of areas the candidate must order; absent means all of them,
    /// and `max_choices` is then ignored.
    pub min_choices: Option<Lexical<u64>>,
    /// The number of areas the candidate may order; absent means all of them.
    pub max_choices: Option<Lexical<u64>>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The instruction to order the areas.
    pub prompt: Option<Prompt>,
    /// The image the areas lie on.
    pub graphic: Graphic,
    /// The areas, in the order a candidate without a pointer is offered
    /// them.
    pub choices: Vec<HotspotChoice>,
    /// Where it was read from.
    pub location: Location,
}

impl GraphicOrderInteraction {
    /// The number of areas the candidate may order, 0 meaning no limit:
    /// `max_choices` applies only beside `min_choices` (QTI 3.0.1
    /// information model, section 5.61.1).
    #[must_use]
    pub fn max_choices(&self) -> u64 {
        match (&self.min_choices, &self.max_choices) {
            (Some(_), Some(max)) => *max.value(),
            (None, _) | (_, None) => 0,
        }
    }

    pub(super) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let response_identifier = attributes.required(reporter, "response-identifier");
        let min_choices = attributes.optional(reporter, "min-choices");
        let max_choices = attributes.optional(reporter, "max-choices");
        let common = CommonAttributes::read(reporter, attributes);
        let mut children = Children::new(reporter, element);
        let prompt = children.read_optional(reporter, "qti-prompt", Prompt::read);
        let graphic = Graphic::read(reporter, &mut children, element);
        let choices = children.at_least_one(reporter, "qti-hotspot-choice", HotspotChoice::read);
        children.finish(reporter);
        Ok(Self {
            response_identifier: response_identifier?,
            min_choices: min_choices?,
            max_choices: max_choices?,
            attributes: common?,
            prompt: prompt?,
            graphic: graphic?,
            choices: choices?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for GraphicOrderInteraction {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("response-identifier", &self.response_identifier)
            .with_optional("min-choices", self.min_choices.as_ref())
            .with_optional("max-choices", self.max_choices.as_ref());
        writer.elements(
            "qti-graphic-order-interaction",
            self.attributes.written(attributes),
            |writer| {
                write::each(writer, self.prompt.as_slice());
                self.graphic.write(writer);
                write::each(writer, &self.choices);
            },
        );
    }
}

walk_fields!(part GraphicOrderInteraction { prompt, graphic, #[non_empty] choices });

/// A `qti-graphic-associate-interaction`: the candidate makes pairs of
/// areas of an image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphicAssociateInteraction {
    /// The response variable that holds the pairs of areas associated.
    pub response_identifier: Identifier,
    /// The number of pairs a valid response needs; absent means 0.
    pub min_associations: Option<Lexical<u64>>,
    /// The number of pairs the candidate may make, 0 meaning no limit; absent
    /// means 1.
    pub max_associations: Option<Lexical<u64>>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The question that asks for the associations of areas.
    pub prompt: Option<Prompt>,
    /// The image the areas lie on.
    pub graphic: Graphic,
    /// The areas, in the order a candidate without a pointer is offered
    /// them.
    pub choices: Vec<AssociableHotspot>,
    /// Where it was read from.
    pub location: Location,
}

impl GraphicAssociateInteraction {
    /// The number of pairs the candidate may make, 0 meaning no limit.
    #[must_use]
    pub fn max_associations(&self) -> u64 {
        self.max_associations
            .as_ref()
            .map_or(1, |value| *value.value())
    }

    pub(super) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let response_identifier = attributes.required(reporter, "response-identifier");
        let min_associations = attributes.optional(reporter, "min-associations");
        let max_associations = attributes.optional(reporter, "max-associations");
        let common = CommonAttributes::read(reporter, attributes);
        let mut children = Children::new(reporter, element);
        let prompt = children.read_optional(reporter, "qti-prompt", Prompt::read);
        let graphic = Graphic::read(reporter, &mut children, element);
        let choices =
            children.at_least_one(reporter, "qti-associable-hotspot", AssociableHotspot::read);
        children.finish(reporter);
        Ok(Self {
            response_identifier: response_identifier?,
            min_associations: min_associations?,
            max_associations: max_associations?,
            attributes: common?,
            prompt: prompt?,
            graphic: graphic?,
            choices: choices?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for GraphicAssociateInteraction {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("response-identifier", &self.response_identifier)
            .with_optional("min-associations", self.min_associations.as_ref())
            .with_optional("max-associations", self.max_associations.as_ref());
        writer.elements(
            "qti-graphic-associate-interaction",
            self.attributes.written(attributes),
            |writer| {
                write::each(writer, self.prompt.as_slice());
                self.graphic.write(writer);
                write::each(writer, &self.choices);
            },
        );
    }
}

walk_fields!(part GraphicAssociateInteraction { prompt, graphic, #[non_empty] choices });

/// A `qti-graphic-gap-match-interaction`: the candidate fills areas of an
/// image with texts and images.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphicGapMatchInteraction {
    /// The response variable that holds the pairs of a choice and the
    /// area it is placed on.
    pub response_identifier: Identifier,
    /// The number of areas a valid response needs; absent means 0.
    pub min_associations: Option<Lexical<u64>>,
    /// The number of areas the candidate may fill, 0 meaning no limit; absent
    /// means 1.
    pub max_associations: Option<Lexical<u64>>,
    /// The message shown when fewer than `min_associations` areas are
    /// filled.
    pub data_min_selections_message: Option<String>,
    /// The message shown when more than `max_associations` areas are
    /// filled.
    pub data_max_selections_message: Option<String>,
    /// The width of the container of the texts and images, in pixels.
    pub data_choices_container_width: Option<Lexical<u64>>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The instruction to place the choices on the image.
    pub prompt: Option<Prompt>,
    /// The image the areas lie on.
    pub graphic: Graphic,
    /// The texts and images that fill the areas, in their authored order.
    pub choices: Vec<GapChoice>,
    /// The areas to fill, in the order a candidate without a pointer is
    /// offered them.
    pub hotspots: Vec<AssociableHotspot>,
    /// Where it was read from.
    pub location: Location,
}

impl GraphicGapMatchInteraction {
    /// The number of associations the candidate may make, 0 meaning no
    /// limit.
    #[must_use]
    pub fn max_associations(&self) -> u64 {
        self.max_associations
            .as_ref()
            .map_or(1, |value| *value.value())
    }

    pub(super) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let response_identifier = attributes.required(reporter, "response-identifier");
        let min_associations = attributes.optional(reporter, "min-associations");
        let max_associations = attributes.optional(reporter, "max-associations");
        let data_min_selections_message =
            attributes.optional(reporter, "data-min-selections-message");
        let data_max_selections_message =
            attributes.optional(reporter, "data-max-selections-message");
        let data_choices_container_width =
            attributes.optional(reporter, "data-choices-container-width");
        let common = CommonAttributes::read(reporter, attributes);
        let mut children = Children::new(reporter, element);
        let prompt = children.read_optional(reporter, "qti-prompt", Prompt::read);
        let graphic = Graphic::read(reporter, &mut children, element);
        let choices = GapChoice::read_at_least_one(reporter, &mut children, element);
        let hotspots =
            children.at_least_one(reporter, "qti-associable-hotspot", AssociableHotspot::read);
        children.finish(reporter);
        Ok(Self {
            response_identifier: response_identifier?,
            min_associations: min_associations?,
            max_associations: max_associations?,
            data_min_selections_message: data_min_selections_message?,
            data_max_selections_message: data_max_selections_message?,
            data_choices_container_width: data_choices_container_width?,
            attributes: common?,
            prompt: prompt?,
            graphic: graphic?,
            choices: choices?,
            hotspots: hotspots?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for GraphicGapMatchInteraction {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("response-identifier", &self.response_identifier)
            .with_optional("min-associations", self.min_associations.as_ref())
            .with_optional("max-associations", self.max_associations.as_ref())
            .with_optional(
                "data-min-selections-message",
                self.data_min_selections_message.as_ref(),
            )
            .with_optional(
                "data-max-selections-message",
                self.data_max_selections_message.as_ref(),
            )
            .with_optional(
                "data-choices-container-width",
                self.data_choices_container_width.as_ref(),
            );
        writer.elements(
            "qti-graphic-gap-match-interaction",
            self.attributes.written(attributes),
            |writer| {
                write::each(writer, self.prompt.as_slice());
                self.graphic.write(writer);
                write::each(writer, &self.choices);
                write::each(writer, &self.hotspots);
            },
        );
    }
}

walk_fields!(part GraphicGapMatchInteraction {
    prompt,
    graphic,
    #[non_empty] choices,
    #[non_empty] hotspots
});

/// A `qti-hotspot-choice`: an area of the image of a hotspot or graphic
/// order interaction that the candidate selects or orders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotspotChoice {
    /// Its attributes as a choice.
    pub choice: ChoiceAttributes,
    /// The shape of the area.
    pub shape: Shape,
    /// Where the shape lies on the image.
    pub coords: Coords,
    /// The text that replaces the area for a reader who cannot see it.
    pub hotspot_label: Option<String>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// Where the hotspot was read from.
    pub location: Location,
}

impl HotspotChoice {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let choice = ChoiceAttributes::read(reporter, &mut attributes);
        let shape = attributes.required(reporter, "shape");
        let coords = attributes.required(reporter, "coords");
        let hotspot_label = attributes.optional(reporter, "hotspot-label");
        let common = CommonAttributes::read(reporter, attributes);
        Children::new(reporter, element).finish(reporter);
        Ok(Self {
            choice: choice?,
            shape: shape?,
            coords: coords?,
            hotspot_label: hotspot_label?,
            attributes: common?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for HotspotChoice {
    fn write(&self, writer: &mut Writer) {
        let attributes = self
            .choice
            .written()
            .with("shape", &self.shape)
            .with("coords", &self.coords)
            .with_optional("hotspot-label", self.hotspot_label.as_ref());
        writer.empty("qti-hotspot-choice", self.attributes.written(attributes));
    }
}

walk_fields!(part HotspotChoice {});

/// A `qti-associable-hotspot`: an area of the image of a graphic associate
/// or graphic gap match interaction that the candidate pairs or fills.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssociableHotspot {
    /// Its attributes as a choice.
    pub choice: ChoiceAttributes,
    /// The choices it may be associated with, and how often.
    pub associable: AssociableAttributes,
    /// The shape of the area.
    pub shape: Shape,
    /// Where the shape lies on the image.
    pub coords: Coords,
    /// The text that replaces the area for a reader who cannot see it.
    pub hotspot_label: Option<String>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// Where the hotspot was read from.
    pub location: Location,
}

impl AssociableHotspot {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let choice = ChoiceAttributes::read(reporter, &mut attributes);
        let associable = AssociableAttributes::read(reporter, &mut attributes);
        let shape = attributes.required(reporter, "shape");
        let coords = attributes.required(reporter, "coords");
        let hotspot_label = attributes.optional(reporter, "hotspot-label");
        let common = CommonAttributes::read(reporter, attributes);
        Children::new(reporter, element).finish(reporter);
        Ok(Self {
            choice: choice?,
            associable: associable?,
            shape: shape?,
            coords: coords?,
            hotspot_label: hotspot_label?,
            attributes: common?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for AssociableHotspot {
    fn write(&self, writer: &mut Writer) {
        let attributes = self
            .associable
            .written(self.choice.written())
            .with("shape", &self.shape)
            .with("coords", &self.coords)
            .with_optional("hotspot-label", self.hotspot_label.as_ref());
        writer.empty(
            "qti-associable-hotspot",
            self.attributes.written(attributes),
        );
    }
}

walk_fields!(part AssociableHotspot {});
