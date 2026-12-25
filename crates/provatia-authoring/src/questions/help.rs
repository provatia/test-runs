//! Help with words of a text: what a candidate whose access needs or whose
//! examination allow it is given beside them.

use std::collections::{BTreeMap, BTreeSet};

use provatia_qti::{Identifier, Language};
use serde::Serialize;
use utoipa::ToSchema;

use super::catalogs;
use super::texts::Text;
use super::tree::{Element, Node};

/// The support that explains words.
const EXPLANATION: &str = "glossary-on-screen";

/// The support that translates words.
const TRANSLATION: &str = "keyword-translation";

/// The support that signs words.
const SIGNED: &str = "sign-language";

/// The format of a video of signs.
const VIDEO: &str = "video/mp4";

/// Help with the words of one `span`, which names it in its
/// `data-catalog-idref`: an explanation, translations, a video of signs, or
/// several of these.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Help {
    /// Its name in the document, which the `span` gives.
    #[schema(value_type = String)]
    pub id: Identifier,
    /// What the words mean, for `glossary-on-screen`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Text, nullable = false)]
    pub explanation: Option<Text>,
    /// What they say in other languages, one text for each, for
    /// `keyword-translation`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
    pub translations: Vec<Translation>,
    /// What they say in a sign language, for `sign-language`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = SignedVideo, nullable = false)]
    pub signed: Option<SignedVideo>,
}

/// What words say in another language.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Translation {
    /// The language, as a language tag of BCP 47.
    #[serde(serialize_with = "super::as_text")]
    #[schema(value_type = String, example = "id")]
    pub language: Language,
    /// The words in it.
    pub text: Text,
}

/// A video in which words are signed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct SignedVideo {
    /// The sign language, as a language tag of BCP 47.
    #[serde(serialize_with = "super::as_text")]
    #[schema(value_type = String, example = "ase")]
    pub language: Language,
    /// The path of the video, an MP4 file.
    pub file: String,
}

impl Help {
    /// The catalog of the help.
    pub(super) fn write(&self) -> Element {
        let explanation = self
            .explanation
            .as_ref()
            .map(|text| catalogs::card(EXPLANATION).child(content(text)));
        let translations = (!self.translations.is_empty()).then(|| {
            let entries = self.translations.iter().map(|translation| {
                let entry = entry(&translation.language).child(content(&translation.text));
                Node::Element(entry)
            });
            catalogs::card(TRANSLATION).children(entries)
        });
        let signed = self.signed.as_ref().map(|video| {
            let file = Element::new("qti-file-href")
                .with("mime-type", VIDEO)
                .text(&video.file);
            catalogs::card(SIGNED).child(entry(&video.language).child(file))
        });
        let cards = [explanation, translations, signed];
        catalogs::catalog(self.id.as_str(), cards.into_iter().flatten())
    }

    /// The help that `catalog` holds, as far as one states it.
    fn read(catalog: &Element) -> Option<Self> {
        let entries = |support| {
            catalogs::card_of(catalog, support)
                .into_iter()
                .flat_map(|card| card.all("qti-card-entry"))
        };
        let language = |entry: &Element| entry.attribute("xml:lang")?.parse::<Language>().ok();
        Some(Self {
            id: catalog.attribute("id")?.parse().ok()?,
            explanation: catalogs::card_of(catalog, EXPLANATION).and_then(text_of),
            translations: entries(TRANSLATION)
                .filter_map(|entry| {
                    Some(Translation {
                        language: language(entry)?,
                        text: text_of(entry)?,
                    })
                })
                .collect(),
            signed: entries(SIGNED).next().and_then(|entry| {
                Some(SignedVideo {
                    language: language(entry)?,
                    file: entry.first("qti-file-href")?.characters().trim().to_owned(),
                })
            }),
        })
    }
}

/// The help that the catalogs `info` hold with the words of each `span` of
/// `body`, in the order of the catalogs.
pub(super) fn read(body: &[Node], info: Option<&Element>) -> Vec<Help> {
    let mut helped = BTreeSet::new();
    collect_references(body, &mut helped);
    catalogs::all(info)
        .filter(|catalog| {
            let id = catalog.attribute("id");
            id.is_some_and(|id| helped.contains(id))
        })
        .filter_map(Help::read)
        .collect()
}

/// The help that something in `body` refers to, and whether each reference to
/// it is that of a `span`. What stands for a sound or a video is none.
pub(super) fn named(body: &Element) -> BTreeMap<String, bool> {
    let mut named = BTreeMap::new();
    collect_named(body, &mut named);
    named
}

/// Adds what the elements of `holder` refer to to `named`.
fn collect_named(holder: &Element, named: &mut BTreeMap<String, bool>) {
    for element in holder.elements() {
        let reference = element
            .attribute(catalogs::REFERENCE)
            .filter(|_| !matches!(element.name.as_str(), "audio" | "video"));
        if let Some(reference) = reference {
            let is_of_spans = named.entry(reference.to_owned()).or_insert(true);
            *is_of_spans &= element.name == "span";
        }
        collect_named(element, named);
    }
}

/// Adds the catalog that each `span` of `nodes` refers to to `helped`.
fn collect_references<'a>(nodes: &'a [Node], helped: &mut BTreeSet<&'a str>) {
    for element in nodes.iter().filter_map(Node::element) {
        if element.name == "span" {
            helped.extend(element.attribute(catalogs::REFERENCE));
        }
        collect_references(&element.content, helped);
    }
}

/// The entry of a card in `language`.
fn entry(language: &Language) -> Element {
    Element::new("qti-card-entry").with("xml:lang", language.as_str())
}

/// The element that holds `text` in a card.
pub(super) fn content(text: &Text) -> Element {
    Element::new("qti-html-content").children(text.nodes().iter().cloned())
}

/// The text that `holder`, a card or an entry of one, holds.
pub(super) fn text_of(holder: &Element) -> Option<Text> {
    let content = holder.first("qti-html-content")?;
    Text::of(&content.content).ok()
}
