//! An item of the reference simulation: its declarations, its body, its
//! response processing, and its explanation, around its kind of question.

use sha2::{Digest, Sha256};

use super::cohort_scores::{DIFFICULTY, DISCRIMINATION};
use super::media::recording_path;
use super::question::{
    Mapping, Question, Response, build_sentence, choice, complete_text, complete_words, correction,
    extended_text, headings, matching, multiple_choice, named, spoken_answer, table, text_entry,
    translated_directions, wrong_part,
};
use super::right_parts::{dictation, drop_downs, order, typed_words, word_bank, wrong_words};
use super::scoring_rules::match_correct;
use super::{SCHEMA, document};
use crate::Result;
use crate::format_sheet::{Interaction, Scoring, Section, Trait};
use crate::layout::Item;

/// The score of an item that a person does not mark.
const SCORE_DECLARATION: &str =
    r#"  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>"#;

/// The outcome whose value `EXPLANATION` shows an item's explanation, which
/// its response processing sets whatever the response.
pub(super) const FEEDBACK: &str = "FEEDBACK";

/// The declaration of [`FEEDBACK`] in an item.
const FEEDBACK_DECLARATION: &str = r#"  <qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>"#;

/// The item `placed` of `section`, whose first question is the `number`-th
/// of the test, and which refers to `stimuli`.
/// Its correct answer, or its best option, moves along the options from one
/// item to the next; an item of a section that counts for nothing has none.
/// Its response processing scores it, unless a marker does or it counts for
/// nothing, and then shows its explanation.
/// Where `estimated`, an ability is estimated from its items, each of which
/// declares its parameters.
pub(super) fn item(
    identifier: &str,
    number: usize,
    placed: &Item<'_>,
    section: &Section,
    stimuli: &[String],
    estimated: bool,
) -> Result<String> {
    let kind = placed.kind;
    let index = placed.first;
    let scoring = &section.scoring;
    let counted = section.counted();
    let marked = scoring.is_marked();
    if let Some(what) = refusal(placed, section, estimated) {
        return Err(format!("{identifier}: {what}").into());
    }
    let questions = if kind.is_question() {
        placed.questions
    } else {
        0
    };
    let name = named(number, questions);
    let question = match kind.interaction {
        Interaction::Choice => choice(identifier, number, placed, scoring, counted)?,
        Interaction::MultipleChoice => multiple_choice(identifier, number, placed, scoring)?,
        Interaction::Match => table(identifier, number, kind)?,
        Interaction::TextEntry => text_entry(number, index),
        Interaction::ExtendedText => extended_text(number, kind),
        Interaction::Matching => matching(identifier, number, placed, scoring)?,
        Interaction::Headings => headings(identifier, number, placed, scoring)?,
        Interaction::CompleteText => complete_text(identifier, number, placed, scoring)?,
        Interaction::CompleteWords => complete_words(identifier, number, placed, scoring)?,
        Interaction::BuildSentence => build_sentence(identifier, number, kind)?,
        Interaction::WrongPart => wrong_part(number, index),
        Interaction::SpokenAnswer => spoken_answer(&name, kind),
        Interaction::Correction => correction(number, index, scoring),
        Interaction::Instructions => return Ok(instructions(identifier)),
        Interaction::DropDowns => drop_downs(identifier, number, kind, scoring)?,
        Interaction::WordBank => word_bank(identifier, number, kind, scoring)?,
        Interaction::TypedWords => typed_words(identifier, number, kind, scoring)?,
        Interaction::Order => order(identifier, number, kind, scoring)?,
        Interaction::WrongWords => wrong_words(identifier, number, kind, scoring)?,
        Interaction::Dictation => dictation(identifier, number, kind, scoring)?,
    };
    // The plays of the recording, which the media interaction counts.
    let plays = kind.recording.then(|| {
        r#"  <qti-response-declaration identifier="PLAYS" cardinality="single" base-type="integer"/>"#
            .to_owned()
    });
    let stated = match questions {
        1 => String::new(),
        _ => format!(r#" data-questions="{questions}""#),
    };
    let mut lines = vec![
        r#"<?xml version="1.0" encoding="UTF-8"?>"#.to_owned(),
        format!("<qti-assessment-item {SCHEMA}"),
        // The title names the question as its prompt does, which a
        // candidate hears when its time limit ends.
        format!(
            r#"    identifier="{identifier}" title="{name}" adaptive="false" time-dependent="false" xml:lang="id"{stated}>"#
        ),
    ];
    lines.extend(response_declarations(
        &question,
        counted.then_some(scoring),
        plays,
        estimated.then(|| item_parameters(index)),
    ));
    lines.push(FEEDBACK_DECLARATION.to_owned());
    lines.extend(stimuli.iter().map(|stimulus| {
        format!(
            r#"  <qti-assessment-stimulus-ref identifier="{stimulus}" href="../stimuli/{stimulus}.xml"/>"#
        )
    }));
    lines.push("  <qti-item-body>".to_owned());
    if kind.recording {
        lines.extend(recording_played(
            &recording_path(kind.silent_seconds),
            kind.plays.unwrap_or(1),
            kind.started_by.is_none(),
        ));
    }
    lines.extend(question.body);
    lines.extend(marking_rule(&scoring.traits));
    lines.extend(explanation(&name));
    lines.push("  </qti-item-body>".to_owned());
    if kind.directions.is_some() {
        lines.extend(translated_directions(number..number + placed.questions));
    }
    let scored = (counted && !marked).then(|| {
        question.processing.unwrap_or_else(|| {
            match_correct(
                scoring.correct.unwrap_or(1.0),
                scoring.incorrect.unwrap_or_default(),
            )
        })
    });
    lines.extend(response_processing(scored.unwrap_or_default()));
    lines.push("</qti-assessment-item>".to_owned());
    Ok(document(&lines))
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
    document(&[
        r#"<?xml version="1.0" encoding="UTF-8"?>"#.to_owned(),
        format!("<qti-assessment-item {SCHEMA}"),
        format!(
            r#"    identifier="{identifier}" title="Petunjuk" adaptive="false" time-dependent="false" xml:lang="id" data-questions="0">"#
        ),
        "  <qti-item-body>".to_owned(),
        "    <p>Petunjuk bagian berikutnya. Waktu bagian itu berjalan setelah Anda melanjutkan dari halaman ini.</p>".to_owned(),
        "  </qti-item-body>".to_owned(),
        "</qti-assessment-item>".to_owned(),
    ])
}

/// Why the item `placed` of `section`, from which an ability is `estimated`
/// or not, cannot be written, if it cannot.
fn refusal(placed: &Item<'_>, section: &Section, estimated: bool) -> Option<&'static str> {
    let interaction = placed.kind.interaction;
    let scoring = &section.scoring;
    let holds_several = matches!(
        interaction,
        Interaction::Choice
            | Interaction::MultipleChoice
            | Interaction::Matching
            | Interaction::Headings
            | Interaction::CompleteText
            | Interaction::CompleteWords
    );
    let gives_points = scoring.correct.is_some() && scoring.incorrect == Some(0.0);
    let is_chosen = matches!(
        interaction,
        Interaction::MultipleChoice | Interaction::WrongWords
    );
    let has_answers = is_chosen
        || matches!(
            interaction,
            Interaction::DropDowns
                | Interaction::WordBank
                | Interaction::TypedWords
                | Interaction::Order
                | Interaction::Dictation
        );
    // map_response.xml, and the processing of the other kinds, score a
    // question without a response 0.
    if scoring.unanswered != 0.0 {
        Some("the writer scores an unanswered question 0")
    } else if section.counted() && placed.kind.is_marked() != scoring.is_marked() {
        Some("a marker scores a written text or a spoken answer, and nothing else")
    } else if section.counted() && interaction != Interaction::Choice && scoring.weights.is_some() {
        Some("weights score only a question of one option")
    } else if !placed.kind.is_question() && (section.counted() || section.numbered_questions() > 0)
    {
        Some(
            "what is no question, such as a page of instructions, stands only in a section that holds nothing else and does not count",
        )
    } else if placed.kind.answers.is_some()
        && (!has_answers || placed.questions > 1 || estimated || !(is_chosen || gives_points))
    {
        Some(
            "several right answers only in a question of a kind that has them, alone in its item, from which no ability is estimated, and which loses points only for options and words chosen",
        )
    } else if placed.questions > 1 && (estimated || !holds_several || !gives_points) {
        Some(
            "several questions only in an item of a kind that holds them, each with points for a correct answer alone, and from which no ability is estimated",
        )
    } else {
        None
    }
}

/// The declarations of the responses of `question`, of what it is `scored`
/// by, where it counts, of the `plays` of its recording, where it has one,
/// and of the `parameters` of a counted item an ability is estimated from.
fn response_declarations(
    question: &Question,
    scored: Option<&Scoring>,
    plays: Option<String>,
    parameters: Option<[String; 2]>,
) -> Vec<String> {
    let scored_here = scored.is_some_and(|scoring| !scoring.is_marked());
    let mut lines: Vec<_> = question
        .responses
        .iter()
        .flat_map(|response| response_declaration(response, scored_here))
        .collect();
    lines.extend(plays);
    if scored_here {
        lines.push(SCORE_DECLARATION.to_owned());
        lines.extend(parameters.into_iter().flatten());
    } else if let Some(scoring) = scored {
        lines.extend(
            scoring
                .marked_out_of
                .map(|maximum| marked_outcome("SCORE", "human", maximum)),
        );
        lines.extend(
            scoring
                .traits
                .iter()
                .map(|of| marked_outcome(&of.outcome, "externalMachine", of.maximum)),
        );
    }
    lines
}

/// The declaration of an outcome that a marker sets, from 0 to `maximum`,
/// and that its owner's test leaves to `scorer`.
fn marked_outcome(identifier: &str, scorer: &str, maximum: f64) -> String {
    format!(
        r#"  <qti-outcome-declaration identifier="{identifier}" cardinality="single" base-type="float" external-scored="{scorer}" normal-minimum="0" normal-maximum="{maximum}"/>"#
    )
}

/// What a marker reads of the decisive ones of `traits`, where there are
/// any: that the others count for nothing where one of them is 0.
fn marking_rule(traits: &[Trait]) -> Vec<String> {
    let decisive: Vec<&str> = traits
        .iter()
        .filter(|of| of.decisive)
        .map(|of| of.outcome.as_str())
        .collect();
    if decisive.is_empty() {
        return Vec::new();
    }
    vec![
        r#"    <qti-rubric-block view="scorer" use="scoring">"#.to_owned(),
        "      <qti-content-body>".to_owned(),
        format!(
            "        <p>Jawaban yang mendapat 0 untuk {} tidak mendapat nilai dari aspek lain.</p>",
            decisive.join(" atau ")
        ),
        "      </qti-content-body>".to_owned(),
        "    </qti-rubric-block>".to_owned(),
    ]
}

/// The declaration of `response`, with its correct values and its mapping
/// where it is `scored` here.
fn response_declaration(response: &Response, scored: bool) -> Vec<String> {
    let declaration = format!(
        r#"  <qti-response-declaration identifier="{}" cardinality="{}" base-type="{}""#,
        response.identifier, response.cardinality, response.base_type
    );
    if !scored {
        return vec![format!("{declaration}/>")];
    }
    let mut lines = vec![
        format!("{declaration}>"),
        "    <qti-correct-response>".to_owned(),
    ];
    lines.extend(
        response
            .correct
            .iter()
            .map(|value| format!("      <qti-value>{value}</qti-value>")),
    );
    lines.push("    </qti-correct-response>".to_owned());
    if let Some(Mapping {
        entries,
        other,
        from_zero,
    }) = &response.mapping
    {
        let least = if *from_zero {
            r#" lower-bound="0""#
        } else {
            ""
        };
        lines.push(format!(
            r#"    <qti-mapping{least} default-value="{other}">"#
        ));
        lines.extend(entries.iter().map(|(value, points)| {
            format!(r#"      <qti-map-entry map-key="{value}" mapped-value="{points}"/>"#)
        }));
        lines.push("    </qti-mapping>".to_owned());
    }
    lines.push("  </qti-response-declaration>".to_owned());
    lines
}

/// The declarations of the discrimination, 1, and the difficulty, from -2
/// to 2 and round again with each fifth question, of the item at `index` of
/// its section, from which an ability is estimated.
fn item_parameters(index: usize) -> [String; 2] {
    #[expect(
        clippy::cast_precision_loss,
        reason = "an index below 5 is exact as a float"
    )]
    let difficulty = (index % 5) as f64 - 2.0;
    [(DISCRIMINATION, 1.0), (DIFFICULTY, difficulty)].map(|(identifier, value)| {
        format!(
            r#"  <qti-outcome-declaration identifier="{identifier}" cardinality="single" base-type="float"><qti-default-value><qti-value>{value}</qti-value></qti-default-value></qti-outcome-declaration>"#
        )
    })
}

/// The media interaction that plays the `recording` of an item `plays` times
/// at most, starting by itself, and playing again by itself while plays
/// remain, where `autostart`, counting its plays in `PLAYS`.
fn recording_played(recording: &str, plays: u32, autostart: bool) -> [String; 3] {
    let again = if autostart && plays > 1 {
        r#" loop="true""#
    } else {
        ""
    };
    [
        format!(
            r#"    <qti-media-interaction response-identifier="PLAYS" autostart="{autostart}"{again} max-plays="{plays}">"#
        ),
        format!(r#"      <audio src="../{recording}" controls="controls"/>"#),
        "    </qti-media-interaction>".to_owned(),
    ]
}

/// The feedback block of the explanation of the item `name`, shown once
/// response processing sets [`FEEDBACK`] to `EXPLANATION`: after the test,
/// in a test part that submits simultaneously and shows feedback.
fn explanation(name: &str) -> Vec<String> {
    let (first, rest) = name.split_at(1);
    vec![
        format!(
            r#"    <qti-feedback-block outcome-identifier="{FEEDBACK}" identifier="EXPLANATION" show-hide="show">"#
        ),
        "      <qti-content-body>".to_owned(),
        format!("        <p>Pembahasan {}{rest}.</p>", first.to_lowercase()),
        "      </qti-content-body>".to_owned(),
        "    </qti-feedback-block>".to_owned(),
    ]
}

/// The response processing of an item: the rules `scoring`, which score it
/// where it is scored here, and then the rule that shows its explanation.
fn response_processing(scoring: Vec<String>) -> Vec<String> {
    let mut lines = vec!["  <qti-response-processing>".to_owned()];
    lines.extend(scoring);
    lines.extend([
        format!(r#"    <qti-set-outcome-value identifier="{FEEDBACK}">"#),
        r#"      <qti-base-value base-type="identifier">EXPLANATION</qti-base-value>"#.to_owned(),
        "    </qti-set-outcome-value>".to_owned(),
        "  </qti-response-processing>".to_owned(),
    ]);
    lines
}

#[cfg(test)]
mod tests {
    use crate::package::TEST;
    use crate::test_material::{files_error, programme, written_file};

    #[test]
    fn each_question_is_solved_and_explained_after_the_test_in_a_part_that_submits_together() {
        let format = programme().format;
        let test = written_file(&format, TEST);
        assert_eq!(
            test.matches(r#"submission-mode="simultaneous">"#).count(),
            test.matches(
                r#"<qti-item-session-control show-feedback="true" show-solution="true"/>"#
            )
            .count(),
            "{test}"
        );
        let item = written_file(&format, "items/listening1-02.xml");
        assert!(
            item.contains(
                r#"  <qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>"#
            ) && item.contains(
                r#"    </qti-choice-interaction>
    <qti-feedback-block outcome-identifier="FEEDBACK" identifier="EXPLANATION" show-hide="show">
      <qti-content-body>
        <p>Pembahasan soal nomor 2.</p>
      </qti-content-body>
    </qti-feedback-block>
  </qti-item-body>"#
            ) && item.contains(
                r#"        <qti-set-outcome-value identifier="SCORE">
          <qti-map-response identifier="RESPONSE"/>
        </qti-set-outcome-value>
      </qti-response-else>
    </qti-response-condition>
    <qti-set-outcome-value identifier="FEEDBACK">
      <qti-base-value base-type="identifier">EXPLANATION</qti-base-value>
    </qti-set-outcome-value>
  </qti-response-processing>"#
            ),
            "{item}"
        );
    }

    #[test]
    fn a_page_of_instructions_asks_for_no_answer_and_counts_for_nothing() {
        let mut format = programme().format;
        let section = &mut format["parts"][0]["sections"][0];
        section["questionKinds"] =
            serde_json::json!([{ "interaction": "instructions", "demands": [] }]);
        assert_eq!(
            files_error(&format),
            "listening1-01: what is no question, such as a page of instructions, stands only in a section that holds nothing else and does not count"
        );
        let section = &mut format["parts"][0]["sections"][0];
        section["scoring"] = serde_json::json!({ "counted": false, "demands": [] });
        section
            .as_object_mut()
            .expect("a section")
            .remove("maximum");
        let item = written_file(&format, "items/listening1-01.xml");
        assert!(
            item.contains(r#"identifier="listening1-01" title="Petunjuk" "#)
                && !item.contains("-declaration ")
                && !item.contains("interaction")
                && item.contains(r#" data-questions="0">"#),
            "{item}"
        );
        // The question after its 50 pages is the first of the test.
        let after = written_file(&format, "items/reading1-01.xml");
        assert!(after.contains(r#" title="Soal nomor 1" "#), "{after}");
    }

    #[test]
    fn an_introduction_of_oneself_is_no_question_and_leaves_the_first_number_to_the_next() {
        // programmes/coverage#Introduction before the questions
        let mut format = programme().format;
        let introduction = serde_json::json!({
            "interaction": "spokenAnswer",
            "material": "introduction",
            "preparationSeconds": 25,
            "responseSeconds": 30,
        });
        let section = &mut format["parts"][0]["sections"][0];
        section["questionKinds"] = serde_json::json!([introduction]);
        section["scoring"] = serde_json::json!({ "counted": false });
        section
            .as_object_mut()
            .expect("a section")
            .remove("maximum");
        let item = written_file(&format, "items/listening1-01.xml");
        assert!(
            item.contains(r#"identifier="listening1-01" title="Perkenalan diri" "#)
                && item.contains(r#" data-questions="0">"#)
                && item
                    .contains("<qti-prompt>Perkenalan diri: jawab dengan berbicara.</qti-prompt>")
                && item.contains("<p>Pembahasan perkenalan diri.</p>"),
            "{item}"
        );
        let after = written_file(&format, "items/reading1-01.xml");
        assert!(after.contains(r#" title="Soal nomor 1" "#), "{after}");
        let section = &mut format["parts"][0]["sections"][0];
        section["questionKinds"] = serde_json::json!([
            { "interaction": "choice", "choices": 4 },
            introduction,
        ]);
        assert_eq!(
            files_error(&format),
            "listening1-02: what is no question, such as a page of instructions, stands only in a section that holds nothing else and does not count"
        );
    }

    #[test]
    fn a_question_is_titled_by_its_number_through_the_test() {
        let item = written_file(&programme().format, "items/reading1-01.xml");
        assert!(
            item.contains(r#"identifier="reading1-01" title="Soal nomor 51" "#),
            "{item}"
        );
    }

    #[test]
    fn an_item_of_several_questions_states_how_many_and_a_table_of_statements_none() {
        // kernel/candidate-session#Questions an item stands for
        let mut format = programme().format;
        let mut item_of = |kind: serde_json::Value| {
            format["parts"][0]["sections"][0]["questionKinds"] = serde_json::json!([kind]);
            written_file(&format, "items/listening1-01.xml")
        };
        let notes = item_of(serde_json::json!({ "interaction": "completeWords", "together": 10 }));
        assert!(notes.contains(r#" data-questions="10">"#), "{notes}");
        let table = item_of(serde_json::json!({ "interaction": "match", "choices": 2 }));
        assert!(!table.contains("data-questions"), "{table}");
    }

    #[test]
    fn each_trait_of_a_response_has_its_range_and_its_marker_reads_which_of_them_decide() {
        let mut format = programme().format;
        let section = &mut format["parts"][0]["sections"][0];
        section["questionKinds"] = serde_json::json!([{ "interaction": "extendedText" }]);
        section["scoring"] = serde_json::json!({ "traits": [
            { "outcome": "CONTENT", "maximum": 4, "decisive": true },
            { "outcome": "FORM", "maximum": 1, "decisive": true },
            { "outcome": "GRAMMAR", "maximum": 2 },
        ] });
        let item = written_file(&format, "items/listening1-01.xml");
        let declared = [("CONTENT", 4), ("FORM", 1), ("GRAMMAR", 2)].map(|(of, maximum)| {
            format!(
                r#"  <qti-outcome-declaration identifier="{of}" cardinality="single" base-type="float" external-scored="externalMachine" normal-minimum="0" normal-maximum="{maximum}"/>"#
            )
        });
        assert!(item.contains(&declared.join("\n")), "{item}");
        assert!(!item.contains("SCORE"), "{item}");
        assert!(
            item.contains(
                r#"    </qti-extended-text-interaction>
    <qti-rubric-block view="scorer" use="scoring">
      <qti-content-body>
        <p>Jawaban yang mendapat 0 untuk CONTENT atau FORM tidak mendapat nilai dari aspek lain.</p>
      </qti-content-body>
    </qti-rubric-block>
    <qti-feedback-block "#
            ),
            "{item}"
        );
    }

    #[test]
    fn a_recording_played_twice_by_itself_plays_again_and_holds_its_question() {
        let mut format = programme().format;
        let section = &mut format["parts"][0]["sections"][0];
        section["questionKinds"][0]["recording"] = serde_json::json!(true);
        section["questionKinds"][0]["plays"] = serde_json::json!(2);
        section["questionMinimumTime"] = serde_json::json!({ "seconds": 20, "demands": [] });
        section["questionTimeLimit"] = serde_json::json!({ "seconds": 27, "demands": [] });
        let item = written_file(&format, "items/listening1-01.xml");
        let test = written_file(&format, TEST);
        assert!(
            item.contains(
                r#"<qti-media-interaction response-identifier="PLAYS" autostart="true" loop="true" max-plays="2">"#
            ) && test.contains(
                r#"      <qti-assessment-item-ref identifier="listening1-01" href="items/listening1-01.xml">
        <qti-time-limits min-time="20" max-time="27"/>"#
            ),
            "{item}\n{test}"
        );
    }

    #[test]
    fn a_recording_the_candidate_starts_plays_as_often_as_the_sheet_says() {
        let mut format = programme().format;
        format["parts"][0]["sections"][0]["questionKinds"][0]["recording"] =
            serde_json::json!(true);
        format["parts"][0]["sections"][0]["questionKinds"][0]["plays"] = serde_json::json!(2);
        format["parts"][0]["sections"][0]["questionKinds"][0]["startedBy"] =
            serde_json::json!("candidate");
        let item = written_file(&format, "items/listening1-01.xml");
        assert!(
            item.contains(
                r#"<qti-media-interaction response-identifier="PLAYS" autostart="false" max-plays="2">"#
            ),
            "{item}"
        );
    }
}
