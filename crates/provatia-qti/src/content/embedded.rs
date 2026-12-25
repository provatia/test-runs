//! Embedded content: images, pictures, objects, sounds, and videos.

use crate::content::html::HtmlElement;
use crate::content::walk::{walk_fields, walk_variants};
use crate::content::{self, CommonAttributes, ContentModel, FlowStatic, Length};
use crate::read::{self, Attributes, Children, Read, Reporter};
use crate::simple_types::{Lexical, MimeType, qti_enumeration};
use crate::validate::unsafe_markup::{Srcset, Url};
use crate::write::{Writer, WrittenAttributes};
use crate::xml::{Element, Node};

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

qti_enumeration! {
    /// Whether a media resource plays as soon as it can: `autoplay` or
    /// `true` for yes.
    Autoplay {
        /// It plays.
        True = "true",
        /// It does not.
        False = "false",
        /// It plays, written as the attribute's name.
        Autoplay = "autoplay",
    }
}

qti_enumeration! {
    /// Whether a media resource starts again when it ends: `loop` or `true`
    /// for yes.
    Loop {
        /// It starts again.
        True = "true",
        /// It does not.
        False = "false",
        /// It starts again, written as the attribute's name.
        Loop = "loop",
    }
}

qti_enumeration! {
    /// Whether a media resource's sound is muted at first: `muted` or `true`
    /// for yes.
    Muted {
        /// It is muted.
        True = "true",
        /// It is not.
        False = "false",
        /// It is muted, written as the attribute's name.
        Muted = "muted",
    }
}

qti_enumeration! {
    /// Whether the browser shows its controls for a media resource:
    /// `controls` or `true` for yes.
    Controls {
        /// It shows them.
        True = "true",
        /// It does not.
        False = "false",
        /// It shows them, written as the attribute's name.
        Controls = "controls",
    }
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
    /// Whether a timed text track is enabled when no preference selects
    /// another: `default` or `true` for yes.
    TrackDefault {
        /// It is enabled.
        True = "true",
        /// It is not.
        False = "false",
        /// It is enabled, written as the attribute's name.
        Default = "default",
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

impl HtmlElement for Img {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let src = attributes.required(reporter, "src").map(|Url(src)| src);
        let alt = attributes.required(reporter, "alt");
        let longdesc = super::read_url(reporter, &mut attributes, "longdesc");
        let height = attributes.optional(reporter, "height");
        let width = attributes.optional(reporter, "width");
        let common = CommonAttributes::read(reporter, attributes);
        Children::new(reporter, element).finish(reporter);
        Ok(Self {
            src: src?,
            alt: alt?,
            longdesc: longdesc?,
            height: height?,
            width: width?,
            attributes: common?,
        })
    }

    fn write(&self, writer: &mut Writer, name: &str) {
        let attributes = WrittenAttributes::new()
            .with("src", &self.src)
            .with("alt", &self.alt)
            .with_optional("longdesc", self.longdesc.as_ref())
            .with_optional("height", self.height.as_ref())
            .with_optional("width", self.width.as_ref());
        writer.empty(name, self.attributes.written(attributes));
    }
}

walk_fields!(part Img {});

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

impl HtmlElement for Picture {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let attributes = CommonAttributes::read(reporter, Attributes::new(element));
        let mut children = Children::new(reporter, element);
        let sources = children.at_least_one(reporter, "source", |reporter, element| {
            Source::read(reporter, element, "picture", "srcset")
        });
        let img = match children.optional("img") {
            Some(img) => Img::read(reporter, img),
            None => reporter.reject(
                element.position,
                format!("{} needs an img after its sources", element.qualified),
            ),
        };
        children.finish(reporter);
        Ok(Self {
            attributes: attributes?,
            sources: sources?,
            img: img?,
        })
    }

    fn write(&self, writer: &mut Writer, name: &str) {
        writer.elements(
            name,
            self.attributes.written(WrittenAttributes::new()),
            |writer| {
                for source in &self.sources {
                    source.write(writer, "source");
                }
                self.img.write(writer, "img");
            },
        );
    }
}

