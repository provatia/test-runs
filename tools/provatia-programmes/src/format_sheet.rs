//! The format sheet of a testing programme, `format.json`: the members it
//! may have, what each may hold, and what it says.

use std::collections::{BTreeMap, BTreeSet};
use std::num::{NonZeroU32, NonZeroUsize};
use std::{iter, slice};

use jiff::civil::Date;
use provatia_authoring::templates::AnswerPoints;
use provatia_qti::decimal;
use serde::Deserialize;
use serde::de::{Deserializer, Error, Unexpected};

use crate::cited::{Cited, listed};

/// The format of one edition of a testing programme, as its owner publishes
/// it. It is replaced when the owner changes the format; where two documents
/// of the owner disagree, it follows the later and notes the other.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct FormatSheet {
    /// The name its owner gives the testing programme.
    pub(crate) programme: String,
    pub(crate) owners: Vec<Owner>,
    /// The documents of the owners that the two sheets cite, each by a key
    /// such as `K674`.
    pub(crate) documents: BTreeMap<String, Document>,
    #[expect(dead_code, reason = "people read it")]
    edition: Cited<Edition>,
    /// The time limit of the whole test, where its parts share one.
    pub(crate) time_limit: Option<Cited<Seconds>>,
    /// The score of the whole test; none in a template that keeps nothing of
    /// what it combines.
    pub(crate) total: Option<Cited<Total>>,
    /// How the owner ranks candidates, where it does.
    pub(crate) rank: Option<Cited<Rank>>,
    /// What the owner reports of a result, in the order a candidate reads it.
    pub(crate) reported: Vec<Cited<Reported>>,
    /// The outcomes of the test that the owner reports no score for.
    #[serde(default)]
    pub(crate) unreported: Vec<Unreported>,
    pub(crate) cohort_score: Option<CohortScore>,
    #[serde(default)]
    pub(crate) scores: Vec<Cited<Score>>,
    pub(crate) stages: Option<Cited<Stages>>,
    #[serde(default)]
    pub(crate) levels: Vec<Cited<Levels>>,
    #[serde(deserialize_with = "listed")]
    pub(crate) parts: Vec<Part>,
}

/// A number above 0.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(try_from = "f64")]
pub(crate) struct Positive(f64);

impl Positive {
    pub(crate) fn get(self) -> f64 {
        self.0
    }
}

impl TryFrom<f64> for Positive {
    type Error = String;

    fn try_from(number: f64) -> Result<Self, String> {
        if number > 0.0 {
            Ok(Self(number))
        } else {
            Err(format!(
                "invalid value: `{number}`, expected a number above 0"
            ))
        }
    }
}

/// An owner of the testing programme, and the hosts on which it publishes.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Owner {
    #[expect(dead_code, reason = "people read it")]
    name: String,
    pub(crate) hosts: Vec<String>,
}

/// A document of an owner.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Document {
    #[expect(dead_code, reason = "people read it")]
    title: String,
    pub(crate) address: String,
    /// The day it was read.
    #[expect(dead_code, reason = "people read it")]
    read: Date,
}

/// The edition the sheet states, such as the regulation from which it holds.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Edition {
    #[expect(dead_code, reason = "people read it")]
    edition: String,
}

/// The outcomes by which the owner ranks candidates, each later one breaking
/// the ties of those before. The suite `simulations` ranks an examination by
/// them.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Rank {
    #[serde(deserialize_with = "listed")]
    pub(crate) order: Vec<String>,
}

/// How the test's score, `SCORE`, comes from those of its sections: the sum
/// of the points of each that counts, or, of the scores it names, the sum or
/// the mean, then multiplied, divided, and rounded.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Total {
    pub(crate) rule: TotalRule,
    /// The sections and scores it combines, each on its scale where it has a
    /// conversion: a list for each form of the test, of which a candidate
    /// takes one by the parts they choose.
    #[serde(default, deserialize_with = "forms")]
    pub(crate) of: Option<Vec<Vec<String>>>,
    pub(crate) multiply: Option<Positive>,
    pub(crate) divide: Option<Positive>,
    /// The step it is rounded to, the half up.
    pub(crate) round_to: Option<Positive>,
    /// None where it adds every section and candidates choose among them.
    pub(crate) maximum: Option<f64>,
    pub(crate) threshold: Option<Cited<Threshold>>,
}

