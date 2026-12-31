//! Passages: texts that several questions are about, as stimuli, and the
//! reference of a question to one.

use std::collections::{BTreeMap, BTreeSet};

use provatia_qti::{AssessmentStimulus, Identifier, Language};
use serde::Serialize;
use utoipa::ToSchema;

use super::catalogs;
use super::direction::is_right_to_left;
use super::help::{self, Help};
use super::limits;
use super::sounds::{self, Sound};
use super::texts::Text;
use super::tree::{self, Element, Node, Obstacle};
use super::videos::{self, Video};

/// A passage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Passage {
    /// Its title, by which staff find it.
    #[schema(min_length = 1, max_length = 200)]
    pub title: String,
    /// The language of its text, as a language tag of BCP 47, which also
    /// gives the direction it runs in. A request has to state it; only an
    /// imported stimulus may lack it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = String, required = false, example = "en")]
    pub language: Option<Language>,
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
        tree::written(&self.stimulus(identifier), |document| {
            AssessmentStimulus::read(document).map(|stimulus| stimulus.to_xml())
        })
    }

    /// The passage with its files renamed, as [`Question::with_files`] does it.
    ///
    /// [`Question::with_files`]: super::Question::with_files
    ///
    /// # Errors
    ///
    /// As [`Passage::read`], of a passage that it could not read before.
    pub fn with_files(self, renamed: &BTreeMap<String, String>) -> Result<Self, Vec<Obstacle>> {
        if renamed.is_empty() {
            return Ok(self);
        }
        let document = self.document(&Identifier::from_static("passage"));
        let read = AssessmentStimulus::read(&document);
        let mut stimulus = read.map_err(|error| vec![error.into()])?;
        stimulus.rewrite_asset_references(tree::renamed(renamed));
        Self::read(&stimulus.to_xml())
    }

    /// The help that its text names.
    pub(crate) fn named_help(&self) -> BTreeSet<String> {
        help::named(self.text.nodes())
    }

    /// The stimulus `identifier` of the passage.
    fn stimulus(&self, identifier: &Identifier) -> Element {
        let is_right_to_left = self.language.as_ref().is_some_and(is_right_to_left);
        let content = sounds::written_in_passage(self.text.blocks(), &self.sounds);
        let body = Element::new("qti-stimulus-body")
            .with_optional("dir", is_right_to_left.then_some("rtl"))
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
            .with_optional("xml:lang", self.language.as_ref().map(Language::as_str))
            .child(body)
            .children(catalogs.map(Node::Element))
    }

    /// The passage that `document`, the document of a stimulus, holds.
    ///
    /// # Errors
    ///
    /// Returns what stands in the way where writing the passage again would
    /// give another stimulus, so that something of it would be lost, or where
    /// the stimulus has more help than a passage states.
    pub fn read(document: &str) -> Result<Self, Vec<Obstacle>> {
        let stimulus = AssessmentStimulus::read(document).map_err(|error| vec![error.into()])?;
        let held = Element::parse(&stimulus.to_xml()).map_err(|error| vec![error.into()])?;
        let passage = Self::of(&held)?;
        let exceeded = limits::exceeded(limits::of_help(&passage.help));
        let written = passage.document(&stimulus.identifier);
        tree::unless_lost(passage, exceeded, &held, &written)
    }

    /// The passage that `stimulus` holds, as far as one states it.
    fn of(stimulus: &Element) -> Result<Self, Vec<Obstacle>> {
        let body = stimulus.first("qti-stimulus-body");
        let body = body.map_or_default(|body| body.content.clone());
        let catalogs = stimulus.first(catalogs::INFO);
        let (nodes, sounds) = sounds::read_in_passage(body, catalogs);
        let (nodes, videos) = videos::read(nodes, catalogs);
        let help = help::read(&nodes, catalogs);
        let text = Text::of(&nodes).map_err(|error| vec![error.obstacle("qti-stimulus-body")])?;
        let language = stimulus.attribute("xml:lang");
        Ok(Self {
            title: stimulus.attribute("title").unwrap_or_default().to_owned(),
            language: language.and_then(|tag| tag.parse().ok()),
            text,
            sounds,
            videos,
            help,
        })
    }
}
