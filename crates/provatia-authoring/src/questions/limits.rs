//! The most that a question states of each thing it lists, and of what an item
//! has more. An author could store such an item as a question only without some
//! of it.

use std::iter;

use super::gaps::{Filled, Gaps};
use super::help::Help;
use super::labels::Labels;
use super::one_answer::OneAnswer;
use super::parts::{Part, Parts};
use super::pictures::{Place, Shape};
use super::places::Places;
use super::several_answers::SeveralAnswers;
use super::tree::{Obstacle, add};
use super::typed::Accepted;
use super::{Answers, Asked, Question};

/// The options of a question, its statements, the choices of a gap, and the
/// answers that a typed one accepts.
pub(crate) const MAX_ANSWERS: usize = 20;

/// The digits of the numbers that a question compares by patterns, together.
/// The patterns of an item may cost the runtime 4 MiB, and none cost it more
/// for each digit than that of `-1`, 1,880 bytes, but that of 0, which stands
/// beside a number with decimals, whose digits cost half as much.
pub(crate) const MAX_PATTERN_DIGITS: usize = 2_000;

/// The ways to write the accepted texts of a question, together, each an entry
/// of a mapping. A text has up to 63, and a QTI document 100,000 elements and
/// attributes at most, of which an entry is three.
pub(crate) const MAX_WAYS: usize = 10_000;

/// The characters of an accepted text.
pub(crate) const MAX_ACCEPTED_CHARACTERS: usize = 200;

/// The gaps of a text, or the places on a picture.
pub(crate) const MAX_PLACES: usize = 50;

/// The words to mark of a text: a candidate who looks for the wrong words of a
/// transcript may mark each word of it.
pub(crate) const MAX_WORDS_TO_MARK: usize = 300;

/// The words of a bank.
pub(crate) const MAX_WORDS: usize = 40;

/// The corners of an outline.
pub(crate) const MAX_CORNERS: usize = 100;

/// The parts of a question.
pub(crate) const MAX_PARTS: usize = 20;

/// The words of a question or a passage with help.
pub(crate) const MAX_HELP: usize = 50;

/// The translations of the same words.
pub(crate) const MAX_TRANSLATIONS: usize = 20;

/// The settings of a look that no member names.
pub(crate) const MAX_KEPT: usize = 20;

/// The columns of statements, which are fewer in a table.
pub(crate) const fn max_columns(as_pairs: bool) -> usize {
    if as_pairs { MAX_ANSWERS } else { 5 }
}