/// The scores of each form of the test, which a sheet writes as one list
/// where the test has one form.
fn forms<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Vec<Vec<String>>>, D::Error> {
    #[derive(Deserialize)]
    #[serde(
        untagged,
        expecting = "the scores it combines, or a list of them for each form of the test"
    )]
    enum Of {
        One(Vec<String>),
        Each(Vec<Vec<String>>),
    }
    let of = Option::deserialize(deserializer)?.map(|of| match of {
        Of::One(form) => vec![form],
        Of::Each(forms) => forms,
    });
    match &of {
        Some(forms) if forms.iter().any(Vec::is_empty) => {
            Err(D::Error::invalid_value(Unexpected::Seq, &"one or more"))
        }
        _ => Ok(of),
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum TotalRule {
    Sum,
    Mean,
}

/// The least score with which a candidate passes, on its scale where it has
/// a conversion.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Threshold {
    pub(crate) minimum: f64,
}

/// A score the owner reports, in words, with the outcomes that a candidate
/// reads of it, or the reason why the simulation leaves it out: what the
/// owner's documents leave open begins with `Open: `.
#[derive(Debug, Clone, Deserialize)]
#[serde(
    untagged,
    rename_all_fields = "camelCase",
    deny_unknown_fields,
    expecting = "a `score` with what is `read` of it, one outcome or more, or with why it is `leftOut`, and the `outcomes` that the test computes for it all the same"
)]
pub(crate) enum Reported {
    Read {
        #[expect(dead_code, reason = "people read it")]
        score: String,
        #[serde(deserialize_with = "listed")]
        read: Vec<CandidateScore>,
    },
    LeftOut {
        score: String,
        left_out: String,
        #[serde(default)]
        outcomes: Vec<String>,
    },
}

impl Reported {
    /// What a candidate reads of it.
    pub(crate) fn read(&self) -> &[CandidateScore] {
        match self {
            Self::Read { read, .. } => read,
            Self::LeftOut { .. } => &[],
        }
    }
}

/// An outcome of the test that a candidate reads, and the label they read it
/// by, which the test declares as its interpretation.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CandidateScore {
    pub(crate) outcome: String,
    pub(crate) label: String,
}

/// Outcomes of the test that the owner reports no score for, and why.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Unreported {
    pub(crate) outcomes: Vec<String>,
    #[expect(dead_code, reason = "people read it")]
    reason: String,
}

/// A score computed over an examination's candidates for each score of
/// several sections, and each other section that counts. It is an outcome,
/// the identifier of the score or section followed by `_COHORT`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CohortScore {
    pub(crate) method: Cited<CohortMethod>,
    pub(crate) placement: Cited<Placement>,
    /// The ends that no score leaves, where the owner states them.
    pub(crate) scale: Option<Cited<Scale>>,
}

/// How a cohort score is computed.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CohortMethod {
    pub(crate) method: CohortRule,
}

/// The mean and the standard deviation that a cohort score is placed on.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Placement {
    pub(crate) mean: f64,
    pub(crate) standard_deviation: Positive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CohortRule {
    Standardised,
    #[serde(rename = "irt_2pl")]
    Irt2pl,
}

/// A score of several sections together, as their sum.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Score {
    pub(crate) identifier: String,
    pub(crate) sections: Vec<String>,
    pub(crate) maximum: f64,
    pub(crate) scale: Option<Cited<Scale>>,
    pub(crate) conversion: Option<Cited<Conversion>>,
    pub(crate) threshold: Option<Cited<Threshold>>,
}

/// A score of the test beside its total: of a section with a maximum, or of
/// several sections.
pub(crate) struct ComponentScore<'a> {
    pub(crate) identifier: &'a str,
    pub(crate) sections: &'a [String],
    pub(crate) maximum: f64,
    pub(crate) scale: Option<&'a Cited<Scale>>,
    pub(crate) conversion: Option<&'a Cited<Conversion>>,
    pub(crate) threshold: Option<&'a Cited<Threshold>>,
    has_whole_points: bool,
}

/// The final score across stages, the outcome `identifier`: the scores of
/// earlier stages and the test's total, each as its percent of its share of
/// its maximum, on the scale; NULL where an earlier score is none that its
/// stage gives.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Stages {
    pub(crate) identifier: String,
    pub(crate) earlier: Vec<Stage>,
    /// The percent of the test's total.
    pub(crate) percent: Positive,
    pub(crate) scale: Cited<StagesScale>,
}

/// The score of an earlier stage, a test outcome that is given from outside
/// the test, by whoever finds its title.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Stage {
    pub(crate) identifier: String,
    pub(crate) title: String,
    pub(crate) maximum: Positive,
    pub(crate) percent: Positive,
}

/// The greatest value of the final score across stages.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StagesScale {
    pub(crate) maximum: Positive,
}

/// The levels that scores give by one table. A level is an outcome, the
/// identifier of its score followed by `_LEVEL`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Levels {
    /// The scores, each by the identifier of its outcome.
    pub(crate) of: Vec<String>,
    /// The least score of each level, falling from row to row, and its name.
    #[serde(deserialize_with = "listed")]
    pub(crate) table: Vec<(f64, String)>,
}

