//! Questions of several right parts, each of which scores by itself: gaps
//! filled from lists, from words to move, or by typing, paragraphs put in
//! order, wrong words marked, and a sentence written as it is heard.

use super::question::{LABELS, Question, RESPONSE, Response, text_box, typed_gap};
use super::scoring_rules::{add_where, map_response, sum_of};
use super::texts::{AFTER_GAPS, DICTATED, GAPS, Gap, OTHER_WORDS, PARAGRAPHS, TRANSCRIPT};
use crate::Result;
use crate::format_sheet::{QuestionKind, Scoring};

/// Refuses a question of `kind` that has not the right answers and the
/// choices of the text the writer has for it.
fn as_written(
    identifier: &str,
    kind: &QuestionKind,
    answers: usize,
    choices: Option<usize>,
) -> Result<()> {
    if (kind.answers, kind.choices) == (Some(answers), choices) {
        return Ok(());
    }
    let choices = choices.map_or_else(String::new, |choices| format!(" and {choices} choices"));
    Err(format!("{identifier}: the writer's text has {answers} right answers{choices}").into())
}

/// The text of [`GAPS`] with what `written` puts in each of them, given its
/// number.
fn gapped_text(mut written: impl FnMut(usize, &Gap) -> String) -> String {
    let gaps = GAPS.iter().zip(1..);
    let text: String = gaps
        .map(|(gap, number)| gap.before.to_owned() + &written(number, gap))
        .collect();
    text + AFTER_GAPS
}

