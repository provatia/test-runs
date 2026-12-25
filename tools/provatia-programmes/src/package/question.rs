//! The kinds of question of an item: what each declares and shows, its
//! correct response, and which rules score it.

use std::fmt::Display;
use std::iter;
use std::num::NonZeroU32;
use std::ops::Range;

use quick_xml::escape::escape;
use serde_json::{Map, Value, json};

use super::element::{Element, element, empty, line};
use super::media::{Media, OPTION_FIGURES};
use super::scoring_rules::{map_response, sum_of};
use super::texts::{
    FIRST_SPEAKER, INCOMPLETE_WORDS, NOTES, REPLY, REPLY_WORDS, WRONG_PARTS, figure_shown,
    material, sentence,
};
use crate::Result;
use crate::format_sheet::{
    Clipboard, Counter, Interaction, OptionForm, Options, QuestionKind, Scoring, Sentence, Shared,
};
use crate::layout::Item;

/// What an item's kind of question gives it: its responses, its body, and
/// the rules of its response processing that score it, where they are not
/// those of [`match_correct`](super::scoring_rules::match_correct).
pub(super) struct Question {
    pub(super) responses: Vec<Response>,
    pub(super) body: Vec<Element>,
    pub(super) processing: Option<Vec<Element>>,
}

/// A response of an item: its identifier, cardinality, base type, and
/// correct values, and its mapping, where it is scored by one.
pub(super) struct Response {
    pub(super) identifier: String,
    pub(super) cardinality: &'static str,
    pub(super) base_type: &'static str,
    pub(super) correct: Vec<String>,
    pub(super) mapping: Option<Mapping>,
}

/// The points of the values of a response, and of any `other`, and whether
/// they never give less than 0 together.
pub(super) struct Mapping {
    pub(super) entries: Vec<(String, f64)>,
    pub(super) other: f64,
    pub(super) from_zero: bool,
}

impl Response {
    /// The response `RESPONSE`, of which `correct` are the correct values.
    pub(super) fn new(
        cardinality: &'static str,
        base_type: &'static str,
        correct: Vec<String>,
    ) -> Self {
        Self {
            identifier: RESPONSE.to_owned(),
            cardinality,
            base_type,
            correct,
            mapping: None,
        }
    }

    /// The response `identifier`, whose correct values each give the points
    /// of a correct answer in `scoring`, and any other those of an incorrect
    /// one, never less than 0 together.
    pub(super) fn each(self, identifier: impl Into<String>, scoring: &Scoring) -> Self {
        let (points, other) = scoring.of_answers();
        let entries = self.correct.iter().map(|value| (value.clone(), points));
        Self {
            identifier: identifier.into(),
            mapping: Some(Mapping {
                entries: entries.collect(),
                other,
                from_zero: other < 0.0,
            }),
            ..self
        }
    }
}

/// The response of an item that has one.
pub(super) const RESPONSE: &str = "RESPONSE";

/// The name of an item, which its prompt repeats: the numbers through the
/// test of its questions, or what an answer is that is no question.
pub(super) fn named(number: usize, questions: usize) -> String {
    match questions {
        0 => "Perkenalan diri".to_owned(),
        1 => format!("Soal nomor {number}"),
        _ => format!("Soal nomor {number} sampai {}", number + questions - 1),
    }
}

/// The labels of the options of a choice, in order.
pub(super) const LABELS: [char; 10] = ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J'];

/// A question of one option of the kind's choices, or as many of them as
/// `item` holds. The right option, or that of the best weight, is `A` in the
/// first question of a section, `B` in the second, and so on round. One
/// question alone is scored by the mapping of the weights or of the points of
/// a correct and an incorrect answer, and one of several by the points of a
/// correct one.
pub(super) fn choice(
    identifier: &str,
    number: usize,
    item: &Item<'_>,
    scoring: &Scoring,
    counted: bool,
) -> Result<Question> {
    let kind = item.kind;
    let mut question = Question {
        responses: Vec::new(),
        body: question_text(identifier, kind)?,
        processing: None,
    };
    for place in 0..item.questions {
        let response = choice_response(item, place);
        let number = number + place;
        let labels = choice_labels(identifier, kind)?;
        let best = (item.first + place) % labels.len();
        let mapping = if counted && item.questions == 1 {
            Some(choice_points(identifier, labels, best, scoring)?)
        } else {
            None
        };
        question.responses.push(Response {
            identifier: response.clone(),
            mapping,
            ..Response::new("single", "identifier", vec![labels[best].to_string()])
        });
        let is_blank = item
            .group
            .is_some_and(|group| group.shares == Shared::GappedPassage);
        let prompt = choice_prompt(number, kind, is_blank);
        question.body.push(options(&response, prompt, labels, kind));
    }
    question.processing = Some(if item.questions == 1 {
        map_response()
    } else {
        sum_of(&question.responses, scoring.of_answers().0)
    });
    Ok(question)
}

