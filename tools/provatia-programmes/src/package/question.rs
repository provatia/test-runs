//! The kinds of question of an item: what each declares and shows, its
//! correct response, and which rules score it.

use std::borrow::Cow;
use std::fmt::Display;
use std::iter;
use std::num::NonZeroUsize;

use provatia_authoring::questions::spoken::RECORDING;
use quick_xml::escape::escape;
use serde_json::{Map, Value, json};

use super::element::{Element, element, empty, line};
use super::media::{Media, OPTION_FIGURES};
use super::scoring_rules::{map_response, sum_of};
use super::texts::{
    FIRST_SPEAKER, INCOMPLETE_WORDS, JUDGED, NOTES, QUESTIONS, REPLY, REPLY_WORDS, WRONG_PARTS,
    figure_shown, material, sentence,
};
use crate::Result;
use crate::format_sheet::{
    Clipboard, Counter, Interaction, Material, OptionForm, Options, QuestionKind, Scoring,
    Sentence, Shared,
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
        if let Some(Options::Words(_)) = kind.options {
            let statement = judged(item.first + place, labels.len());
            question.body.push(line(r#"p xml:lang="en""#, statement));
        }
        let prompt = choice_prompt(item, place);
        question.body.push(options(&response, prompt, labels, kind));
    }
    question.processing = Some(if item.questions == 1 {
        map_response()
    } else {
        sum_of(&question.responses, scoring.of_answers().0)
    });
    Ok(question)
}

/// The statement that the `index`-th question of a section, from 0, gives to
/// judge in one of so many `choices`, of which the right one goes round.
fn judged(index: usize, choices: usize) -> &'static str {
    let alike = JUDGED[index % choices];
    alike[index / choices % alike.len()]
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
/// in turn the label of an option or of a part of its sentence, or none for
/// one left unanswered.
pub(crate) fn chosen(
    item: &Item<'_>,
    letters: impl Iterator<Item = Option<char>>,
) -> Result<Map<String, Value>> {
    let mut responses = Map::new();
    for (place, letter) in letters.enumerate() {
        let Some(letter) = letter else { continue };
        let question = format!("question {}", item.first + place + 1);
        let labels = match item.kind.interaction {
            Interaction::Choice => choice_labels(&question, item.kind)?,
            Interaction::WrongPart => &LABELS[..WRONG_PARTS.len()],
            _ => &[],
        };
        if !labels.contains(&letter) {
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
        Some(Options::Words(words)) => (Some(words.len()), JUDGED.len()),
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

/// What the question at `place`, from 0, of the choices that `item` holds
/// asks. It names the blank of a shared passage that it fills, or its place
/// among several, and never its number in the test, which the player gives.
fn choice_prompt(item: &Item<'_>, place: usize) -> String {
    let kind = item.kind;
    let gapped = item
        .group
        .filter(|group| group.shares == Shared::GappedPassage);
    if let Some(group) = gapped {
        let blank = item.first + place - group.first + 1;
        return format!("Pilih jawaban yang mengisi rumpang ({blank}).");
    }
    let asks = match kind.sentence {
        _ if kind.directions.is_some() => {
            r#"<span data-catalog-idref="directions" xml:lang="en">Choose the right answer.</span>"#
        }
        Some(Sentence::Blank | Sentence::Dialogue) => "Pilih jawaban yang mengisi rumpang.",
        Some(Sentence::Underlined) => "Pilih jawaban untuk kata yang digarisbawahi.",
        Some(Sentence::Starred) => {
            "Susun keempat jawaban, lalu pilih yang mengisi tempat bertanda bintang."
        }
        None => match &kind.options {
            Some(Options::Form(OptionForm::Heard)) => "Dengarkan, lalu pilih satu jawaban.",
            Some(Options::Form(OptionForm::Figures)) => "Pilih bentuk yang melanjutkan deret.",
            Some(Options::Words(_)) => "Bandingkan pernyataan itu dengan teks, lalu pilih jawaban.",
            None if kind.figure && kind.recording().is_none() => {
                "Pilih kalimat yang sesuai dengan gambar."
            }
            None => "Pilih satu jawaban.",
        },
    };
    match item.questions {
        1 => asks.to_owned(),
        _ => format!("({}) {asks}", place + 1),
    }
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

/// The catalog that translates the English directions of a question into
/// Indonesian, for a candidate whose PNP document asks for keyword
/// translation into it.
pub(super) fn translated_directions() -> Element {
    let text = line("qti-html-content", "Pilih jawaban yang benar.");
    let entry = element(r#"qti-card-entry xml:lang="id""#, [text]);
    let card = element(r#"qti-card support="keyword-translation""#, [entry]);
    let catalog = element(r#"qti-catalog id="directions""#, [card]);
    element("qti-catalog-info", [catalog])
}

/// The statements of a table, of which the owners' samples have three to
/// five or say nothing, and its columns.
const STATEMENTS: usize = 3;
const COLUMNS: [&str; 2] = ["Benar", "Salah"];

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
    let labels = labels(identifier, item.kind.choices(), LABELS.len())?;
    let right = if item.questions == 1 {
        item.kind.answers().unwrap_or(2)
    } else {
        item.questions
    };
    if right >= labels.len() {
        return Err(format!("{identifier}: {right} right answers of {}", labels.len()).into());
    }
    let sets: Vec<usize> = (0..1 << labels.len())
        .filter(|set: &usize| set.count_ones() as usize == right)
        .collect();
    let set = sets[in_turn(number, item, sets.len())];
    let correct = labels
        .iter()
        .enumerate()
        .filter(|(place, _)| set >> place & 1 == 1)
        .map(|(_, label)| label.to_string())
        .collect();
    let response = Response::new("multiple", "identifier", correct);
    let (most, prompt, response) = if item.questions == 1 {
        let prompt = "Pilih semua jawaban yang benar. Jawaban benar lebih dari satu.".to_owned();
        let response = match item.kind.answers() {
            Some(_) => response.each(RESPONSE, scoring),
            None => response,
        };
        (0, prompt, response)
    } else {
        let prompt = format!("Pilih {} jawaban yang benar.", in_words(right));
        (right, prompt, response.each(RESPONSE, scoring))
    };
    let options = labels
        .iter()
        .map(|&label| option(label, format!("Pernyataan {label}")));
    let tag = format!(
        r#"qti-choice-interaction response-identifier="RESPONSE" max-choices="{most}" class="qti-labels-upper-alpha""#
    );
    Ok(Question {
        processing: response.mapping.is_some().then(map_response),
        responses: vec![response],
        body: vec![interaction(tag, prompt, options)],
    })
}

/// Which of `count` keys `item` has, whose first question is the `number`-th
/// of the test: each in turn from one item of its kind to the next, and one
/// further each time all have come, so that the items of a section have as
/// many of them as they can.
fn in_turn(number: usize, item: &Item<'_>, count: usize) -> usize {
    let before = (number - 1) / item.round;
    (before + before / count) % count
}

/// A table of [`STATEMENTS`] statements, each answered with one of the
/// [`COLUMNS`], each way to answer them all correct in turn from one item to
/// the next, so that one statement tells nothing of the others.
pub(super) fn table(identifier: &str, number: usize, item: &Item<'_>) -> Result<Question> {
    if item.kind.choices() != Some(COLUMNS.len()) {
        return Err(format!(
            "{identifier}: the writer writes a table of {} columns",
            COLUMNS.len()
        )
        .into());
    }
    let columns = in_turn(number, item, 1 << STATEMENTS);
    let right = (0..STATEMENTS).map(|row| {
        let column = COLUMNS[columns >> row & 1].to_uppercase();
        format!("P{} {column}", row + 1)
    });
    let rows = (1..=STATEMENTS).map(|row| (format!("P{row}"), format!("Pernyataan {row}")));
    let columns = COLUMNS.map(|column| (column.to_uppercase(), column.to_owned()));
    let prompt = "Tentukan Benar atau Salah untuk setiap pernyataan.";
    Ok(Question {
        responses: vec![Response::new("multiple", "directedPair", right.collect())],
        body: vec![match_table(prompt, rows.collect(), columns.to_vec())],
        processing: None,
    })
}

/// The match interaction with `prompt` in which each of `rows` is given one
/// of `columns`, each of these by its identifier and its text.
fn match_table(
    prompt: &str,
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
pub(super) fn text_entry(index: usize) -> Question {
    Question {
        responses: vec![Response::new(
            "single",
            "integer",
            vec![(index + 1).to_string()],
        )],
        body: vec![
            line("p", "Isi rumpang dengan sebuah bilangan bulat."),
            line(
                "p",
                r#"Jawaban: <qti-text-entry-interaction response-identifier="RESPONSE" expected-length="4"/>"#,
            ),
        ],
        processing: None,
    }
}

/// `number` as Indonesian writes it in a text: in letters where that takes
/// one word, and in digits otherwise (EYD V, Angka dan Bilangan, 2).
fn in_words(number: usize) -> Cow<'static, str> {
    const WORDS: [&str; 11] = [
        "satu", "dua", "tiga", "empat", "lima", "enam", "tujuh", "delapan", "sembilan", "sepuluh",
        "sebelas",
    ];
    let word = match number {
        100 => Some(&"seratus"),
        _ => number.checked_sub(1).and_then(|place| WORDS.get(place)),
    };
    word.map_or_else(|| number.to_string().into(), |word| (*word).into())
}

/// What a text of `kind` is to be: what it does with what stands before it,
/// and how long it is.
fn written_task(kind: &QuestionKind) -> String {
    let task = match kind.material {
        Some(Material::TwoWords) => {
            "Tulis satu kalimat tentang gambar itu yang memakai kedua kata itu"
        }
        Some(Material::PromptingSentence) => {
            "Kembangkan kalimat dan gambar itu menjadi sebuah tulisan"
        }
        Some(_) => "Tulis jawaban Anda",
        None if kind.figure => "Jelaskan apa yang ditunjukkan gambar itu",
        None if kind.recording().is_some() => "Ringkas apa yang Anda dengar",
        None => "Ringkas teks itu dalam satu kalimat",
    };
    let least = kind.least_words.map(NonZeroUsize::get);
    let words = match (least, kind.word_limit) {
        (Some(least), Some(most)) => format!(" dengan {least} sampai {most} kata"),
        (Some(least), None) => format!(" dengan paling sedikit {} kata", in_words(least)),
        (None, Some(most)) => format!(" dengan paling banyak {} kata", in_words(most.get())),
        (None, None) => String::new(),
    };
    format!("{task}{words}.")
}

/// The box in which a text is written that `prompt` asks for: its words
/// counted, and its text kept in it, where `kind` says so.
pub(super) fn text_box(kind: &QuestionKind, prompt: &str) -> Element {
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
pub(super) fn extended_text(kind: &QuestionKind) -> Question {
    let mut body = answered_to(kind);
    body.push(text_box(kind, &written_task(kind)));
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

/// The gap of `response`, whose correct answer is the first of `answers` and
/// which gives as much for each other, as wide as `letters`, with
/// `attributes` of its own, and its response.
pub(super) fn typed_gap(
    response: String,
    answers: &[&str],
    letters: usize,
    attributes: &str,
    scoring: &Scoring,
) -> (String, Response) {
    let gap = format!(
        r#"<qti-text-entry-interaction response-identifier="{response}" expected-length="{letters}"{attributes}/>"#
    );
    let answers: Vec<String> = answers.iter().map(ToString::to_string).collect();
    let correct = answers[..1].to_vec();
    let declared = Response::new("single", "string", answers).each(response, scoring);
    (
        gap,
        Response {
            correct,
            ..declared
        },
    )
}

/// A paragraph in which the second half of each second word is missing
/// after its first sentence, a gap for each question of `item`, with a dash
/// for each missing letter.
pub(super) fn complete_words(
    identifier: &str,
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
            r#" data-length-hint="dashes" aria-label="{}, kata {} dari {}""#,
            begun,
            place + 1,
            words.len(),
        );
        let (gap, response) = typed_gap(
            format!("G{}", place + 1),
            &[missing],
            letters,
            &attributes,
            scoring,
        );
        paragraph.push_str(before);
        paragraph.push_str(&gap);
        responses.push(response);
    }
    let prompt = line("p", "Ketik huruf yang hilang dari setiap kata.");
    Ok(Question {
        processing: Some(sum_of(&responses, 1.0)),
        responses,
        body: vec![prompt, english(paragraph + end)],
    })
}

/// A paragraph of the English `text`.
pub(super) fn english(text: impl Display) -> Element {
    line(r#"p xml:lang="en""#, text)
}

/// Notes, or questions, with a numbered gap for each question of `item`, each
/// filled with words or a number within the kind's limit.
pub(super) fn complete_text(
    identifier: &str,
    item: &Item<'_>,
    scoring: &Scoring,
) -> Result<Question> {
    let written = match item.kind.material {
        Some(Material::Question) => &QUESTIONS[..],
        _ => &NOTES[..],
    };
    let lines_of = written.get(..item.questions);
    let gapped = lines_of
        .ok_or_else(|| format!("{identifier}: the writer's text has {} gaps", written.len()))?;
    let limit = item
        .kind
        .word_limit
        .ok_or_else(|| format!("{identifier}: no limit of words"))?;
    let mut lines = Vec::new();
    let mut responses = Vec::new();
    for ((before, answers, after), number) in gapped.iter().zip(1..) {
        let attributes = format!(r#" aria-label="Rumpang {number}""#);
        let (gap, response) = typed_gap(format!("G{number}"), answers, 15, &attributes, scoring);
        let space = if ["", "."].contains(after) { "" } else { " " };
        lines.push(line(
            "li",
            format!("{before} <strong>({number})</strong> {gap}{space}{after}"),
        ));
        responses.push(response);
    }
    let prompt = format!(
        "Isi setiap rumpang. Setiap jawaban paling banyak {} kata dan/atau satu bilangan.",
        in_words(limit.get())
    );
    let figure = item.kind.figure.then(figure_shown);
    let text = [line("p", prompt), element(r#"ul xml:lang="en""#, lines)];
    Ok(Question {
        processing: Some(sum_of(&responses, 1.0)),
        responses,
        body: figure.into_iter().chain(text).collect(),
    })
}

/// A table with a row for each question of `item`, each given an entry of
/// one list, whose entries are its columns.
pub(super) fn matching(identifier: &str, item: &Item<'_>, scoring: &Scoring) -> Result<Question> {
    let list = labels(identifier, item.kind.choices(), LABELS.len())?;
    let rows = (1..=item.questions).map(|row| (format!("P{row}"), format!("Butir {row}")));
    let columns = list
        .iter()
        .map(|label| (label.to_string(), format!("Jawaban {label}")));
    let prompt = "Pilih satu jawaban dari daftar untuk setiap butir.";
    let table = match_table(prompt, rows.collect(), columns.collect());
    let figure = item.kind.figure.then(figure_shown);
    let right = matched(item, list.len(), |place, entry| format!("P{place} {entry}"));
    Ok(Question {
        responses: vec![Response::new("multiple", "directedPair", right).each(RESPONSE, scoring)],
        body: figure.into_iter().chain([table]).collect(),
        processing: Some(map_response()),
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

/// The interaction with `prompt` in which `words`, each by its identifier
/// and its text, are moved into the gaps of `text`, each into one.
pub(super) fn gap_match(
    prompt: &str,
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

/// A list of more entries than `item` has questions, one of which is moved
/// into the gap of each.
pub(super) fn matching_gaps(
    identifier: &str,
    item: &Item<'_>,
    scoring: &Scoring,
) -> Result<Question> {
    let list = labels(identifier, item.kind.choices(), LABELS.len())?;
    if list.len() <= item.questions {
        return Err(format!("{identifier}: no more entries to move than gaps").into());
    }
    let entries = list
        .iter()
        .map(|label| (label.to_string(), format!("Jawaban {label}")));
    let gaps = (1..=item.questions).map(|place| {
        line(
            "p",
            format!(r#"Butir {place} <qti-gap identifier="P{place}"/>"#),
        )
    });
    let prompt = "Pindahkan jawaban yang tepat ke setiap butir. Tidak semua jawaban terpakai.";
    let figure = item.kind.figure.then(figure_shown);
    let right = matched(item, list.len(), |place, entry| format!("{entry} P{place}"));
    Ok(Question {
        responses: vec![Response::new("multiple", "directedPair", right).each(RESPONSE, scoring)],
        body: figure
            .into_iter()
            .chain([gap_match(prompt, entries, gaps)])
            .collect(),
        processing: Some(map_response()),
    })
}

/// The order in which the words of [`REPLY_WORDS`] stand to be moved.
const SHOWN_WORDS: [usize; REPLY_WORDS.len()] = [4, 2, 5, 0, 3, 1];

/// A first speaker's sentence and a reply with gaps, into which its words
/// are moved; one of them belongs nowhere. Right only where every gap is.
pub(super) fn build_sentence(identifier: &str, kind: &QuestionKind) -> Result<Question> {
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
    let prompt = "Pindahkan kata-kata ke dalam jawaban. Satu kata tidak terpakai.";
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
pub(super) fn wrong_part(index: usize) -> Question {
    let wrong = index % WRONG_PARTS.len();
    let (parts, end) = &WRONG_PARTS[wrong];
    let marked = parts.iter().zip(LABELS).map(|((before, part), label)| {
        format!(
            r#"{before}<qti-hottext identifier="{label}"><span class="qti-underline">{part}</span> ({label})</qti-hottext>"#
        )
    });
    let sentence = marked.collect::<String>() + end;
    let right = vec![LABELS[wrong].to_string()];
    Question {
        responses: vec![Response::new("single", "identifier", right)],
        body: vec![hottext(1, "Pilih bagian kalimat yang salah.", sentence)],
        processing: None,
    }
}

/// The interaction with `prompt` in which `most` parts of the English `text`
/// can be marked, or any number where it is 0.
pub(super) fn hottext(most: usize, prompt: &str, text: String) -> Element {
    let tag =
        format!(r#"qti-hottext-interaction response-identifier="RESPONSE" max-choices="{most}""#);
    interaction(tag, prompt, [english(text)])
}

/// An answer spoken into the microphone, prepared and recorded for the kind's
/// seconds, which a marker scores. The player starts the preparation once the
/// recording that asks for the answer has been heard.
pub(super) fn spoken_answer(identifier: &str, kind: &QuestionKind) -> Result<Question> {
    let seconds = kind
        .response_seconds
        .ok_or_else(|| format!("{identifier}: no seconds of its answer"))?;
    // A module's location is a path from the package's root, as
    // interpretation INT-026 of the conformance suite reads it.
    let module = r#"qti-interaction-module id="recording" primary-path="modules/recording""#;
    let lets = [
        (kind.begin_early, r#" data-begin-early="true""#),
        (kind.playback, r#" data-playback="true""#),
    ];
    let lets = lets.map(|(is_let, attribute)| if is_let { attribute } else { "" });
    let tag = format!(
        r#"qti-portable-custom-interaction response-identifier="RESPONSE" module="recording" custom-interaction-type-identifier="{RECORDING}" data-preparation-seconds="{}" data-response-seconds="{seconds}"{}"#,
        kind.preparation_seconds,
        lets.concat()
    );
    let held = [
        element("qti-interaction-modules", [empty(module)]),
        empty("qti-interaction-markup"),
    ];
    let mut body = answered_to(kind);
    body.push(interaction(tag, "Jawab dengan berbicara.", held));
    Ok(Question {
        responses: vec![Response::new("single", "file", Vec::new())],
        body,
        processing: None,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use serde_json::{Value, json};

    use crate::test_material::{changed, cited, scores_of, written_file};

    /// The item of 50 questions of `kind` whose first is the `first`-th,
    /// which names that number in its title alone.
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
        let item = written_file(&format, &format!("items/listening1-{first}.xml"));
        // programmes/coverage#Question met by a choice of subjects
        assert_eq!(item.matches("nomor").count(), 1, "{item}");
        item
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
                json!({ "interaction": "choice", "sentence": "blank", "text": "ko", "choices": 4 }),
                "01",
                vec!["저는 매일 아침에 차를 ____."],
            ),
            (
                json!({ "interaction": "choice", "options": "heard", "choices": 3 }),
                "01",
                vec![r#"<qti-simple-choice identifier="C">C</qti-simple-choice>"#],
            ),
            (
                json!({ "interaction": "choice", "options": ["True", "False", "Not given"] }),
                "01",
                vec![
                    r#"<p xml:lang="en">The library keeps its shelves tidy.</p>"#,
                    r#"<qti-simple-choice identifier="C">Not given</qti-simple-choice>"#,
                ],
            ),
            (
                json!({ "interaction": "choice", "options": ["Yes", "No", "Not given"] }),
                "05",
                vec![r#"<p xml:lang="en">A family may keep its books for a month.</p>"#],
            ),
            (
                json!({ "interaction": "choice", "figure": true, "choices": 4 }),
                "01",
                vec!["Pilih kalimat yang sesuai dengan gambar."],
            ),
            (
                json!({ "interaction": "choice", "figure": true, "options": "figures", "choices": 5 }),
                "01",
                vec![
                    "Pilih bentuk yang melanjutkan deret.",
                    r#"src="../images/hexagon.svg""#,
                ],
            ),
            (
                json!({ "interaction": "choice", "text": "ja", "furigana": true, "directions": "en", "choices": 4 }),
                "03",
                vec![
                    r#"<p xml:lang="ja">これは わたしの <ruby>本<rt>ほん</rt></ruby>です。</p>"#,
                    r#"<qti-prompt><span data-catalog-idref="directions" xml:lang="en">Choose the right answer.</span></qti-prompt>"#,
                    r#"<qti-catalog id="directions">"#,
                    r#"<qti-card support="keyword-translation">"#,
                    "<qti-html-content>Pilih jawaban yang benar.</qti-html-content>",
                ],
            ),
            (
                json!({ "interaction": "choice", "together": 2, "choices": 3, "options": "figures", "recording": true, "directions": "en" }),
                "01",
                vec![
                    r#"alt="Segitiga""#,
                    r#"<qti-prompt>(2) <span data-catalog-idref="directions" "#,
                ],
            ),
            (
                json!({ "interaction": "multipleChoice", "choices": 4 }),
                "01",
                vec![r#"max-choices="0""#],
            ),
            (
                json!({ "interaction": "multipleChoice", "together": 2, "choices": 5 }),
                "03",
                vec![
                    r#"max-choices="2""#,
                    "<qti-prompt>Pilih dua jawaban yang benar.",
                ],
            ),
        ] {
            assert_shown(&kind, first, &shown);
        }
    }

    #[test]
    fn a_gap_takes_the_words_of_the_passage_and_each_form_that_is_as_right() {
        // programmes/coverage#Number typed as a word
        let kind = json!({ "interaction": "completeText", "together": 5, "wordLimit": 2 });
        let typed = |words: [&str; 5]| {
            let gaps = words.iter().zip(1..);
            let typed =
                gaps.map(|(word, gap)| (format!("G{gap}"), json!({ "base": { "string": word } })));
            Value::from_iter(typed)
        };
        let scores = scores_of(
            &item_of(&kind, "01"),
            &[
                typed(["eight", "garden", "three", "two weeks", "Saturday mornings"]),
                typed(["8", "Garden", "3", "2 weeks", "Saturday"]),
                typed(["nine", "yard", "thirty", "weeks", "Sunday"]),
            ],
        );
        assert_eq!(scores, [5.0, 5.0, 0.0]);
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
                    r#"match-max="1">Butir 5</qti-simple-associable-choice>"#,
                    r#"identifier="G" match-max="5">Jawaban G<"#,
                ],
            ),
            (
                json!({ "interaction": "matchingGaps", "together": 5, "choices": 7, "figure": true }),
                "01",
                vec![
                    r#"src="../images/figure.svg""#,
                    r#"<qti-gap-text identifier="G" match-max="1">Jawaban G<"#,
                    r#"Butir 5 <qti-gap identifier="P5"/>"#,
                ],
            ),
            (
                json!({ "interaction": "completeWords", "together": 10 }),
                "11",
                vec![
                    r#"title="Soal nomor 11 sampai 20""#,
                    r#"give bi<qti-text-entry-interaction response-identifier="G5" expected-length="3" data-length-hint="dashes" aria-label="bi, kata 5 dari 10"/> a sa<"#,
                ],
            ),
            (
                json!({ "interaction": "completeText", "together": 5, "wordLimit": 2 }),
                "06",
                vec![
                    "Setiap jawaban paling banyak dua kata dan/atau satu bilangan.",
                    r#"<strong>(2)</strong> <qti-text-entry-interaction response-identifier="G2" expected-length="15" aria-label="Rumpang 2"/>."#,
                ],
            ),
            (
                json!({ "interaction": "completeText", "material": "question", "together": 2, "wordLimit": 2, "figure": true }),
                "01",
                vec![
                    r#"src="../images/figure.svg""#,
                    r#"mended? <strong>(2)</strong> <qti-text-entry-interaction response-identifier="G2" expected-length="15" aria-label="Rumpang 2"/></li>"#,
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
                    "preparationSeconds": 3, "responseSeconds": 25,
                    "beginEarly": true, "playback": true,
                }),
                "01",
                vec![
                    r#"max-plays="2""#,
                    "Which do you prefer?",
                    r#"data-preparation-seconds="3" data-response-seconds="25" data-begin-early="true" data-playback="true">"#,
                ],
            ),
        ] {
            assert_shown(&kind, first, &shown);
        }
    }

    #[test]
    fn a_written_task_says_what_to_write_and_how_much() {
        // programmes/coverage#Length of a written answer
        for (members, task) in [
            (
                json!({ "figure": true, "leastWords": 150 }),
                "Jelaskan apa yang ditunjukkan gambar itu dengan paling sedikit 150 kata.",
            ),
            (
                json!({ "material": "posts", "leastWords": 100 }),
                "Tulis jawaban Anda dengan paling sedikit seratus kata.",
            ),
            (
                json!({ "leastWords": 5, "wordLimit": 75 }),
                "Ringkas teks itu dalam satu kalimat dengan 5 sampai 75 kata.",
            ),
            (
                json!({ "recording": true, "wordLimit": 70 }),
                "Ringkas apa yang Anda dengar dengan paling banyak 70 kata.",
            ),
            (
                json!({ "material": "twoWords", "figure": true }),
                "Tulis satu kalimat tentang gambar itu yang memakai kedua kata itu.",
            ),
        ] {
            let mut kind = json!({ "interaction": "extendedText" });
            for (name, value) in members.as_object().expect("members") {
                kind[name] = value.clone();
            }
            assert_shown(&kind, "01", &[&format!("<qti-prompt>{task}<")]);
        }
    }

    #[test]
    fn a_right_answer_tells_nothing_of_the_others_of_its_question() {
        // programmes/coverage#Questions of several right answers
        let several =
            |choices: usize| json!({ "interaction": "multipleChoice", "choices": choices });
        let table = json!({ "interaction": "match", "choices": 2 });
        let one = json!({ "interaction": "choice", "choices": 5 });
        for (kinds, pairs) in [
            (json!([several(4), table]), 6),
            (json!([several(5), table, one]), 10),
        ] {
            let step = kinds.as_array().expect("the kinds").len();
            let format = changed(json!({ "/parts/0/sections/0/questionKinds": cited(kinds) }));
            let keys = |first: usize| -> BTreeSet<String> {
                (first..=50)
                    .step_by(step)
                    .map(|number| {
                        let item =
                            written_file(&format, &format!("items/listening1-{number:02}.xml"));
                        let (_, key) = item.split_once("<qti-correct-response>").expect("a key");
                        let (key, _) = key.split_once("</qti-correct-response>").expect("its end");
                        key.to_owned()
                    })
                    .collect()
            };
            assert_eq!(keys(1).len(), pairs, "each two of the options");
            assert_eq!(keys(2).len(), 8, "each row right or wrong");
        }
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
