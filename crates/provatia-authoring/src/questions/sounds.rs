//! The sounds of a text: which text stands for each, and, in a question,
//! how each is played.

use serde::Serialize;
use utoipa::ToSchema;

use super::texts::Text;
use super::tree::{Element, Node, replaced};
use super::{catalogs, help};

/// The most times that a question may let a candidate play a sound.
pub const MAX_PLAYS: u8 = 10;

/// The support of the card that holds what is heard.
const TRANSCRIPT: &str = "transcript";

/// The support of the card that says that a sound has no transcript,
/// since the question tests listening (INT-120).
const TESTS_LISTENING: &str = "ext:tests-listening";

/// A sound of a text, and what stands for it: a transcript, or that the
/// question tests listening. A request has to state one of them; only an
/// imported document may lack both.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Sound {
    /// The `src` of its `audio` in the text.
    pub file: String,
    /// What is heard, for candidates whose access needs ask for it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Text, nullable = false)]
    pub transcript: Option<Text>,
    /// Whether it tests listening, so that no candidate is shown what is
    /// heard.
    #[schema(required = false)]
    pub tests_listening: bool,
}

/// A sound of the text of a question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct PlayedSound {
    /// The sound.
    #[serde(flatten)]
    pub sound: Sound,
    /// How often a candidate may play it; as often as they want when
    /// absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1, maximum = 10)]
    pub plays: Option<u8>,
    /// Whether it starts by itself.
    #[schema(required = false)]
    pub starts_by_itself: bool,
    /// Whether it is played again by itself, as often as it may be.
    #[schema(required = false)]
    pub repeats_by_itself: bool,
}

/// The response variable that counts how often sound `index` was played.
fn plays_variable(index: usize) -> String {
    match index {
        0 => "PLAYS".to_owned(),
        _ => format!("PLAYS_{}", index + 1),
    }
}

/// The identifier of the catalog of sound `index`.
fn catalog_identifier(index: usize) -> String {
    format!("sound-{}", index + 1)
}

impl Sound {
    /// Whether it states what stands for it.
    #[must_use]
    pub fn is_described(&self) -> bool {
        self.transcript.is_some() || self.tests_listening
    }

    /// The catalog of the sound `index`, if anything stands for it.
    fn catalog(&self, index: usize) -> Option<Element> {
        let card = match &self.transcript {
            Some(transcript) => catalogs::card(TRANSCRIPT).child(help::content(transcript)),
            None if self.tests_listening => catalogs::card(TESTS_LISTENING),
            None => return None,
        };
        Some(catalogs::catalog(&catalog_identifier(index), [card]))
    }

    /// The sound `audio`, by what the catalogs `info` say of it, and the
    /// element without its reference to them.
    fn read(audio: &Element, info: Option<&Element>) -> (Self, Element) {
        let mut audio = audio.clone();
        let catalog = catalogs::referred(&audio, info);
        let card = |support| catalog.and_then(|catalog| catalogs::card_of(catalog, support));
        let sound = Self {
            file: audio.attribute("src").unwrap_or_default().to_owned(),
            transcript: card(TRANSCRIPT).and_then(help::text_of),
            tests_listening: card(TESTS_LISTENING).is_some(),
        };
        if sound.is_described() {
            audio
                .attributes
                .retain(|(name, _)| name != catalogs::REFERENCE);
        }
        (sound, audio)
    }

    /// The audio element `audio` with its reference to the catalog of sound
    /// `index`, if it has one.
    fn referring(&self, audio: &Element, index: usize) -> Element {
        let reference = self.catalog(index).map(|_| catalog_identifier(index));
        audio.clone().with_optional(catalogs::REFERENCE, reference)
    }
}

/// The catalogs of `sounds`, one for each that something stands for.
pub(super) fn catalogs<'a>(
    sounds: impl Iterator<Item = &'a Sound>,
) -> impl Iterator<Item = Element> {
    sounds
        .enumerate()
        .filter_map(|(index, sound)| sound.catalog(index))
}

