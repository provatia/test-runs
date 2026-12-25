//! What the commands read of a format sheet.

use std::collections::BTreeSet;
use std::{iter, slice};

use provatia_qti::decimal;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

use crate::Result;

/// What the writer reads of a format sheet; `programmes/README.md`
/// describes each member.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FormatSheet {
    pub(crate) programme: String,
    /// The time limit of the whole test, where its parts share one.
    pub(crate) time_limit: Option<Seconds>,
    /// The total; none in a template that keeps nothing of what it combines.
    pub(crate) total: Option<Total>,
    #[serde(default)]
    pub(crate) scores: Vec<Score>,
    pub(crate) stages: Option<Stages>,
    #[serde(default)]
    pub(crate) levels: Vec<Levels>,
    pub(crate) parts: Vec<Part>,
    pub(crate) cohort_score: Option<CohortSheet>,
    #[serde(default)]
    pub(crate) reported: Vec<Reported>,
}

/// What the owner reports of a result: the scores a candidate reads of it,
/// in the order the test declares them, none where the simulation leaves it
/// out.
#[derive(Debug, Deserialize)]
pub(crate) struct Reported {
    #[serde(default)]
    pub(crate) read: Vec<CandidateScore>,
}

/// A score a candidate reads: its outcome, and its label.
#[derive(Debug, Deserialize)]
pub(crate) struct CandidateScore {
    pub(crate) outcome: String,
    pub(crate) label: String,
}

/// A score computed over an examination's candidates for each section that
/// counts, and each score of several sections.
#[derive(Debug, Deserialize)]
pub(crate) struct CohortSheet {
    pub(crate) scale: CohortScale,
    pub(crate) method: CohortMethod,
}

/// The scale of a cohort score, where it states its mean and deviation.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CohortScale {
    pub(crate) mean: Option<f64>,
    pub(crate) standard_deviation: Option<f64>,
}

/// How a cohort score is computed, with the mean and deviation it is placed
/// at where its scale states none.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CohortMethod {
    pub(crate) method: CohortRule,
    pub(crate) mean: Option<f64>,
    pub(crate) standard_deviation: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CohortRule {
    Standardised,
    #[serde(rename = "irt_2pl")]
    Irt2pl,
}

/// The level each of the scores `of` gives: each row the least score of a
/// level and its name, the least falling from row to row, and the name
/// `below` the least of all, where the owner gives one.
#[derive(Debug, Deserialize)]
pub(crate) struct Levels {
    pub(crate) of: Vec<String>,
    pub(crate) table: Vec<(f64, String)>,
    pub(crate) below: Option<String>,
}

/// The final score across stages: the scores of earlier stages, which the
/// context of the attempt holds, and the test's total, each weighed by its
/// percent as a share of its maximum, on the scale's maximum.
#[derive(Debug, Deserialize)]
pub(crate) struct Stages {
    pub(crate) identifier: String,
    pub(crate) earlier: Vec<Stage>,
    pub(crate) percent: f64,
    pub(crate) scale: StagesScale,
}

/// The score of an earlier stage, a context variable of its identifier.
#[derive(Debug, Deserialize)]
pub(crate) struct Stage {
    pub(crate) identifier: String,
    pub(crate) maximum: f64,
    pub(crate) percent: f64,
}

/// The greatest value of the final score across stages.
#[derive(Debug, Deserialize)]
pub(crate) struct StagesScale {
    pub(crate) maximum: f64,
}