/// A thing that a question lists, how many of it there are, and the most.
type Count = (&'static str, usize, usize);

/// What of `counts` is above its most.
pub(super) fn exceeded(counts: impl IntoIterator<Item = Count>) -> Vec<Obstacle> {
    let mut found = Vec::new();
    for (things, count, most) in counts {
        if count > most {
            add(Obstacle::TooMany { things, most }, &mut found);
        }
    }
    found
}

/// How many `question` has of each thing.
pub(super) fn of_question(question: &Question) -> Vec<Count> {
    let mut counts = of_answers(&question.asked, &question.answers);
    let digits = of_typed(&question.answers, &Accepted::pattern_digits);
    counts.push(("digits of accepted numbers", digits, MAX_PATTERN_DIGITS));
    let ways = of_typed(&question.answers, &Accepted::ways);
    counts.push(("ways to write accepted texts", ways, MAX_WAYS));
    counts.extend(of_help(&question.common.help));
    counts
}

/// How many entries `help` has, and each of them.
pub(super) fn of_help(help: &[Help]) -> impl Iterator<Item = Count> {
    let translations = |help: &Help| {
        let count = help.translations.len();
        ("translations of the same words", count, MAX_TRANSLATIONS)
    };
    iter::once(("words with help", help.len(), MAX_HELP)).chain(help.iter().map(translations))
}

/// How many of each thing what is `asked` and its `answers` have.
fn of_answers(asked: &Asked, answers: &Answers) -> Vec<Count> {
    let mut counts = vec![("settings of the look", asked.look.kept.len(), MAX_KEPT)];
    match answers {
        Answers::OneAnswer(OneAnswer { options, .. }) => {
            counts.push(("options", options.len(), MAX_ANSWERS));
        }
        Answers::SeveralAnswers(SeveralAnswers { options, .. }) => {
            counts.push(("options", options.len(), MAX_ANSWERS));
        }
        Answers::Statements(answers) => counts.extend([
            ("statements", answers.statements.len(), MAX_ANSWERS),
            (
                "columns",
                answers.columns.len(),
                max_columns(answers.as_pairs),
            ),
        ]),
        Answers::Typed(typed) => counts.extend(of_accepted(&typed.accepted)),
        Answers::Essay(_) | Answers::Spoken(_) => {}
        Answers::Gaps(Gaps { filled, .. }) => match filled {
            Filled::FromList { gaps } => {
                counts.push(("gaps", gaps.len(), MAX_PLACES));
                let choices = |choices: usize| ("choices of a gap", choices, MAX_ANSWERS);
                counts.extend(gaps.iter().map(|gap| choices(gap.choices.len())));
            }
            Filled::FromBank { gaps, bank } => counts.extend([
                ("gaps", gaps.len(), MAX_PLACES),
                ("words of the bank", bank.len(), MAX_WORDS),
            ]),
            Filled::Typed { gaps, .. } => {
                counts.push(("gaps", gaps.len(), MAX_PLACES));
                counts.extend(gaps.iter().flat_map(|gap| of_accepted(&gap.accepted)));
            }
        },
        Answers::Words(_) => {
            let marks = asked.text.marks().len();
            counts.push(("words to mark", marks, MAX_WORDS_TO_MARK));
        }
        Answers::Places(Places { places, .. }) => counts.extend(of_places(places.iter())),
        Answers::Labels(Labels { places, bank, .. }) => {
            counts.push(("words of the bank", bank.len(), MAX_WORDS));
            counts.extend(of_places(places.iter().map(|labelled| &labelled.place)));
        }
        Answers::Parts(Parts { parts }) => {
            counts.push(("parts", parts.len(), MAX_PARTS));
            let of_part = |part: &Part| of_answers(&part.asked, &part.answers);
            counts.extend(parts.iter().flat_map(of_part));
        }
    }
    counts
}

/// The sum of what `count` gives for each answer that `answers` have typed.
fn of_typed(answers: &Answers, count: &impl Fn(&Accepted) -> usize) -> usize {
    match answers {
        Answers::Typed(typed) => count(&typed.accepted),
        Answers::Gaps(Gaps {
            filled: Filled::Typed { gaps, .. },
            ..
        }) => gaps.iter().map(|gap| count(&gap.accepted)).sum(),
        Answers::Parts(Parts { parts }) => {
            let of_part = |part: &Part| of_typed(&part.answers, count);
            parts.iter().map(of_part).sum()
        }
        _ => 0,
    }
}

/// How many answers `accepted` has, and how long each is.
fn of_accepted(accepted: &Accepted) -> Vec<Count> {
    let characters = |text: &String| {
        let count = text.chars().count();
        (
            "characters of an accepted answer",
            count,
            MAX_ACCEPTED_CHARACTERS,
        )
    };
    let (count, lengths) = match accepted {
        Accepted::Number(numbers) => (numbers.len(), Vec::new()),
        Accepted::Text(texts) => (texts.len(), texts.iter().map(characters).collect()),
    };
    [vec![("accepted answers", count, MAX_ANSWERS)], lengths].concat()
}

/// How many `places` there are, and how many corners each has.
fn of_places<'a>(places: impl ExactSizeIterator<Item = &'a Place>) -> Vec<Count> {
    let mut counts = vec![("places", places.len(), MAX_PLACES)];
    counts.extend(places.filter_map(|place| match &place.shape {
        Shape::Outline { corners } => Some(("corners of a place", corners.len(), MAX_CORNERS)),
        Shape::Rectangle { .. } | Shape::Circle { .. } => None,
    }));
    counts
}
