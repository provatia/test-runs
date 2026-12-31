//! The scores a candidate reads that the simulation estimates: each one
//! computed from a placeholder of the format sheet, whose label then says so.

use std::collections::BTreeMap;

use crate::cited::Cited;
use crate::format_sheet::{CandidateScore, FormatSheet, Section};
use crate::package::{COHORT, SCALED};

/// The label by which a candidate reads the score `read` of `sheet`: the
/// sheet's own, which an estimate follows with the words for one in Indonesian
/// and in English.
pub(crate) fn label(sheet: &FormatSheet, read: &CandidateScore) -> String {
    let estimate = if is_estimated(sheet, &read.outcome) {
        ", perkiraan simulasi (simulation estimate)"
    } else {
        ""
    };
    format!("{}{estimate}", read.label)
}

/// Whether `sheet` computes the test outcome `outcome` from a placeholder.
pub(crate) fn is_estimated(sheet: &FormatSheet, outcome: &str) -> bool {
    let total = sheet.total.as_ref();
    if outcome == "PASS" {
        let of_total = total.and_then(|total| total.threshold.as_ref());
        return of_total.is_some_and(|of| of.is_placeholder || is_estimated(sheet, "SCORE"))
            || sheet.component_scores().iter().any(|score| {
                score.threshold.is_some_and(|threshold| {
                    threshold.is_placeholder || is_estimated_on_scale(sheet, score.identifier)
                })
            });
    }
    if outcome == "SCORE" {
        return is_placeholder(total)
            || match total.and_then(|total| total.of.as_ref()) {
                Some(forms) => forms
                    .iter()
                    .flatten()
                    .any(|score| is_estimated_on_scale(sheet, score)),
                None => sheet
                    .sections()
                    .any(|section| section.counted() && are_points_estimated(section)),
            };
    }
    if let Some(stages) = &sheet.stages
        && stages.identifier == outcome
    {
        let mut weighed = stages.percents.iter().flat_map(BTreeMap::keys);
        return stages.is_placeholder
            || stages.scale.is_placeholder
            || weighed.any(|score| is_estimated_on_scale(sheet, score));
    }
    if let Some((levels, of)) = sheet.level(outcome) {
        return levels.is_placeholder || is_estimated(sheet, of);
    }
    if let Some(of) = outcome.strip_suffix(COHORT) {
        let cohort = sheet.cohort_score.as_ref();
        return is_estimated(sheet, of)
            || cohort.is_some_and(|of| of.method.is_placeholder || of.placement.is_placeholder);
    }
    if let Some(of) = outcome.strip_suffix(SCALED) {
        return is_estimated_on_scale(sheet, of);
    }
    let of_section = |name: &str| {
        let mut sections = sheet.sections();
        sections.any(|section| section.identifier == name && are_points_estimated(section))
    };
    let mut scores = sheet.scores.iter();
    match scores.find(|score| score.identifier == outcome) {
        Some(score) => score.is_placeholder || score.sections.iter().any(|name| of_section(name)),
        None => of_section(outcome),
    }
}

/// Whether `value` is there and is a placeholder.
pub(crate) fn is_placeholder<T>(value: Option<&Cited<T>>) -> bool {
    value.is_some_and(|value| value.is_placeholder)
}

/// Whether the score `identifier` of `sheet` is computed from a placeholder,
/// on its scale where it has one.
fn is_estimated_on_scale(sheet: &FormatSheet, identifier: &str) -> bool {
    is_estimated(sheet, identifier)
        || sheet.component_scores().iter().any(|score| {
            score.identifier == identifier
                && (is_placeholder(score.scale) || is_placeholder(score.conversion))
        })
}

/// Whether a value that gives the points of `section` is a placeholder.
fn are_points_estimated(section: &Section) -> bool {
    section.questions.is_placeholder
        || section.scoring.is_placeholder
        || is_placeholder(section.maximum.as_ref())
        || is_placeholder(section.question_marks.as_ref())
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::test_material::{cited, estimated, programme, sheet};

    /// The format sheet of the test programme, its first section's points
    /// converted by a table that is a placeholder.
    fn format() -> Value {
        let mut format = programme().format;
        format["parts"][0]["sections"][0]["conversion"] = estimated(json!({ "roundTo": 1 }));
        format["total"]["of"] = json!([["reading1"], ["listening1"]]);
        format
    }

    /// The label of `outcome` by `format`, which calls it a score.
    fn labelled(format: &Value, outcome: &str) -> String {
        let read = json!({ "outcome": outcome, "label": "Score" });
        label(
            &sheet(format),
            &serde_json::from_value(read).expect("a score"),
        )
    }

    const ESTIMATE: &str = "Score, perkiraan simulasi (simulation estimate)";

    #[test]
    fn a_score_read_from_a_placeholder_is_named_an_estimate() {
        // programmes/coverage#Score read from a placeholder
        let mut format = format();
        assert_eq!(labelled(&format, "listening1_SCALED"), ESTIMATE);
        assert_eq!(labelled(&format, "SCORE"), ESTIMATE);
        assert_eq!(labelled(&format, "reading1"), "Score");
        format["parts"][0]["sections"][0]["conversion"] = cited(json!({ "roundTo": 1 }));
        assert_eq!(labelled(&format, "listening1_SCALED"), "Score");
        assert_eq!(labelled(&format, "SCORE"), "Score");
    }

    #[test]
    fn a_final_score_that_weighs_an_estimate_is_one() {
        let mut format = format();
        let mut weighing = |weighed: &str| {
            format["stages"] = cited(json!({
                "identifier": "FINAL",
                "given": [{ "identifier": "FIRST", "title": "First", "maximum": 550 }],
                "percents": [{ "FIRST": 40, (weighed): 60 }],
                "scale": cited(json!({ "maximum": 100 })),
            }));
            labelled(&format, "FINAL")
        };
        assert_eq!(weighing("reading1"), "Score");
        assert_eq!(weighing("listening1"), ESTIMATE);
    }

    #[test]
    fn a_pass_that_rests_on_a_placeholder_is_an_estimate() {
        assert_eq!(labelled(&format(), "PASS"), "Score");
        for score in ["/parts/0/sections/0", "/total"] {
            let mut format = format();
            let score = format.pointer_mut(score).expect("the score");
            score["threshold"] = cited(json!({ "minimum": 19 }));
            assert_eq!(labelled(&format, "PASS"), ESTIMATE);
        }
    }
}
