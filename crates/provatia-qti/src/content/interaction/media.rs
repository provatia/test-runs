//! The media interaction, which reports how often the candidate plays a
//! sound or a video.

use super::Prompt;
use crate::content::{Audio, CommonAttributes, Object, Video};
use crate::diagnostics::Location;
use crate::element::{element, elements};
use crate::simple_types::{Coords, Identifier, Lexical};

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

element!(part MediaInteraction at location = "qti-media-interaction" [
    response_identifier, autostart, min_plays, max_plays, r#loop = "loop", coords, ..attributes
] { prompt, media });

impl MediaInteraction {
    /// The number of plays allowed, 0 meaning no limit.
    #[must_use]
    pub fn max_plays(&self) -> u64 {
        self.max_plays.as_ref().map_or(0, |value| *value.value())
    }
}

/// The sound or video a media interaction plays, given by one of three
/// HTML elements.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Media {
    /// `audio`.
    Audio(Box<Audio>),
    /// `object`.
    Object(Box<Object>),
    /// `video`.
    Video(Box<Video>),
}

elements!(part Media, "an audio, an object, or a video" {
    Audio = "audio",
    Object = "object",
    Video = "video"
});
