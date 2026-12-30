//! Questions of several right parts, each of which scores by itself: gaps
//! filled from lists, from words to move, or by typing, paragraphs put in
//! order, wrong words marked, and a sentence written as it is heard.

use std::ops::RangeInclusive;

use super::element::{element, line};
use super::processing::{self, variable};
use super::question::{
    LABELS, Question, RESPONSE, Response, english, gap_match, hottext, interaction, option,
    text_box, typed_gap,
};
use super::scoring_rules::{add_where, map_response, sum_of};
use super::texts::{AFTER_GAPS, DICTATED, GAPS, Gap, OTHER_WORDS, PARAGRAPHS, TRANSCRIPT};
use crate::Result;
use crate::format_sheet::{QuestionKind, Scoring};

/// A text whose gaps are each filled from a list of its own.
pub(super) fn drop_downs(
    identifier: &str,
    kind: &QuestionKind,
    scoring: &Scoring,
) -> Result<Question> {
    let answers = right_answers(identifier, kind, 1..=GAPS.len(), |_| {
        Some(GAPS[0].offered.len())
    })?;
    let labelled = |gap: &Gap| LABELS.into_iter().zip(gap.offered);
    let responses: Vec<Response> = GAPS[..answers]
        .iter()
        .zip(1..)
        .map(|(gap, number)| {
            let right = labelled(gap).filter(|(_, offered)| *offered == gap.word);
            Response {
                identifier: format!("G{number}"),
                ..Response::new(
                    "single",
                    "identifier",
                    right.map(|(label, _)| label.to_string()).collect(),
                )
            }
        })
        .collect();
    let text = gapped_text(answers, |number, gap| {
        let list: Vec<String> = labelled(gap)
            .map(|(label, offered)| {
                format!(r#"<qti-inline-choice identifier="{label}">{offered}</qti-inline-choice>"#)
            })
            .collect();
        format!(
            r#"<qti-inline-choice-interaction response-identifier="G{number}">{}</qti-inline-choice-interaction>"#,
            list.concat()
        )
    });
    Ok(Question {
        processing: Some(sum_of(&responses, scoring.of_answers().0)),
        responses,
        body: vec![
            line("p", "Pilih kata yang tepat untuk setiap rumpang."),
            english(text),
        ],
    })
}

/// A text into whose gaps words are moved, some of which belong nowhere.
pub(super) fn word_bank(
    identifier: &str,
    kind: &QuestionKind,
    scoring: &Scoring,
) -> Result<Question> {
    let answers = right_answers(identifier, kind, 1..=GAPS.len(), |answers| {
        Some(answers + OTHER_WORDS.len())
    })?;
    let mut words: Vec<&str> = GAPS[..answers].iter().map(|gap| gap.word).collect();
    words.extend(OTHER_WORDS);
    words.sort_unstable();
    let mut right = Vec::new();
    let text = gapped_text(answers, |number, gap| {
        let place = words.iter().take_while(|word| **word != gap.word).count();
        right.push(format!("W{} G{number}", place + 1));
        format!(r#"<qti-gap identifier="G{number}"/>"#)
    });
    let words = words.iter().zip(1..).map(|(word, place)| {
        let text = format!(r#"<span xml:lang="en">{word}</span>"#);
        (format!("W{place}"), text)
    });
    let prompt = "Pindahkan kata yang tepat ke setiap rumpang. Beberapa kata tidak terpakai.";
    Ok(Question {
        responses: vec![Response::new("multiple", "directedPair", right).each(RESPONSE, scoring)],
        body: vec![gap_match(prompt, words, [english(text)])],
        processing: Some(map_response()),
    })
}

/// A text that is heard, in whose gaps the words that it lacks are typed.
pub(super) fn typed_words(
    identifier: &str,
    kind: &QuestionKind,
    scoring: &Scoring,
) -> Result<Question> {
    let answers = right_answers(identifier, kind, 1..=GAPS.len(), |_| None)?;
    let mut responses = Vec::new();
    let text = gapped_text(answers, |number, gap| {
        let (typed, response) = typed_gap(format!("G{number}"), &[gap.word], 15, "", scoring);
        responses.push(response);
        typed
    });
    Ok(Question {
        processing: Some(sum_of(&responses, 1.0)),
        responses,
        body: vec![
            line(
                "p",
                "Dengarkan, lalu ketik kata yang hilang di setiap rumpang.",
            ),
            english(text),
        ],
    })
}

/// The places in the text of the paragraphs of [`PARAGRAPHS`] as they are
/// shown, in which none follows the one it follows in the text.
const SHOWN_PARAGRAPHS: [usize; PARAGRAPHS.len()] = [3, 1, 4, 0, 2];

/// The paragraphs of a text, moved into an order from a list of them, with
/// the points of a correct answer for each two that follow one another there
/// as they do in the text.
pub(super) fn order(identifier: &str, kind: &QuestionKind, scoring: &Scoring) -> Result<Question> {
    let paragraphs = 1 + right_answers(identifier, kind, 1..=PARAGRAPHS.len() - 1, |pairs| {
        Some(pairs + 1)
    })?;
    let mut right = vec![' '; paragraphs];
    let mut options = Vec::new();
    let shown = SHOWN_PARAGRAPHS.into_iter();
    let shown = shown.filter(|place| *place < paragraphs);
    for (label, place) in LABELS.into_iter().zip(shown) {
        right[place] = label;
        let text = format!(r#"<span xml:lang="en">{}</span>"#, PARAGRAPHS[place]);
        options.push(option(label, text));
    }
    let tag = format!(
        r#"qti-order-interaction response-identifier="RESPONSE" min-choices="1" max-choices="{paragraphs}""#
    );
    let prompt = "Susun paragraf-paragraf ini menurut urutannya dalam teks.";
    let pairs = right.windows(2).map(|pair| {
        let pair = element("qti-ordered", pair.iter().map(processing::identifier));
        element("qti-contains", [variable(RESPONSE), pair])
    });
    Ok(Question {
        processing: Some(add_where(pairs, scoring.of_answers().0)),
        responses: vec![Response::new(
            "ordered",
            "identifier",
            right.iter().map(char::to_string).collect(),
        )],
        body: vec![interaction(tag, prompt, options)],
    })
}

/// A text that is heard, every word of which can be marked, those that
/// differ from what is heard to be. A full stop or a comma stands outside its
/// word, so that the words are targets in a text, which WCAG 2.2 lets be as
/// small as a short word is (success criterion 2.5.8).
pub(super) fn wrong_words(
    identifier: &str,
    kind: &QuestionKind,
    scoring: &Scoring,
) -> Result<Question> {
    let mut wrong = Vec::new();
    let words: Vec<String> = TRANSCRIPT
        .split(' ')
        .enumerate()
        .map(|(place, word)| {
            let marked = format!("W{}", place + 1);
            let word = word.strip_prefix('*').map_or(word, |word| {
                wrong.push(marked.clone());
                word
            });
            let letters = word.trim_end_matches(['.', ',']);
            let after = &word[letters.len()..];
            format!(r#"<qti-hottext identifier="{marked}">{letters}</qti-hottext>{after}"#)
        })
        .collect();
    right_answers(identifier, kind, wrong.len()..=wrong.len(), |_| None)?;
    let prompt = "Dengarkan, lalu tandai kata yang berbeda dari yang Anda dengar.";
    Ok(Question {
        responses: vec![Response::new("multiple", "identifier", wrong).each(RESPONSE, scoring)],
        body: vec![hottext(0, prompt, words.join(" "))],
        processing: Some(map_response()),
    })
}

/// A sentence typed as it is heard, with the points of a correct answer for
/// each of its words that the answer holds, whatever the case of the word's
/// first letter.
pub(super) fn dictation(
    identifier: &str,
    kind: &QuestionKind,
    scoring: &Scoring,
) -> Result<Question> {
    right_answers(identifier, kind, DICTATED.len()..=DICTATED.len(), |_| None)?;
    let held = DICTATED.iter().map(|word| {
        let (first, rest) = word.split_at(1);
        let either = format!("[{}{}]", first.to_uppercase(), first.to_lowercase());
        let tag = format!(r#"qti-pattern-match pattern="([\s\S]*\W)?{either}{rest}(\W[\s\S]*)?""#);
        element(tag, [variable(RESPONSE)])
    });
    Ok(Question {
        processing: Some(add_where(held, scoring.of_answers().0)),
        responses: vec![Response::new(
            "single",
            "string",
            vec![format!("{}.", DICTATED.join(" "))],
        )],
        body: vec![text_box(kind, "Ketik kalimat yang Anda dengar.")],
    })
}

/// The right answers of a question of `kind`. Refuses a number that the
/// writer's text cannot have, which has those of `held`, and choices other
/// than `choices` gives for it.
fn right_answers(
    identifier: &str,
    kind: &QuestionKind,
    held: RangeInclusive<usize>,
    choices: impl Fn(usize) -> Option<usize>,
) -> Result<usize> {
    let Some(answers) = kind.answers().filter(|answers| held.contains(answers)) else {
        let (least, most) = held.into_inner();
        return Err(format!(
            "{identifier}: the writer's text has from {least} to {most} right answers"
        )
        .into());
    };
    let choices = choices(answers);
    if kind.choices() == choices {
        return Ok(answers);
    }
    Err(format!(
        "{identifier}: {answers} right answers have {} choices",
        choices.unwrap_or_default()
    )
    .into())
}

/// The text of [`GAPS`] with what `written` puts in each of the first
/// `answers`, given its number, and with its own word in each other.
fn gapped_text(answers: usize, mut written: impl FnMut(usize, &Gap) -> String) -> String {
    let gaps = GAPS.iter().zip(1..);
    let text: String = gaps
        .map(|(gap, number)| {
            let filled = if number > answers {
                gap.word.to_owned()
            } else {
                written(number, gap)
            };
            gap.before.to_owned() + &filled
        })
        .collect();
    text + AFTER_GAPS
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use crate::test_material::{changed, cited, scores_of, written_file};

    /// The first question of `kind`, each right part of which has a point.
    fn item(kind: &Value, incorrect: i32) -> String {
        let points = json!({ "correct": 1, "incorrect": incorrect, "unanswered": 0 });
        let format = changed(json!({
            "/parts/0/sections/0/questionKinds": cited(json!([kind])),
            "/parts/0/sections/0/scoring": cited(points),
        }));
        written_file(&format, "items/listening1-01.xml")
    }

    /// The scores of `answers` to the first question of `kind`.
    fn scored(kind: &Value, incorrect: i32, answers: &[Value]) -> Vec<f64> {
        scores_of(&item(kind, incorrect), answers)
    }

    fn identifiers(chosen: &[&str]) -> Value {
        json!({ "RESPONSE": { "list": { "identifier": chosen } } })
    }

    fn text(written: &str) -> Value {
        json!({ "RESPONSE": { "base": { "string": written } } })
    }

    #[test]
    fn each_gap_filled_from_its_list_scores() {
        let kind = json!({ "interaction": "dropDowns", "choices": 4, "answers": 5 });
        let filled = |words: [&str; 5]| {
            let gaps = words.iter().zip(1..).map(|(label, gap)| {
                let chosen = json!({ "base": { "identifier": label } });
                (format!("G{gap}"), chosen)
            });
            Value::Object(gaps.collect())
        };
        assert_eq!(
            scored(
                &kind,
                0,
                &[
                    filled(["B", "C", "D", "D", "B"]),
                    filled(["B", "A", "D", "D", "A"]),
                    json!({ "G4": { "base": { "identifier": "D" } } }),
                    json!({}),
                ]
            ),
            [5.0, 3.0, 1.0, 0.0]
        );
    }

    #[test]
    fn a_text_has_as_many_gaps_and_a_list_as_many_paragraphs_as_the_sheet_says() {
        for (kind, right, shown) in [
            (
                json!({ "interaction": "dropDowns", "choices": 4, "answers": 4 }),
                json!({ "G1": { "base": { "identifier": "B" } }, "G4": { "base": { "identifier": "D" } } }),
                "The result is a place that belongs to everyone",
            ),
            (
                json!({ "interaction": "wordBank", "choices": 6, "answers": 3 }),
                json!({ "RESPONSE": { "list": { "directedPair": [["W3", "G1"], ["W5", "G2"]] } } }),
                "so that parents can read while their children play",
            ),
            (
                json!({ "interaction": "order", "choices": 4, "answers": 3 }),
                identifiers(&["A", "C", "B", "D"]),
                "each family brought ten books from home",
            ),
        ] {
            let item = item(&kind, 0);
            assert!(item.contains(shown), "{item}");
            assert_eq!(scores_of(&item, &[right]), [2.0], "{item}");
        }
    }

    #[test]
    fn each_word_moved_to_its_gap_scores() {
        let kind = json!({ "interaction": "wordBank", "choices": 8, "answers": 5 });
        let moved =
            |pairs: &[[&str; 2]]| json!({ "RESPONSE": { "list": { "directedPair": pairs } } });
        let right = [
            ["W4", "G1"],
            ["W6", "G2"],
            ["W5", "G3"],
            ["W8", "G4"],
            ["W2", "G5"],
        ];
        assert_eq!(
            scored(
                &kind,
                0,
                &[
                    moved(&right),
                    moved(&[["W4", "G1"], ["W1", "G2"], ["W2", "G5"]]),
                    json!({}),
                ]
            ),
            [5.0, 2.0, 0.0]
        );
    }

    #[test]
    fn each_word_typed_as_it_is_spelled_scores() {
        let kind = json!({ "interaction": "typedWords", "answers": 5 });
        let typed = json!({
            "G1": { "base": { "string": "borrow" } },
            "G2": { "base": { "string": "livly" } },
            "G5": { "base": { "string": "belongs" } },
        });
        assert_eq!(scored(&kind, 0, &[typed, json!({})]), [2.0, 0.0]);
    }

    #[test]
    fn each_two_paragraphs_that_follow_one_another_as_in_the_text_score() {
        let kind = json!({ "interaction": "order", "choices": 5, "answers": 4 });
        let ordered = |paragraphs: &[&str]| identifiers(paragraphs);
        assert_eq!(
            scored(
                &kind,
                0,
                &[
                    ordered(&["D", "B", "E", "A", "C"]),
                    // As they are shown.
                    ordered(&["A", "B", "C", "D", "E"]),
                    ordered(&["A", "C", "D", "B", "E"]),
                    ordered(&["B", "E"]),
                ]
            ),
            [4.0, 0.0, 3.0, 1.0]
        );
    }

    #[test]
    fn a_word_marked_wrongly_takes_back_a_point_and_never_more_than_there_are() {
        let kind = json!({ "interaction": "wrongWords", "answers": 5 });
        assert_eq!(
            scored(
                &kind,
                -1,
                &[
                    identifiers(&["W9", "W13", "W26", "W38", "W47"]),
                    identifiers(&["W9", "W13", "W1"]),
                    identifiers(&["W9", "W1", "W2", "W3"]),
                    json!({}),
                ]
            ),
            [5.0, 1.0, 0.0, 0.0]
        );
    }

    #[test]
    fn each_word_of_a_sentence_written_from_dictation_scores_wherever_it_stands() {
        let kind = json!({ "interaction": "dictation", "answers": 8 });
        assert_eq!(
            scored(
                &kind,
                0,
                &[
                    text("Volunteers mend the damaged books on Saturday mornings."),
                    text("on saturday mornings, volunteers\nmend the damaged books"),
                    text("Volunteer mends the books, the books"),
                    text("Themes"),
                    json!({}),
                ]
            ),
            [8.0, 8.0, 2.0, 0.0, 0.0]
        );
    }
}