walk_fields!(part Picture { #[non_empty] sources, img });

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

impl Source {
    /// Reads a source of `parent`, whose resource its attribute `required`
    /// names: "This characteristic must be present" of `src`, and `srcset`
    /// "is required when 'source' is used in 'picture'" (QTI 3.0.1
    /// information model, Tables 5.135.1 and 5.135.3).
    fn read(
        reporter: &mut Reporter,
        element: &Element,
        parent: &str,
        required: &str,
    ) -> Read<Self> {
        if element.attribute(None, required).is_none() {
            reporter.report(
                element.position,
                format!("source of {parent} needs the attribute {required}"),
            );
        }
        let mut attributes = Attributes::new(element);
        let src = super::read_url(reporter, &mut attributes, "src");
        let mime_type = attributes.optional(reporter, "type");
        let srcset = attributes
            .optional(reporter, "srcset")
            .map(|srcset| srcset.map(|Srcset(srcset)| srcset));
        let media = attributes.optional(reporter, "media");
        let sizes = attributes.optional(reporter, "sizes");
        let common = CommonAttributes::read(reporter, attributes);
        Children::new(reporter, element).finish(reporter);
        Ok(Self {
            src: src?,
            mime_type: mime_type?,
            srcset: srcset?,
            media: media?,
            sizes: sizes?,
            attributes: common?,
        })
    }

    fn write(&self, writer: &mut Writer, name: &str) {
        let attributes = WrittenAttributes::new()
            .with_optional("src", self.src.as_ref())
            .with_optional("type", self.mime_type.as_ref())
            .with_optional("srcset", self.srcset.as_ref())
            .with_optional("media", self.media.as_ref())
            .with_optional("sizes", self.sizes.as_ref());
        writer.empty(name, self.attributes.written(attributes));
    }
}

walk_fields!(part Source {});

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

impl HtmlElement for Object {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let data = attributes.required(reporter, "data").map(|Url(data)| data);
        let mime_type = attributes.required(reporter, "type");
        let width = attributes.optional(reporter, "width");
        let height = attributes.optional(reporter, "height");
        let common = CommonAttributes::read(reporter, attributes);
        let content = content::read_mixed(reporter, element, ContentModel::OBJECT);
        Ok(Self {
            data: data?,
            mime_type: mime_type?,
            width: width?,
            height: height?,
            attributes: common?,
            content: content?,
        })
    }

    fn write(&self, writer: &mut Writer, name: &str) {
        let attributes = WrittenAttributes::new()
            .with("data", &self.data)
            .with("type", &self.mime_type)
            .with_optional("width", self.width.as_ref())
            .with_optional("height", self.height.as_ref());
        content::write_mixed(writer, name, attributes, &self.attributes, &self.content);
    }
}

walk_fields!(part Object { content });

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

impl HtmlElement for Param {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let name = attributes.required(reporter, "name");
        let value = attributes.required(reporter, "value");
        let valuetype = attributes.required(reporter, "valuetype");
        let mime_type = attributes.optional(reporter, "type");
        attributes.finish(reporter);
        Children::new(reporter, element).finish(reporter);
        Ok(Self {
            name: name?,
            value: value?,
            valuetype: valuetype?,
            mime_type: mime_type?,
        })
    }

    fn write(&self, writer: &mut Writer, name: &str) {
        let attributes = WrittenAttributes::new()
            .with("name", &self.name)
            .with("value", &self.value)
            .with("valuetype", &self.valuetype)
            .with_optional("type", self.mime_type.as_ref());
        writer.empty(name, attributes);
    }
}

walk_fields!(part Param {});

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

impl MediaAttributes {
    fn read(reporter: &mut Reporter, attributes: &mut Attributes<'_>) -> Read<Self> {
        let src = super::read_url(reporter, attributes, "src");
        let crossorigin = attributes.optional(reporter, "crossorigin");
        let preload = attributes.optional(reporter, "preload");
        let autoplay = attributes.optional(reporter, "autoplay");
        let mediagroup = attributes.optional(reporter, "mediagroup");
        let r#loop = attributes.optional(reporter, "loop");
        let muted = attributes.optional(reporter, "muted");
        let controls = attributes.optional(reporter, "controls");
        Ok(Self {
            src: src?,
            crossorigin: crossorigin?,
            preload: preload?,
            autoplay: autoplay?,
            mediagroup: mediagroup?,
            r#loop: r#loop?,
            muted: muted?,
            controls: controls?,
        })
    }