/// A score of several sections together, as their sum.
#[derive(Debug, Deserialize)]
pub(crate) struct Score {
    pub(crate) identifier: String,
    pub(crate) sections: Vec<String>,
    pub(crate) maximum: f64,
    pub(crate) scale: Option<Scale>,
    pub(crate) conversion: Option<Conversion>,
    pub(crate) threshold: Option<Threshold>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Total {
    pub(crate) rule: TotalRule,
    /// The sections and scores it combines, where not the points of every
    /// section that counts: a list for each form of the test, of which a
    /// candidate takes one by the parts they choose.
    #[serde(default, deserialize_with = "forms")]
    pub(crate) of: Option<Vec<Vec<String>>>,
    pub(crate) multiply: Option<f64>,
    pub(crate) divide: Option<f64>,
    pub(crate) round_to: Option<f64>,
    pub(crate) maximum: f64,
    /// The least total with which a candidate passes.
    pub(crate) threshold: Option<Threshold>,
}

/// The scores of each form of the test, which a sheet writes as one list where
/// the test has one form.
fn forms<'de, D: Deserializer<'de>>(
    of: D,
) -> std::result::Result<Option<Vec<Vec<String>>>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Of {
        One(Vec<String>),
        Each(Vec<Vec<String>>),
    }
    let of = Option::deserialize(of)?;
    Ok(of.map(|of| match of {
        Of::One(form) => vec![form],
        Of::Each(forms) => forms,
    }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum TotalRule {
    Sum,
    Mean,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Part {
    pub(crate) identifier: String,
    pub(crate) title: String,
    pub(crate) time_limit: Option<Seconds>,
    /// The time before which the candidate cannot end the part.
    pub(crate) minimum_time: Option<Seconds>,
    /// Present where the part is presented only to a candidate who chose
    /// it, as the context variable `CHOSEN_PARTS` names.
    pub(crate) chosen: Option<Chosen>,
    /// Present where one recording serves every question of the part.
    pub(crate) recording: Option<SharedRecording>,
    pub(crate) navigation: Option<Navigation>,
    pub(crate) routing: Option<Routing>,
    pub(crate) sections: Vec<Section>,
}

impl Part {
    /// Whether a candidate only goes forward in it.
    pub(crate) fn is_linear(&self) -> bool {
        matches!(
            self.navigation,
            Some(Navigation {
                mode: NavigationMode::Linear
            })
        )
    }
}

/// How a candidate moves within a part, where not freely.
#[derive(Debug, Deserialize)]
pub(crate) struct Navigation {
    pub(crate) mode: NavigationMode,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum NavigationMode {
    Linear,
}

/// The parts that follow a router part: the `upper` for a candidate whose
/// points in it reach `at_least`, and the `lower` for any other, who goes on
/// past the `upper` where there is none.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Routing {
    pub(crate) at_least: f64,
    pub(crate) upper: String,
    pub(crate) lower: Option<String>,
}

/// The mark of a part whose questions share one recording; its members are
/// citations.
#[derive(Debug, Deserialize)]
pub(crate) struct SharedRecording {}

/// The mark of a section whose questions each candidate is given in
/// another order; its members are citations.
#[derive(Debug, Deserialize)]
pub(crate) struct Shuffled {}

/// The mark of a part that a candidate chooses; its members are citations.
#[derive(Debug, Deserialize)]
pub(crate) struct Chosen {}

#[derive(Debug, Deserialize)]
pub(crate) struct Seconds {
    pub(crate) seconds: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Section {
    pub(crate) identifier: String,
    pub(crate) title: String,
    pub(crate) questions: Count,
    pub(crate) time_limit: Option<Seconds>,
    /// Present where each candidate is given the questions in another
    /// order.
    pub(crate) shuffled: Option<Shuffled>,
    /// The versions of each question, of which each candidate is given
    /// one.
    pub(crate) parallel_forms: Option<Count>,
    pub(crate) question_kinds: Vec<QuestionKind>,
    /// What its questions share, from the first question to the last; none
    /// share anything where it is absent.
    #[serde(default)]
    pub(crate) sharing: Vec<Sharing>,
    pub(crate) scoring: Scoring,
    pub(crate) maximum: Option<Points>,
    pub(crate) question_weights: Option<Weights>,
    /// The time limit of each question.
    pub(crate) question_time_limit: Option<Seconds>,
    /// The time before which no question of the section is left.
    pub(crate) question_minimum_time: Option<Seconds>,
    pub(crate) scale: Option<Scale>,
    pub(crate) conversion: Option<Conversion>,
    pub(crate) threshold: Option<Threshold>,
}

/// What each question's points count for in its section's, in turn.
#[derive(Debug, Deserialize)]
pub(crate) struct Weights {
    pub(crate) weights: Vec<f64>,
}

impl Section {
    /// Whether its answers count towards the test's scores.
    pub(crate) fn counted(&self) -> bool {
        self.scoring.counted != Some(false)
    }

    /// Whether it holds pages of instructions, and so no question.
    pub(crate) fn is_instructions(&self) -> bool {
        let mut kinds = self.question_kinds.iter();
        kinds.all(|kind| kind.interaction == Interaction::Instructions)
    }

    /// How many numbers of the test its questions take.
    pub(crate) fn numbered_questions(&self) -> usize {
        if self.question_kinds.iter().any(QuestionKind::is_question) {
            self.questions.count
        } else {
            0
        }
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct Count {
    pub(crate) count: usize,
}

/// Groups of questions that follow one another in a section, each of which
/// shares one passage, recording, or schedule, or nothing.
#[derive(Debug, Deserialize)]
pub(crate) struct Sharing {
    /// The number of questions of each group.
    pub(crate) questions: Vec<usize>,
    /// What each group shares.
    pub(crate) shares: Option<Shared>,
    /// The length of a passage: in words, or in characters in Japanese and
    /// Korean.
    pub(crate) length: Option<usize>,
    /// The paragraphs of a passage, which are then lettered.
    pub(crate) paragraphs: Option<usize>,
    /// The texts a passage consists of, where more than one.
    pub(crate) texts: Option<usize>,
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

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct QuestionKind {
    pub(crate) interaction: Interaction,
    /// How many questions of the section are of this kind, following those
    /// of the kind before; the kinds go in turn where none says.
    pub(crate) count: Option<usize>,
    /// How many questions one item holds, where more than one.
    pub(crate) together: Option<usize>,
    /// The seconds of silence with which its recording begins.
    #[serde(default)]
    pub(crate) silent_seconds: u32,
    /// How many right answers one question has, where more than one, each
    /// worth the points of a correct answer.
    pub(crate) answers: Option<usize>,
    pub(crate) choices: Option<usize>,
    /// What the options of a choice are, where not words.
    pub(crate) options: Option<Options>,
    /// What the sentence of a choice asks about.
    pub(crate) sentence: Option<Sentence>,
    /// What a written or spoken answer answers to.
    pub(crate) material: Option<Material>,
    /// The most words of an answer in a gap.
    pub(crate) word_limit: Option<usize>,
    #[serde(default)]
    pub(crate) figure: bool,
    #[serde(default)]
    pub(crate) recording: bool,
    /// The plays of the recording, where more than one.
    pub(crate) plays: Option<u32>,
    /// Who starts the recording, where it does not start by itself.
    pub(crate) started_by: Option<Starter>,
    /// The language of a sentence the question shows, where not Indonesian.
    pub(crate) text: Option<Language>,
    /// Whether the kanji of the sentence carry their reading.
    #[serde(default)]
    pub(crate) furigana: bool,
    /// The language of the directions, where not Indonesian, which are
    /// translated into Indonesian for a candidate who asks for it.
    pub(crate) directions: Option<DirectionsLanguage>,
    pub(crate) counter: Option<Counter>,
    /// Where the text of a written answer may go.
    pub(crate) clipboard: Option<Clipboard>,
    /// The seconds a spoken answer is prepared and recorded for.
    pub(crate) preparation_seconds: Option<u32>,
    pub(crate) response_seconds: Option<u32>,
}

impl QuestionKind {
    /// Whether it is a question, and so has a number in the test: a page of
    /// instructions is none, nor is what candidates say of themselves.
    pub(crate) fn is_question(&self) -> bool {
        self.interaction != Interaction::Instructions
            && self.material != Some(Material::Introduction)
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

/// Who starts a recording that does not start by itself.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Starter {
    Candidate,
}

/// The language of directions translated into Indonesian.
#[derive(Debug, Clone, Copy, Deserialize)]
pub(crate) enum DirectionsLanguage {
    #[serde(rename = "en")]
    English,
}

/// The options of a choice.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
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

/// What the field of a written text counts.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Counter {
    Words,
}

/// Where the text of a written answer may go: `Interaction`, nowhere but its
/// own box.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Clipboard {
    Interaction,
}

/// How a question is answered; `programmes/README.md` describes what the
/// writer writes of each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Interaction {
    Choice,
    MultipleChoice,
    Match,
    Matching,
    Headings,
    TextEntry,
    CompleteText,
    CompleteWords,
    BuildSentence,
    WrongPart,
    WrongWords,
    DropDowns,
    WordBank,
    TypedWords,
    Order,
    Dictation,
    ExtendedText,
    SpokenAnswer,
    /// None: a page that a candidate reads before the part that follows.
    Instructions,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Scoring {
    /// The most a marker gives a question, which the package leaves to be
    /// scored by a person.
    pub(crate) marked_out_of: Option<f64>,
    /// The traits on which the owner's machine scores a response, which the
    /// package leaves to a marker.
    #[serde(default)]
    pub(crate) traits: Vec<Trait>,
    pub(crate) correct: Option<f64>,
    pub(crate) incorrect: Option<f64>,
    pub(crate) weights: Option<Vec<f64>>,
    #[serde(default)]
    pub(crate) unanswered: f64,
    pub(crate) counted: Option<bool>,
}

impl Scoring {
    /// Whether a marker gives the points.
    pub(crate) fn is_marked(&self) -> bool {
        self.marked_out_of.is_some() || !self.traits.is_empty()
    }

    /// Whether a response can lose the points of its traits by one of them.
    pub(crate) fn has_decisive_trait(&self) -> bool {
        self.traits.iter().any(|of| of.decisive)
    }

    /// The most points of the traits of a response together.
    fn most_of_traits(&self) -> f64 {
        let each: Vec<f64> = self.traits.iter().map(|of| of.maximum).collect();
        decimal::sum(&each)
    }

    /// The most points of a question of `kind`.
    pub(crate) fn most(&self, kind: &QuestionKind) -> f64 {
        if !self.traits.is_empty() {
            return self.most_of_traits();
        }
        let best = self.weights.iter().flatten().copied().fold(0.0, f64::max);
        let each = self.marked_out_of.or(self.correct).unwrap_or(best);
        #[expect(
            clippy::cast_precision_loss,
            reason = "a question has far fewer than 2^52 right answers"
        )]
        let answers = kind.answers.unwrap_or(1) as f64;
        decimal::product(&[each, answers])
    }
}

/// A trait of a response, which a marker scores from 0 to its maximum.
#[derive(Debug, Deserialize)]
pub(crate) struct Trait {
    /// The outcome of its score.
    pub(crate) outcome: String,
    pub(crate) maximum: f64,
    /// Whether a response given 0 in it scores nothing in any other.
    #[serde(default)]
    pub(crate) decisive: bool,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Points {
    pub(crate) points: f64,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Threshold {
    pub(crate) minimum: f64,
}

/// The scale the owner reports a score on.
#[derive(Debug, Deserialize)]
pub(crate) struct Scale {
    pub(crate) minimum: f64,
    pub(crate) maximum: f64,
}

/// The table that converts points into a score on the scale: each row the
/// least points and the score they give.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Conversion {
    #[serde(default)]
    pub(crate) table: Vec<(f64, f64)>,
    /// The step of the scores of a straight line, where the sheet states one
    /// in place of a table.
    round_to: Option<f64>,
}

impl Conversion {
    /// Writes the table of the straight line, where the sheet states one: no
    /// points give the least score of `scale` and `most` points its greatest,
    /// and each score begins at the points, in hundredths, that round to it,
    /// the half up.
    fn draw(&mut self, most: f64, scale: &Scale) {
        let Some(step) = self.round_to else { return };
        let steps = ((scale.maximum - scale.minimum) / step).ceil();
        let least = |at: f64| ((at - 0.5) * most * 100.0 / steps).ceil() / 100.0;
        self.table = iter::successors(Some(steps), |at| Some(at - 1.0))
            .take_while(|at| *at > 0.0)
            .map(|at| (least(at), scale.minimum + at * step))
            .chain([(0.0, scale.minimum)])
            .collect();
    }
}

impl FormatSheet {
    /// The format sheet `sheet`, which its schema has accepted.
    pub(crate) fn new(sheet: &Value) -> Result<Self> {
        let mut sheet = Self::deserialize(sheet)?;
        let sections = sheet.parts.iter_mut().flat_map(|part| &mut part.sections);
        let sections = sections.map(|section| {
            let most = section.maximum.as_ref().map(|maximum| maximum.points);
            (&mut section.conversion, most, &section.scale)
        });
        let scores = sheet.scores.iter_mut();
        let scores = scores.map(|score| (&mut score.conversion, Some(score.maximum), &score.scale));
        for converted in sections.chain(scores) {
            if let (Some(conversion), Some(most), Some(scale)) = converted {
                conversion.draw(most, scale);
            }
        }
        Ok(sheet)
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
        let leads =
            |routing: &Routing| routing.upper == part || routing.lower.as_deref() == Some(part);
        let parts = self.parts.iter();
        parts
            .filter(|router| router.routing.as_ref().is_some_and(leads))
            .collect()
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
            if !scoring.traits.is_empty() {
                scoring.marked_out_of = Some(scoring.most_of_traits());
                scoring.traits.clear();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::FormatSheet;
    use crate::test_material::programme;

    #[test]
    fn a_straight_line_gives_each_number_of_points_the_score_nearest_to_its_share() {
        // programmes/coverage#Neighbouring numbers of right answers
        let mut format = programme().format;
        let scale = json!({ "minimum": 5, "maximum": 495, "demands": [] });
        let line = json!({ "roundTo": 5, "demands": [] });
        let section = &mut format["parts"][0]["sections"][0];
        section["maximum"]["points"] = json!(100);
        section["scale"] = scale.clone();
        section["conversion"] = line.clone();
        format["scores"] = json!([{
            "identifier": "BOTH", "sections": ["listening1", "reading1"], "maximum": 100,
            "scale": scale, "conversion": line,
        }]);
        let sheet = FormatSheet::new(&format).expect("the sheet is read");
        for conversion in [
            &sheet.parts[0].sections[0].conversion,
            &sheet.scores[0].conversion,
        ] {
            let table = &conversion.as_ref().expect("a conversion").table;
            for points in 0..=100_u32 {
                let row = table.iter().find(|(least, _)| *least <= f64::from(points));
                let nearest = 5 + 5 * ((98 * points + 50) / 100);
                assert_eq!(row.expect("a row").1, f64::from(nearest), "{points} points");
            }
        }
    }
}