/// `nodes`, a text whose sounds are `sounds`, as the body of a stimulus
/// holds it.
pub(super) fn written_in_passage(nodes: Vec<Node>, sounds: &[Sound]) -> Vec<Node> {
    replace_audio(nodes, |audio| {
        let index = sound_of(audio, sounds.iter())?;
        Some(sounds[index].referring(audio, index))
    })
}

/// The nodes `body` of a stimulus as a text, and its sounds, each by what
/// the catalogs `info` say of it.
pub(super) fn read_in_passage(body: Vec<Node>, info: Option<&Element>) -> (Vec<Node>, Vec<Sound>) {
    let mut sounds = Vec::new();
    let body = replace_audio(body, |audio| {
        let (sound, audio) = Sound::read(audio, info);
        if sound.is_described() && sound_of(&audio, sounds.iter()).is_none() {
            sounds.push(sound);
        }
        Some(audio)
    });
    (body, sounds)
}

/// `nodes`, a text whose sounds are `sounds`, as the body of an item holds
/// it: each a media interaction, which counts how often it is played.
pub(super) fn written(nodes: Vec<Node>, sounds: &[PlayedSound]) -> Vec<Node> {
    replace_audio(nodes, |audio| {
        let index = sound_of(audio, sounds.iter().map(|played| &played.sound))?;
        let played = &sounds[index];
        let repeats = played.repeats_by_itself.then_some(true);
        let interaction = Element::new("qti-media-interaction")
            .with("response-identifier", plays_variable(index))
            .with("autostart", played.starts_by_itself)
            .with_optional("max-plays", played.plays)
            .with_optional("loop", repeats)
            .child(played.sound.referring(audio, index));
        Some(interaction)
    })
}

/// The declarations of the responses that count how often `sounds` are
/// played.
pub(super) fn declarations(sounds: &[PlayedSound]) -> impl Iterator<Item = Node> {
    (0..sounds.len()).map(|index| {
        Node::Element(
            Element::new("qti-response-declaration")
                .with("identifier", plays_variable(index))
                .with("cardinality", "single")
                .with("base-type", "integer"),
        )
    })
}

/// The nodes `body` of an item as a text, each media interaction of a sound
/// the sound itself, and those sounds, by what the catalogs `info` say.
pub(super) fn read(body: Vec<Node>, info: Option<&Element>) -> (Vec<Node>, Vec<PlayedSound>) {
    let mut sounds: Vec<PlayedSound> = Vec::new();
    let body = replaced(body, &mut |interaction| {
        if interaction.name != "qti-media-interaction" {
            return None;
        }
        let audio = interaction.first("audio")?;
        let (sound, audio) = Sound::read(audio, info);
        let is_set = |name: &str| {
            interaction
                .attribute(name)
                .and_then(provatia_qti::parse_boolean)
                .unwrap_or(false)
        };
        let plays = interaction.attribute("max-plays");
        let plays = plays.and_then(|plays| plays.trim().parse().ok());
        sounds.push(PlayedSound {
            sound,
            plays: plays.filter(|plays| (1..=MAX_PLAYS).contains(plays)),
            starts_by_itself: is_set("autostart"),
            repeats_by_itself: is_set("loop"),
        });
        Some(audio)
    });
    (body, sounds)
}

/// The place in `sounds` of the sound that `audio` plays.
fn sound_of<'a>(audio: &Element, mut sounds: impl Iterator<Item = &'a Sound>) -> Option<usize> {
    let file = audio.attribute("src")?;
    sounds.position(|sound| sound.file == file)
}

/// `nodes` with each sound among them replaced by what `replacement` gives
/// for it, if anything.
fn replace_audio(
    nodes: Vec<Node>,
    mut replacement: impl FnMut(&Element) -> Option<Element>,
) -> Vec<Node> {
    replaced(nodes, &mut |element| {
        (element.name == "audio").then(|| replacement(element))?
    })
}
