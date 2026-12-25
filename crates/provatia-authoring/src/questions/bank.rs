//! The words and pictures that a candidate puts in the gaps of a text or on
//! the places of a picture.

use provatia_qti::Identifier;
use serde::Serialize;
use utoipa::ToSchema;

use super::Ask;
use super::choices::{AnswerOption, PointsFor, right_values};
use super::reading::Reading;
use super::scoring::{self, Scoring};
use super::tree::{Element, Node};

/// The element of a word.
const WORD: &str = "qti-gap-text";

/// The element of a picture alone.
const PICTURE: &str = "qti-gap-img";

/// A word of a bank, or a picture.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct BankWord {
    /// Its `id`, and its text: one line, which may be a picture alone.
    #[serde(flatten)]
    pub word: AnswerOption,
    /// How often it may be used; as often as the candidate wants when
    /// absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1)]
    pub uses: Option<u32>,
}

impl BankWord {
    /// The word as an element of an interaction.
    fn write(&self) -> Element {
        let is_picture = matches!(
            self.word.text.nodes(),
            [Node::Element(element)] if element.name == "img"
        );
        self.word
            .write(if is_picture { PICTURE } else { WORD })
            .with("match-max", self.uses.unwrap_or(0))
    }

    /// The word that `element` is.
    fn read(reading: &mut Reading<'_>, element: &Element) -> Option<Self> {
        let uses = element.attribute("match-max")?.trim().parse().ok();
        Some(Self {
            word: AnswerOption::read(reading, element)?,
            uses: uses.filter(|uses| *uses > 0),
        })
    }
}

/// `words` as elements of an interaction.
pub(super) fn write(words: &[BankWord]) -> impl Iterator<Item = Node> {
    words.iter().map(|word| Node::Element(word.write()))
}

/// Whether `element` is a word of a bank.
pub(super) fn is_word(element: &Element) -> bool {
    matches!(element.name.as_str(), WORD | PICTURE)
}

/// The words of the interaction of `reading`.
pub(super) fn read(reading: &mut Reading<'_>) -> Option<Vec<BankWord>> {
    // Each is read, so that all that stands in the way is noted.
    let words: Vec<_> = reading
        .interaction
        .elements()
        .filter(|element| is_word(element))
        .map(|element| BankWord::read(reading, element))
        .collect();
    words.into_iter().collect()
}

/// The declaration of the response to `ask` that puts the word `right` on
/// each `place`, and its scoring.
pub(super) fn declare<'a>(
    ask: &Ask<'_>,
    right: impl Iterator<Item = (&'a Identifier, &'a Identifier)>,
    points_for: PointsFor,
) -> (Element, Scoring) {
    let pairs: Vec<_> = right
        .map(|(place, right)| format!("{right} {place}"))
        .collect();
    right_values(ask, ("multiple", "directedPair"), &pairs, points_for, false)
}

/// The word that `declaration` puts on the place `place`, noted where there
/// is none.
pub(super) fn right_word(
    reading: &mut Reading<'_>,
    declaration: &Element,
    place: &Identifier,
) -> Option<Identifier> {
    let word = scoring::right_values(declaration).iter().find_map(|pair| {
        let (word, target) = pair.split_once(char::is_whitespace)?;
        (target.trim() == place.as_str()).then(|| word.parse().ok())?
    });
    if word.is_none() {
        reading.lacks(&format!(
            "the right word of {place} in qti-correct-response"
        ));
    }
    word
}
