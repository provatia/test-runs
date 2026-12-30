//! The videos of a text, and the captions of each.

use provatia_qti::Language;
use serde::Serialize;
use utoipa::ToSchema;

use super::catalogs;
use super::tree::{Element, Node, replaced};

/// The support of the card that says that a video has no captions, since
/// nothing is said in it (INT-120).
const SAYS_NOTHING: &str = "ext:says-nothing";

/// A video of a text, and what stands for what is said in it: captions, or
/// that nothing is. A request has to state one of them; only an imported
/// document may lack both.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Video {
    /// The `src` of its `video` in the text.
    pub file: String,
    /// What is said, shown as the video plays.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Captions, nullable = false)]
    pub captions: Option<Captions>,
    /// Whether nothing is said in it.
    #[schema(required = false)]
    pub says_nothing: bool,
}

/// The captions of a video.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Captions {
    /// The path of the captions, a `WebVTT` file.
    pub file: String,
    /// Their language, as a language tag of BCP 47.
    #[schema(value_type = String, example = "id")]
    pub language: Language,
}

impl Captions {
    /// The track of the captions.
    fn write(&self) -> Element {
        Element::new("track")
            .with("kind", "captions")
            .with("src", &self.file)
            .with("srclang", self.language.as_str())
    }

    /// The captions that `node` is the track of.
    fn read(node: &Node) -> Option<Self> {
        let track = node.element()?;
        let is_captions = track.name == "track"
            && track.attributes.len() == 3
            && track.attribute("kind") == Some("captions");
        is_captions.then_some(())?;
        Some(Self {
            file: track.attribute("src")?.to_owned(),
            language: track.attribute("srclang")?.parse().ok()?,
        })
    }
}

/// The identifier of the catalog of video `index`.
fn catalog_identifier(index: usize) -> String {
    format!("video-{}", index + 1)
}

/// The catalogs of those of `videos` in which nothing is said.
pub(super) fn catalogs(videos: &[Video]) -> impl Iterator<Item = Element> {
    let silent = |(index, video): (usize, &Video)| {
        let id = catalog_identifier(index);
        video
            .says_nothing
            .then(|| catalogs::catalog(&id, [catalogs::card(SAYS_NOTHING)]))
    };
    videos.iter().enumerate().filter_map(silent)
}

/// `nodes`, a text whose videos are `videos`, as the body of a document
/// holds it.
pub(super) fn written(nodes: Vec<Node>, videos: &[Video]) -> Vec<Node> {
    replaced(nodes, &mut |element| {
        let index = place_of(element, videos)?;
        let video = &videos[index];
        let reference = video.says_nothing.then(|| catalog_identifier(index));
        let track = video.captions.as_ref().map(Captions::write);
        let written = element
            .clone()
            .with_optional(catalogs::REFERENCE, reference)
            .children(track.map(Node::Element));
        Some(written)
    })
}

/// The nodes `body` as a text, and its videos, each by its track and by
/// what the catalogs `info` say of it.
pub(super) fn read(body: Vec<Node>, info: Option<&Element>) -> (Vec<Node>, Vec<Video>) {
    let mut videos = Vec::new();
    let body = replaced(body, &mut |element| {
        if element.name != "video" {
            return None;
        }
        let mut element = element.clone();
        let track = element
            .content
            .iter()
            .enumerate()
            .find_map(|(place, node)| Some((place, Captions::read(node)?)));
        let captions = track.map(|(place, captions)| {
            element.content.remove(place);
            captions
        });
        let says_nothing = catalogs::referred(&element, info)
            .is_some_and(|catalog| catalogs::card_of(catalog, SAYS_NOTHING).is_some());
        if says_nothing {
            element
                .attributes
                .retain(|(name, _)| name != catalogs::REFERENCE);
        }
        if (captions.is_some() || says_nothing) && place_of(&element, &videos).is_none() {
            videos.push(Video {
                file: element.attribute("src").unwrap_or_default().to_owned(),
                captions,
                says_nothing,
            });
        }
        Some(element)
    });
    (body, videos)
}

/// The place in `videos` of the one that `element` plays, if it is a video.
fn place_of(element: &Element, videos: &[Video]) -> Option<usize> {
    let file = element.attribute("src")?;
    (element.name == "video").then(|| videos.iter().position(|video| video.file == file))?
}