/// A text whose gaps are each filled from a list of its own.
pub(super) fn drop_downs(
    identifier: &str,
    number: usize,
    kind: &QuestionKind,
    scoring: &Scoring,
) -> Result<Question> {
    as_written(identifier, kind, GAPS.len(), Some(GAPS[0].offered.len()))?;
    let labelled = |gap: &Gap| LABELS.into_iter().zip(gap.offered);
    let responses: Vec<Response> = GAPS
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
    let text = gapped_text(|number, gap| {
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
        processing: Some(sum_of(&responses, scoring.correct.unwrap_or(1.0))),
        responses,
        body: vec![
            format!("    <p>Soal nomor {number}: pilih kata yang tepat untuk setiap rumpang.</p>"),
            format!(r#"    <p xml:lang="en">{text}</p>"#),
        ],
    })
}

/// A text into whose gaps words are moved, some of which belong nowhere.
pub(super) fn word_bank(
    identifier: &str,
    number: usize,
    kind: &QuestionKind,
    scoring: &Scoring,
) -> Result<Question> {
    let mut words: Vec<&str> = GAPS.iter().map(|gap| gap.word).collect();
    words.extend(OTHER_WORDS);
    words.sort_unstable();
    as_written(identifier, kind, GAPS.len(), Some(words.len()))?;
    let mut right = Vec::new();
    let text = gapped_text(|number, gap| {
        let place = words.iter().take_while(|word| **word != gap.word).count();
        right.push(format!("W{} G{number}", place + 1));
        format!(r#"<qti-gap identifier="G{number}"/>"#)
    });
    let mut body = vec![
        r#"    <qti-gap-match-interaction response-identifier="RESPONSE" max-associations="0">"#
            .to_owned(),
        format!(
            "      <qti-prompt>Soal nomor {number}: pindahkan kata yang tepat ke setiap rumpang. Beberapa kata tidak terpakai.</qti-prompt>"
        ),
    ];
    body.extend(words.iter().enumerate().map(|(place, word)| {
        format!(
            r#"      <qti-gap-text identifier="W{}" match-max="1"><span xml:lang="en">{word}</span></qti-gap-text>"#,
            place + 1
        )
    }));
    body.extend([
        format!(r#"      <p xml:lang="en">{text}</p>"#),
        "    </qti-gap-match-interaction>".to_owned(),
    ]);
    Ok(Question {
        responses: vec![Response::new("multiple", "directedPair", right).each(RESPONSE, scoring)],
        body,
        processing: Some(map_response()),
    })
}

/// A text that is heard, in whose gaps the words that it lacks are typed.
pub(super) fn typed_words(
    identifier: &str,
    number: usize,
    kind: &QuestionKind,
    scoring: &Scoring,
) -> Result<Question> {
    as_written(identifier, kind, GAPS.len(), None)?;
    let mut responses = Vec::new();
    let text = gapped_text(|number, gap| {
        let (typed, response) = typed_gap(format!("G{number}"), gap.word, 15, "", scoring);
        responses.push(response);
        typed
    });
    Ok(Question {
        processing: Some(sum_of(&responses, 1.0)),
        responses,
        body: vec![
            format!(
                "    <p>Soal nomor {number}: dengarkan, lalu ketik kata yang hilang di setiap rumpang.</p>"
            ),
            format!(r#"    <p xml:lang="en">{text}</p>"#),
        ],
    })
}

/// The places in the text of the paragraphs of [`PARAGRAPHS`] as they are
/// shown, in which none follows the one it follows in the text.
const SHOWN_PARAGRAPHS: [usize; PARAGRAPHS.len()] = [3, 1, 4, 0, 2];

/// The paragraphs of a text, moved into an order from a list of them, with
/// the points of a correct answer for each two that follow one another there
/// as they do in the text.
pub(super) fn order(
    identifier: &str,
    number: usize,
    kind: &QuestionKind,
    scoring: &Scoring,
) -> Result<Question> {
    let paragraphs = PARAGRAPHS.len();
    as_written(identifier, kind, paragraphs - 1, Some(paragraphs))?;
    let mut body = vec![
        format!(
            r#"    <qti-order-interaction response-identifier="RESPONSE" min-choices="1" max-choices="{paragraphs}">"#
        ),
        format!(
            "      <qti-prompt>Soal nomor {number}: susun paragraf-paragraf ini menurut urutannya dalam teks.</qti-prompt>"
        ),
    ];
    let mut right = [' '; PARAGRAPHS.len()];
    for (label, place) in LABELS.into_iter().zip(SHOWN_PARAGRAPHS) {
        right[place] = label;
        body.push(format!(
            r#"      <qti-simple-choice identifier="{label}"><span xml:lang="en">{}</span></qti-simple-choice>"#,
            PARAGRAPHS[place]
        ));
    }
    body.push("    </qti-order-interaction>".to_owned());
    let pairs = right.windows(2).map(|pair| {
        let mut contains = vec![
            "<qti-contains>".to_owned(),
            r#"  <qti-variable identifier="RESPONSE"/>"#.to_owned(),
            "  <qti-ordered>".to_owned(),
        ];
        contains.extend(pair.iter().map(|label| {
            format!(r#"    <qti-base-value base-type="identifier">{label}</qti-base-value>"#)
        }));
        contains.extend(["  </qti-ordered>".to_owned(), "</qti-contains>".to_owned()]);
        contains
    });
    Ok(Question {
        processing: Some(add_where(pairs, scoring.correct.unwrap_or(1.0))),
        responses: vec![Response::new(
            "ordered",
            "identifier",
            right.iter().map(char::to_string).collect(),
        )],
        body,
    })
}

/// A text that is heard, every word of which can be marked, those that
/// differ from what is heard to be. A full stop or a comma stands outside its
/// word, so that the words are targets in a text, which WCAG 2.2 lets be as
/// small as a short word is (success criterion 2.5.8).
pub(super) fn wrong_words(
    identifier: &str,
    number: usize,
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
    as_written(identifier, kind, wrong.len(), None)?;
    Ok(Question {
        responses: vec![Response::new("multiple", "identifier", wrong).each(RESPONSE, scoring)],
        body: vec![
            r#"    <qti-hottext-interaction response-identifier="RESPONSE" max-choices="0">"#
                .to_owned(),
            format!(
                "      <qti-prompt>Soal nomor {number}: dengarkan, lalu tandai kata yang berbeda dari yang Anda dengar.</qti-prompt>"
            ),
            format!(r#"      <p xml:lang="en">{}</p>"#, words.join(" ")),
            "    </qti-hottext-interaction>".to_owned(),
        ],
        processing: Some(map_response()),
    })
}

/// A sentence typed as it is heard, with the points of a correct answer for
/// each of its words that the answer holds, whatever the case of the word's
/// first letter.
pub(super) fn dictation(
    identifier: &str,
    number: usize,
    kind: &QuestionKind,
    scoring: &Scoring,
) -> Result<Question> {
    as_written(identifier, kind, DICTATED.len(), None)?;
    let held = DICTATED.iter().map(|word| {
        let (first, rest) = word.split_at(1);
        let either = format!("[{}{}]", first.to_uppercase(), first.to_lowercase());
        vec![
            format!(r#"<qti-pattern-match pattern="([\s\S]*\W)?{either}{rest}(\W[\s\S]*)?">"#),
            r#"  <qti-variable identifier="RESPONSE"/>"#.to_owned(),
            "</qti-pattern-match>".to_owned(),
        ]
    });
    Ok(Question {
        processing: Some(add_where(held, scoring.correct.unwrap_or(1.0))),
        responses: vec![Response::new(
            "single",
            "string",
            vec![format!("{}.", DICTATED.join(" "))],
        )],
        body: text_box(
            kind,
            &format!("Soal nomor {number}: ketik kalimat yang Anda dengar."),
        )
        .to_vec(),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use crate::test_material::{files_error, programme, scores_of, written_file};

    /// The format whose first section has questions of `kind`, scored by
    /// `scoring`.
    fn format(kind: &Value, scoring: &Value) -> Value {
        let mut format = programme().format;
        let section = &mut format["parts"][0]["sections"][0];
        section["questionKinds"] = json!([kind]);
        section["scoring"] = scoring.clone();
        format
    }

    /// The scores of `answers` to the first question of `kind`, each right
    /// part of which has a point.
    fn scored(kind: &Value, incorrect: i32, answers: &[Value]) -> Vec<f64> {
        let scoring = json!({ "correct": 1, "incorrect": incorrect, "unanswered": 0 });
        let item = written_file(&format(kind, &scoring), "items/listening1-01.xml");
        scores_of(&item, answers)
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
    fn what_ends_a_sentence_is_no_part_of_the_word_that_can_be_marked() {
        let kind = json!({ "interaction": "wrongWords", "answers": 5 });
        let scoring = json!({ "correct": 1, "incorrect": -1, "unanswered": 0 });
        let item = written_file(&format(&kind, &scoring), "items/listening1-01.xml");
        assert!(
            item.contains(
                r#">night</qti-hottext>. <qti-hottext identifier="W10">The</qti-hottext>"#
            ) && item.contains(">empty</qti-hottext>, <"),
            "{item}"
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

    #[test]
    fn a_text_is_written_only_with_as_many_right_parts_as_it_has() {
        let point = json!({ "correct": 1, "incorrect": 0, "unanswered": 0 });
        let refused = |kind: Value| files_error(&format(&kind, &point));
        assert_eq!(
            refused(json!({ "interaction": "wordBank", "choices": 7, "answers": 5 })),
            "listening1-01: the writer's text has 5 right answers and 8 choices"
        );
        assert_eq!(
            refused(json!({ "interaction": "dictation" })),
            "listening1-01: the writer's text has 8 right answers"
        );
    }

    #[test]
    fn a_sentence_is_dictated_into_a_box_that_counts_its_words() {
        let kind = json!({
            "interaction": "dictation",
            "answers": 8,
            "counter": "words",
            "clipboard": "interaction",
        });
        let point = json!({ "correct": 1, "incorrect": 0, "unanswered": 0 });
        let item = written_file(&format(&kind, &point), "items/listening1-01.xml");
        assert!(
            item.contains(
                r#"<qti-extended-text-interaction response-identifier="RESPONSE" class="qti-counter-up" data-counter-unit="words" data-clipboard="interaction">"#
            ),
            "{item}"
        );
    }
}
