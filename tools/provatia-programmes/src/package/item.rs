//! An item of the reference simulation: its declarations, its body, its
//! response processing, and its explanation, around its kind of question.

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use super::cohort_scores::{DIFFICULTY, DISCRIMINATION, difficulty};
use super::directions::in_both_languages;
use super::element::{Element, document, element, empty, line};
use super::media::Media;
use super::processing;
use super::question::{
    Mapping, Question, Response, build_sentence, choice, complete_text, complete_words,
    extended_text, matching, matching_gaps, multiple_choice, spoken_answer, table, text_entry,
    translated_directions, wrong_part,
};
use super::right_parts::{dictation, drop_downs, order, typed_words, word_bank, wrong_words};
use super::scoring_rules::match_correct;
use super::{SCHEMA, declared};
use crate::Result;
use crate::format_sheet::{
    Interaction, Positive, QuestionKind, Recording, Scoring, Section, Starter, Trait,
};
use crate::layout::Item;

/// The outcome whose value `EXPLANATION` shows an item's explanation, which
/// its response processing sets whatever the response.
pub(super) const FEEDBACK: &str = "FEEDBACK";

/// The item `placed` of `section`, `identifier` in the package `package`,
/// whose first question is the `number`-th of the test, and which refers to
/// `stimuli`.
/// Its correct answer, or its best option, moves along the options from one
/// item to the next; an item of a section that counts for nothing has none.
/// Its response processing scores it, unless a marker does or it counts for
/// nothing, and then shows its explanation.
/// Where `estimated`, an ability is estimated from its items, each of which
/// declares its parameters.
pub(super) fn item(
    (package, identifier): (&str, &str),
    number: usize,
    placed: &Item<'_>,
    section: &Section,
    stimuli: &[String],
    estimated: bool,
) -> Result<String> {
    let kind = placed.kind;
    let index = placed.first;
    let scoring = &section.scoring;
    if let Some(what) = refusal(placed, section, estimated) {
        return Err(format!("{identifier}: {what}").into());
    }
    let questions = if kind.is_question() {
        placed.questions
    } else {
        0
    };
    let Some(question) = question(identifier, number, placed, section)? else {
        return Ok(instructions(&declared(package, identifier)));
    };
    let mut held = declarations(&question, section, kind, estimated);
    if estimated {
        held.extend(item_parameters(index));
    }
    held.push(outcome(FEEDBACK, "identifier", ""));
    held.extend(stimuli.iter().map(|stimulus| {
        empty(format!(
            r#"qti-assessment-stimulus-ref identifier="{stimulus}" href="../stimuli/{stimulus}.xml""#
        ))
    }));
    let is_scored = section.counted() && !scoring.is_marked();
    let mut rules = match question.processing {
        _ if !is_scored => Vec::new(),
        Some(rules) => rules,
        None => {
            let (correct, incorrect) = scoring.of_answers();
            match_correct(correct, incorrect)
        }
    };
    rules.push(processing::set(
        FEEDBACK,
        processing::identifier("EXPLANATION"),
    ));
    let recording = kind.recording();
    let recording = recording.map(|recording| recording_played(kind, recording));
    let mut body = Vec::from_iter(recording);
    body.extend(question.body);
    body.extend(marking_rule(scoring.traits()));
    body.push(explanation());
    held.push(element("qti-item-body", body));
    if kind.directions.is_some() {
        held.push(translated_directions());
    }
    held.push(element("qti-response-processing", rules));
    let stated = match questions {
        1 => String::new(),
        _ => format!(r#" data-questions="{questions}""#),
    };
    let title = titled(number, questions);
    let identifier = declared(package, identifier);
    Ok(assessment_item(&identifier, &title, &stated, held))
}

/// What its kind gives the item `placed` of `section`, whose first question
/// is the `number`-th of the test, or none for a page of instructions.
fn question(
    identifier: &str,
    number: usize,
    placed: &Item<'_>,
    section: &Section,
) -> Result<Option<Question>> {
    let kind = placed.kind;
    let scoring = &section.scoring;
    Ok(Some(match kind.interaction {
        Interaction::Choice => choice(identifier, placed, scoring, section.counted())?,
        Interaction::MultipleChoice => multiple_choice(identifier, number, placed, scoring)?,
        Interaction::Match => table(identifier, number, placed)?,
        Interaction::TextEntry => text_entry(placed.first),
        Interaction::ExtendedText => extended_text(kind),
        Interaction::Matching => matching(identifier, placed, scoring)?,
        Interaction::MatchingGaps => matching_gaps(identifier, placed, scoring)?,
        Interaction::CompleteText => complete_text(identifier, placed, scoring)?,
        Interaction::CompleteWords => complete_words(identifier, placed, scoring)?,
        Interaction::BuildSentence => build_sentence(identifier, kind)?,
        Interaction::WrongPart => wrong_part(placed.first),
        Interaction::SpokenAnswer => spoken_answer(identifier, kind)?,
        Interaction::Instructions => return Ok(None),
        Interaction::DropDowns => drop_downs(identifier, kind, scoring)?,
        Interaction::WordBank => word_bank(identifier, kind, scoring)?,
        Interaction::TypedWords => typed_words(identifier, kind, scoring)?,
        Interaction::Order => order(identifier, kind, scoring)?,
        Interaction::WrongWords => wrong_words(identifier, kind, scoring)?,
        Interaction::Dictation => dictation(identifier, kind, scoring)?,
    }))
}

/// The identifiers of the responses to the questions of the item `placed` of
/// `section`, without that which counts the plays of its recording.
pub(super) fn responses(placed: &Item<'_>, section: &Section) -> Result<Vec<String>> {
    // Which answers are right follows from the number, and nothing else does.
    let question = question(&section.identifier, 1, placed, section)?;
    let responses = question.into_iter().flat_map(|question| question.responses);
    Ok(responses.map(|response| response.identifier).collect())
}

/// The responses that answer rightly the questions at `answered`, from 0, of
/// the item `placed` of `section`, whose first question is the `number`-th of
/// the test.
pub(crate) fn right_answers(
    number: usize,
    placed: &Item<'_>,
    section: &Section,
    answered: &[usize],
) -> Result<Map<String, Value>> {
    if answered.is_empty() {
        return Ok(Map::new());
    }
    let question = question(&section.identifier, number, placed, section)?;
    let responses = question.map_or_else(Vec::new, |question| question.responses);
    // The questions of an item share its correct values evenly, in order.
    let share = responses.iter().map(|of| of.correct.len()).sum::<usize>() / placed.questions;
    if share == 0 {
        return Err(format!("question {} has no right answer", placed.first + 1).into());
    }
    let mut given = Map::new();
    let mut before = 0;
    for response in responses {
        let values = response.correct.iter().zip(before..);
        let values = values.filter(|(_, index)| answered.contains(&(index / share)));
        let values = values.map(|(value, _)| match response.base_type {
            "directedPair" => Ok(json!(value.split(' ').collect::<Vec<_>>())),
            "integer" => Ok(json!(value.parse::<i64>()?)),
            _ => Ok(json!(value)),
        });
        let values = values.collect::<Result<Vec<_>>>()?;
        before += response.correct.len();
        let base_type = response.base_type;
        let value = match &values[..] {
            [] => continue,
            [value] if response.cardinality == "single" => json!({ "base": { base_type: value } }),
            values => json!({ "list": { base_type: values } }),
        };
        given.insert(response.identifier, value);
    }
    Ok(given)
}

/// The title of an item, by which staff find it: the numbers of its questions
/// through the whole package, of which no candidate need be given every one,
/// or what an answer is that is no question.
fn titled(number: usize, questions: usize) -> String {
    match questions {
        0 => "Perkenalan diri".to_owned(),
        1 => format!("Soal nomor {number}"),
        _ => format!("Soal nomor {number} sampai {}", number + questions - 1),
    }
}

/// The document of the item `identifier`, titled `title`, with `attributes`
/// of its own, which holds `held`.
fn assessment_item(identifier: &str, title: &str, attributes: &str, held: Vec<Element>) -> String {
    let tag = format!(
        "qti-assessment-item {SCHEMA}\n    identifier=\"{identifier}\" title=\"{title}\" adaptive=\"false\" time-dependent=\"false\" xml:lang=\"id\"{attributes}"
    );
    document(&element(tag, held))
}

/// The page of instructions that templates hold, with its identifier, which
/// follows from its text, so that a page of another text is another item.
pub(crate) fn instructions_page() -> (String, String) {
    let digest = Sha256::digest(instructions(""));
    let digest = base16ct::lower::encode_string(&digest[..8]);
    let identifier = format!("instructions-{digest}");
    let page = instructions(&identifier);
    (identifier, page)
}

/// The item of a page of instructions, which asks for no answer and stands
/// for no question.
fn instructions(identifier: &str) -> String {
    let text = in_both_languages([
        "Waktu bagian berikutnya berjalan setelah Anda melanjutkan dari halaman ini.".to_owned(),
        "The time of the next part runs once you go on from this page.".to_owned(),
    ]);
    let body = element("qti-item-body", text);
    let title = "Petunjuk (Instructions)";
    assessment_item(identifier, title, r#" data-questions="0""#, vec![body])
}

/// Why the item `placed` of `section`, from which an ability is `estimated`
/// or not, cannot be written, if it cannot.
fn refusal(placed: &Item<'_>, section: &Section, estimated: bool) -> Option<&'static str> {
    let kind = placed.kind;
    let scoring = &section.scoring;
    let holds_several = matches!(
        kind.interaction,
        Interaction::Choice
            | Interaction::MultipleChoice
            | Interaction::Matching
            | Interaction::MatchingGaps
            | Interaction::CompleteText
            | Interaction::CompleteWords
    );
    let is_chosen = matches!(
        kind.interaction,
        Interaction::MultipleChoice | Interaction::WrongWords
    );
    let has_answers = is_chosen
        || matches!(
            kind.interaction,
            Interaction::DropDowns
                | Interaction::WordBank
                | Interaction::TypedWords
                | Interaction::Order
                | Interaction::Dictation
        );
    let takes_back = section.counted()
        && !matches!(**scoring, Scoring::Answers { incorrect, .. } if incorrect == 0.0);
    let several_answers = kind.answers().is_some();
    let several_questions = placed.questions > 1;
    let stands_apart = !section.counted() && section.numbered_questions() == 0;
    let refused = [
        // map_response.xml, and the processing of the other kinds, score a
        // question without a response 0.
        (
            scoring.of_no_answer() != 0.0,
            "the writer scores an unanswered question 0",
        ),
        (
            section.counted() && kind.is_marked() != scoring.is_marked(),
            "a marker scores a written text or a spoken answer, and nothing else",
        ),
        (
            kind.interaction != Interaction::Choice && matches!(**scoring, Scoring::Weights { .. }),
            "weights score only a question of one option",
        ),
        (
            !kind.is_question() && !stands_apart,
            "what is no question, such as a page of instructions, stands only in a section that holds nothing else and does not count",
        ),
        (
            several_answers && !has_answers,
            "a question of its kind has one right answer",
        ),
        (
            several_answers && several_questions,
            "a question of several right answers is alone in its item",
        ),
        (
            several_answers && takes_back && !is_chosen,
            "several right answers each give points, and only options and words chosen take some back",
        ),
        (
            several_questions && !holds_several,
            "an item of its kind holds one question",
        ),
        (
            several_questions && takes_back,
            "several questions of an item each give points for a correct answer alone",
        ),
        (
            estimated
                && (several_answers
                    || several_questions
                    || matches!(**scoring, Scoring::Weights { .. })),
            "an ability is estimated from items of one question with one right answer",
        ),
    ];
    let mut refused = refused.into_iter();
    refused.find_map(|(is_refused, why)| is_refused.then_some(why))
}

/// The declarations of the responses of `question`, of `kind`, with the plays
/// of its recording, which the media interaction counts, and of the scores
/// that `section` gives it, where it counts: with the greatest where an ability
/// is `estimated` from it, which that makes a right answer.
fn declarations(
    question: &Question,
    section: &Section,
    kind: &QuestionKind,
    estimated: bool,
) -> Vec<Element> {
    let scoring = &section.scoring;
    let is_scored = section.counted() && !scoring.is_marked();
    let responses = question.responses.iter();
    let mut declared: Vec<Element> = responses
        .map(|response| response_declaration(response, is_scored))
        .collect();
    if kind.recording().is_some() {
        declared.push(empty(
            r#"qti-response-declaration identifier="PLAYS" cardinality="single" base-type="integer""#,
        ));
    }
    let marked = |identifier: &str, scorer: &str, maximum: Positive| {
        let maximum = maximum.get();
        let attributes =
            format!(r#" external-scored="{scorer}" normal-minimum="0" normal-maximum="{maximum}""#);
        outcome(identifier, "float", &attributes)
    };
    if is_scored {
        let greatest = estimated.then(|| scoring.of_answers().0);
        let greatest = greatest.map(|points| format!(r#" normal-maximum="{points}""#));
        declared.push(outcome("SCORE", "float", &greatest.unwrap_or_default()));
    } else if let Scoring::Marked { marked_out_of } = **scoring {
        declared.push(marked("SCORE", "human", marked_out_of));
    }
    let traits = scoring.traits().iter();
    declared.extend(traits.map(|of| marked(&of.outcome, "externalMachine", of.maximum)));
    declared
}

/// The declaration of the outcome `identifier` of `base_type`, with
/// `attributes` of its own.
fn outcome(identifier: &str, base_type: &str, attributes: &str) -> Element {
    empty(format!(
        r#"qti-outcome-declaration identifier="{identifier}" cardinality="single" base-type="{base_type}"{attributes}"#
    ))
}

/// The declaration of `response`, with its correct values and its mapping
/// where it is `scored` here.
fn response_declaration(response: &Response, scored: bool) -> Element {
    let Response {
        identifier,
        cardinality,
        base_type,
        correct,
        mapping,
    } = response;
    let correct = correct.iter().map(|value| line("qti-value", value));
    let correct = element("qti-correct-response", correct);
    let mapping = mapping.as_ref().map(|mapping| {
        let Mapping {
            entries,
            other,
            from_zero,
        } = mapping;
        let least = if *from_zero {
            r#" lower-bound="0""#
        } else {
            ""
        };
        let entries = entries.iter().map(|(value, points)| {
            empty(format!(
                r#"qti-map-entry map-key="{value}" mapped-value="{points}""#
            ))
        });
        element(
            format!(r#"qti-mapping{least} default-value="{other}""#),
            entries,
        )
    });
    let held = scored.then_some([Some(correct), mapping]);
    element(
        format!(
            r#"qti-response-declaration identifier="{identifier}" cardinality="{cardinality}" base-type="{base_type}""#
        ),
        held.into_iter().flatten().flatten(),
    )
}

/// What a marker reads of the decisive ones of `traits`, where there are
/// any: that the others count for nothing where one of them is 0.
fn marking_rule(traits: &[Trait]) -> Option<Element> {
    let decisive = traits.iter().filter(|of| of.decisive);
    let decisive: Vec<&str> = decisive.map(|of| of.outcome.as_str()).collect();
    if decisive.is_empty() {
        return None;
    }
    let decisive = decisive.join(" atau ");
    let rule =
        format!("Jawaban yang mendapat 0 untuk {decisive} tidak mendapat nilai dari aspek lain.");
    let content = element("qti-content-body", [line("p", rule)]);
    let tag = r#"qti-rubric-block view="scorer" use="scoring""#;
    Some(element(tag, [content]))
}

/// The declarations of the discrimination and the difficulty of the item at
/// `index` of its section, from which an ability is estimated.
fn item_parameters(index: usize) -> [Element; 2] {
    [(DISCRIMINATION, 1.0), (DIFFICULTY, difficulty(index))].map(|(identifier, value)| {
        let tag = format!(
            r#"qti-outcome-declaration identifier="{identifier}" cardinality="single" base-type="float""#
        );
        line(tag, format!("<qti-default-value><qti-value>{value}</qti-value></qti-default-value>"))
    })
}

/// The media interaction that plays the `recording` of an item of `kind` as
/// often as the kind says at most, counting its plays in `PLAYS`: starting by
/// itself where no candidate starts it, and playing again by itself while
/// plays remain, unless the candidate starts each.
fn recording_played(kind: &QuestionKind, recording: Recording) -> Element {
    let plays = kind.plays();
    let autostart = kind.started_by.is_none();
    let again = if plays > 1 && kind.started_by != Some(Starter::Candidate) {
        r#" loop="true""#
    } else {
        ""
    };
    let recording = Media::Recording(recording).path();
    let audio = empty(format!(r#"audio src="../{recording}" controls="controls""#));
    let tag = format!(
        r#"qti-media-interaction response-identifier="PLAYS" autostart="{autostart}"{again} max-plays="{plays}""#
    );
    element(tag, [audio])
}

/// The feedback block of the explanation of an item, shown once response
/// processing sets [`FEEDBACK`] to `EXPLANATION`: after the test, in a test
/// part that submits simultaneously and shows feedback.
fn explanation() -> Element {
    let text = line("p", "Pembahasan soal ini.");
    let tag = format!(
        r#"qti-feedback-block outcome-identifier="{FEEDBACK}" identifier="EXPLANATION" show-hide="show""#
    );
    element(tag, [element("qti-content-body", [text])])
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use crate::package::TEST;
    use crate::test_material::{changed, cited, programme, written_file};

    /// The format whose first section has questions of `kind`, scored by
    /// `scoring`, and a maximum only where they have points.
    fn format(kind: &Value, scoring: &Value) -> Value {
        let maximum = scoring["correct"].is_number();
        let maximum = maximum.then(|| cited(json!({ "points": 50 })));
        changed(json!({
            "/parts/0/sections/0/questionKinds": cited(json!([kind])),
            "/parts/0/sections/0/scoring": cited(scoring.clone()),
            "/parts/0/sections/0/maximum": maximum,
        }))
    }

    #[test]
    fn each_question_is_solved_and_explained_after_the_test() {
        let format = programme().format;
        let test = written_file(&format, TEST);
        let shows = r#"<qti-item-session-control show-feedback="true" show-solution="true"/>"#;
        assert_eq!(test.matches(shows).count(), 2, "{test}");
        let item = written_file(&format, "items/reading1-01.xml");
        for held in [
            r#"identifier="toefl-itp-reading1-01" title="Soal nomor 51" "#,
            r#"<qti-feedback-block outcome-identifier="FEEDBACK" identifier="EXPLANATION" show-hide="show">"#,
            "<p>Pembahasan soal ini.</p>",
            r#"    <qti-set-outcome-value identifier="FEEDBACK">
      <qti-base-value base-type="identifier">EXPLANATION</qti-base-value>
    </qti-set-outcome-value>
  </qti-response-processing>"#,
        ] {
            assert!(item.contains(held), "{held}: {item}");
        }
    }

    #[test]
    fn what_is_no_question_has_a_title_and_leaves_the_first_number_to_the_next() {
        // programmes/coverage#Introduction before the questions
        let introduction = json!({
            "interaction": "spokenAnswer", "material": "introduction",
            "preparationSeconds": 20, "responseSeconds": 30,
        });
        let instructions = json!({ "interaction": "instructions" });
        for (kind, title, answers) in [
            (introduction, "Perkenalan diri", 1),
            (instructions, "Petunjuk (Instructions)", 0),
        ] {
            let format = format(&kind, &json!({ "counted": false }));
            let item = written_file(&format, "items/listening1-01.xml");
            assert!(
                item.contains(&format!(
                    r#"identifier="toefl-itp-listening1-01" title="{title}" "#
                )) && item.contains(r#" data-questions="0">"#)
                    && item.matches("<qti-response-declaration ").count() == answers,
                "{item}"
            );
            let next = written_file(&format, "items/reading1-01.xml");
            assert!(next.contains(r#" title="Soal nomor 1" "#), "{next}");
        }
    }

    #[test]
    fn an_item_of_several_questions_says_how_many_and_a_table_of_statements_does_not() {
        // kernel/candidate-session#Questions an item stands for
        // programmes/coverage#Items of several questions
        let points = json!({ "correct": 1, "incorrect": 0, "unanswered": 0 });
        let words = format(
            &json!({ "interaction": "completeWords", "together": 10 }),
            &points,
        );
        let test = written_file(&words, TEST);
        let items = r#"<qti-assessment-item-ref identifier="listening1-"#;
        assert_eq!(test.matches(items).count(), 5, "{test}");
        for first in ["01", "11", "21", "31", "41"] {
            let item = written_file(&words, &format!("items/listening1-{first}.xml"));
            assert!(item.contains(r#" data-questions="10""#), "{item}");
        }
        let table = format(&json!({ "interaction": "match", "choices": 2 }), &points);
        let table = written_file(&table, "items/listening1-01.xml");
        assert!(!table.contains("data-questions"), "{table}");
    }

    #[test]
    fn each_trait_of_a_response_has_its_range_and_its_marker_reads_which_of_them_decide() {
        let traits = json!({ "traits": [
            { "outcome": "CONTENT", "maximum": 4, "decisive": true },
            { "outcome": "FORM", "maximum": 1, "decisive": true },
            { "outcome": "GRAMMAR", "maximum": 2 },
        ] });
        let mut format = format(&json!({ "interaction": "extendedText" }), &traits);
        format["parts"][0]["sections"][0]["maximum"] = cited(json!({ "points": 350 }));
        let item = written_file(&format, "items/listening1-01.xml");
        for (of, maximum) in [("CONTENT", 4), ("FORM", 1), ("GRAMMAR", 2)] {
            let declared = format!(
                r#"<qti-outcome-declaration identifier="{of}" cardinality="single" base-type="float" external-scored="externalMachine" normal-minimum="0" normal-maximum="{maximum}"/>"#
            );
            assert!(item.contains(&declared), "{item}");
        }
        let told = "<p>Jawaban yang mendapat 0 untuk CONTENT atau FORM tidak mendapat nilai dari aspek lain.</p>";
        let marker = r#"<qti-rubric-block view="scorer" use="scoring">"#;
        assert!(item.contains(told) && item.contains(marker), "{item}");
        assert!(!item.contains("SCORE"), "{item}");
    }

    #[test]
    fn a_recording_starts_by_itself_or_by_the_candidate_and_plays_as_often_as_the_sheet_says() {
        let mut kind =
            json!({ "interaction": "choice", "choices": 4, "recording": true, "plays": 2 });
        let points = json!({ "correct": 1, "incorrect": 0, "unanswered": 0 });
        for (starter, plays) in [
            (None, r#"autostart="true" loop="true" max-plays="2">"#),
            (Some("candidate"), r#"autostart="false" max-plays="2">"#),
            (
                Some("candidateOnce"),
                r#"autostart="false" loop="true" max-plays="2">"#,
            ),
        ] {
            if let Some(starter) = starter {
                kind["startedBy"] = json!(starter);
            }
            let item = written_file(&format(&kind, &points), "items/listening1-01.xml");
            assert!(item.contains(plays), "{starter:?}: {item}");
        }
    }
}