/// A test part.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Part {
    pub(crate) identifier: String,
    pub(crate) title: String,
    /// Its time limit, where it has one of its own.
    pub(crate) time_limit: Option<Cited<Seconds>>,
    /// The time before which the candidate cannot end it.
    pub(crate) minimum_time: Option<Cited<Seconds>>,
    /// Present where a candidate takes it only if they chose it, as the
    /// context variable `CHOSEN_PARTS` names.
    pub(crate) chosen: Option<Cited<Mark>>,
    /// Present where one recording serves all its questions.
    pub(crate) recording: Option<Cited<Mark>>,
    /// How a candidate moves within it, where not freely.
    pub(crate) navigation: Option<Cited<Navigation>>,
    /// Present where its points choose the part that follows.
    pub(crate) routing: Option<Cited<Routing>>,
    #[serde(deserialize_with = "listed")]
    pub(crate) sections: Vec<Section>,
}

impl Part {
    /// Whether a candidate only goes forward in it.
    pub(crate) fn is_linear(&self) -> bool {
        let mode = self.navigation.as_ref().map(|navigation| &navigation.mode);
        matches!(mode, Some(NavigationMode::Linear))
    }
}

/// What is so by being there.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Mark {}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Seconds {
    pub(crate) seconds: NonZeroU32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Navigation {
    pub(crate) mode: NavigationMode,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum NavigationMode {
    /// A question once left does not open again.
    Linear,
}

/// The parts that follow a router part: the `upper` for a candidate whose
/// points in its sections, and in those of the routers that route to it in
/// turn, reach `at_least`, and the `lower` for any other, who goes on past
/// the `upper` where there is none. Routers of one part share their least.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Routing {
    pub(crate) at_least: Positive,
    pub(crate) upper: String,
    pub(crate) lower: Option<String>,
}

impl Routing {
    /// Whether some candidates go on to the part `part`.
    pub(crate) fn leads_to(&self, part: &str) -> bool {
        self.upper == part || self.lower.as_deref() == Some(part)
    }
}

/// A section of a test part.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Section {
    pub(crate) identifier: String,
    pub(crate) title: String,
    pub(crate) questions: Cited<Questions>,
    /// Its time limit, where it has one within its part's.
    pub(crate) time_limit: Option<Cited<Seconds>>,
    /// The time limit of each question.
    pub(crate) question_time_limit: Option<Cited<Seconds>>,
    /// The time before which none of its questions is left: that of the
    /// recording it plays, on whose length the time limit then rests too.
    pub(crate) question_minimum_time: Option<Cited<Seconds>>,
    /// Present where each candidate is given its questions in another order.
    pub(crate) shuffled: Option<Cited<Mark>>,
    /// The versions of each question, of which each candidate is given one.
    pub(crate) parallel_forms: Option<Cited<Versions>>,
    /// Its kinds of question: each as many as it counts, after those of the
    /// kind before, or the kinds in turn where none has a count.
    #[serde(deserialize_with = "listed")]
    pub(crate) question_kinds: Vec<Cited<QuestionKind>>,
    /// What its questions share, from the first to the last.
    #[serde(default)]
    pub(crate) sharing: Vec<Cited<Sharing>>,
    pub(crate) scoring: Cited<Scoring>,
    /// What the points of its questions count for.
    pub(crate) question_weights: Option<Cited<Weights>>,
    /// Its greatest score. A section without one has no score of its own.
    pub(crate) maximum: Option<Cited<Points>>,
    pub(crate) scale: Option<Cited<Scale>>,
    pub(crate) conversion: Option<Cited<Conversion>>,
    pub(crate) threshold: Option<Cited<Threshold>>,
}

impl Section {
    /// Whether its answers count towards the test's scores.
    pub(crate) fn counted(&self) -> bool {
        !matches!(*self.scoring, Scoring::Uncounted { .. })
    }

    /// Whether each answer to its questions gives whole points.
    fn has_whole_points(&self) -> bool {
        let Scoring::Answers {
            correct,
            incorrect,
            unanswered,
        } = &*self.scoring
        else {
            return false;
        };
        let mut points = [correct, incorrect, unanswered].into_iter();
        self.question_weights.is_none() && points.all(|points| points.fract() == 0.0)
    }

    /// Whether it holds pages of instructions, and so no question.
    pub(crate) fn is_instructions(&self) -> bool {
        let mut kinds = self.question_kinds.iter();
        kinds.all(|kind| kind.interaction == Interaction::Instructions)
    }

    /// How many numbers of the test its questions take.
    pub(crate) fn numbered_questions(&self) -> usize {
        if self.question_kinds.iter().any(|kind| kind.is_question()) {
            self.questions.count
        } else {
            0
        }
    }

