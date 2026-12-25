//! Passages: texts that several questions are about, as stimuli, and the
//! reference of a question to one.

use std::collections::BTreeMap;

use provatia_qti::{AssessmentStimulus, DocumentError, Identifier, Language};
use serde::Serialize;
use utoipa::ToSchema;

use super::catalogs;
use super::direction::is_right_to_left;
use super::help::{self, Help};
use super::sounds::{self, Sound};
use super::texts::Text;
use super::tree::{self, Element, Node, Obstacle, add};
use super::videos::{self, Video};

/// A passage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Passage {
    /// Its title, by which staff find it.
    #[schema(min_length = 1, max_length = 200)]
    pub title: String,
    /// The language of its text, as a language tag of BCP 47, which also
    /// gives the direction it runs in.
    #[serde(serialize_with = "super::as_text")]
    #[schema(value_type = String, example = "en")]
    pub language: Language,
    /// Its text: one or more blocks, such as paragraphs, in the markup of
    /// QTI's HTML subset. A sound stands by itself between them.
    pub text: Text,
    /// The sounds of the text, one for each file.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
    pub sounds: Vec<Sound>,
    /// The videos of the text, one for each file.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
    pub videos: Vec<Video>,
    /// The help with words of the text, each a `span` that names its help in
    /// `data-catalog-idref`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false, max_items = 50)]
    pub help: Vec<Help>,
}

/// The reference of the item of a question to the stimulus of a passage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassageReference {
    /// The QTI identifier of the stimulus.
    pub identifier: Identifier,
    /// The path of its document, relative to that of the item.
    pub href: String,
}

impl PassageReference {
    /// The reference as an element of the item.
    pub(super) fn write(&self) -> Element {
        Element::new("qti-assessment-stimulus-ref")
            .with("identifier", &self.identifier)
            .with("href", &self.href)
    }

    /// The reference that `element` is.
    pub(super) fn read(element: &Element) -> Option<Self> {
        Some(Self {
            identifier: element.attribute("identifier")?.parse().ok()?,
            href: element.attribute("href")?.to_owned(),
        })
    }
}

impl Passage {
    /// The document of the stimulus `identifier` of the passage.
    #[must_use]
    pub fn document(&self, identifier: &Identifier) -> String {
        let document = self.stimulus(identifier).to_string();
        AssessmentStimulus::read(&document).map_or(document, |stimulus| stimulus.to_xml())
    }

    /// The help that its text names, and whether each time in a `span` alone.
    #[must_use]
    pub fn named_help(&self) -> BTreeMap<String, bool> {
        let stimulus = self.stimulus(&Identifier::from_static("passage"));
        stimulus
            .first("qti-stimulus-body")
            .map_or_default(help::named)
    }

    /// The stimulus `identifier` of the passage.
    fn stimulus(&self, identifier: &Identifier) -> Element {
        let direction = is_right_to_left(&self.language).then_some("rtl");
        let content = sounds::written_in_passage(self.text.blocks(), &self.sounds);
        let body = Element::new("qti-stimulus-body")
            .with_optional("dir", direction)
            .children(videos::written(content, &self.videos));
        let catalogs = catalogs::info(
            sounds::catalogs(self.sounds.iter())
                .chain(videos::catalogs(&self.videos))
                .chain(self.help.iter().map(Help::write)),
        );
        Element::new("qti-assessment-stimulus")
            .with("xmlns", tree::QTI)
            .with("identifier", identifier)
            .with("title", &self.title)
            .with("xml:lang", self.language.as_str())
            .child(body)
            .children(catalogs.map(Node::Element))
    }

    /// The passage that `document`, the document of a stimulus, holds.
    ///
    /// # Errors
    ///
    /// Returns what stands in the way where writing the passage again would
    /// give another stimulus, so that something of it would be lost.
    pub fn read(document: &str) -> Result<Self, Vec<Obstacle>> {
        let unreadable = |error: DocumentError| vec![Obstacle::Unreadable(error.to_string())];
        let stimulus = AssessmentStimulus::read(document).map_err(unreadable)?;
        let held = Element::parse(&stimulus.to_xml()).map_err(unreadable)?;
        let passage = Self::of(&held)?;
        let written = passage.document(&stimulus.identifier);
        let written = Element::parse(&written).map_err(unreadable)?;
        let obstacles = tree::obstacles(&held, &written);
        if obstacles.is_empty() {
            Ok(passage)
        } else {
            Err(obstacles)
        }
    }

    /// The passage that `stimulus` holds, as far as one states it.
    fn of(stimulus: &Element) -> Result<Self, Vec<Obstacle>> {
        let mut obstacles = Vec::new();
        let language = stimulus
            .attribute("xml:lang")
            .and_then(|tag| tag.parse::<Language>().ok());
        if language.is_none() {
            let missing = "xml:lang of qti-assessment-stimulus".to_owned();
            add(Obstacle::Missing(missing), &mut obstacles);
        }
        let body = stimulus.first("qti-stimulus-body");
        let body = body.map_or_default(|body| body.content.clone());
        let catalogs = stimulus.first(catalogs::INFO);
        let (nodes, sounds) = sounds::read_in_passage(body, catalogs);
        let (nodes, videos) = videos::read(nodes, catalogs);
        let help = help::read(&nodes, catalogs);
        let text = Text::of(&nodes)
            .map_err(|error| add(error.obstacle("qti-stimulus-body"), &mut obstacles))
            .ok();
        match (language, text) {
            (Some(language), Some(text)) => Ok(Self {
                title: stimulus.attribute("title").unwrap_or_default().to_owned(),
                language,
                text,
                sounds,
                videos,
                help,
            }),
            _ => Err(obstacles),
        }
    }
}
