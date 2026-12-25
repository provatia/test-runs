//! The outcome processing of the test: the score of each section and of
//! several together, each on its scale, the total, the pass, the levels, and
//! the final score across stages.

use std::collections::{BTreeMap, BTreeSet};

use super::test_document::{CHOSEN, named};
use super::{indented, item_identifiers};
use crate::Result;
use crate::format_sheet::{
    Conversion, FormatSheet, Scale, Section, Stages, Total, TotalRule, Trait,
};

/// What a test of `sections` scores: those with a maximum, which have a
/// score of their own; those `counted`, which count; the scores `converted`
/// onto a scale; and the scores of parts a candidate chooses, `untaken`.
pub(super) struct Scored<'a> {
    pub(super) sections: &'a [&'a Section],
    pub(super) counted: &'a [&'a str],
    pub(super) converted: &'a [Converted<'a>],
    pub(super) untaken: &'a Untaken<'a>,
}

/// What ends the identifier of a score on its scale.
pub(crate) const SCALED: &str = "_SCALED";

/// What ends the identifier of the level a score gives, after that of the
/// score.
pub(crate) const LEVEL: &str = "_LEVEL";

/// What ends the identifier of the score of an earlier stage, after that of
/// its context variable.
pub(super) const STAGE: &str = "_STAGE";

/// The identifier of the weight of a question in its section's points.
pub(super) const WEIGHT: &str = "WEIGHT";