    /// What the points of the question at `place`, from 0, count for.
    pub(crate) fn weight(&self, place: usize) -> Option<f64> {
        let weights = &self.question_weights.as_ref()?.weights;
        let weight = weights.iter().cycle().nth(place);
        weight.map(|weight| weight.get())
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Questions {
    /// One or more in a sheet, and none in the template of a page of
    /// instructions.
    #[serde(deserialize_with = "above_0")]
    pub(crate) count: usize,
}

fn above_0<'de, D: Deserializer<'de>>(deserializer: D) -> Result<usize, D::Error> {
    NonZeroUsize::deserialize(deserializer).map(NonZeroUsize::get)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Versions {
    pub(crate) count: NonZeroUsize,
}

/// What the points of each question count for, in turn.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Weights {
    #[serde(deserialize_with = "listed")]
    weights: Vec<Positive>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Points {
    pub(crate) points: f64,
}

/// Groups of questions that follow one another in a section, each of which
/// shares one passage, recording, or schedule, or nothing.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Sharing {
    /// The number of questions of each group.
    pub(crate) questions: Vec<NonZeroUsize>,
    /// What each group shares.
    pub(crate) shares: Option<Shared>,
    /// The length of a passage, which each states: in words, or in characters
    /// in Japanese and Korean.
    pub(crate) length: Option<NonZeroUsize>,
    /// The paragraphs of a passage, which are then lettered.
    pub(crate) paragraphs: Option<NonZeroUsize>,
    /// The texts a passage consists of, where more than one.
    pub(crate) texts: Option<NonZeroUsize>,
    /// The language of a passage, where not Indonesian.
    pub(crate) text: Option<Language>,
    /// Whether the kanji of a passage carry their reading.
    #[serde(default)]
    pub(crate) furigana: bool,
}

/// What a group of questions shares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Shared {
    Passage,
    /// A passage with a numbered blank for each question.
    GappedPassage,
    /// A recording that plays once, by itself.
    Recording,
    Schedule,
}

/// A kind of question of a section.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct QuestionKind {
    /// The name its owner gives the task, where the section has several.
    #[expect(dead_code, reason = "people read it")]
    task: Option<String>,
    pub(crate) interaction: Interaction,
    /// How many questions of the section are of the kind.
    pub(crate) count: Option<NonZeroUsize>,
    /// How many questions one item holds, where more than one: the gaps of a
    /// text, the rows of a table, or the questions on one screen. The item
    /// states it, so that the player numbers and counts its questions.
    together: Option<NonZeroUsize>,
    /// How many right answers one question has, where more than one, each
    /// worth the points of a correct answer: the right options of a
    /// `multipleChoice`, the gaps of `dropDowns`, of a `wordBank`, or of
    /// `typedWords`, the pairs of neighbours of an `order`, the `wrongWords`,
    /// or the words of a `dictation`.
    answers: Option<NonZeroUsize>,
    /// The options of a `choice` or a `multipleChoice`, the columns of a
    /// `match`, the list of a `matching` or of `headings`, the words to move
    /// of a `buildSentence` or a `wordBank`, the words offered for each gap
    /// of `dropDowns`, or the paragraphs of an `order`.
    choices: Option<NonZeroUsize>,
    /// What the options of a `choice` are, where not words of their own.
    pub(crate) options: Option<Options>,
    /// What the sentence above the options of a `choice` asks about.
    pub(crate) sentence: Option<Sentence>,
    /// Whether it shows a figure.
    #[serde(default)]
    pub(crate) figure: bool,
    /// Whether it plays a recording of its own.
    #[serde(default)]
    pub(crate) recording: bool,
    /// The plays of its recording, where more than one.
    pub(crate) plays: Option<NonZeroU32>,
    /// Who starts its recording, where it does not start by itself.
    pub(crate) started_by: Option<Starter>,
    /// The seconds of silence with which its recording begins, in which the
    /// candidate reads the question.
    #[serde(default)]
    pub(crate) silent_seconds: u32,
    /// What a written or spoken answer answers to.
    pub(crate) material: Option<Material>,
    /// The language of a sentence it shows, where not Indonesian.
    pub(crate) text: Option<Language>,
    /// Whether the kanji of the sentence carry their reading.
    #[serde(default)]
    pub(crate) furigana: bool,
    /// The language of its directions, where not Indonesian, which are then
    /// translated into Indonesian for a candidate who asks for it.
    pub(crate) directions: Option<DirectionsLanguage>,
    /// The most words of an answer in a gap of a `completeText`.
    pub(crate) word_limit: Option<NonZeroUsize>,
    /// What the field of an `extendedText` or a `dictation` counts.
    pub(crate) counter: Option<Counter>,
    /// Where the text of an `extendedText` may go, where not everywhere.
    pub(crate) clipboard: Option<Clipboard>,
    /// The seconds in which a `spokenAnswer` is prepared.
    #[serde(default)]
    pub(crate) preparation_seconds: u32,
    /// The seconds for which a `spokenAnswer` is recorded.
    pub(crate) response_seconds: Option<NonZeroU32>,
}

