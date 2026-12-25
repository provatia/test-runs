//! The media interaction, which reports how often the candidate plays a
//! sound or a video.

use super::{Prompt, html_alternatives};
use crate::content::walk::walk_fields;
use crate::content::{Audio, CommonAttributes, Object, Video};
use crate::diagnostics::Location;
use crate::read::{Attributes, Children, Read, Reporter};
use crate::shape::Coords;
use crate::simple_types::{Identifier, Lexical};
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::xml::Element;

/// A `qti-media-interaction`: the candidate plays a sound or a video, and
/// the response is the number of times it was played.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaInteraction {
    /// The response variable that counts the plays.
    pub response_identifier: Identifier,
    /// Whether the media starts when the attempt starts, rather than when
    /// the candidate starts it.
    pub autostart: Lexical<bool>,
    /// The number of plays a valid response needs; absent means 0.
    pub min_plays: Option<Lexical<u64>>,
    /// The number of plays allowed, 0 meaning no limit; absent means 0.
    pub max_plays: Option<Lexical<u64>>,
    /// Whether the media plays continuously once started, within
    /// `max_plays`; absent means false.
    pub r#loop: Option<Lexical<bool>>,
    /// The rectangle the media occupies: left x, top y, right x, and bottom
    /// y.
    pub coords: Option<Coords>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The instruction that goes with the media.
    pub prompt: Option<Prompt>,
    /// The sound or video.
    pub media: Media,
    /// Where it was read from.
    pub location: Location,
}

impl MediaInteraction {
    /// The number of plays allowed, 0 meaning no limit.
    #[must_use]
    pub fn max_plays(&self) -> u64 {
        self.max_plays.as_ref().map_or(0, |value| *value.value())
    }

    pub(super) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let response_identifier = attributes.required(reporter, "response-identifier");
        let autostart = attributes.required(reporter, "autostart");
        let min_plays = attributes.optional(reporter, "min-plays");
        let max_plays = attributes.optional(reporter, "max-plays");
        let r#loop = attributes.optional(reporter, "loop");
        let coords = attributes.optional(reporter, "coords");
        let common = CommonAttributes::read(reporter, attributes);
        let mut children = Children::new(reporter, element);
        let prompt = children.read_optional(reporter, "qti-prompt", Prompt::read);
        let media = Media::read(reporter, &mut children, element);
        children.finish(reporter);
        Ok(Self {
            response_identifier: response_identifier?,
            autostart: autostart?,
            min_plays: min_plays?,
            max_plays: max_plays?,
            r#loop: r#loop?,
            coords: coords?,
            attributes: common?,
            prompt: prompt?,
            media: media?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for MediaInteraction {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("response-identifier", &self.response_identifier)
            .with("autostart", &self.autostart)
            .with_optional("min-plays", self.min_plays.as_ref())
            .with_optional("max-plays", self.max_plays.as_ref())
            .with_optional("loop", self.r#loop.as_ref())
            .with_optional("coords", self.coords.as_ref());
        writer.elements(
            "qti-media-interaction",
            self.attributes.written(attributes),
            |writer| {
                write::each(writer, self.prompt.as_slice());
                self.media.write(writer);
            },
        );
    }
}

walk_fields!(part MediaInteraction { prompt, media });

html_alternatives! {
    /// The sound or video a media interaction plays, given by one of three
    /// HTML elements.
    Media needs "an audio, an object, or a video" {
        Audio(Audio) = "audio",
        Object(Object) = "object",
        Video(Video) = "video",
    }
}