/// The identifier of the response to the question at `place`, from 0, of the
/// choices that `item` holds.
fn choice_response(item: &Item<'_>, place: usize) -> String {
    if item.questions == 1 {
        RESPONSE.to_owned()
    } else {
        format!("{RESPONSE}_{}", place + 1)
    }
}

/// The responses to `item` that choose `letters`, for each of its questions
/// in turn the label of an option, or none for one left unanswered.
pub(crate) fn chosen(
    item: &Item<'_>,
    letters: impl Iterator<Item = Option<char>>,
) -> Result<Map<String, Value>> {
    let mut responses = Map::new();
    for (place, letter) in letters.enumerate() {
        let Some(letter) = letter else { continue };
        let question = format!("question {}", item.first + place + 1);
        if item.kind.interaction != Interaction::Choice
            || !choice_labels(&question, item.kind)?.contains(&letter)
        {
            return Err(format!("{question} has no option {letter}").into());
        }
        responses.insert(
            choice_response(item, place),
            json!({ "base": { "identifier": letter } }),
        );
    }
    Ok(responses)
}

/// The labels of the options of `kind`.
fn choice_labels(identifier: &str, kind: &QuestionKind) -> Result<&'static [char]> {
    let (choices, most) = match &kind.options {
        Some(Options::Words(words)) => (Some(words.len()), LABELS.len()),
        Some(Options::Form(OptionForm::Figures)) => (kind.choices(), OPTION_FIGURES.len()),
        Some(Options::Form(OptionForm::Heard)) | None => (kind.choices(), LABELS.len()),
    };
    labels(identifier, choices, most)
}

/// The labels of so many `choices`, 2 to `most`.
fn labels(identifier: &str, choices: Option<usize>, most: usize) -> Result<&'static [char]> {
    let choices = choices.filter(|choices| (2..=most).contains(choices));
    let choices = choices.ok_or_else(|| format!("{identifier}: `choices` are 2 to {most}"))?;
    Ok(&LABELS[..choices])
}

/// The points of the options `labels`, of which `best` is the best, and of
/// any other response.
fn choice_points(
    identifier: &str,
    labels: &[char],
    best: usize,
    scoring: &Scoring,
) -> Result<Mapping> {
    let (entries, other) = match scoring {
        Scoring::Weights { weights, .. } if weights.len() == labels.len() => {
            let entries = weights
                .iter()
                .enumerate()
                .map(|(offset, points)| (labels[(best + offset) % labels.len()], *points));
            let entries = entries.map(|(label, points)| (label.to_string(), points));
            (entries.collect(), 0.0)
        }
        Scoring::Weights { weights, .. } => {
            return Err(format!(
                "{identifier}: {} weights for {} choices",
                weights.len(),
                labels.len()
            )
            .into());
        }
        _ => {
            let (correct, incorrect) = scoring.of_answers();
            (vec![(labels[best].to_string(), correct)], incorrect)
        }
    };
    Ok(Mapping {
        entries,
        other,
        from_zero: false,
    })
}

/// What stands above the options of a question of `kind`: its figure, and
/// its sentence.
fn question_text(identifier: &str, kind: &QuestionKind) -> Result<Vec<Element>> {
    let mut shown: Vec<Element> = kind.figure.then(figure_shown).into_iter().collect();
    if kind.text.is_some() || kind.sentence.is_some() {
        let written = sentence(kind.text, kind.sentence, kind.furigana);
        let refused = || format!("{identifier}: the writer has no such sentence in its language");
        shown.extend(written.ok_or_else(refused)?);
    }
    Ok(shown)
}

/// The prompt of the question `number` of one option, of `kind`, which
/// fills the blank of its number in a shared passage where `is_blank`.
fn choice_prompt(number: usize, kind: &QuestionKind, is_blank: bool) -> String {
    if kind.directions.is_some() {
        return format!(
            r#"<span data-catalog-idref="directions-{number}" xml:lang="en">Question {number}: choose the right answer.</span>"#
        );
    }
    let asks = match kind.sentence {
        _ if is_blank => format!("pilih jawaban yang mengisi rumpang ({number})."),
        Some(Sentence::Blank | Sentence::Dialogue) => {
            "pilih jawaban yang mengisi rumpang.".to_owned()
        }
        Some(Sentence::Underlined) => "pilih jawaban untuk kata yang digarisbawahi.".to_owned(),
        Some(Sentence::Starred) => {
            "susun keempat jawaban, lalu pilih yang mengisi tempat bertanda bintang.".to_owned()
        }
        None if matches!(kind.options, Some(Options::Form(OptionForm::Heard))) => {
            "dengarkan, lalu pilih satu jawaban.".to_owned()
        }
        None if kind.figure && !kind.recording => "pilih bentuk yang melanjutkan deret.".to_owned(),
        None => "pilih satu jawaban.".to_owned(),
    };
    format!("Soal nomor {number}: {asks}")
}

/// The element `tag` of an interaction, which shows `prompt` above `held`.
pub(super) fn interaction(
    tag: String,
    prompt: impl Display,
    held: impl IntoIterator<Item = Element>,
) -> Element {
    element(tag, iter::once(line("qti-prompt", prompt)).chain(held))
}