    fn written<'a>(&'a self, attributes: WrittenAttributes<'a>) -> WrittenAttributes<'a> {
        attributes
            .with_optional("src", self.src.as_ref())
            .with_optional("crossorigin", self.crossorigin)
            .with_optional("preload", self.preload)
            .with_optional("autoplay", self.autoplay)
            .with_optional("mediagroup", self.mediagroup.as_ref())
            .with_optional("loop", self.r#loop)
            .with_optional("muted", self.muted)
            .with_optional("controls", self.controls)
    }
}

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

impl HtmlElement for Audio {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let media = MediaAttributes::read(reporter, &mut attributes);
        let common = CommonAttributes::read(reporter, attributes);
        let content = read_media_content(reporter, element);
        Ok(Self {
            media: media?,
            attributes: common?,
            content: content?,
        })
    }

    fn write(&self, writer: &mut Writer, name: &str) {
        let attributes = self.media.written(WrittenAttributes::new());
        write_media(
            writer,
            name,
            self.attributes.written(attributes),
            &self.content,
        );
    }
}

walk_fields!(part Audio { content });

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

impl HtmlElement for Video {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let media = MediaAttributes::read(reporter, &mut attributes);
        let poster = super::read_url(reporter, &mut attributes, "poster");
        let width = attributes.optional(reporter, "width");
        let height = attributes.optional(reporter, "height");
        let common = CommonAttributes::read(reporter, attributes);
        let content = read_media_content(reporter, element);
        Ok(Self {
            media: media?,
            poster: poster?,
            width: width?,
            height: height?,
            attributes: common?,
            content: content?,
        })
    }

    fn write(&self, writer: &mut Writer, name: &str) {
        let attributes = self
            .media
            .written(WrittenAttributes::new())
            .with_optional("poster", self.poster.as_ref())
            .with_optional("width", self.width.as_ref())
            .with_optional("height", self.height.as_ref());
        write_media(
            writer,
            name,
            self.attributes.written(attributes),
            &self.content,
        );
    }
}

walk_fields!(part Video { content });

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

impl Track {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let kind = attributes.optional(reporter, "kind");
        let src = attributes.required(reporter, "src").map(|Url(src)| src);
        let srclang = attributes.optional(reporter, "srclang");
        let default = attributes.optional(reporter, "default");
        let common = CommonAttributes::read(reporter, attributes);
        Children::new(reporter, element).finish(reporter);
        // "This attribute must be present if the tag's kind attribute is in
        // the subtitles state" (QTI 3.0.1 information model, Table 5.163.3).
        if matches!(
            (&kind, &srclang),
            (Ok(Some(TrackKind::Subtitles)), Ok(None))
        ) {
            reporter.report(
                element.position,
                "track of the kind subtitles needs the attribute srclang",
            );
        }
        Ok(Self {
            kind: kind?,
            src: src?,
            srclang: srclang?,
            default: default?,
            attributes: common?,
        })
    }

    fn write(&self, writer: &mut Writer, name: &str) {
        let attributes = WrittenAttributes::new()
            .with_optional("kind", self.kind)
            .with("src", &self.src)
            .with_optional("srclang", self.srclang.as_ref())
            .with_optional("default", self.default);
        writer.empty(name, self.attributes.written(attributes));
    }
}

walk_fields!(part Track {});

walk_variants!(MediaContent { Source, Track } else { Text });

/// Reads the content of an `audio` or a `video`: `source` elements, then
/// `track` elements, with text among them.
fn read_media_content(reporter: &mut Reporter, parent: &Element) -> Read<Vec<MediaContent>> {
    let mut tracks_begun = false;
    let content = parent
        .content
        .iter()
        .map(|node| match node {
            Node::Text { text, .. } => Ok(MediaContent::Text(text.clone())),
            Node::Element(element) => match read::qti_local(&element.name) {
                Some("source") if !tracks_begun => {
                    Source::read(reporter, element, &parent.name.local, "src")
                        .map(MediaContent::Source)
                }
                Some("track") => {
                    tracks_begun = true;
                    Track::read(reporter, element).map(MediaContent::Track)
                }
                _ => read::not_allowed(reporter, element, parent),
            },
        })
        .collect();
    read::all(content)
}

/// Writes an `audio` or a `video`.
fn write_media(
    writer: &mut Writer,
    name: &str,
    attributes: WrittenAttributes<'_>,
    content: &[MediaContent],
) {
    writer.mixed(name, attributes, |writer| {
        for piece in content {
            match piece {
                MediaContent::Text(text) => writer.text(text),
                MediaContent::Source(source) => source.write(writer, "source"),
                MediaContent::Track(track) => track.write(writer, "track"),
            }
        }
    });
}
