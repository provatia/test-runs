//! The kinds of question of an item: what each declares and shows, its
//! correct response, and which rules score it.

use std::ops::Range;

use quick_xml::escape::escape;
use serde_json::{Map, Value, json};

use super::media::OPTION_FIGURES;
use super::scoring_rules::{map_response, match_all_correct, sum_of};
use super::texts::{
    FIRST_SPEAKER, INCOMPLETE_WORDS, NOTES, REPLY, REPLY_WORDS, WRONG_PARTS, figure_shown, letter,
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
    pub(super) body: Vec<String>,
    pub(super) processing: Option<Vec<String>>,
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
        let points = scoring.correct.unwrap_or(1.0);
        let other = scoring.incorrect.unwrap_or_default();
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
/// `item` holds. One alone is scored by the mapping of the weights or of the
/// points of a correct and an incorrect answer, and one of several by the
/// points of a correct one.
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
        body: question_text(kind),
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
        question.body.extend(options(
            &response,
            &choice_prompt(number, kind, is_blank),
            labels,
            kind,
        ));
    }
    question.processing = Some(if item.questions == 1 {
        map_response()
    } else {
        sum_of(&question.responses, scoring.correct.unwrap_or(1.0))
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
    let choices = match &kind.options {
        Some(Options::Words(words)) => Some(words.len()),
        _ => kind.choices,
    };
    let choices = choices.ok_or_else(|| format!("{identifier}: no number of choices"))?;
    let most = match kind.options {
        Some(Options::Form(OptionForm::Figures)) => OPTION_FIGURES.len(),
        _ => LABELS.len(),
    };
    Ok(LABELS
        .get(..choices)
        .filter(|_| choices <= most)
        .ok_or_else(|| format!("{identifier}: more than {most} choices"))?)
}

/// The points of the options `labels`, of which `best` is the best, and of
/// any other response.
fn choice_points(
    identifier: &str,
    labels: &[char],
    best: usize,
    scoring: &Scoring,
) -> Result<Mapping> {
    let (entries, other) = match (&scoring.weights, scoring.correct) {
        (Some(weights), _) if weights.len() == labels.len() => {
            let entries = weights
                .iter()
                .enumerate()
                .map(|(offset, points)| (labels[(best + offset) % labels.len()], *points));
            let entries = entries.map(|(label, points)| (label.to_string(), points));
            (entries.collect(), 0.0)
        }
        (Some(weights), _) => {
            return Err(format!(
                "{identifier}: {} weights for {} choices",
                weights.len(),
                labels.len()
            )
            .into());
        }
        (None, Some(correct)) => (
            vec![(labels[best].to_string(), correct)],
            scoring.incorrect.unwrap_or_default(),
        ),
        (None, None) => return Err(format!("{identifier}: no scoring").into()),
    };
    Ok(Mapping {
        entries,
        other,
        from_zero: false,
    })
}

/// What stands above the options of a question of `kind`: its figure, and
/// its sentence.
fn question_text(kind: &QuestionKind) -> Vec<String> {
    let mut lines = Vec::new();
    if kind.figure {
        lines.push(figure_shown());
    }
    if kind.text.is_some() || kind.sentence.is_some() {
        lines.extend(sentence(kind.text, kind.sentence, kind.furigana));
    }
    lines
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

/// The choice interaction of `response` with `prompt` and an option for
/// each of `labels`: lettered words, the figures of the options, the
/// letters alone where they are heard, or the words of the sheet.
fn options(response: &str, prompt: &str, labels: &[char], kind: &QuestionKind) -> Vec<String> {
    let lettered = match &kind.options {
        None | Some(Options::Form(OptionForm::Figures)) => r#" class="qti-labels-upper-alpha""#,
        Some(Options::Form(OptionForm::Heard) | Options::Words(_)) => "",
    };
    let mut lines = vec![
        format!(
            r#"    <qti-choice-interaction response-identifier="{response}" max-choices="1"{lettered}>"#
        ),
        format!("      <qti-prompt>{prompt}</qti-prompt>"),
    ];
    lines.extend(labels.iter().enumerate().map(|(place, label)| {
        let option = match &kind.options {
            None => format!("Jawaban {label}"),
            Some(Options::Form(OptionForm::Heard)) => label.to_string(),
            Some(Options::Form(OptionForm::Figures)) => {
                let (path, name, _) = OPTION_FIGURES[place];
                format!(r#"<img src="../{path}" alt="{name}" width="80" height="80"/>"#)
            }
            Some(Options::Words(words)) => escape(&words[place]).into_owned(),
        };
        format!(r#"      <qti-simple-choice identifier="{label}">{option}</qti-simple-choice>"#)
    }));
    lines.push("    </qti-choice-interaction>".to_owned());
    lines
}

/// The catalogs that translate the English directions of each of the
/// questions `numbers` into Indonesian, for a candidate whose PNP document
/// asks for keyword translation into it.
pub(super) fn translated_directions(numbers: Range<usize>) -> Vec<String> {
    let mut lines = vec!["  <qti-catalog-info>".to_owned()];
    for number in numbers {
        lines.extend([
            format!(r#"    <qti-catalog id="directions-{number}">"#),
            r#"      <qti-card support="keyword-translation">"#.to_owned(),
            r#"        <qti-card-entry xml:lang="id">"#.to_owned(),
            format!(
                "          <qti-html-content>Soal nomor {number}: pilih jawaban yang benar.</qti-html-content>"
            ),
            "        </qti-card-entry>".to_owned(),
            "      </qti-card>".to_owned(),
            "    </qti-catalog>".to_owned(),
        ]);
    }
    lines.push("  </qti-catalog-info>".to_owned());
    lines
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
    let choices = item.kind.choices.unwrap_or(MULTIPLE_CHOICES);
    let right = if item.questions == 1 {
        item.kind.answers.unwrap_or(2)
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
        let response = match item.kind.answers {
            Some(_) => response.each(RESPONSE, scoring),
            None => response,
        };
        (0, asks, response)
    } else {
        let asks = format!("pilih {right} jawaban yang benar.");
        (right, asks, response.each(RESPONSE, scoring))
    };
    let mut body = vec![
        format!(
            r#"    <qti-choice-interaction response-identifier="RESPONSE" max-choices="{most}" class="qti-labels-upper-alpha">"#
        ),
        format!(
            "      <qti-prompt>{}: {asks}</qti-prompt>",
            named(number, item.questions)
        ),
    ];
    body.extend(labels.iter().map(|label| {
        format!(r#"      <qti-simple-choice identifier="{label}">Pernyataan {label}</qti-simple-choice>"#)
    }));
    body.push("    </qti-choice-interaction>".to_owned());
    Ok(Question {
        processing: response.mapping.is_some().then(map_response),
        responses: vec![response],
        body,
    })
}

/// A table of [`STATEMENTS`] statements, each answered with one of the
/// [`COLUMNS`], each way to answer them all correct in turn from one item to
/// the next, so that one statement tells nothing of the others.
pub(super) fn table(identifier: &str, number: usize, kind: &QuestionKind) -> Result<Question> {
    if kind.choices != Some(COLUMNS.len()) {
        return Err(format!(
            "{identifier}: the writer writes a table of {} columns",
            COLUMNS.len()
        )
        .into());
    }
    let columns = in_turn(number, 1 << STATEMENTS);
    let mut body = vec![
        format!(
            r#"    <qti-match-interaction response-identifier="RESPONSE" max-associations="{STATEMENTS}">"#
        ),
        format!(
            "      <qti-prompt>Soal nomor {number}: tentukan Benar atau Salah untuk setiap pernyataan.</qti-prompt>"
        ),
        "      <qti-simple-match-set>".to_owned(),
    ];
    body.extend((1..=STATEMENTS).map(|statement| {
        format!(
            r#"        <qti-simple-associable-choice identifier="P{statement}" match-max="1">Pernyataan {statement}</qti-simple-associable-choice>"#
        )
    }));
    body.extend([
        "      </qti-simple-match-set>".to_owned(),
        "      <qti-simple-match-set>".to_owned(),
    ]);
    body.extend(COLUMNS.iter().map(|column| {
        format!(
            r#"        <qti-simple-associable-choice identifier="{}" match-max="{STATEMENTS}">{column}</qti-simple-associable-choice>"#,
            column.to_uppercase()
        )
    }));
    body.extend([
        "      </qti-simple-match-set>".to_owned(),
        "    </qti-match-interaction>".to_owned(),
    ]);
    Ok(Question {
        responses: vec![Response::new(
            "multiple",
            "directedPair",
            (0..STATEMENTS)
                .map(|row| {
                    format!(
                        "P{} {}",
                        row + 1,
                        COLUMNS[columns >> row & 1].to_uppercase()
                    )
                })
                .collect(),
        )],
        body,
        processing: None,
    })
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
            format!("    <p>Soal nomor {number}: isi rumpang dengan sebuah bilangan bulat.</p>"),
            r#"    <p>Jawaban: <qti-text-entry-interaction response-identifier="RESPONSE" expected-length="4"/></p>"#.to_owned(),
        ],
        processing: None,
    }
}

/// The box in which a text is written that `prompt` asks for: its words
/// counted, and its text kept in it, where `kind` says so.
pub(super) fn text_box(kind: &QuestionKind, prompt: &str) -> [String; 3] {
    let counter = match kind.counter {
        Some(Counter::Words) => r#" class="qti-counter-up" data-counter-unit="words""#,
        None => "",
    };
    let clipboard = match kind.clipboard {
        Some(Clipboard::Interaction) => r#" data-clipboard="interaction""#,
        None => "",
    };
    [
        format!(
            r#"    <qti-extended-text-interaction response-identifier="RESPONSE"{counter}{clipboard}>"#
        ),
        format!("      <qti-prompt>{prompt}</qti-prompt>"),
        "    </qti-extended-text-interaction>".to_owned(),
    ]
}

/// A text written, which a marker scores.
pub(super) fn extended_text(number: usize, kind: &QuestionKind) -> Question {
    let mut body = answered_to(kind);
    let prompt = format!("Soal nomor {number}: tulis jawaban Anda.");
    body.extend(text_box(kind, &prompt));
    Question {
        responses: vec![Response::new("single", "string", Vec::new())],
        body,
        processing: None,
    }
}

/// What a written or spoken answer of `kind` answers to: its material and
/// its figure.
fn answered_to(kind: &QuestionKind) -> Vec<String> {
    let mut lines = kind.material.map_or_else(Vec::new, material);
    if kind.figure {
        lines.push(figure_shown());
    }
    lines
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
    Ok(Question {
        processing: Some(sum_of(&responses, 1.0)),
        responses,
        body: vec![
            format!(
                "    <p>{}: ketik huruf yang hilang dari setiap kata.</p>",
                named(number, item.questions)
            ),
            format!(r#"    <p xml:lang="en">{paragraph}{end}</p>"#),
        ],
    })
}

/// Notes with a numbered gap for each question of `item`, each filled with
/// words or a number within the kind's limit.
pub(super) fn complete_text(
    identifier: &str,
    number: usize,
    item: &Item<'_>,
    scoring: &Scoring,
) -> Result<Question> {
    let lines = NOTES
        .get(..item.questions)
        .ok_or_else(|| format!("{identifier}: the writer's notes have {} gaps", NOTES.len()))?;
    let limit = item
        .kind
        .word_limit
        .ok_or_else(|| format!("{identifier}: no limit of words"))?;
    let mut body = vec![
        format!(
            "    <p>{}: lengkapi catatan. Setiap jawaban paling banyak {limit} kata dan/atau satu bilangan.</p>",
            named(number, item.questions)
        ),
        r#"    <ul xml:lang="en">"#.to_owned(),
    ];
    let mut responses = Vec::new();
    for (place, (before, answer, after)) in lines.iter().enumerate() {
        let number = number + place;
        let attributes = format!(r#" aria-label="Soal nomor {number}""#);
        let (gap, response) =
            typed_gap(format!("G{}", place + 1), answer, 15, &attributes, scoring);
        let space = if *after == "." { "" } else { " " };
        body.push(format!(
            "      <li>{before} <strong>({number})</strong> {gap}{space}{after}</li>"
        ));
        responses.push(response);
    }
    body.push("    </ul>".to_owned());
    Ok(Question {
        processing: Some(sum_of(&responses, 1.0)),
        responses,
        body,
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

/// The entries of the list of the kind of `item`, at most as many as there
/// are [`LABELS`].
fn list_of(identifier: &str, item: &Item<'_>) -> Result<&'static [char]> {
    let choices = item.kind.choices;
    let choices = choices.ok_or_else(|| format!("{identifier}: no number of choices"))?;
    Ok(LABELS
        .get(..choices)
        .ok_or_else(|| format!("{identifier}: more than {} choices", LABELS.len()))?)
}

/// A table with a row for each question of `item`, each given an entry of
/// one list, whose entries are its columns.
pub(super) fn matching(
    identifier: &str,
    number: usize,
    item: &Item<'_>,
    scoring: &Scoring,
) -> Result<Question> {
    let list = list_of(identifier, item)?;
    let mut body = Vec::new();
    if item.kind.figure {
        body.push(figure_shown());
    }
    body.extend([
        format!(
            r#"    <qti-match-interaction response-identifier="RESPONSE" max-associations="{}">"#,
            item.questions
        ),
        format!(
            "      <qti-prompt>{}: pilih satu jawaban dari daftar untuk setiap butir.</qti-prompt>",
            named(number, item.questions)
        ),
        "      <qti-simple-match-set>".to_owned(),
    ]);
    body.extend((0..item.questions).map(|place| {
        format!(
            r#"        <qti-simple-associable-choice identifier="P{}" match-max="1">Butir {}</qti-simple-associable-choice>"#,
            place + 1,
            number + place
        )
    }));
    body.extend([
        "      </qti-simple-match-set>".to_owned(),
        "      <qti-simple-match-set>".to_owned(),
    ]);
    body.extend(list.iter().map(|label| {
        format!(
            r#"        <qti-simple-associable-choice identifier="{label}" match-max="{}">Jawaban {label}</qti-simple-associable-choice>"#,
            item.questions
        )
    }));
    body.extend([
        "      </qti-simple-match-set>".to_owned(),
        "    </qti-match-interaction>".to_owned(),
    ]);
    let right = matched(item, list.len(), |place, entry| format!("P{place} {entry}"));
    Ok(Question {
        responses: vec![Response::new("multiple", "directedPair", right).each(RESPONSE, scoring)],
        body,
        processing: Some(map_response()),
    })
}

/// A list of headings, more than the questions of `item`, each of which
/// asks for the heading of one paragraph of the passage.
pub(super) fn headings(
    identifier: &str,
    number: usize,
    item: &Item<'_>,
    scoring: &Scoring,
) -> Result<Question> {
    let list = list_of(identifier, item)?;
    if list.len() <= item.questions {
        return Err(format!("{identifier}: no more headings than paragraphs").into());
    }
    let mut body = vec![
        r#"    <qti-gap-match-interaction response-identifier="RESPONSE" max-associations="0">"#
            .to_owned(),
        format!(
            "      <qti-prompt>{}: pindahkan judul yang tepat ke setiap paragraf. Beberapa judul tidak terpakai.</qti-prompt>",
            named(number, item.questions)
        ),
    ];
    body.extend(list.iter().map(|label| {
        format!(
            r#"      <qti-gap-text identifier="{label}" match-max="1">Judul {label}</qti-gap-text>"#
        )
    }));
    body.extend((0..item.questions).map(|place| {
        format!(
            r#"      <p><strong>({})</strong> Paragraf {} <qti-gap identifier="P{}"/></p>"#,
            number + place,
            letter(place),
            place + 1
        )
    }));
    body.push("    </qti-gap-match-interaction>".to_owned());
    let right = matched(item, list.len(), |place, entry| format!("{entry} P{place}"));
    Ok(Question {
        responses: vec![Response::new("multiple", "directedPair", right).each(RESPONSE, scoring)],
        body,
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
    if kind.choices != Some(REPLY_WORDS.len()) {
        return Err(format!(
            "{identifier}: the writer's reply has {} words to move",
            REPLY_WORDS.len()
        )
        .into());
    }
    let mut body = vec![
        format!(r#"    <p xml:lang="en">{FIRST_SPEAKER}</p>"#),
        r#"    <qti-gap-match-interaction response-identifier="RESPONSE" max-associations="0">"#
            .to_owned(),
        format!(
            "      <qti-prompt>Soal nomor {number}: pindahkan kata-kata ke dalam jawaban. Satu kata tidak terpakai.</qti-prompt>"
        ),
    ];
    body.extend(SHOWN_WORDS.iter().map(|&word| {
        format!(
            r#"      <qti-gap-text identifier="W{}" match-max="1"><span xml:lang="en">{}</span></qti-gap-text>"#,
            word + 1,
            REPLY_WORDS[word]
        )
    }));
    let mut gaps = 0;
    let reply: Vec<_> = REPLY
        .iter()
        .map(|word| {
            word.map_or_else(
                || {
                    gaps += 1;
                    format!(r#"<qti-gap identifier="G{gaps}"/>"#)
                },
                str::to_owned,
            )
        })
        .collect();
    body.extend([
        format!(r#"      <p xml:lang="en">{}</p>"#, reply.join(" ")),
        "    </qti-gap-match-interaction>".to_owned(),
    ]);
    let right = (1..=gaps).map(|gap| format!("W{gap} G{gap}")).collect();
    Ok(Question {
        responses: vec![Response::new("multiple", "directedPair", right)],
        body,
        processing: None,
    })
}

/// A sentence of four underlined parts, one of which is wrong: `A` in the
/// first item, `B` in the second, and so on round.
pub(super) fn wrong_part(number: usize, index: usize) -> Question {
    let wrong = index % WRONG_PARTS.len();
    let (parts, end) = &WRONG_PARTS[wrong];
    let sentence: Vec<_> = parts
        .iter()
        .zip(LABELS)
        .map(|((before, part), label)| {
            format!(
                r#"{before}<qti-hottext identifier="{label}"><span class="qti-underline">{part}</span> ({label})</qti-hottext>"#
            )
        })
        .collect();
    Question {
        responses: vec![Response::new(
            "single",
            "identifier",
            vec![LABELS[wrong].to_string()],
        )],
        body: vec![
            r#"    <qti-hottext-interaction response-identifier="RESPONSE" max-choices="1">"#
                .to_owned(),
            format!(
                "      <qti-prompt>Soal nomor {number}: pilih bagian kalimat yang salah.</qti-prompt>"
            ),
            format!(r#"      <p xml:lang="en">{}{end}</p>"#, sentence.concat()),
            "    </qti-hottext-interaction>".to_owned(),
        ],
        processing: None,
    }
}

/// The parts marked in the sentence of a question of correction, one of
/// which is wrong.
const MARKED_PARTS: usize = 2;

/// The corrections offered for the wrong part.
const CORRECTIONS: usize = 4;

/// A question of correction in two steps: the wrong one of the
/// [`MARKED_PARTS`] of a sentence, found as a hottext, `A` in the first
/// item, `B` in the second, and so on round, and its correction, one of
/// [`CORRECTIONS`], `B` in the first item and the next label round in each
/// after it; right only where both are, and scored as `scoring` says.
pub(super) fn correction(number: usize, index: usize, scoring: &Scoring) -> Question {
    let marked = &LABELS[..MARKED_PARTS];
    let corrections = &LABELS[..CORRECTIONS];
    let wrong = marked[index % MARKED_PARTS];
    let fix = corrections[(index + 1) % CORRECTIONS];
    let mut body = vec![
        r#"    <qti-hottext-interaction response-identifier="PART" max-choices="1">"#.to_owned(),
        format!(
            "      <qti-prompt>Soal nomor {number}: pilih bagian kalimat yang salah.</qti-prompt>"
        ),
        "      <p>".to_owned(),
    ];
    body.extend(marked.iter().map(|label| {
        format!(r#"        <qti-hottext identifier="{label}">Bagian {label}</qti-hottext>"#)
    }));
    body.extend([
        "      </p>".to_owned(),
        "    </qti-hottext-interaction>".to_owned(),
        r#"    <qti-choice-interaction response-identifier="RESPONSE" max-choices="1" class="qti-labels-upper-alpha">"#.to_owned(),
        "      <qti-prompt>Pilih perbaikannya.</qti-prompt>".to_owned(),
    ]);
    body.extend(corrections.iter().map(|label| {
        format!(
            r#"      <qti-simple-choice identifier="{label}">Perbaikan {label}</qti-simple-choice>"#
        )
    }));
    body.push("    </qti-choice-interaction>".to_owned());
    Question {
        responses: vec![
            Response::new("single", "identifier", vec![fix.to_string()]),
            Response {
                identifier: "PART".to_owned(),
                ..Response::new("single", "identifier", vec![wrong.to_string()])
            },
        ],
        body,
        processing: Some(match_all_correct(
            &["RESPONSE", "PART"],
            scoring.correct.unwrap_or(1.0),
            scoring.incorrect.unwrap_or_default(),
        )),
    }
}

/// The type identifier of the recording interaction the player ships.
const RECORDING_INTERACTION: &str = "urn:provatia:interaction:recording";

/// An answer to the item `name`, spoken into the microphone, prepared and
/// recorded for the kind's seconds, which a marker scores. The player starts
/// the preparation once the recording that asks for the answer has been
/// heard.
pub(super) fn spoken_answer(name: &str, kind: &QuestionKind) -> Question {
    let mut body = answered_to(kind);
    body.extend([
        format!(
            r#"    <qti-portable-custom-interaction response-identifier="RESPONSE" module="recording" custom-interaction-type-identifier="{RECORDING_INTERACTION}" data-preparation-seconds="{}" data-response-seconds="{}">"#,
            kind.preparation_seconds.unwrap_or_default(),
            kind.response_seconds.unwrap_or_default()
        ),
        format!("      <qti-prompt>{name}: jawab dengan berbicara.</qti-prompt>"),
        // A module's location is a path from the package's root, as
        // interpretation INT-026 of the conformance suite reads it.
        "      <qti-interaction-modules>".to_owned(),
        r#"        <qti-interaction-module id="recording" primary-path="modules/recording"/>"#
            .to_owned(),
        "      </qti-interaction-modules>".to_owned(),
        "      <qti-interaction-markup/>".to_owned(),
        "    </qti-portable-custom-interaction>".to_owned(),
    ]);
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

    use crate::format_sheet::FormatSheet;
    use crate::package::{TEST, files};
    use crate::test_material::{EXPLAINED_ALONE, files_error, programme, scores_of, written_file};

    #[test]
    fn options_score_their_weights_and_the_best_option_moves_from_item_to_item() {
        let mut format = programme().format;
        format["parts"][0]["sections"][0]["scoring"] =
            serde_json::json!({ "weights": [4, 3, 2, 1], "unanswered": 0 });
        let files = files(
            "toefl-itp",
            &FormatSheet::new(&format).expect("the sheet is read"),
        )
        .expect("the package is written");
        let second = String::from_utf8(files["items/listening1-02.xml"].clone()).expect("text");
        assert!(
            second.contains(
                r#"      <qti-map-entry map-key="B" mapped-value="4"/>
      <qti-map-entry map-key="C" mapped-value="3"/>
      <qti-map-entry map-key="D" mapped-value="2"/>
      <qti-map-entry map-key="A" mapped-value="1"/>"#
            ),
            "{second}"
        );
        assert!(
            second.contains(r#"max-choices="1" class="qti-labels-upper-alpha">"#),
            "the options are labelled A, B, and so on: {second}"
        );
        let first = String::from_utf8(files["items/reading1-01.xml"].clone()).expect("text");
        assert!(
            first.contains(
                r#"      <qti-value>A</qti-value>
    </qti-correct-response>
    <qti-mapping default-value="0">
      <qti-map-entry map-key="A" mapped-value="1"/>
    </qti-mapping>"#
            ),
            "{first}"
        );
    }

    #[test]
    fn each_kind_of_question_has_its_correct_response_and_is_scored_right_or_wrong() {
        let mut format = programme().format;
        format["parts"][0]["sections"][0]["questionKinds"] = serde_json::json!([
            { "interaction": "multipleChoice", "demands": [] },
            { "interaction": "match", "choices": 2, "demands": [] },
            { "interaction": "textEntry", "demands": [] },
        ]);
        let several = written_file(&format, "items/listening1-01.xml");
        assert!(
            several.contains(
                r#"  <qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="identifier">
    <qti-correct-response>
      <qti-value>A</qti-value>
      <qti-value>B</qti-value>
    </qti-correct-response>"#
            ) && several.contains(r#"max-choices="0""#)
                && several.contains(r#"<qti-simple-choice identifier="D">"#),
            "{several}"
        );
        let table = written_file(&format, "items/listening1-02.xml");
        assert!(
            table.contains(
                r#"  <qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="directedPair">
    <qti-correct-response>
      <qti-value>P1 SALAH</qti-value>
      <qti-value>P2 BENAR</qti-value>
      <qti-value>P3 BENAR</qti-value>
    </qti-correct-response>"#
            ) && table.contains(r#"<qti-simple-associable-choice identifier="BENAR" match-max="3">Benar</qti-simple-associable-choice>"#),
            "{table}"
        );
        let gap = written_file(&format, "items/listening1-03.xml");
        assert!(
            gap.contains(
                r#"  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer">
    <qti-correct-response>
      <qti-value>3</qti-value>
    </qti-correct-response>"#
            ) && gap.contains("<qti-text-entry-interaction"),
            "{gap}"
        );
        for item in [several, table, gap] {
            assert!(
                item.contains(
                    r#"      <qti-response-else-if>
        <qti-match>
          <qti-variable identifier="RESPONSE"/>
          <qti-correct identifier="RESPONSE"/>
        </qti-match>
        <qti-set-outcome-value identifier="SCORE">
          <qti-base-value base-type="float">1</qti-base-value>"#
                ),
                "{item}"
            );
        }
        format["parts"][0]["sections"][0]["questionKinds"][1]["choices"] = serde_json::json!(3);
        assert_eq!(
            files_error(&format),
            "listening1-02: the writer writes a table of 2 columns"
        );
    }

    #[test]
    fn a_written_text_awaits_its_marker_and_counts_its_words_and_its_weight_and_keeps_its_text() {
        let mut format = programme().format;
        let section = &mut format["parts"][0]["sections"][0];
        section["questions"]["count"] = serde_json::json!(2);
        section["questionKinds"] = serde_json::json!([{ "interaction": "extendedText", "counter": "words", "clipboard": "interaction", "demands": [] }]);
        section["scoring"] = serde_json::json!({ "markedOutOf": 9, "demands": [] });
        section["questionWeights"] = serde_json::json!({ "weights": [1, 2], "demands": [] });
        let item = written_file(&format, "items/listening1-02.xml");
        assert!(
            item.contains(
                r#"  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" external-scored="human" normal-minimum="0" normal-maximum="9"/>
  <qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>
  <qti-item-body>
    <qti-extended-text-interaction response-identifier="RESPONSE" class="qti-counter-up" data-counter-unit="words" data-clipboard="interaction">"#
            ) && item.contains(EXPLAINED_ALONE),
            "{item}"
        );
        let test = written_file(&format, TEST);
        assert!(
            test.contains(
                r#"      <qti-assessment-item-ref identifier="listening1-02" href="items/listening1-02.xml">
        <qti-weight identifier="WEIGHT" value="2"/>
      </qti-assessment-item-ref>"#
            ) && test.contains(
                r#"<qti-test-variables variable-identifier="SCORE" section-identifier="listening1" weight-identifier="WEIGHT"/>"#
            ) && test.contains(
                r#"<qti-test-variables variable-identifier="SCORE" section-identifier="reading1"/>"#
            ),
            "{test}"
        );
        format["parts"][0]["sections"][0]["scoring"] =
            serde_json::json!({ "correct": 1, "incorrect": 0, "unanswered": 0, "demands": [] });
        assert_eq!(
            files_error(&format),
            "listening1-01: a marker scores a written text or a spoken answer, and nothing else"
        );
    }

    #[test]
    fn a_japanese_sentence_shows_its_reading_and_english_directions_their_translation() {
        let mut format = programme().format;
        let kind = &mut format["parts"][0]["sections"][0]["questionKinds"][0];
        kind["text"] = serde_json::json!("ja");
        kind["furigana"] = serde_json::json!(true);
        kind["directions"] = serde_json::json!("en");
        let item = written_file(&format, "items/listening1-03.xml");
        assert!(
            item.contains(r#"<p xml:lang="ja">これは わたしの <ruby>本<rt>ほん</rt></ruby>です。</p>"#)
                && item.contains(
                    r#"<qti-prompt><span data-catalog-idref="directions-3" xml:lang="en">Question 3: choose the right answer.</span></qti-prompt>"#
                )
                && item.contains(
                    r#"  </qti-item-body>
  <qti-catalog-info>
    <qti-catalog id="directions-3">
      <qti-card support="keyword-translation">
        <qti-card-entry xml:lang="id">
          <qti-html-content>Soal nomor 3: pilih jawaban yang benar.</qti-html-content>"#
                ),
            "{item}"
        );
    }

    #[test]
    fn a_question_of_correction_is_right_only_where_its_wrong_part_and_its_correction_are() {
        let mut format = programme().format;
        format["parts"][0]["sections"][0]["questionKinds"][0] =
            serde_json::json!({ "interaction": "correction", "demands": [] });
        let item = written_file(&format, "items/listening1-02.xml");
        assert!(
            item.contains(
                r#"  <qti-response-declaration identifier="PART" cardinality="single" base-type="identifier">
    <qti-correct-response>
      <qti-value>B</qti-value>"#
            ) && item.contains(r#"<qti-hottext identifier="B">Bagian B</qti-hottext>"#)
                && !item.contains("Bagian C")
                && item.contains(
                    r#"<qti-simple-choice identifier="D">Perbaikan D</qti-simple-choice>"#
                )
                && item.contains(
                    r#"        <qti-and>
          <qti-match>
            <qti-variable identifier="RESPONSE"/>
            <qti-correct identifier="RESPONSE"/>
          </qti-match>
          <qti-match>
            <qti-variable identifier="PART"/>
            <qti-correct identifier="PART"/>
          </qti-match>
        </qti-and>"#
                ),
            "{item}"
        );
    }

    #[test]
    fn a_right_answer_tells_nothing_of_the_others_of_its_question() {
        // programmes/coverage#Questions of several right answers
        let mut format = programme().format;
        format["parts"][0]["sections"][0]["questionKinds"] = json!([
            { "interaction": "multipleChoice", "demands": [] },
            { "interaction": "match", "choices": 2, "demands": [] },
        ]);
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

    /// The item of 50 questions of `kind` whose first is the `first`-th, in
    /// the sheet that shares as `sharing` says.
    fn item_of(kind: &Value, sharing: &Value, first: &str) -> String {
        let mut format = programme().format;
        let section = &mut format["parts"][0]["sections"][0];
        section["questionKinds"] = json!([kind]);
        section["sharing"] = sharing.clone();
        written_file(&format, &format!("items/listening1-{first}.xml"))
    }

    #[test]
    fn a_paragraph_lacks_the_second_half_of_ten_words_each_a_point() {
        // programmes/coverage#Words to complete
        let kind = json!({ "interaction": "completeWords", "together": 10 });
        let item = item_of(&kind, &json!([]), "11");
        assert!(
            item.contains(r#"title="Soal nomor 11 sampai 20""#)
                && item.contains(
                    r#"give bi<qti-text-entry-interaction response-identifier="G5" expected-length="3" placeholder-text="---" aria-label="bi, kata 5 dari 10, kurang 3 huruf"/> a sa<"#
                )
                && item.contains(r#"<qti-map-entry map-key="rds" mapped-value="1"/>"#),
            "{item}"
        );
        for gap in 1..=10 {
            assert!(
                item.contains(&format!(
                    r#"          <qti-sum>
            <qti-variable identifier="SCORE"/>
            <qti-map-response identifier="G{gap}"/>
          </qti-sum>"#
                )),
                "{item}"
            );
        }
    }

    #[test]
    fn notes_number_their_gaps_through_the_test_and_say_the_limit_of_words() {
        let kind = json!({ "interaction": "completeText", "together": 5, "wordLimit": 2 });
        let item = item_of(&kind, &json!([]), "06");
        assert!(
            item.contains("Setiap jawaban paling banyak 2 kata dan/atau satu bilangan.")
                && item.contains(
                    r#"<strong>(7)</strong> <qti-text-entry-interaction response-identifier="G2" expected-length="15" aria-label="Soal nomor 7"/>."#
                )
                && item.contains(r#"<qti-map-entry map-key="two weeks" mapped-value="1"/>"#)
                && item.matches("<qti-text-entry-interaction").count() == 5,
            "{item}"
        );
    }

    #[test]
    fn questions_matched_with_one_list_each_give_a_point() {
        let kind = json!({ "interaction": "matching", "together": 5, "choices": 7 });
        let item = item_of(&kind, &json!([]), "06");
        assert!(
            item.contains(r#"match-max="1">Butir 10</qti-simple-associable-choice>"#)
                && item.contains(r#"identifier="G" match-max="5">Jawaban G<"#)
                && item.contains(r#"<qti-map-entry map-key="P1 F" mapped-value="1"/>"#)
                && item.contains(r#"<qti-map-response identifier="RESPONSE"/>"#),
            "{item}"
        );
    }

    #[test]
    fn headings_are_more_than_the_paragraphs_they_are_moved_to() {
        let mut kind = json!({ "interaction": "headings", "together": 5, "choices": 7 });
        let item = item_of(&kind, &json!([]), "01");
        assert!(
            item.matches("<qti-gap-text").count() == 7
                && item.contains(r#"Paragraf E <qti-gap identifier="P5"/>"#)
                && item.contains(r#"<qti-map-entry map-key="B P2" mapped-value="1"/>"#),
            "{item}"
        );
        kind["choices"] = json!(5);
        let mut format = programme().format;
        format["parts"][0]["sections"][0]["questionKinds"] = json!([kind]);
        assert_eq!(
            files_error(&format),
            "listening1-01: no more headings than paragraphs"
        );
    }

    #[test]
    fn a_reply_takes_its_words_into_its_gaps_and_leaves_one_out() {
        let kind = json!({ "interaction": "buildSentence", "choices": 6 });
        let item = item_of(&kind, &json!([]), "01");
        assert!(
            item.contains(r#"<p xml:lang="en">Did you find the book you wanted?</p>"#)
                && item.matches("<qti-gap-text").count() == 6
                && item.contains(
                    r#"<qti-gap identifier="G4"/> it <qti-gap identifier="G5"/> me.</p>"#
                )
                && item.contains("<qti-value>W5 G5</qti-value>")
                && !item.contains("<qti-value>W6"),
            "{item}"
        );
    }

    #[test]
    fn the_wrong_part_of_a_sentence_moves_from_item_to_item() {
        let kind = json!({ "interaction": "wrongPart" });
        let item = item_of(&kind, &json!([]), "02");
        assert!(
            item.contains(
                r#" <qti-hottext identifier="B"><span class="qti-underline">meets</span> (B)</qti-hottext> every"#
            ) && item.contains("<qti-value>B</qti-value>")
                && item.matches("<qti-hottext ").count() == 4,
            "{item}"
        );
    }

    #[test]
    fn a_list_of_several_answers_gives_a_point_for_each_question_it_holds() {
        let kind = json!({ "interaction": "multipleChoice", "together": 2, "choices": 5 });
        let item = item_of(&kind, &json!([]), "03");
        assert!(
            item.contains(r#"max-choices="2""#)
                && item.contains("Soal nomor 3 sampai 4: pilih 2 jawaban yang benar.")
                && item.contains(r#"<qti-map-entry map-key="B" mapped-value="1"/>"#)
                && item.contains(r#"<qti-map-entry map-key="C" mapped-value="1"/>"#),
            "{item}"
        );
    }

    #[test]
    fn each_right_option_scores_and_a_wrong_one_takes_back_a_point_down_to_none() {
        let mut format = programme().format;
        let section = &mut format["parts"][0]["sections"][0];
        section["questionKinds"] =
            json!([{ "interaction": "multipleChoice", "choices": 5, "answers": 2 }]);
        section["scoring"] = json!({ "correct": 1, "incorrect": -1, "unanswered": 0 });
        let chosen = |labels: &[&str]| json!({ "RESPONSE": { "list": { "identifier": labels } } });
        // Of the first question, A and B are right.
        let answers = [
            chosen(&["A", "B"]),
            chosen(&["A", "B", "C"]),
            chosen(&["B"]),
            chosen(&["C", "D", "A"]),
            json!({}),
        ];
        assert_eq!(
            scores_of(&written_file(&format, "items/listening1-01.xml"), &answers),
            [2.0, 1.0, 1.0, 0.0, 0.0]
        );
    }

    #[test]
    fn two_choices_on_one_screen_are_scored_each_by_itself() {
        let kind = json!({
            "interaction": "choice", "together": 2, "choices": 3,
            "options": "figures", "recording": true, "directions": "en",
        });
        let item = item_of(&kind, &json!([]), "01");
        assert!(
            item.matches("<qti-media-interaction").count() == 1
                && item.contains(r#"alt="Segitiga""#)
                && item.contains(r#"idref="directions-2" xml:lang="en">Question 2: "#)
                && item.contains(r#"<qti-catalog id="directions-2">"#)
                && item.contains("<qti-html-content>Soal nomor 2: ")
                && item.contains(
                    r#"          <qti-correct identifier="RESPONSE_2"/>
        </qti-match>
        <qti-set-outcome-value identifier="SCORE">
          <qti-sum>
            <qti-variable identifier="SCORE"/>
            <qti-base-value base-type="float">1</qti-base-value>"#
                ),
            "{item}"
        );
    }

    #[test]
    fn a_choice_shows_the_sentence_and_the_options_of_its_kind() {
        for (kind, shown) in [
            (
                json!({ "sentence": "blank", "text": "en", "choices": 4 }),
                "The librarian ____ the door at eight.",
            ),
            (
                json!({ "sentence": "underlined", "text": "ja", "choices": 4 }),
                r#"<span class="qti-underline">本</span>"#,
            ),
            (
                json!({ "sentence": "starred", "text": "ja", "furigana": true, "choices": 4 }),
                "____ ____ ★ ____ <ruby>行<rt>い</rt></ruby>きました。",
            ),
            (
                json!({ "sentence": "dialogue", "text": "ko", "choices": 4 }),
                "나: 도서관에 ____.",
            ),
            (
                json!({ "options": "heard", "choices": 3 }),
                r#"<qti-simple-choice identifier="C">C</qti-simple-choice>"#,
            ),
            (
                json!({ "options": ["True", "False", "Not given"] }),
                r#"<qti-simple-choice identifier="C">Not given</qti-simple-choice>"#,
            ),
        ] {
            let mut kind = kind;
            kind["interaction"] = json!("choice");
            let item = item_of(&kind, &json!([]), "01");
            assert!(item.contains(shown), "{kind}: {item}");
        }
    }

    #[test]
    fn a_spoken_answer_has_the_seconds_of_its_kind_whatever_its_recording_lasts() {
        let mut format = programme().format;
        let section = &mut format["parts"][0]["sections"][0];
        section["questionKinds"] = json!([{
            "interaction": "spokenAnswer", "material": "question", "recording": true, "plays": 2,
            "preparationSeconds": 3, "responseSeconds": 30,
        }]);
        section["scoring"] = json!({ "markedOutOf": 3 });
        let item = written_file(&format, "items/listening1-01.xml");
        assert!(
            item.contains(r#"data-preparation-seconds="3" data-response-seconds="30""#)
                && item.contains("Which do you prefer?")
                && item.contains(r#"max-plays="2""#),
            "{item}"
        );
    }

    #[test]
    fn several_questions_in_one_item_need_a_kind_that_holds_them_and_points_that_add_up() {
        let mut format = programme().format;
        format["parts"][0]["sections"][0]["questionKinds"] =
            json!([{ "interaction": "wrongPart", "together": 2 }]);
        let refused = "listening1-01: several questions only in an item of a kind that holds them, each with points for a correct answer alone, and from which no ability is estimated";
        assert_eq!(files_error(&format), refused);
        let section = &mut format["parts"][0]["sections"][0];
        section["questionKinds"] = json!([{ "interaction": "completeWords", "together": 10 }]);
        section["scoring"] = json!({ "correct": 4, "incorrect": -1, "unanswered": 0 });
        assert_eq!(files_error(&format), refused);
    }

    #[test]
    fn several_right_answers_need_a_kind_that_has_them_and_lose_points_only_for_what_is_chosen() {
        let refused = "listening1-01: several right answers only in a question of a kind that has them, alone in its item, from which no ability is estimated, and which loses points only for options and words chosen";
        let mut format = programme().format;
        for (kind, incorrect) in [
            (
                json!({ "interaction": "choice", "choices": 4, "answers": 2 }),
                0,
            ),
            (
                json!({ "interaction": "multipleChoice", "choices": 5, "answers": 2, "together": 2 }),
                0,
            ),
            (json!({ "interaction": "typedWords", "answers": 5 }), -1),
        ] {
            let section = &mut format["parts"][0]["sections"][0];
            section["questionKinds"] = json!([kind]);
            section["scoring"] = json!({ "correct": 1, "incorrect": incorrect, "unanswered": 0 });
            assert_eq!(files_error(&format), refused);
        }
    }
}