/// The option `identifier` of a choice, which shows `text`.
pub(super) fn option(identifier: char, text: impl Display) -> Element {
    line(
        format!(r#"qti-simple-choice identifier="{identifier}""#),
        text,
    )
}

/// The choice interaction of `response` with `prompt` and an option for
/// each of `labels`: lettered words, the figures of the options, the
/// letters alone where they are heard, or the words of the sheet.
fn options(response: &str, prompt: String, labels: &[char], kind: &QuestionKind) -> Element {
    let lettered = match &kind.options {
        None | Some(Options::Form(OptionForm::Figures)) => r#" class="qti-labels-upper-alpha""#,
        Some(Options::Form(OptionForm::Heard) | Options::Words(_)) => "",
    };
    let options = labels.iter().enumerate().map(|(place, &label)| {
        let text = match &kind.options {
            None => format!("Jawaban {label}"),
            Some(Options::Form(OptionForm::Heard)) => label.to_string(),
            Some(Options::Form(OptionForm::Figures)) => {
                let (path, shows) = (Media::OptionFigure(place).path(), OPTION_FIGURES[place].1);
                format!(r#"<img src="../{path}" alt="{shows}" width="80" height="80"/>"#)
            }
            Some(Options::Words(words)) => escape(&words[place]).into_owned(),
        };
        option(label, text)
    });
    let tag = format!(
        r#"qti-choice-interaction response-identifier="{response}" max-choices="1"{lettered}"#
    );
    interaction(tag, prompt, options)
}

/// The catalogs that translate the English directions of each of the
/// questions `numbers` into Indonesian, for a candidate whose PNP document
/// asks for keyword translation into it.
pub(super) fn translated_directions(numbers: Range<usize>) -> Element {
    let catalogs = numbers.map(|number| {
        let text = format!("Soal nomor {number}: pilih jawaban yang benar.");
        let entry = element(
            r#"qti-card-entry xml:lang="id""#,
            [line("qti-html-content", text)],
        );
        let card = element(r#"qti-card support="keyword-translation""#, [entry]);
        element(format!(r#"qti-catalog id="directions-{number}""#), [card])
    });
    element("qti-catalog-info", catalogs)
}

/// The options of a question of several answers whose sheet states none, and
/// the statements and the columns of a table of statements.
const MULTIPLE_CHOICES: usize = 4;
const STATEMENTS: usize = 3;
const COLUMNS: [&str; 2] = ["Benar", "Salah"];

/// Which of `count` keys the question `number` of the test has: each in turn,
/// and one further each round, so that the questions of a kind, which come at
/// even steps, have them all.
fn in_turn(number: usize, count: usize) -> usize {
    let before = number - 1;
    (before + before / count) % count
}

/// A question of several answers: as many of the options as the kind has
/// right answers are correct, or two, each set of them in turn from one item
/// to the next, so that one correct option tells nothing of the other. It is
/// right only as a whole, unless the kind counts its right answers, which
/// then each have the points of a correct one. Where the item holds several
/// questions, each correct option answers one, and no more can be chosen.
pub(super) fn multiple_choice(
    identifier: &str,
    number: usize,
    item: &Item<'_>,
    scoring: &Scoring,
) -> Result<Question> {
    let choices = item.kind.choices().unwrap_or(MULTIPLE_CHOICES);
    let right = if item.questions == 1 {
        item.kind.answers().unwrap_or(2)
    } else {
        item.questions
    };
    let labels = LABELS
        .get(..choices)
        .filter(|labels| right < labels.len())
        .ok_or_else(|| format!("{identifier}: {right} right answers of {choices}"))?;
    let sets: Vec<usize> = (0..1 << choices)
        .filter(|set: &usize| set.count_ones() as usize == right)
        .collect();
    let set = sets[in_turn(number, sets.len())];
    let correct = labels
        .iter()
        .enumerate()
        .filter(|(place, _)| set >> place & 1 == 1)
        .map(|(_, label)| label.to_string())
        .collect();
    let response = Response::new("multiple", "identifier", correct);
    let (most, asks, response) = if item.questions == 1 {
        let asks = "pilih semua jawaban yang benar. Jawaban benar lebih dari satu.".to_owned();
        let response = match item.kind.answers() {
            Some(_) => response.each(RESPONSE, scoring),
            None => response,
        };
        (0, asks, response)
    } else {
        let asks = format!("pilih {right} jawaban yang benar.");
        (right, asks, response.each(RESPONSE, scoring))
    };
    let options = labels
        .iter()
        .map(|&label| option(label, format!("Pernyataan {label}")));
    let tag = format!(
        r#"qti-choice-interaction response-identifier="RESPONSE" max-choices="{most}" class="qti-labels-upper-alpha""#
    );
    let prompt = format!("{}: {asks}", named(number, item.questions));
    Ok(Question {
        processing: response.mapping.is_some().then(map_response),
        responses: vec![response],
        body: vec![interaction(tag, prompt, options)],
    })
}

/// A table of [`STATEMENTS`] statements, each answered with one of the
/// [`COLUMNS`], each way to answer them all correct in turn from one item to
/// the next, so that one statement tells nothing of the others.
pub(super) fn table(identifier: &str, number: usize, kind: &QuestionKind) -> Result<Question> {
    if kind.choices() != Some(COLUMNS.len()) {
        return Err(format!(
            "{identifier}: the writer writes a table of {} columns",
            COLUMNS.len()
        )
        .into());
    }
    let columns = in_turn(number, 1 << STATEMENTS);
    let right = (0..STATEMENTS).map(|row| {
        let column = COLUMNS[columns >> row & 1].to_uppercase();
        format!("P{} {column}", row + 1)
    });
    let rows = (1..=STATEMENTS).map(|row| (format!("P{row}"), format!("Pernyataan {row}")));
    let columns = COLUMNS.map(|column| (column.to_uppercase(), column.to_owned()));
    let prompt = format!("Soal nomor {number}: tentukan Benar atau Salah untuk setiap pernyataan.");
    Ok(Question {
        responses: vec![Response::new("multiple", "directedPair", right.collect())],
        body: vec![match_table(prompt, rows.collect(), columns.to_vec())],
        processing: None,
    })
}

/// The match interaction with `prompt` in which each of `rows` is given one
/// of `columns`, each of these by its identifier and its text.
fn match_table(
    prompt: String,
    rows: Vec<(String, String)>,
    columns: Vec<(String, String)>,
) -> Element {
    let count = rows.len();
    let set = |choices: Vec<(String, String)>, most: usize| {
        let choices = choices.into_iter().map(|(identifier, text)| {
            let tag = format!(
                r#"qti-simple-associable-choice identifier="{identifier}" match-max="{most}""#
            );
            line(tag, text)
        });
        element("qti-simple-match-set", choices)
    };
    let tag = format!(
        r#"qti-match-interaction response-identifier="RESPONSE" max-associations="{count}""#
    );
    interaction(tag, prompt, [set(rows, 1), set(columns, count)])
}

/// A gap filled in with a whole number: the item's number in its section.
pub(super) fn text_entry(number: usize, index: usize) -> Question {
    Question {
        responses: vec![Response::new(
            "single",
            "integer",
            vec![(index + 1).to_string()],
        )],
        body: vec![
            line(
                "p",
                format!("Soal nomor {number}: isi rumpang dengan sebuah bilangan bulat."),
            ),
            line(
                "p",
                r#"Jawaban: <qti-text-entry-interaction response-identifier="RESPONSE" expected-length="4"/>"#,
            ),
        ],
        processing: None,
    }
}

/// The box in which a text is written that `prompt` asks for: its words
/// counted, and its text kept in it, where `kind` says so.
pub(super) fn text_box(kind: &QuestionKind, prompt: String) -> Element {
    let counter = match kind.counter {
        Some(Counter::Words) => r#" class="qti-counter-up" data-counter-unit="words""#,
        None => "",
    };
    let clipboard = match kind.clipboard {
        Some(Clipboard::Interaction) => r#" data-clipboard="interaction""#,
        None => "",
    };
    let tag = format!(
        r#"qti-extended-text-interaction response-identifier="RESPONSE"{counter}{clipboard}"#
    );
    interaction(tag, prompt, [])
}

/// A text written, which a marker scores.
pub(super) fn extended_text(number: usize, kind: &QuestionKind) -> Question {
    let mut body = answered_to(kind);
    let prompt = format!("Soal nomor {number}: tulis jawaban Anda.");
    body.push(text_box(kind, prompt));
    Question {
        responses: vec![Response::new("single", "string", Vec::new())],
        body,
        processing: None,
    }
}

/// What a written or spoken answer of `kind` answers to: its material and
/// its figure.
fn answered_to(kind: &QuestionKind) -> Vec<Element> {
    let material = kind.material.map(material);
    let figure = kind.figure.then(figure_shown);
    material.into_iter().chain(figure).collect()
}

/// The gap of `response` whose correct answer is `answer`, as wide as
/// `letters`, with `attributes` of its own, and its response.
pub(super) fn typed_gap(
    response: String,
    answer: &str,
    letters: usize,
    attributes: &str,
    scoring: &Scoring,
) -> (String, Response) {
    let gap = format!(
        r#"<qti-text-entry-interaction response-identifier="{response}" expected-length="{letters}"{attributes}/>"#
    );
    let declared = Response::new("single", "string", vec![answer.to_owned()]);
    (gap, declared.each(response, scoring))
}

/// A paragraph in which the second half of each second word is missing
/// after its first sentence, a gap for each question of `item`, with a dash
/// for each missing letter.
pub(super) fn complete_words(
    identifier: &str,
    number: usize,
    item: &Item<'_>,
    scoring: &Scoring,
) -> Result<Question> {
    let (words, end) = &INCOMPLETE_WORDS;
    if item.questions != words.len() {
        return Err(format!(
            "{identifier}: the writer's paragraph lacks {} words",
            words.len()
        )
        .into());
    }
    let mut paragraph = String::new();
    let mut responses = Vec::new();
    for (place, (before, missing)) in words.iter().enumerate() {
        let begun = before.rsplit(' ').next().unwrap_or_default();
        let letters = missing.len();
        let attributes = format!(
            r#" placeholder-text="{}" aria-label="{}, kata {} dari {}, kurang {letters} huruf""#,
            "-".repeat(letters),
            begun,
            place + 1,
            words.len(),
        );
        let (gap, response) = typed_gap(
            format!("G{}", place + 1),
            missing,
            letters,
            &attributes,
            scoring,
        );
        paragraph.push_str(before);
        paragraph.push_str(&gap);
        responses.push(response);
    }
    let prompt = format!(
        "{}: ketik huruf yang hilang dari setiap kata.",
        named(number, item.questions)
    );
    Ok(Question {
        processing: Some(sum_of(&responses, 1.0)),
        responses,
        body: vec![line("p", prompt), english(paragraph + end)],
    })
}

/// A paragraph of the English `text`.
pub(super) fn english(text: impl Display) -> Element {
    line(r#"p xml:lang="en""#, text)
}

/// Notes with a numbered gap for each question of `item`, each filled with
/// words or a number within the kind's limit.
pub(super) fn complete_text(
    identifier: &str,
    number: usize,
    item: &Item<'_>,
    scoring: &Scoring,
) -> Result<Question> {
    let notes = NOTES
        .get(..item.questions)
        .ok_or_else(|| format!("{identifier}: the writer's notes have {} gaps", NOTES.len()))?;
    let limit = item
        .kind
        .word_limit
        .ok_or_else(|| format!("{identifier}: no limit of words"))?;
    let mut lines = Vec::new();
    let mut responses = Vec::new();
    for (place, (before, answer, after)) in notes.iter().enumerate() {
        let number = number + place;
        let attributes = format!(r#" aria-label="Soal nomor {number}""#);
        let (gap, response) =
            typed_gap(format!("G{}", place + 1), answer, 15, &attributes, scoring);
        let space = if *after == "." { "" } else { " " };
        lines.push(line(
            "li",
            format!("{before} <strong>({number})</strong> {gap}{space}{after}"),
        ));
        responses.push(response);
    }
    let prompt = format!(
        "{}: lengkapi catatan. Setiap jawaban paling banyak {limit} kata dan/atau satu bilangan.",
        named(number, item.questions)
    );
    Ok(Question {
        processing: Some(sum_of(&responses, 1.0)),
        responses,
        body: vec![line("p", prompt), element(r#"ul xml:lang="en""#, lines)],
    })
}

/// The pairs of the questions of `item` with entries of a list of `list`,
/// the first of them the entry at the place of the item, and each next one
/// the entry after it, each pair in the order `pair` gives.
fn matched(item: &Item<'_>, list: usize, pair: impl Fn(usize, char) -> String) -> Vec<String> {
    (0..item.questions)
        .map(|place| pair(place + 1, LABELS[(item.first + place) % list]))
        .collect()
}

/// A table with a row for each question of `item`, each given an entry of
/// one list, whose entries are its columns.
pub(super) fn matching(
    identifier: &str,
    number: usize,
    item: &Item<'_>,
    scoring: &Scoring,
) -> Result<Question> {
    let list = labels(identifier, item.kind.choices(), LABELS.len())?;
    let rows = (0..item.questions).map(|place| {
        let number = number + place;
        (format!("P{}", place + 1), format!("Butir {number}"))
    });
    let columns = list
        .iter()
        .map(|label| (label.to_string(), format!("Jawaban {label}")));
    let prompt = format!(
        "{}: pilih satu jawaban dari daftar untuk setiap butir.",
        named(number, item.questions)
    );
    let table = match_table(prompt, rows.collect(), columns.collect());
    let figure = item.kind.figure.then(figure_shown);
    let right = matched(item, list.len(), |place, entry| format!("P{place} {entry}"));
    Ok(Question {
        responses: vec![Response::new("multiple", "directedPair", right).each(RESPONSE, scoring)],
        body: figure.into_iter().chain([table]).collect(),
        processing: Some(map_response()),
    })
}

/// The interaction with `prompt` in which `words`, each by its identifier
/// and its text, are moved into the gaps of `text`, each into one.
pub(super) fn gap_match(
    prompt: String,
    words: impl Iterator<Item = (String, String)>,
    text: impl IntoIterator<Item = Element>,
) -> Element {
    let words = words.map(|(identifier, word)| {
        let tag = format!(r#"qti-gap-text identifier="{identifier}" match-max="1""#);
        line(tag, word)
    });
    let tag = r#"qti-gap-match-interaction response-identifier="RESPONSE" max-associations="0""#;
    interaction(tag.to_owned(), prompt, words.chain(text))
}

/// A list of headings, more than the questions of `item`, each of which
/// asks for the heading of one paragraph of the passage.
pub(super) fn headings(
    identifier: &str,
    number: usize,
    item: &Item<'_>,
    scoring: &Scoring,
) -> Result<Question> {
    let list = labels(identifier, item.kind.choices(), LABELS.len())?;
    if list.len() <= item.questions {
        return Err(format!("{identifier}: no more headings than paragraphs").into());
    }
    let words = list
        .iter()
        .map(|label| (label.to_string(), format!("Judul {label}")));
    let paragraphs = LABELS[..item.questions].iter().enumerate();
    let paragraphs = paragraphs.map(|(place, letter)| {
        let number = number + place;
        let gap = format!(r#"<qti-gap identifier="P{}"/>"#, place + 1);
        line(
            "p",
            format!("<strong>({number})</strong> Paragraf {letter} {gap}"),
        )
    });
    let prompt = format!(
        "{}: pindahkan judul yang tepat ke setiap paragraf. Beberapa judul tidak terpakai.",
        named(number, item.questions)
    );
    let right = matched(item, list.len(), |place, entry| format!("{entry} P{place}"));
    Ok(Question {
        responses: vec![Response::new("multiple", "directedPair", right).each(RESPONSE, scoring)],
        body: vec![gap_match(prompt, words, paragraphs)],
        processing: Some(map_response()),
    })
}

/// The order in which the words of [`REPLY_WORDS`] stand to be moved.
const SHOWN_WORDS: [usize; REPLY_WORDS.len()] = [4, 2, 5, 0, 3, 1];

/// A first speaker's sentence and a reply with gaps, into which its words
/// are moved; one of them belongs nowhere. Right only where every gap is.
pub(super) fn build_sentence(
    identifier: &str,
    number: usize,
    kind: &QuestionKind,
) -> Result<Question> {
    if kind.choices() != Some(REPLY_WORDS.len()) {
        return Err(format!(
            "{identifier}: the writer's reply has {} words to move",
            REPLY_WORDS.len()
        )
        .into());
    }
    let words = SHOWN_WORDS.iter().map(|&word| {
        let text = format!(r#"<span xml:lang="en">{}</span>"#, REPLY_WORDS[word]);
        (format!("W{}", word + 1), text)
    });
    let mut gaps = 0;
    let mut gap = || {
        gaps += 1;
        format!(r#"<qti-gap identifier="G{gaps}"/>"#)
    };
    let reply = REPLY.map(|word| word.map_or_else(&mut gap, str::to_owned));
    let prompt = format!(
        "Soal nomor {number}: pindahkan kata-kata ke dalam jawaban. Satu kata tidak terpakai."
    );
    let interaction = gap_match(prompt, words, [english(reply.join(" "))]);
    let right = (1..=gaps).map(|gap| format!("W{gap} G{gap}")).collect();
    Ok(Question {
        responses: vec![Response::new("multiple", "directedPair", right)],
        body: vec![english(FIRST_SPEAKER), interaction],
        processing: None,
    })
}

/// A sentence of four underlined parts, one of which is wrong: `A` in the
/// first item, `B` in the second, and so on round.
pub(super) fn wrong_part(number: usize, index: usize) -> Question {
    let wrong = index % WRONG_PARTS.len();
    let (parts, end) = &WRONG_PARTS[wrong];
    let marked = parts.iter().zip(LABELS).map(|((before, part), label)| {
        format!(
            r#"{before}<qti-hottext identifier="{label}"><span class="qti-underline">{part}</span> ({label})</qti-hottext>"#
        )
    });
    let sentence = marked.collect::<String>() + end;
    let prompt = format!("Soal nomor {number}: pilih bagian kalimat yang salah.");
    let right = vec![LABELS[wrong].to_string()];
    Question {
        responses: vec![Response::new("single", "identifier", right)],
        body: vec![hottext(1, prompt, sentence)],
        processing: None,
    }
}

/// The interaction with `prompt` in which `most` parts of the English `text`
/// can be marked, or any number where it is 0.
pub(super) fn hottext(most: usize, prompt: String, text: String) -> Element {
    let tag =
        format!(r#"qti-hottext-interaction response-identifier="RESPONSE" max-choices="{most}""#);
    interaction(tag, prompt, [english(text)])
}

/// The type identifier of the recording interaction the player ships.
const RECORDING_INTERACTION: &str = "urn:provatia:interaction:recording";

/// An answer to the item `name`, spoken into the microphone, prepared and
/// recorded for the kind's seconds, which a marker scores. The player starts
/// the preparation once the recording that asks for the answer has been
/// heard.
pub(super) fn spoken_answer(name: &str, kind: &QuestionKind) -> Question {
    // A module's location is a path from the package's root, as
    // interpretation INT-026 of the conformance suite reads it.
    let module = r#"qti-interaction-module id="recording" primary-path="modules/recording""#;
    let tag = format!(
        r#"qti-portable-custom-interaction response-identifier="RESPONSE" module="recording" custom-interaction-type-identifier="{RECORDING_INTERACTION}" data-preparation-seconds="{}" data-response-seconds="{}""#,
        kind.preparation_seconds,
        kind.response_seconds.map_or(0, NonZeroU32::get)
    );
    let held = [
        element("qti-interaction-modules", [empty(module)]),
        empty("qti-interaction-markup"),
    ];
    let mut body = answered_to(kind);
    body.push(interaction(
        tag,
        format!("{name}: jawab dengan berbicara."),
        held,
    ));
    Question {
        responses: vec![Response::new("single", "file", Vec::new())],
        body,
        processing: None,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use serde_json::{Value, json};

    use crate::test_material::{changed, cited, scores_of, written_file};

    /// The item of 50 questions of `kind` whose first is the `first`-th.
    fn item_of(kind: &Value, first: &str) -> String {
        let marked = matches!(
            kind["interaction"].as_str(),
            Some("extendedText" | "spokenAnswer")
        );
        let scoring = if marked {
            json!({ "markedOutOf": 9 })
        } else {
            json!({ "correct": 1, "incorrect": 0, "unanswered": 0 })
        };
        let format = changed(json!({
            "/parts/0/sections/0/questionKinds": cited(json!([kind])),
            "/parts/0/sections/0/scoring": cited(scoring),
        }));
        written_file(&format, &format!("items/listening1-{first}.xml"))
    }

    /// Asserts that the item of `kind` whose first question is the `first`-th
    /// shows each of `shown`.
    fn assert_shown(kind: &Value, first: &str, shown: &[&str]) {
        let item = item_of(kind, first);
        for shown in shown {
            assert!(item.contains(shown), "{kind} lacks {shown}: {item}");
        }
    }

    #[test]
    fn a_choice_shows_what_it_asks_and_its_options() {
        for (kind, first, shown) in [
            (
                json!({ "interaction": "choice", "choices": 4 }),
                "01",
                vec![r#"max-choices="1" class="qti-labels-upper-alpha">"#],
            ),
            (
                json!({ "interaction": "choice", "sentence": "blank", "text": "en", "choices": 4 }),
                "01",
                vec!["The librarian ____ the door at eight."],
            ),
            (
                json!({ "interaction": "choice", "sentence": "underlined", "text": "ja", "choices": 4 }),
                "01",
                vec![r#"<span class="qti-underline">本</span>"#],
            ),
            (
                json!({ "interaction": "choice", "sentence": "starred", "text": "ja", "furigana": true, "choices": 4 }),
                "01",
                vec!["____ ____ ★ ____ <ruby>行<rt>い</rt></ruby>きました。"],
            ),
            (
                json!({ "interaction": "choice", "sentence": "dialogue", "text": "ko", "choices": 4 }),
                "01",
                vec!["나: 도서관에 ____."],
            ),
            (
                json!({ "interaction": "choice", "options": "heard", "choices": 3 }),
                "01",
                vec![r#"<qti-simple-choice identifier="C">C</qti-simple-choice>"#],
            ),
            (
                json!({ "interaction": "choice", "options": ["True", "False", "Not given"] }),
                "01",
                vec![r#"<qti-simple-choice identifier="C">Not given</qti-simple-choice>"#],
            ),
            (
                json!({ "interaction": "choice", "text": "ja", "furigana": true, "directions": "en", "choices": 4 }),
                "03",
                vec![
                    r#"<p xml:lang="ja">これは わたしの <ruby>本<rt>ほん</rt></ruby>です。</p>"#,
                    r#"<span data-catalog-idref="directions-3" xml:lang="en">Question 3: choose the right answer.</span>"#,
                    r#"<qti-catalog id="directions-3">"#,
                    r#"<qti-card support="keyword-translation">"#,
                    "<qti-html-content>Soal nomor 3: pilih jawaban yang benar.</qti-html-content>",
                ],
            ),
            (
                json!({ "interaction": "choice", "together": 2, "choices": 3, "options": "figures", "recording": true, "directions": "en" }),
                "01",
                vec![
                    r#"alt="Segitiga""#,
                    r#"idref="directions-2" xml:lang="en">Question 2: "#,
                    r#"<qti-catalog id="directions-2">"#,
                    "<qti-html-content>Soal nomor 2: ",
                ],
            ),
            (
                json!({ "interaction": "multipleChoice" }),
                "01",
                vec![r#"max-choices="0""#],
            ),
            (
                json!({ "interaction": "multipleChoice", "together": 2, "choices": 5 }),
                "03",
                vec![
                    r#"max-choices="2""#,
                    "Soal nomor 3 sampai 4: pilih 2 jawaban yang benar.",
                ],
            ),
        ] {
            assert_shown(&kind, first, &shown);
        }
    }

    #[test]
    fn each_other_kind_of_question_shows_what_it_asks_and_what_answers_it() {
        // programmes/coverage#Words to complete
        for (kind, first, shown) in [
            (
                json!({ "interaction": "match", "choices": 2 }),
                "01",
                vec![r#"identifier="BENAR" match-max="3">Benar</qti-simple-associable-choice>"#],
            ),
            (
                json!({ "interaction": "matching", "together": 5, "choices": 7 }),
                "06",
                vec![
                    r#"match-max="1">Butir 10</qti-simple-associable-choice>"#,
                    r#"identifier="G" match-max="5">Jawaban G<"#,
                ],
            ),
            (
                json!({ "interaction": "headings", "together": 5, "choices": 7 }),
                "01",
                vec![r#"Paragraf E <qti-gap identifier="P5"/>"#],
            ),
            (
                json!({ "interaction": "completeWords", "together": 10 }),
                "11",
                vec![
                    r#"title="Soal nomor 11 sampai 20""#,
                    r#"give bi<qti-text-entry-interaction response-identifier="G5" expected-length="3" placeholder-text="---" aria-label="bi, kata 5 dari 10, kurang 3 huruf"/> a sa<"#,
                ],
            ),
            (
                json!({ "interaction": "completeText", "together": 5, "wordLimit": 2 }),
                "06",
                vec![
                    "Setiap jawaban paling banyak 2 kata dan/atau satu bilangan.",
                    r#"<strong>(7)</strong> <qti-text-entry-interaction response-identifier="G2" expected-length="15" aria-label="Soal nomor 7"/>."#,
                ],
            ),
            (
                json!({ "interaction": "buildSentence", "choices": 6 }),
                "01",
                vec![
                    r#"<p xml:lang="en">Did you find the book you wanted?</p>"#,
                    r#"<qti-gap identifier="G4"/> it <qti-gap identifier="G5"/> me.</p>"#,
                ],
            ),
            (
                json!({ "interaction": "wrongWords", "answers": 5 }),
                "01",
                vec![
                    r#">night</qti-hottext>. <qti-hottext identifier="W10">The</qti-hottext>"#,
                    ">empty</qti-hottext>, <",
                ],
            ),
            (
                json!({ "interaction": "dictation", "answers": 8, "counter": "words" }),
                "01",
                vec![r#"class="qti-counter-up" data-counter-unit="words">"#],
            ),
            (
                json!({ "interaction": "wrongPart" }),
                "02",
                vec![
                    r#" <qti-hottext identifier="B"><span class="qti-underline">meets</span> (B)</qti-hottext> every"#,
                ],
            ),
            (
                json!({ "interaction": "extendedText", "counter": "words", "clipboard": "interaction" }),
                "01",
                vec![
                    r#"external-scored="human" normal-minimum="0" normal-maximum="9"/>"#,
                    r#"class="qti-counter-up" data-counter-unit="words" data-clipboard="interaction">"#,
                ],
            ),
            (
                json!({
                    "interaction": "spokenAnswer", "material": "question", "recording": true, "plays": 2,
                    "preparationSeconds": 3, "responseSeconds": 30,
                }),
                "01",
                vec![
                    r#"max-plays="2""#,
                    "Which do you prefer?",
                    r#"data-preparation-seconds="3" data-response-seconds="30""#,
                ],
            ),
        ] {
            assert_shown(&kind, first, &shown);
        }
    }

    #[test]
    fn a_right_answer_tells_nothing_of_the_others_of_its_question() {
        // programmes/coverage#Questions of several right answers
        let kinds = json!([
            { "interaction": "multipleChoice" },
            { "interaction": "match", "choices": 2 },
        ]);
        let format = changed(json!({ "/parts/0/sections/0/questionKinds": cited(kinds) }));
        let mut keys = [BTreeSet::new(), BTreeSet::new()];
        for number in 1..=50 {
            let item = written_file(&format, &format!("items/listening1-{number:02}.xml"));
            let (_, key) = item.split_once("<qti-correct-response>").expect("a key");
            let (key, _) = key.split_once("</qti-correct-response>").expect("its end");
            keys[(number + 1) % 2].insert(key.to_owned());
        }
        let [options, statements] = keys;
        assert_eq!(options.len(), 6, "each two of four options: {options:?}");
        assert_eq!(
            statements.len(),
            8,
            "each row right or wrong: {statements:?}"
        );
    }

    #[test]
    fn two_choices_on_one_screen_are_scored_each_by_itself() {
        // Of the first question, A is right, and of the second, B.
        let item = item_of(
            &json!({ "interaction": "choice", "together": 2, "choices": 3 }),
            "01",
        );
        let chosen = |label: &str| json!({ "base": { "identifier": label } });
        let answers = [
            json!({ "RESPONSE_1": chosen("A"), "RESPONSE_2": chosen("B") }),
            json!({ "RESPONSE_1": chosen("A"), "RESPONSE_2": chosen("A") }),
            json!({ "RESPONSE_2": chosen("B") }),
            json!({}),
        ];
        assert_eq!(scores_of(&item, &answers), [2.0, 1.0, 1.0, 0.0]);
    }
}