impl QuestionKind {
    /// Whether it is a question, and so has a number in the test: a page of
    /// instructions is none, nor is what candidates say of themselves.
    pub(crate) fn is_question(&self) -> bool {
        self.interaction != Interaction::Instructions
            && self.material != Some(Material::Introduction)
    }

    /// How many questions one item holds.
    pub(crate) fn together(&self) -> usize {
        self.together.map_or(1, NonZeroUsize::get)
    }

    /// How many right answers one question has, where it says so.
    pub(crate) fn answers(&self) -> Option<usize> {
        self.answers.map(NonZeroUsize::get)
    }

    pub(crate) fn choices(&self) -> Option<usize> {
        self.choices.map(NonZeroUsize::get)
    }

    /// Whether the options are figures of the package.
    pub(crate) fn has_option_figures(&self) -> bool {
        matches!(self.options, Some(Options::Form(OptionForm::Figures)))
    }

    /// Whether it is answered by speaking.
    pub(crate) fn is_spoken(&self) -> bool {
        self.interaction == Interaction::SpokenAnswer
    }

    /// Whether a marker scores its answer, written or spoken.
    pub(crate) fn is_marked(&self) -> bool {
        self.is_spoken() || self.interaction == Interaction::ExtendedText
    }
}

/// How a question is answered: what the candidate does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Interaction {
    /// Chooses one of several options.
    Choice,
    /// Chooses each of several options that is right.
    MultipleChoice,
    /// Answers each of three statements `Benar` or `Salah`.
    Match,
    /// Gives each question, a row of a table, an entry of one list.
    Matching,
    /// Moves a heading of a list to each paragraph.
    Headings,
    /// Fills in one gap with a whole number.
    TextEntry,
    /// Fills in the gaps of notes with words or a number.
    CompleteText,
    /// Types the second halves that words of a paragraph lack.
    CompleteWords,
    /// Moves words into the gaps of a reply.
    BuildSentence,
    /// Chooses the wrong one of four underlined parts of a sentence.
    WrongPart,
    /// Marks the words of a transcript that are not those heard.
    WrongWords,
    /// Fills each gap of a text from a list of its own.
    DropDowns,
    /// Moves words of one list into the gaps of a text.
    WordBank,
    /// Types the words that the text of a recording lacks.
    TypedWords,
    /// Moves paragraphs into the order of their text.
    Order,
    /// Types a sentence as it is heard.
    Dictation,
    /// Writes a text, which a marker scores.
    ExtendedText,
    /// Speaks an answer, which a marker scores.
    SpokenAnswer,
    /// None: a page that a candidate reads before the part that follows.
    Instructions,
}

/// The options of a choice.
#[derive(Debug, Clone, Deserialize)]
#[serde(
    untagged,
    expecting = "`figures`, `heard`, or the words of the options, such as `True` and `False`"
)]
pub(crate) enum Options {
    Form(OptionForm),
    /// These words, such as `True`, `False`, and `Not given`.
    Words(Vec<String>),
}

/// The options of a choice that are no words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum OptionForm {
    Figures,
    /// Said in the recording, and only lettered on the screen.
    Heard,
}

/// The sentence above the options of a choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Sentence {
    /// With a blank that an option fills.
    Blank,
    /// With a word underlined.
    Underlined,
    /// With four blanks, of which the option for the starred one is chosen.
    Starred,
    /// Of two speakers, with a blank that an option fills.
    Dialogue,
}

/// Who starts a recording that does not start by itself.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Starter {
    Candidate,
}

/// What a written or spoken answer answers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Material {
    /// A text to read aloud.
    TextToRead,
    /// A question on which to give an opinion.
    Question,
    /// A situation in which sentences or questions are heard.
    Situation,
    /// A situation and three points of an email, with its To and Subject.
    EmailTask,
    /// A situation and three points of a letter.
    LetterTask,
    /// An email received, and what the answer must hold.
    ReceivedEmail,
    /// A post of a professor and those of two students.
    Posts,
    /// Two words that a sentence must hold.
    TwoWords,
    /// A sentence in Indonesian that opens a task.
    PromptingSentence,
    /// What a candidate may say of themselves.
    Introduction,
    /// A situation, and whom to say something in it.
    SituationToAnswer,
}

/// A language of a text a question shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub(crate) enum Language {
    #[serde(rename = "en")]
    English,
    #[serde(rename = "ja")]
    Japanese,
    #[serde(rename = "ko")]
    Korean,
}

