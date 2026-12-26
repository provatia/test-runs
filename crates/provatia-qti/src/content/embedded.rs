//! Embedded content: images, pictures, objects, sounds, and videos.

use crate::content::walk::walk_variants;
use crate::content::{CommonAttributes, ContentModel, FlowStatic, Kind, Length, Mixed, Recognized};
use crate::element::read::{self, Reporter};
use crate::element::unsafe_markup::{Srcset, Url};
use crate::element::write::{WriteXml, Writer};
use crate::element::{ElementType, NamedElement, attribute_group, element};
use crate::simple_types::{Lexical, MimeType, qti_enumeration};
use crate::xml::{Element, QTI};

qti_enumeration! {
    /// Whether a media resource is fetched with credentials, by the CORS
    /// settings of HTML.
    CrossOrigin {
        /// Fetched without credentials.
        Anonymous = "anonymous",
        /// Fetched with credentials.
        UseCredentials = "use-credentials",
    }
}

qti_enumeration! {
    /// How much of a media resource a browser fetches before it is played.
    Preload {
        /// Nothing.
        None = "none",
        /// The whole resource, if the browser chooses.
        Auto = "auto",
        /// Its metadata, such as its duration.
        Metadata = "metadata",
    }
}

/// Defines the values of an attribute that is a boolean in HTML: the XSD has
/// it say `true`, `false`, or its own name, which means `true` (INT-063).
macro_rules! boolean_attribute {
    ($(#[$documentation:meta])* $type:ident { $name:ident = $token:literal }) => {
        qti_enumeration! {
            $(#[$documentation])*
            $type {
                /// Yes.
                True = "true",
                /// No.
                False = "false",
                /// Yes, written as the attribute's name.
                $name = $token,
            }
        }
    };
}

boolean_attribute! {
    /// Whether a media resource plays as soon as it can.
    Autoplay { Autoplay = "autoplay" }
}

boolean_attribute! {
    /// Whether a media resource starts again when it ends.
    Loop { Loop = "loop" }
}

boolean_attribute! {
    /// Whether a media resource's sound is muted at first.
    Muted { Muted = "muted" }
}

boolean_attribute! {
    /// Whether the browser shows its controls for a media resource.
    Controls { Controls = "controls" }
}

boolean_attribute! {
    /// Whether a timed text track is enabled when no preference selects
    /// another.
    TrackDefault { Default = "default" }
}

qti_enumeration! {
    /// What a timed text track holds.
    TrackKind {
        /// A translation of the dialogue.
        Subtitles = "subtitles",
        /// A transcription of the dialogue and the sound effects.
        Captions = "captions",
        /// A description of the video.
        Descriptions = "descriptions",
        /// Chapter titles.
        Chapters = "chapters",
        /// Data for scripts.
        Metadata = "metadata",
    }
}

qti_enumeration! {
    /// How the value of a `param` is read.
    ValueType {
        /// As data.
        Data = "DATA",
        /// As the URI of a resource.
        Ref = "REF",
    }
}

/// An `img`: an image, with the text that stands for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Img {
    /// The URI of the image, absolute or relative to the document.
    pub src: String,
    /// The text that replaces the image for a reader who cannot see it.
    pub alt: String,
    /// The URI of a longer description.
    pub longdesc: Option<String>,
    /// The height to display it at.
    pub height: Option<Length>,
    /// The width to display it at.
    pub width: Option<Length>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
}

element!(part Img = "img" [src as Url, alt, longdesc as Url, height, width, ..attributes] {});

/// A `picture`: an image with alternative sources, from which the browser
/// chooses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// Its `source` elements, at least one.
    pub sources: Vec<Source>,
    /// Its `img`, shown when no source is chosen.
    pub img: Img,
}

element!(part Picture [..attributes] {
    #[non_empty] sources, img
} checked by reject_source_of_nothing);

/// Reports each `source` of `parent` without the attribute that names its
/// resource there: `srcset`, which "is required when 'source' is used in
/// 'picture'", or `src`, which "must be present" (QTI 3.0.1 information
/// model, Tables 5.135.3 and 5.135.1).
fn reject_source_of_nothing(reporter: &mut Reporter, parent: &Element) {
    let holder = &parent.name.local;
    let required = if holder == "picture" { "srcset" } else { "src" };
    for source in parent.elements() {
        if source.name.is(Some(QTI), "source") && source.attribute(None, required).is_none() {
            reporter.report(
                source.position,
                format!("source of {holder} needs the attribute {required}"),
            );
        }
    }
}

/// A `source`: one of the alternative resources of a `picture`, an `audio`,
/// or a `video`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    /// The URI of the resource.
    pub src: Option<String>,
    /// Its media type.
    pub mime_type: Option<MimeType>,
    /// The images of a `picture` to choose from, with their sizes.
    pub srcset: Option<String>,
    /// The media query the resource is meant for.
    pub media: Option<String>,
    /// The sizes the images of `srcset` are shown at.
    pub sizes: Option<String>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
}

element!(part Source = "source" [
    src as Url, mime_type = "type", srcset as Srcset, media, sizes, ..attributes
] {});

/// An `object`: an external resource, with the content shown in its place
/// when the resource cannot be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Object {
    /// The URI of the resource.
    pub data: String,
    /// Its media type.
    pub mime_type: MimeType,
    /// The width to display it at.
    pub width: Option<Length>,
    /// The height to display it at.
    pub height: Option<Length>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The `param` elements, blocks, and inline content, in document order.
    pub content: Vec<FlowStatic>,
}