/// The outcome processing of the test of `sheet`, which scores as `scored`
/// says: the score of each section with a maximum, of each score of several
/// sections, of each score on its scale, the total, where there are
/// `thresholds`, `PASS`, each level, and the final score across stages.
pub(super) fn outcome_processing(
    scored: &Scored<'_>,
    sheet: &FormatSheet,
    thresholds: &[(String, f64)],
) -> Result<Vec<String>> {
    let Scored {
        sections: all,
        counted,
        converted,
        untaken,
    } = *scored;
    let mut lines = Vec::new();
    lines.push("  <qti-outcome-processing>".to_owned());
    let sum = |identifier: &str, sections: &[&str]| {
        let mut lines = vec![
            format!(r#"    <qti-set-outcome-value identifier="{identifier}">"#),
            "      <qti-sum>".to_owned(),
        ];
        let summed = sections
            .iter()
            .filter_map(|named| all.iter().find(|section| section.identifier == *named));
        lines.extend(summed.flat_map(|section| points(section)));
        lines.extend([
            "      </qti-sum>".to_owned(),
            "    </qti-set-outcome-value>".to_owned(),
        ]);
        lines
    };
    for section in all.iter().filter(|section| section.maximum.is_some()) {
        if section.scoring.has_decisive_trait() {
            lines.extend(decided_points(section)?);
        } else {
            lines.extend(sum(&section.identifier, &[&section.identifier]));
        }
    }
    for score in &sheet.scores {
        let sections: Vec<&str> = score.sections.iter().map(String::as_str).collect();
        lines.extend(sum(&score.identifier, &sections));
    }
    for converted in converted {
        lines.extend([
            format!(
                r#"    <qti-lookup-outcome-value identifier="{}{SCALED}">"#,
                converted.identifier
            ),
            format!(
                r#"      <qti-variable identifier="{}"/>"#,
                converted.identifier
            ),
            "    </qti-lookup-outcome-value>".to_owned(),
        ]);
    }
    if let Some(total) = &sheet.total {
        match (&total.rule, &total.of) {
            (TotalRule::Sum, None) => lines.extend(sum("SCORE", counted)),
            // The writer refuses a mean of no scores named.
            (TotalRule::Mean, None) => {}
            (_, Some(forms)) => {
                let rule = total_by_form(sheet, total, forms, converted).into_iter();
                lines.extend(rule.map(|line| format!("    {line}")));
            }
        }
    }
    if !thresholds.is_empty() {
        lines.extend([
            r#"    <qti-set-outcome-value identifier="PASS">"#.to_owned(),
            "      <qti-and>".to_owned(),
        ]);
        for (identifier, minimum) in thresholds {
            lines.extend([
                "        <qti-gte>".to_owned(),
                format!(r#"          <qti-variable identifier="{identifier}"/>"#),
                format!(
                    r#"          <qti-base-value base-type="float">{minimum}</qti-base-value>"#
                ),
                "        </qti-gte>".to_owned(),
            ]);
        }
        lines.extend([
            "      </qti-and>".to_owned(),
            "    </qti-set-outcome-value>".to_owned(),
        ]);
    }
    for score in sheet.levels.iter().flat_map(|levels| &levels.of) {
        lines.extend([
            format!(r#"    <qti-lookup-outcome-value identifier="{score}{LEVEL}">"#),
            format!(r#"      <qti-variable identifier="{score}"/>"#),
            "    </qti-lookup-outcome-value>".to_owned(),
        ]);
    }
    if let Some((stages, total)) = sheet.stages.as_ref().zip(sheet.total.as_ref()) {
        lines.extend(across_stages(stages, total.maximum));
    }
    lines.extend(not_presented(untaken));
    lines.push("  </qti-outcome-processing>".to_owned());
    Ok(lines)
}

/// The attribute by which a question of `section` counts for its weight,
/// where it has one.
fn weight(section: &Section) -> String {
    if section.question_weights.is_some() {
        format!(r#" weight-identifier="{WEIGHT}""#)
    } else {
        String::new()
    }
}

/// The points of the questions of `section`: their `SCORE`s, or those of
/// their traits, or the score that [`decided_points`] has set.
fn points(section: &Section) -> Vec<String> {
    let Section {
        identifier,
        scoring,
        ..
    } = section;
    if scoring.has_decisive_trait() {
        return vec![format!(
            r#"        <qti-variable identifier="{identifier}"/>"#
        )];
    }
    let outcomes = if scoring.traits.is_empty() {
        vec!["SCORE"]
    } else {
        scoring
            .traits
            .iter()
            .map(|of| of.outcome.as_str())
            .collect()
    };
    let weight = weight(section);
    let of = |outcome| {
        format!(
            r#"        <qti-test-variables variable-identifier="{outcome}" section-identifier="{identifier}"{weight}/>"#
        )
    };
    outcomes.into_iter().map(of).collect()
}

/// The rules that set the score of `section`, whose questions have a
/// decisive trait: each adds the traits of one question, where every decisive
/// one has points. They name the questions one by one, since
/// `qti-test-variables` gives the scores of a trait without saying whose each
/// is.
fn decided_points(section: &Section) -> Result<Vec<String>> {
    let score = &section.identifier;
    let traits = &section.scoring.traits;
    let weight = weight(section);
    let mut lines = Vec::new();
    for question in item_identifiers(section)? {
        let points = |of: &Trait| {
            let outcome = &of.outcome;
            format!(r#"            <qti-variable identifier="{question}.{outcome}"{weight}/>"#)
        };
        lines.extend([
            "    <qti-outcome-condition>".to_owned(),
            "      <qti-outcome-if>".to_owned(),
            "        <qti-and>".to_owned(),
        ]);
        let decisive = traits.iter().filter(|of| of.decisive);
        lines.extend(decisive.flat_map(|of| {
            [
                "          <qti-gt>".to_owned(),
                points(of),
                r#"            <qti-base-value base-type="float">0</qti-base-value>"#.to_owned(),
                "          </qti-gt>".to_owned(),
            ]
        }));
        lines.extend([
            "        </qti-and>".to_owned(),
            format!(r#"        <qti-set-outcome-value identifier="{score}">"#),
            "          <qti-sum>".to_owned(),
            format!(r#"            <qti-variable identifier="{score}"/>"#),
        ]);
        lines.extend(traits.iter().map(points));
        lines.extend([
            "          </qti-sum>".to_owned(),
            "        </qti-set-outcome-value>".to_owned(),
            "      </qti-outcome-if>".to_owned(),
            "    </qti-outcome-condition>".to_owned(),
        ]);
    }
    Ok(lines)
}

/// Each least score of `sheet` with which a candidate passes, by the
/// outcome it is of: a section's or a score's on its scale where it has one,
/// and the total.
pub(super) fn thresholds(sheet: &FormatSheet, sections: &[&Section]) -> Vec<(String, f64)> {
    let on_scale = |identifier: &str, converted: bool| {
        if converted {
            format!("{identifier}{SCALED}")
        } else {
            identifier.to_owned()
        }
    };
    sections
        .iter()
        .filter_map(|section| {
            Some((
                on_scale(&section.identifier, section.conversion.is_some()),
                section.threshold.as_ref()?.minimum,
            ))
        })
        .chain(sheet.scores.iter().filter_map(|score| {
            Some((
                on_scale(&score.identifier, score.conversion.is_some()),
                score.threshold.as_ref()?.minimum,
            ))
        }))
        .chain(
            sheet
                .total
                .iter()
                .filter_map(|total| total.threshold.as_ref())
                .map(|threshold| ("SCORE".to_owned(), threshold.minimum)),
        )
        .collect()
}

/// The scores of the parts a candidate chooses, by those parts: the score
/// of each section, each score of sections of those parts alone, each on
/// its scale, and the level each of them gives.
type Untaken<'a> = BTreeMap<BTreeSet<&'a str>, Vec<String>>;

/// The scores of `sheet` of the parts a candidate chooses, of the sections
/// of `maxima` and the scores `converted` onto a scale.
pub(super) fn untaken<'a>(
    sheet: &'a FormatSheet,
    maxima: &[(&'a str, f64)],
    converted: &[Converted<'_>],
) -> Untaken<'a> {
    let part_of: BTreeMap<&str, &str> = sheet
        .parts
        .iter()
        .filter(|part| part.chosen.is_some())
        .flat_map(|part| {
            part.sections
                .iter()
                .map(|section| (section.identifier.as_str(), part.identifier.as_str()))
        })
        .collect();
    // The parts each score is of, where they are all chosen.
    let mut parts: BTreeMap<&str, BTreeSet<&str>> = maxima
        .iter()
        .filter_map(|(section, _)| Some((*section, BTreeSet::from([*part_of.get(section)?]))))
        .collect();
    for score in &sheet.scores {
        let of: Option<BTreeSet<&str>> = score
            .sections
            .iter()
            .map(|section| part_of.get(section.as_str()).copied())
            .collect();
        if let Some(of) = of {
            parts.insert(&score.identifier, of);
        }
    }
    let mut untaken = Untaken::new();
    for (identifier, of) in &parts {
        let scores = untaken.entry(of.clone()).or_default();
        scores.push((*identifier).to_owned());
        if converted
            .iter()
            .any(|converted| converted.identifier == *identifier)
        {
            scores.push(format!("{identifier}{SCALED}"));
        }
    }
    let given: BTreeSet<&String> = sheet.levels.iter().flat_map(|levels| &levels.of).collect();
    for scores in untaken.values_mut() {
        let levels: Vec<String> = scores
            .iter()
            .filter(|score| given.contains(score))
            .map(|score| format!("{score}{LEVEL}"))
            .collect();
        scores.extend(levels);
    }
    untaken
}

/// The rules that leave NULL each score of `untaken` of parts the candidate
/// chose none of, after every other: a part that is not presented has no
/// score, while the total of every section adds it as 0.
fn not_presented(untaken: &Untaken<'_>) -> Vec<String> {
    let mut lines = Vec::new();
    for (parts, scores) in untaken {
        let mut members: Vec<String> = parts.iter().flat_map(|part| named(part)).collect();
        if parts.len() > 1 {
            members = [
                vec!["<qti-or>".to_owned()],
                indented(members).collect(),
                vec!["</qti-or>".to_owned()],
            ]
            .concat();
        }
        lines.extend([
            "    <qti-outcome-condition>".to_owned(),
            "      <qti-outcome-if>".to_owned(),
            "        <qti-or>".to_owned(),
            "          <qti-is-null>".to_owned(),
            format!(r#"            <qti-variable identifier="{CHOSEN}"/>"#),
            "          </qti-is-null>".to_owned(),
            "          <qti-not>".to_owned(),
        ]);
        lines.extend(
            members
                .into_iter()
                .map(|line| format!("            {line}")),
        );
        lines.extend([
            "          </qti-not>".to_owned(),
            "        </qti-or>".to_owned(),
        ]);
        lines.extend(scores.iter().map(|score| {
            format!(r#"        <qti-set-outcome-value identifier="{score}"><qti-null/></qti-set-outcome-value>"#)
        }));
        lines.extend([
            "      </qti-outcome-if>".to_owned(),
            "    </qti-outcome-condition>".to_owned(),
        ]);
    }
    lines
}

/// The rule that sets the final score of `stages`: each earlier stage's
/// score, and the test's total of `maximum`, as its percent of its share of
/// its maximum, on the scale. A stage the context leaves NULL leaves it
/// NULL. The score of each earlier stage is then an outcome too, by which
/// an examination breaks the ties of its rank.
fn across_stages(stages: &Stages, maximum: f64) -> Vec<String> {
    let share = |identifier: &str, percent: f64, maximum: f64| {
        operation(
            "qti-product",
            vec![format!(r#"<qti-variable identifier="{identifier}"/>"#)],
            percent / 100.0 * stages.scale.maximum / maximum,
        )
    };
    let mut sum = vec!["<qti-sum>".to_owned()];
    for stage in &stages.earlier {
        sum.extend(indented(share(
            &stage.identifier,
            stage.percent,
            stage.maximum,
        )));
    }
    sum.extend(indented(share("SCORE", stages.percent, maximum)));
    sum.push("</qti-sum>".to_owned());
    let mut lines = vec![format!(
        r#"    <qti-set-outcome-value identifier="{}">"#,
        stages.identifier
    )];
    lines.extend(sum.into_iter().map(|line| format!("      {line}")));
    lines.push("    </qti-set-outcome-value>".to_owned());
    for stage in &stages.earlier {
        lines.extend([
            format!(
                r#"    <qti-set-outcome-value identifier="{}{STAGE}">"#,
                stage.identifier
            ),
            format!(r#"      <qti-variable identifier="{}"/>"#, stage.identifier),
            "    </qti-set-outcome-value>".to_owned(),
        ]);
    }
    lines
}

/// The rule that sets the `total` of `sheet`, of the scores of one of the
/// `forms`. Where a candidate chooses their parts, that is the form whose
/// parts they chose, all of them and none that only another form has, and the
/// total is NULL for any other choice.
fn total_by_form(
    sheet: &FormatSheet,
    total: &Total,
    forms: &[Vec<String>],
    converted: &[Converted<'_>],
) -> Vec<String> {
    let within = |element: &str, content: Vec<String>| {
        let mut lines = vec![format!("<{element}>")];
        lines.extend(indented(content));
        lines.push(format!("</{element}>"));
        lines
    };
    let set = |value: Vec<String>| {
        let mut lines = vec![r#"<qti-set-outcome-value identifier="SCORE">"#.to_owned()];
        lines.extend(indented(value));
        lines.push("</qti-set-outcome-value>".to_owned());
        lines
    };
    let choices: Vec<BTreeSet<&str>> = forms.iter().map(|form| sheet.choices(form)).collect();
    let all: BTreeSet<&str> = choices.iter().flatten().copied().collect();
    let mut cases = Vec::new();
    for (form, own) in forms.iter().zip(&choices) {
        let set = set(combined(total, form, converted));
        if all.is_empty() {
            // Nobody chooses a part of it, so the test has one form.
            return set;
        }
        let parts = all.iter().flat_map(|part| {
            if own.contains(part) {
                named(part)
            } else {
                within("qti-not", named(part))
            }
        });
        let element = if cases.is_empty() {
            "qti-outcome-if"
        } else {
            "qti-outcome-else-if"
        };
        cases.extend(within(
            element,
            [within("qti-and", parts.collect()), set].concat(),
        ));
    }
    cases.extend(within(
        "qti-outcome-else",
        set(vec!["<qti-null/>".to_owned()]),
    ));
    within("qti-outcome-condition", cases)
}

/// The expression of the `total` of the scores `of`, each on its scale
/// where `converted` holds it.
fn combined(total: &Total, of: &[String], converted: &[Converted<'_>]) -> Vec<String> {
    let mut expression = vec!["<qti-sum>".to_owned()];
    expression.extend(of.iter().map(|identifier| {
        let scaled = converted
            .iter()
            .any(|converted| converted.identifier == identifier);
        format!(
            r#"  <qti-variable identifier="{identifier}{}"/>"#,
            if scaled { SCALED } else { "" }
        )
    }));
    expression.push("</qti-sum>".to_owned());
    if matches!(total.rule, TotalRule::Mean) {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a test combines far fewer than 2^52 scores"
        )]
        let count = of.len() as f64;
        expression = operation("qti-divide", expression, count);
    }
    if let Some(factor) = total.multiply {
        expression = operation("qti-product", expression, factor);
    }
    if let Some(divisor) = total.divide {
        expression = operation("qti-divide", expression, divisor);
    }
    if let Some(step) = total.round_to {
        // The steps the score holds, rounded half up, then the score.
        let whole = (step - 1.0).abs() < f64::EPSILON;
        if !whole {
            expression = operation("qti-divide", expression, step);
        }
        let mut steps =
            vec![r#"<qti-round-to rounding-mode="decimalPlaces" figures="0">"#.to_owned()];
        steps.extend(indented(expression));
        steps.push("</qti-round-to>".to_owned());
        expression = if whole {
            steps
        } else {
            operation("qti-product", steps, step)
        };
    }
    expression
}

/// The operator `element` of `operand`, an expression, and the float
/// `value`.
fn operation(element: &str, operand: Vec<String>, value: f64) -> Vec<String> {
    let mut lines = vec![format!("<{element}>")];
    lines.extend(indented(operand));
    lines.push(format!(
        r#"  <qti-base-value base-type="float">{value}</qti-base-value>"#
    ));
    lines.push(format!("</{element}>"));
    lines
}

/// A score that a conversion places on a scale.
pub(super) struct Converted<'a> {
    pub(super) identifier: &'a str,
    pub(super) scale: &'a Scale,
    pub(super) conversion: &'a Conversion,
}

impl Converted<'_> {
    /// The declaration of the score on the scale, with its table.
    pub(super) fn declaration(&self) -> Vec<String> {
        let mut lines = vec![
            format!(
                r#"  <qti-outcome-declaration identifier="{}{SCALED}" cardinality="single" base-type="float" normal-minimum="{}" normal-maximum="{}">"#,
                self.identifier, self.scale.minimum, self.scale.maximum
            ),
            "    <qti-interpolation-table>".to_owned(),
        ];
        lines.extend(self.conversion.table.iter().map(|(points, score)| {
            format!(
                r#"      <qti-interpolation-table-entry source-value="{points}" target-value="{score}"/>"#
            )
        }));
        lines.extend([
            "    </qti-interpolation-table>".to_owned(),
            "  </qti-outcome-declaration>".to_owned(),
        ]);
        lines
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::Path;

    use serde_json::json;

    use crate::package::TEST;
    use crate::sheets::Programme;
    use crate::test_material::{EXPLAINED_ALONE, files_error, programme, scores_of, written_file};

    #[test]
    fn a_score_of_several_sections_sums_their_questions() {
        let mut format = programme().format;
        format["scores"] = serde_json::json!([{
            "identifier": "BOTH",
            "title": "Both",
            "sections": ["listening1", "reading1"],
            "maximum": 100,
            "demands": [],
        }]);
        let test = written_file(&format, TEST);
        assert!(
            test.contains(
                r#"  <qti-outcome-declaration identifier="BOTH" cardinality="single" base-type="float" normal-maximum="100"/>"#
            ),
            "{test}"
        );
        assert!(
            test.contains(
                r#"    <qti-set-outcome-value identifier="BOTH">
      <qti-sum>
        <qti-test-variables variable-identifier="SCORE" section-identifier="listening1"/>
        <qti-test-variables variable-identifier="SCORE" section-identifier="reading1"/>
      </qti-sum>
    </qti-set-outcome-value>"#
            ),
            "{test}"
        );
        format["scores"][0]["sections"][1] = serde_json::json!("writing1");
        assert_eq!(
            files_error(&format),
            "score BOTH: no section writing1 that counts"
        );
    }

    #[test]
    fn a_response_scores_its_traits_where_every_decisive_one_has_points() {
        let mut format = programme().format;
        let section = &mut format["parts"][0]["sections"][0];
        section["questionKinds"] = serde_json::json!([{ "interaction": "extendedText" }]);
        section["scoring"] = serde_json::json!({ "traits": [
            { "outcome": "CONTENT", "maximum": 4 },
            { "outcome": "GRAMMAR", "maximum": 2 },
        ] });
        let test = written_file(&format, TEST);
        assert!(
            test.contains(
                r#"    <qti-set-outcome-value identifier="listening1">
      <qti-sum>
        <qti-test-variables variable-identifier="CONTENT" section-identifier="listening1"/>
        <qti-test-variables variable-identifier="GRAMMAR" section-identifier="listening1"/>
      </qti-sum>
    </qti-set-outcome-value>"#
            ),
            "{test}"
        );
        let section = &mut format["parts"][0]["sections"][0];
        section["scoring"]["traits"][0]["decisive"] = true.into();
        section["questionWeights"] = serde_json::json!({ "weights": [2], "demands": [] });
        let test = written_file(&format, TEST);
        let rule = r#"    <qti-outcome-condition>
      <qti-outcome-if>
        <qti-and>
          <qti-gt>
            <qti-variable identifier="listening1-50.CONTENT" weight-identifier="WEIGHT"/>
            <qti-base-value base-type="float">0</qti-base-value>
          </qti-gt>
        </qti-and>
        <qti-set-outcome-value identifier="listening1">
          <qti-sum>
            <qti-variable identifier="listening1"/>
            <qti-variable identifier="listening1-50.CONTENT" weight-identifier="WEIGHT"/>
            <qti-variable identifier="listening1-50.GRAMMAR" weight-identifier="WEIGHT"/>
          </qti-sum>
        </qti-set-outcome-value>
      </qti-outcome-if>
    </qti-outcome-condition>"#;
        assert!(test.contains(rule), "{test}");
        assert_eq!(test.matches("<qti-outcome-condition>").count(), 50);
        let total = r#"    <qti-set-outcome-value identifier="SCORE">
      <qti-sum>
        <qti-variable identifier="listening1"/>
"#;
        assert!(test.contains(total), "{test}");
        let section = &mut format["parts"][0]["sections"][0];
        section
            .as_object_mut()
            .expect("an object")
            .remove("maximum");
        assert_eq!(
            files_error(&format),
            "section listening1: a maximum only for a section that counts, and a threshold or a decisive trait only with a maximum"
        );
    }

    #[test]
    fn a_section_that_counts_for_nothing_has_no_score_and_stays_out_of_the_total() {
        let mut format = programme().format;
        let section = &mut format["parts"][0]["sections"][0];
        section["scoring"] = serde_json::json!({ "counted": false, "demands": [] });
        section
            .as_object_mut()
            .expect("an object")
            .remove("maximum");
        section["timeLimit"] = serde_json::json!({ "seconds": 600, "demands": [] });
        let item = written_file(&format, "items/listening1-01.xml");
        assert!(
            item.contains(r#"  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>"#)
                && !item.contains("SCORE")
                && item.contains(EXPLAINED_ALONE),
            "{item}"
        );
        let test = written_file(&format, TEST);
        assert!(
            test.contains(
                r#"    <qti-assessment-section identifier="listening1" title="listening" visible="true">
      <qti-time-limits max-time="600"/>"#
            ) && !test.contains(r#"identifier="listening1" cardinality"#)
                && test.contains(
                    r#"    <qti-set-outcome-value identifier="SCORE">
      <qti-sum>
        <qti-test-variables variable-identifier="SCORE" section-identifier="reading1"/>
      </qti-sum>"#
                ),
            "{test}"
        );
        format["parts"][0]["sections"][0]["maximum"] =
            serde_json::json!({ "points": 50, "demands": [] });
        assert_eq!(
            files_error(&format),
            "section listening1: a maximum only for a section that counts, and a threshold or a decisive trait only with a maximum"
        );
    }

    #[test]
    fn a_conversion_puts_a_section_on_its_scale_and_the_total_combines_the_converted_scores() {
        let mut format = programme().format;
        for section in [0, 1] {
            let section = &mut format["parts"][section]["sections"][0];
            section["scale"] = serde_json::json!({ "minimum": 31, "maximum": 68, "demands": [] });
            section["conversion"] = serde_json::json!({
                "table": [[50, 68], [25, 50], [0, 31]],
                "demands": [],
            });
        }
        format["total"] = serde_json::json!({
            "rule": "sum",
            "of": ["listening1", "reading1"],
            "multiply": 10,
            "divide": 3,
            "roundTo": 1,
            "maximum": 453,
            "demands": [],
        });
        let test = written_file(&format, TEST);
        assert!(
            test.contains(
                r#"  <qti-outcome-declaration identifier="listening1_SCALED" cardinality="single" base-type="float" normal-minimum="31" normal-maximum="68">
    <qti-interpolation-table>
      <qti-interpolation-table-entry source-value="50" target-value="68"/>
      <qti-interpolation-table-entry source-value="25" target-value="50"/>
      <qti-interpolation-table-entry source-value="0" target-value="31"/>
    </qti-interpolation-table>
  </qti-outcome-declaration>"#
            ) && test.contains(
                r#"    <qti-lookup-outcome-value identifier="listening1_SCALED">
      <qti-variable identifier="listening1"/>
    </qti-lookup-outcome-value>"#
            ) && test.contains(
                r#"    <qti-set-outcome-value identifier="SCORE">
      <qti-round-to rounding-mode="decimalPlaces" figures="0">
        <qti-divide>
          <qti-product>
            <qti-sum>
              <qti-variable identifier="listening1_SCALED"/>
              <qti-variable identifier="reading1_SCALED"/>
            </qti-sum>
            <qti-base-value base-type="float">10</qti-base-value>
          </qti-product>
          <qti-base-value base-type="float">3</qti-base-value>
        </qti-divide>
      </qti-round-to>
    </qti-set-outcome-value>"#
            ),
            "{test}"
        );
        format["total"]["roundTo"] = serde_json::json!(0.5);
        let test = written_file(&format, TEST);
        assert!(
            test.contains(
                r#"      <qti-product>
        <qti-round-to rounding-mode="decimalPlaces" figures="0">
          <qti-divide>
            <qti-divide>"#
            ) && test.contains(
                r#"          </qti-divide>
        </qti-round-to>
        <qti-base-value base-type="float">0.5</qti-base-value>
      </qti-product>"#
            ),
            "{test}"
        );
        format["total"]["of"] = serde_json::json!(["listening1", "writing1"]);
        assert_eq!(
            files_error(&format),
            "total: no section with a maximum, and no score, writing1"
        );
    }

    #[test]
    fn a_mean_of_converted_scores_rounds_to_its_step_and_a_score_of_several_sections_converts() {
        let mut format = programme().format;
        format["scores"] = serde_json::json!([{
            "identifier": "BOTH",
            "title": "Both",
            "sections": ["listening1", "reading1"],
            "maximum": 100,
            "scale": { "minimum": 0, "maximum": 9, "demands": [] },
            "conversion": { "table": [[50, 9], [0, 0]], "demands": [] },
            "demands": [],
        }]);
        format["total"] = serde_json::json!({
            "rule": "mean",
            "of": ["BOTH", "reading1"],
            "roundTo": 0.5,
            "maximum": 9,
            "demands": [],
        });
        let test = written_file(&format, TEST);
        assert!(
            test.contains(
                r#"    <qti-lookup-outcome-value identifier="BOTH_SCALED">
      <qti-variable identifier="BOTH"/>
    </qti-lookup-outcome-value>"#
            ) && test.contains(
                r#"            <qti-divide>
              <qti-sum>
                <qti-variable identifier="BOTH_SCALED"/>
                <qti-variable identifier="reading1"/>
              </qti-sum>
              <qti-base-value base-type="float">2</qti-base-value>
            </qti-divide>
            <qti-base-value base-type="float">0.5</qti-base-value>"#
            ),
            "{test}"
        );
        format["scores"][0]["conversion"]["table"] = serde_json::json!([[50, 10], [0, 0]]);
        assert_eq!(
            files_error(&format),
            "BOTH: a conversion's least points fall from row to row to 0, and its scores lie on the scale"
        );
        format["scores"][0]["conversion"]["table"] = serde_json::json!([[50, 9], [0, 0]]);
        format["total"]
            .as_object_mut()
            .expect("an object")
            .remove("of");
        assert_eq!(
            files_error(&format),
            "total: a mean only of the scores it names"
        );
    }

    #[test]
    fn a_threshold_of_a_converted_score_is_on_its_scale_and_one_of_the_total_on_the_total() {
        let mut format = programme().format;
        format["scores"] = serde_json::json!([{
            "identifier": "BOTH",
            "title": "Both",
            "sections": ["listening1", "reading1"],
            "maximum": 100,
            "scale": { "minimum": 0, "maximum": 120, "demands": [] },
            "conversion": { "table": [[50, 120], [0, 0]], "demands": [] },
            "threshold": { "minimum": 38, "demands": [] },
            "demands": [],
        }]);
        format["total"]["threshold"] = serde_json::json!({ "minimum": 80, "demands": [] });
        let test = written_file(&format, TEST);
        assert!(
            test.contains(
                r#"    <qti-set-outcome-value identifier="PASS">
      <qti-and>
        <qti-gte>
          <qti-variable identifier="BOTH_SCALED"/>
          <qti-base-value base-type="float">38</qti-base-value>
        </qti-gte>
        <qti-gte>
          <qti-variable identifier="SCORE"/>
          <qti-base-value base-type="float">80</qti-base-value>
        </qti-gte>
      </qti-and>"#
            ),
            "{test}"
        );
    }

    #[test]
    fn a_level_is_looked_up_from_each_score_with_the_sign_below_the_least() {
        let mut format = programme().format;
        format["levels"] = serde_json::json!([{
            "of": ["SCORE"],
            "table": [[200, "A2"], [145, "A1"]],
            "below": "*",
            "demands": [],
        }, {
            "of": ["listening1", "reading1"],
            "table": [[10, "A"]],
            "demands": [],
        }]);
        let test = written_file(&format, TEST);
        assert!(
            test.contains(
                r#"  <qti-outcome-declaration identifier="SCORE_LEVEL" cardinality="single" base-type="string">
    <qti-interpolation-table default-value="*">
      <qti-interpolation-table-entry source-value="200" target-value="A2"/>
      <qti-interpolation-table-entry source-value="145" target-value="A1"/>"#
            ) && test.contains(
                r#"    <qti-lookup-outcome-value identifier="SCORE_LEVEL">
      <qti-variable identifier="SCORE"/>"#
            ) && test.contains(
                r#"    <qti-lookup-outcome-value identifier="reading1_LEVEL">
      <qti-variable identifier="reading1"/>"#
            ),
            "{test}"
        );
        format["levels"][1]["of"][1] = serde_json::json!("UNKNOWN");
        assert!(files_error(&format).starts_with("levels: UNKNOWN is no score"));
        format["levels"][1]["of"][1] = serde_json::json!("reading1");
        format["levels"][0]["table"] = serde_json::json!([[145, "A1"], [200, "A2"]]);
        assert!(files_error(&format).starts_with("levels of SCORE:"));
    }

    #[test]
    fn the_final_score_weighs_an_earlier_stage_from_the_context_with_the_total() {
        let mut format = programme().format;
        format["stages"] = serde_json::json!({
            "identifier": "FINAL",
            "title": "Final",
            "earlier": [{ "identifier": "SKD", "title": "SKD", "maximum": 550, "percent": 40 }],
            "percent": 60,
            "scale": { "maximum": 100, "placeholder": "Not published.", "demands": [] },
            "demands": [],
        });
        let test = written_file(&format, TEST);
        assert!(
            test.contains(
                r#"  <qti-context-declaration identifier="SKD" cardinality="single" base-type="float"/>
  <qti-outcome-declaration identifier="SCORE""#
            ) && test.contains(
                r#"  <qti-outcome-declaration identifier="FINAL" cardinality="single" base-type="float" normal-maximum="100"/>
  <qti-outcome-declaration identifier="SKD_STAGE" cardinality="single" base-type="float" normal-maximum="550"/>"#
            ) && test.contains(
                r#"    <qti-set-outcome-value identifier="FINAL">
      <qti-sum>
        <qti-product>
          <qti-variable identifier="SKD"/>
          <qti-base-value base-type="float">0.07272727272727272</qti-base-value>
        </qti-product>
        <qti-product>
          <qti-variable identifier="SCORE"/>
          <qti-base-value base-type="float">0.6</qti-base-value>
        </qti-product>
      </qti-sum>
    </qti-set-outcome-value>
    <qti-set-outcome-value identifier="SKD_STAGE">
      <qti-variable identifier="SKD"/>
    </qti-set-outcome-value>
  </qti-outcome-processing>"#
            ),
            "{test}"
        );
    }

    #[test]
    fn the_scores_of_a_part_not_chosen_are_null_and_a_total_of_others_is_kept() {
        // programmes/coverage#Part not chosen
        let mut format = programme().format;
        format["parts"][1]["chosen"] = serde_json::json!({ "demands": [] });
        format["levels"] = serde_json::json!([{
            "of": ["listening1", "reading1"], "table": [[0, "C"]], "demands": [],
        }]);
        let test = written_file(&format, TEST);
        assert!(
            test.contains(
                r#"    <qti-outcome-condition>
      <qti-outcome-if>
        <qti-or>
          <qti-is-null>
            <qti-variable identifier="CHOSEN_PARTS"/>
          </qti-is-null>
          <qti-not>
            <qti-member>
              <qti-base-value base-type="identifier">reading</qti-base-value>
              <qti-variable identifier="CHOSEN_PARTS"/>
            </qti-member>
          </qti-not>
        </qti-or>
        <qti-set-outcome-value identifier="reading1"><qti-null/></qti-set-outcome-value>
        <qti-set-outcome-value identifier="reading1_LEVEL"><qti-null/></qti-set-outcome-value>
      </qti-outcome-if>
    </qti-outcome-condition>
  </qti-outcome-processing>"#
            ) && test.matches("<qti-null/>").count() == 2,
            "{test}"
        );
    }

    #[test]
    fn a_total_is_that_of_the_one_form_whose_parts_a_candidate_chose() {
        // programmes/coverage#One form chosen
        // programmes/coverage#No form chosen whole
        // programmes/coverage#Both forms chosen
        let mut format = programme().format;
        for part in 0..2 {
            format["parts"][part]["chosen"] = serde_json::json!({ "demands": [] });
        }
        format["total"]["of"] = serde_json::json!([["listening1"], ["reading1"]]);
        let test = written_file(&format, TEST);
        let rule = r#"
    <qti-outcome-condition>
      <qti-outcome-if>
        <qti-and>
          <qti-member>
            <qti-base-value base-type="identifier">listening</qti-base-value>
            <qti-variable identifier="CHOSEN_PARTS"/>
          </qti-member>
          <qti-not>
            <qti-member>
              <qti-base-value base-type="identifier">reading</qti-base-value>
              <qti-variable identifier="CHOSEN_PARTS"/>
            </qti-member>
          </qti-not>
        </qti-and>
        <qti-set-outcome-value identifier="SCORE">
          <qti-sum>
            <qti-variable identifier="listening1"/>
          </qti-sum>
        </qti-set-outcome-value>
      </qti-outcome-if>
      <qti-outcome-else-if>
        <qti-and>
          <qti-not>
            <qti-member>
              <qti-base-value base-type="identifier">listening</qti-base-value>
              <qti-variable identifier="CHOSEN_PARTS"/>
            </qti-member>
          </qti-not>
          <qti-member>
            <qti-base-value base-type="identifier">reading</qti-base-value>
            <qti-variable identifier="CHOSEN_PARTS"/>
          </qti-member>
        </qti-and>
        <qti-set-outcome-value identifier="SCORE">
          <qti-sum>
            <qti-variable identifier="reading1"/>
          </qti-sum>
        </qti-set-outcome-value>
      </qti-outcome-else-if>
      <qti-outcome-else>
        <qti-set-outcome-value identifier="SCORE">
          <qti-null/>
        </qti-set-outcome-value>
      </qti-outcome-else>
    </qti-outcome-condition>
"#;
        assert!(test.contains(rule), "{test}");
        for part in 0..2 {
            format["parts"][part]["chosen"].take();
        }
        assert_eq!(
            files_error(&format),
            "total: two forms of the same chosen parts"
        );
    }

    /// The `SCORE` that the rule of `test` gives for `scaled`, the scaled
    /// score of each part of a form of it.
    fn total(test: &str, scaled: &[(&str, f64)]) -> f64 {
        let setting = r#"<qti-set-outcome-value identifier="SCORE">"#;
        let end = "</qti-set-outcome-value>";
        let rules = test.split(setting).skip(1);
        let expressions = rules.map(|rule| {
            let (expression, _) = rule.split_once(end).expect("the rule ends");
            scaled
                .iter()
                .fold(expression.to_owned(), |text, (part, value)| {
                    text.replace(
                        &format!(r#"<qti-variable identifier="{part}_SCALED"/>"#),
                        &format!(r#"<qti-base-value base-type="float">{value}</qti-base-value>"#),
                    )
                })
        });
        let expression = expressions
            .into_iter()
            .find(|expression| !expression.contains("<qti-variable"))
            .expect("a rule of these scores");
        let item = format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-item-body><p>.</p></qti-item-body>
  <qti-response-processing>{setting}{expression}{end}</qti-response-processing>
</qti-assessment-item>"#
        );
        scores_of(&item, &[json!({})])[0]
    }

    /// The bands are counted in halves and the sections of TOEFL ITP in
    /// points, so that the expected total is a division of whole numbers, the
    /// half up. `programmes/<programme>/format.json` cites the rule of each
    /// owner.
    #[test]
    fn the_total_of_each_programme_that_rounds_one_is_that_of_its_owner_for_every_sum() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../programmes");
        let tests: BTreeMap<String, String> = Programme::discover(&root)
            .expect("the testing programmes")
            .into_iter()
            .map(|programme| (programme.name, written_file(&programme.format, TEST)))
            .collect();
        let total = |programme: &str, scaled: &[(&str, f64)]| total(&tests[programme], scaled);
        for halves in 0..=54_u32 {
            let each = [
                halves.min(18),
                halves.saturating_sub(18).min(18),
                halves.saturating_sub(36),
            ];
            let [listening, reading, writing] = each.map(|band| f64::from(band) / 2.0);
            let parts = [
                ("LISTENING", listening),
                ("READING", reading),
                ("WRITING", writing),
            ];
            let expected = f64::from((2 * halves + 3) / 6) / 2.0;
            for programme in ["ielts-academic", "ielts-general-training"] {
                assert_eq!(total(programme, &parts), expected, "{programme}: {parts:?}");
            }
            for (of_reading, of_writing) in [
                ("READING_ACADEMIC", "WRITING_ACADEMIC"),
                ("READING_GENERAL", "WRITING_GENERAL"),
            ] {
                let form = [
                    ("LISTENING", listening),
                    (of_reading, reading),
                    (of_writing, writing),
                ];
                assert_eq!(total("ielts-for-ukvi", &form), expected, "{form:?}");
            }
        }
        for halves in 8..=48_u32 {
            let over = halves - 8;
            let band = |part: u32| f64::from(2 + over.saturating_sub(part * 10).min(10)) / 2.0;
            let parts = [
                ("READING", band(0)),
                ("LISTENING", band(1)),
                ("WRITING", band(2)),
                ("SPEAKING", band(3)),
            ];
            let expected = f64::from((halves + 2) / 4) / 2.0;
            assert_eq!(total("toefl-ibt", &parts), expected, "toefl-ibt: {parts:?}");
        }
        for points in 93..=203_u32 {
            let over = points - 93;
            let part = |start: u32, most: u32| f64::from(31 + over.saturating_sub(start).min(most));
            let parts = [
                ("LISTENING", part(0, 37)),
                ("STRUCTURE", part(37, 37)),
                ("READING", part(74, 36)),
            ];
            let expected = f64::from((20 * points + 3) / 6);
            assert_eq!(total("toefl-itp", &parts), expected, "toefl-itp: {parts:?}");
        }
        let examples = [([5.0, 5.0, 5.0, 5.5], 5.0), ([5.0, 5.0, 5.5, 5.5], 5.5)];
        for ([reading, listening, writing, speaking], published) in examples {
            let parts = [
                ("READING", reading),
                ("LISTENING", listening),
                ("WRITING", writing),
                ("SPEAKING", speaking),
            ];
            assert_eq!(total("toefl-ibt", &parts), published, "an example of ETS");
        }
    }
}