/// The language of directions translated into Indonesian.
#[derive(Debug, Clone, Copy, Deserialize)]
pub(crate) enum DirectionsLanguage {
    #[serde(rename = "en")]
    English,
}

/// What the field of a written text counts.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Counter {
    Words,
}

/// Where the text of a written answer may go.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Clipboard {
    /// Nowhere but its own box.
    Interaction,
}

/// What the answers to the questions of a section give.
#[derive(Debug, Clone, Deserialize)]
#[serde(
    untagged,
    rename_all_fields = "camelCase",
    deny_unknown_fields,
    expecting = "the points of `correct`, `incorrect`, and `unanswered` questions; the `weights` of the options and the points of `unanswered` questions; the points a marker gives, `markedOutOf`; the `traits` a marker gives points for; or `counted` false"
)]
pub(crate) enum Scoring {
    /// Points for a right and for a wrong answer.
    Answers {
        correct: f64,
        incorrect: f64,
        unanswered: f64,
    },
    /// The points of each option, the best first.
    Weights { weights: Vec<f64>, unanswered: f64 },
    /// What a marker gives, so many points at most.
    Marked { marked_out_of: Positive },
    /// What a marker gives for each trait of a response.
    Traits {
        #[serde(deserialize_with = "listed")]
        traits: Vec<Trait>,
    },
    /// Nothing, as in practice and in a survey.
    Uncounted {
        #[serde(rename = "counted", deserialize_with = "no")]
        _counted: (),
    },
}

/// Reads `false`.
fn no<'de, D: Deserializer<'de>>(deserializer: D) -> Result<(), D::Error> {
    if bool::deserialize(deserializer)? {
        return Err(D::Error::invalid_value(Unexpected::Bool(true), &"false"));
    }
    Ok(())
}

impl Scoring {
    /// The points of a right and of a wrong answer, 0 where the section
    /// scores otherwise.
    pub(crate) fn of_answers(&self) -> (f64, f64) {
        match self {
            Self::Answers {
                correct, incorrect, ..
            } => (*correct, *incorrect),
            _ => (0.0, 0.0),
        }
    }

    /// What the worst and the best answer give, 0 where nothing counts.
    pub(crate) fn answer_points(&self) -> AnswerPoints {
        let (least, most) = match self {
            Self::Answers {
                correct, incorrect, ..
            } => (*incorrect, *correct),
            Self::Weights { weights, .. } => {
                let of = |pick: fn(f64, f64) -> f64| weights.iter().copied().reduce(pick);
                (of(f64::min).unwrap_or(0.0), of(f64::max).unwrap_or(0.0))
            }
            Self::Marked { marked_out_of } => (0.0, marked_out_of.get()),
            Self::Traits { traits } => (0.0, of_traits(traits)),
            Self::Uncounted { .. } => (0.0, 0.0),
        };
        AnswerPoints { least, most }
    }

    /// The points of a question left unanswered.
    pub(crate) fn of_no_answer(&self) -> f64 {
        match self {
            Self::Answers { unanswered, .. } | Self::Weights { unanswered, .. } => *unanswered,
            Self::Marked { .. } | Self::Traits { .. } | Self::Uncounted { .. } => 0.0,
        }
    }

    /// Whether a marker gives the points.
    pub(crate) fn is_marked(&self) -> bool {
        matches!(self, Self::Marked { .. } | Self::Traits { .. })
    }

    /// The traits a marker gives points for.
    pub(crate) fn traits(&self) -> &[Trait] {
        match self {
            Self::Traits { traits } => traits,
            _ => &[],
        }
    }

    /// Whether a response can lose the points of its traits by one of them.
    pub(crate) fn has_decisive_trait(&self) -> bool {
        self.traits().iter().any(|of| of.decisive)
    }

    /// The most points of a question of `kind`.
    pub(crate) fn most(&self, kind: &QuestionKind) -> f64 {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a question has far fewer than 2^52 right answers"
        )]
        let answers = kind.answers().unwrap_or(1) as f64;
        match self {
            Self::Answers { correct, .. } => decimal::product(&[*correct, answers]),
            Self::Weights { weights, .. } => weights.iter().copied().fold(0.0, f64::max),
            Self::Marked { marked_out_of } => marked_out_of.get(),
            Self::Traits { traits } => of_traits(traits),
            Self::Uncounted { .. } => 0.0,
        }
    }
}

/// The most points of a response that has `traits`.
fn of_traits(traits: &[Trait]) -> f64 {
    let each: Vec<f64> = traits.iter().map(|of| of.maximum.get()).collect();
    decimal::sum(&each)
}