element!(part Object [
    data as Url, mime_type = "type", width, height, ..attributes
] mixed { content in OBJECT });

/// A `param`: a parameter of the `object` holding it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Param {
    /// The parameter's name.
    pub name: String,
    /// Its value.
    pub value: String,
    /// How its value is read.
    pub valuetype: ValueType,
    /// The media type of the resource its value refers to.
    pub mime_type: Option<MimeType>,
}

element!(part Param [name, value, valuetype, mime_type = "type"] {});

/// The attributes `audio` and `video` share.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MediaAttributes {
    /// The URI of the resource, when no `source` gives it.
    pub src: Option<String>,
    /// Whether the resource is fetched with credentials.
    pub crossorigin: Option<CrossOrigin>,
    /// How much of the resource is fetched before it is played.
    pub preload: Option<Preload>,
    /// Whether it plays as soon as it can.
    pub autoplay: Option<Autoplay>,
    /// The name of the group of media resources it is played with.
    pub mediagroup: Option<String>,
    /// Whether it starts again when it ends.
    pub r#loop: Option<Loop>,
    /// Whether its sound is muted at first.
    pub muted: Option<Muted>,
    /// Whether the browser shows its controls.
    pub controls: Option<Controls>,
}

attribute_group!(MediaAttributes [
    src as Url, crossorigin, preload, autoplay, mediagroup, r#loop = "loop", muted, controls
]);

/// A piece of the content of an `audio` or a `video`: its sources, then its
/// tracks, with text among them for a browser that plays neither.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaContent {
    /// Text.
    Text(String),
    /// A `source`.
    Source(Source),
    /// A `track`.
    Track(Track),
}

/// An `audio`: a sound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Audio {
    /// The attributes of the media resource.
    pub media: MediaAttributes,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// Its sources, tracks, and text, in document order.
    pub content: Vec<MediaContent>,
}

element!(part Audio [..media, ..attributes] mixed {
    content in MEDIA_CONTENT
} checked by reject_source_after_track, reject_source_of_nothing);

/// A `video`: moving pictures, with an image that may stand in until they
/// play.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Video {
    /// The attributes of the media resource.
    pub media: MediaAttributes,
    /// The URI of an image shown until the video plays.
    pub poster: Option<String>,
    /// The width to display it at, in pixels.
    pub width: Option<Lexical<u64>>,
    /// The height to display it at, in pixels.
    pub height: Option<Lexical<u64>>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// Its sources, tracks, and text, in document order.
    pub content: Vec<MediaContent>,
}

element!(part Video [..media, poster as Url, width, height, ..attributes] mixed {
    content in MEDIA_CONTENT
} checked by reject_source_after_track, reject_source_of_nothing);

/// Reports each `source` or `track` of `media` that keeps the sources from
/// standing before the tracks.
fn reject_source_after_track(reporter: &mut Reporter, media: &Element) {
    let place = |child: &Element| {
        [Source::NAME, Track::NAME]
            .iter()
            .position(|name| child.name.is(Some(QTI), name))
    };
    let placed: Vec<_> = media
        .elements()
        .filter_map(|child| Some((child, place(child)?)))
        .collect();
    for child in read::out_of_order(&placed) {
        reporter.add(child.not_allowed_in(media));
    }
}

/// A `track`: a timed text track of an `audio` or a `video`, such as its
/// captions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    /// What the track holds.
    pub kind: Option<TrackKind>,
    /// The URI of the track.
    pub src: String,
    /// The language of the track.
    pub srclang: Option<String>,
    /// Whether the track is enabled when no preference selects another.
    pub default: Option<TrackDefault>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
}

element!(part Track = "track" [
    kind, src as Url, srclang, default, ..attributes
] {} checked by reject_subtitles_without_language);

/// Reports a `track` without `srclang`, which "must be present if the tag's
/// kind attribute is in the subtitles state" (QTI 3.0.1 information model,
/// Table 5.163.3).
fn reject_subtitles_without_language(reporter: &mut Reporter, track: &Element) {
    let holds_subtitles = track
        .attribute(None, "kind")
        .is_some_and(|kind| kind.value == TrackKind::Subtitles.token());
    if holds_subtitles && track.attribute(None, "srclang").is_none() {
        reporter.report(
            track.position,
            "track of the kind subtitles needs the attribute srclang",
        );
    }
}

walk_variants!(MediaContent { Source, Track } else { Text });

impl WriteXml for MediaContent {
    fn write(&self, writer: &mut Writer) {
        match self {
            MediaContent::Text(text) => writer.text(text),
            MediaContent::Source(source) => source.write(writer),
            MediaContent::Track(track) => track.write(writer),
        }
    }
}

impl Kind for MediaContent {
    fn recognize(
        reporter: &mut Reporter,
        element: &Element,
        _model: ContentModel,
    ) -> Recognized<Self> {
        Recognized::Read(match read::qti_local(&element.name) {
            Some("source") => Source::read(reporter, element).map(MediaContent::Source),
            Some("track") => Track::read(reporter, element).map(MediaContent::Track),
            _ => return Recognized::Other,
        })
    }
}

impl Mixed for MediaContent {
    fn text(text: String) -> Self {
        MediaContent::Text(text)
    }
}