/// A trait of a response, which a marker scores from 0 to its maximum.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Trait {
    /// The outcome of its score.
    pub(crate) outcome: String,
    pub(crate) maximum: Positive,
    /// Whether a response given 0 in it scores nothing in any other.
    #[serde(default)]
    pub(crate) decisive: bool,
}

/// The scale the owner reports a score on.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Scale {
    pub(crate) minimum: f64,
    pub(crate) maximum: f64,
}

/// How points become a score on its scale, which is an outcome, the
/// identifier of the score or section followed by `_SCALED`: in the place of
/// a table that the owner keeps to itself, by a line from the least of the
/// scale, at no points, to its greatest, at the most.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Conversion {
    /// The step between the scores that the line is rounded to.
    pub(crate) round_to: Positive,
    /// The points, and the score they give, of each place between the ends
    /// that the owner publishes, rising. The line is straight between two.
    #[serde(default)]
    through: Vec<(f64, f64)>,
}

impl ComponentScore<'_> {
    /// The places that the line of its conversion joins, from one end of its
    /// scale to the other.
    pub(crate) fn line(&self) -> Option<Vec<(f64, f64)>> {
        let (conversion, scale) = self.conversion.zip(self.scale)?;
        let ends = [(0.0, scale.minimum), (self.maximum, scale.maximum)];
        let mut line = ends.to_vec();
        line.splice(1..1, conversion.through.iter().copied());
        Some(line)
    }

    /// The table that its conversion makes: the least points of each score,
    /// falling to none, whole where its answers give whole points, and
    /// otherwise in hundredths. The half is rounded up.
    pub(crate) fn rows(&self) -> Option<Vec<(f64, f64)>> {
        let line = self.line()?;
        let (_, minimum) = line[0];
        let step = self.conversion?.round_to.get();
        let steps = |score: f64| decimal::quotient(decimal::difference(score, minimum), step);
        let parts = if self.has_whole_points { 1.0 } else { 100.0 };
        let least = |at: f64| {
            let half = at - 0.5;
            let below = |two: &&[(f64, f64)]| steps(two[0].1) < half;
            let two = line.windows(2).rfind(below)?;
            let (points, score) = two[0];
            let share = (half - steps(score)) * (two[1].0 - points) * parts;
            let points = points * parts + share / (steps(two[1].1) - steps(score));
            Some(points.ceil() / parts)
        };
        let score = |at| decimal::sum(&[minimum, decimal::product(&[at, step])]);
        let most = steps(line[line.len() - 1].1);
        let mut rows: Vec<_> = iter::successors(Some(most), |at| Some(at - 1.0))
            .map_while(|at| Some((least(at)?, score(at))))
            .chain([(0.0, minimum)])
            .collect();
        // Of scores nearer together than its points, one is the greatest.
        rows.dedup_by_key(|(points, _)| *points);
        Some(rows)
    }
}

impl FormatSheet {
    /// Its sections, in order.
    pub(crate) fn sections(&self) -> impl Iterator<Item = &Section> {
        self.parts.iter().flat_map(|part| &part.sections)
    }

    /// Its scores beside its total: those of its sections, and then those of
    /// several.
    pub(crate) fn component_scores(&self) -> Vec<ComponentScore<'_>> {
        let sections = self.sections().filter_map(|of| {
            Some(ComponentScore {
                identifier: &of.identifier,
                sections: slice::from_ref(&of.identifier),
                maximum: of.maximum.as_ref()?.points,
                scale: of.scale.as_ref(),
                conversion: of.conversion.as_ref(),
                threshold: of.threshold.as_ref(),
                has_whole_points: of.has_whole_points(),
            })
        });
        let several = self.scores.iter().map(|of| ComponentScore {
            identifier: &of.identifier,
            sections: &of.sections,
            maximum: of.maximum,
            scale: of.scale.as_ref(),
            conversion: of.conversion.as_ref(),
            threshold: of.threshold.as_ref(),
            has_whole_points: self
                .sections()
                .filter(|section| of.sections.contains(&section.identifier))
                .all(Section::has_whole_points),
        });
        sections.chain(several).collect()
    }

    /// The test parts, of those a candidate chooses, that the sections and
    /// scores `form` come from.
    pub(crate) fn choices<'a>(&'a self, form: &'a [String]) -> BTreeSet<&'a str> {
        let sections = form.iter().flat_map(|name| {
            let score = self.scores.iter().find(|score| score.identifier == *name);
            score.map_or(slice::from_ref(name), |score| &score.sections)
        });
        let sections: BTreeSet<&String> = sections.collect();
        let chosen = self.parts.iter().filter(|part| part.chosen.is_some());
        let of_form = chosen.filter(|part| {
            let mut own = part.sections.iter();
            own.any(|section| sections.contains(&section.identifier))
        });
        of_form.map(|part| part.identifier.as_str()).collect()
    }

    /// The parts that route to the part `part`.
    pub(crate) fn routers_to(&self, part: &str) -> Vec<&Part> {
        let leads = |router: &&Part| router.routing.as_ref().is_some_and(|to| to.leads_to(part));
        self.parts.iter().filter(leads).collect()
    }

    /// Whether a candidate who answers every question correctly reaches
    /// `part`: no part routes to it, or one they reach has it as its upper.
    pub(crate) fn is_reached_by_right_answers(&self, part: &Part) -> bool {
        let routers = self.routers_to(&part.identifier);
        let leads_up = |router: &&Part| {
            let routing = router.routing.as_ref();
            routing.is_some_and(|routing| routing.upper == part.identifier)
                && self.is_reached_by_right_answers(router)
        };
        routers.is_empty() || routers.iter().any(leads_up)
    }

    /// Puts one score, out of their points together, in the place of the
    /// traits of each response.
    pub(crate) fn join_traits(&mut self) {
        let sections = self.parts.iter_mut().flat_map(|part| &mut part.sections);
        for Section { scoring, .. } in sections {
            if let Scoring::Traits { traits } = &**scoring {
                let marked_out_of = Positive(of_traits(traits));
                **scoring = Scoring::Marked { marked_out_of };
            }
        }
    }

    /// Leaves out both times of each question that has a least time, since
    /// they rest on the length of the recording that the reference simulation
    /// plays in it.
    pub(crate) fn leave_out_recording_times(&mut self) {
        for section in self.parts.iter_mut().flat_map(|part| &mut part.sections) {
            if section.question_minimum_time.take().is_some() {
                section.question_time_limit = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use crate::test_material::{changed, cited, sheet};

    /// The table of the first section, of `most` points in answers of
    /// `correct` each, which `conversion` places on a scale from `least` to
    /// `greatest`.
    fn rows(
        (most, correct): (u32, f64),
        (least, greatest): (u32, u32),
        conversion: Value,
    ) -> Vec<(f64, f64)> {
        let section = json!({
            "/parts/0/sections/0/scoring/correct": correct,
            "/parts/0/sections/0/maximum/points": most,
            "/parts/0/sections/0/scale": cited(json!({ "minimum": least, "maximum": greatest })),
            "/parts/0/sections/0/conversion": cited(conversion),
        });
        let rows = sheet(&changed(section)).component_scores()[0].rows();
        rows.expect("the rows")
    }

    /// What `table` gives for `points`.
    fn score(table: &[(f64, f64)], points: f64) -> f64 {
        let row = table.iter().find(|(least, _)| *least <= points);
        row.expect("a row").1
    }

    #[test]
    fn a_line_gives_each_number_of_points_the_score_nearest_to_its_share() {
        // programmes/coverage#Neighbouring numbers of right answers
        let table = rows((100, 1.0), (5, 495), json!({ "roundTo": 5 }));
        for points in 0..=100_u32 {
            let nearest = 5 + 5 * ((98 * points + 50) / 100);
            let given = score(&table, f64::from(points));
            assert_eq!(given, f64::from(nearest), "{points} points");
        }
        let table = rows((100, 0.5), (5, 495), json!({ "roundTo": 5 }));
        for halves in 0..=200_u32 {
            let nearest = 5 + 5 * ((98 * halves + 100) / 200);
            let given = score(&table, f64::from(halves) / 2.0);
            assert_eq!(given, f64::from(nearest), "{halves} halves");
        }
    }

    #[test]
    fn a_line_of_small_steps_has_a_row_for_each_number_of_points() {
        let table = rows((30, 1.0), (0, 100), json!({ "roundTo": 0.01 }));
        let shares = (0..=30_u32).rev().map(|points| {
            let hundredths = (10_000 * points + 15) / 30;
            (f64::from(points), f64::from(hundredths) / 100.0)
        });
        assert_eq!(table, shares.collect::<Vec<_>>());
    }

    #[test]
    fn a_line_goes_through_the_scores_that_the_owner_publishes() {
        // programmes/coverage#Scores published for some numbers of points
        let through = json!([[16, 5], [23, 6], [30, 7], [35, 8]]);
        let line = json!({ "roundTo": 0.5, "through": through });
        let table = rows((40, 1.0), (0, 9), line);
        for (points, band) in [
            (0.0, 0.0),
            (16.0, 5.0),
            (17.0, 5.0),
            (18.0, 5.5),
            (23.0, 6.0),
            (30.0, 7.0),
            (35.0, 8.0),
            (38.0, 8.5),
            (39.0, 9.0),
        ] {
            assert_eq!(score(&table, points), band, "{points} points");
        }
    }
}
