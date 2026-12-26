//! The scores a candidate reads that the simulation estimates: each one
//! computed from a placeholder of the format sheet, whose label says so in
//! Indonesian and in English, as `programmes/README.md` states.

use crate::cited::Cited;
use crate::format_sheet::{FormatSheet, Section};
use crate::package::{COHORT, LEVEL, SCALED};
use crate::reported;

/// The words each such label holds, in lower case: Indonesian, then
/// English.
const ESTIMATE: [&str; 3] = ["perkiraan", "simulasi", "simulation estimate"];

/// Each label of a score a candidate reads that `sheet`, at `path`, computes
/// from a placeholder and that does not name it the simulation's estimate.
pub(crate) fn problems(path: &str, sheet: &FormatSheet) -> Vec<String> {
    let estimates = reported::read(sheet).filter(|(_, read)| {
        let label = read.label.to_lowercase();
        !ESTIMATE.iter().all(|word| label.contains(word)) && is_estimated(sheet, &read.outcome)
    });
    let problems = estimates.map(|(at, read)| {
        format!(
            "{path}: {at}/label: {} is computed from a placeholder, and its label does not name it the simulation's estimate in Indonesian and in English",
            read.outcome
        )
    });
    problems.collect()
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
        return stages.is_placeholder
            || stages.scale.is_placeholder
            || is_estimated(sheet, "SCORE");
    }
    if let Some(of) = outcome.strip_suffix(LEVEL) {
        let mut levels = sheet.levels.iter();
        return is_estimated(sheet, of)
            || levels
                .any(|levels| levels.is_placeholder && levels.of.iter().any(|score| score == of));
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
fn is_placeholder<T>(value: Option<&Cited<T>>) -> bool {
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
        || is_placeholder(section.question_weights.as_ref())
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::test_material::{cited, programme, sheet};

    /// The format sheet of the test programme, its first section's points
    /// converted by `conversion`, with a candidate reading its scaled score
    /// and the total by `labels`.
    fn format(conversion: &Value, labels: [&str; 2]) -> Value {
        let mut format = programme().format;
        format["parts"][0]["sections"][0]["conversion"] = conversion.clone();
        format["total"]["of"] = json!([["reading1"], ["listening1"]]);
        format["reported"][0]["read"] = json!([
            { "outcome": "listening1_SCALED", "label": labels[0] },
            { "outcome": "SCORE", "label": labels[1] },
        ]);
        format
    }

    /// What is said of the label at `at` of the estimate `outcome`.
    fn unnamed(at: &str, outcome: &str) -> String {
        format!(
            "format.json: {at}/label: {outcome} is computed from a placeholder, and its label does not name it the simulation's estimate in Indonesian and in English"
        )
    }

    #[test]
    fn a_score_read_from_a_placeholder_line_under_the_owners_label_is_named() {
        // programmes/coverage#Score read from a placeholder
        let kept = json!({ "roundTo": 1, "placeholder": "Not published." });
        let cited = cited(json!({ "roundTo": 1 }));
        let owners = ["Listening", "Total"];
        let estimates = [
            "Listening, perkiraan simulasi (simulation estimate)",
            "Total, perkiraan simulasi (simulation estimate)",
        ];
        let problems_of =
            |conversion, labels| problems("format.json", &sheet(&format(conversion, labels)));
        assert_eq!(
            problems_of(&kept, owners),
            [
                unnamed("/reported/0/read/0", "listening1_SCALED"),
                unnamed("/reported/0/read/1", "SCORE"),
            ]
        );
        let in_one_language = [
            "Listening, perkiraan simulasi",
            "Total (simulation estimate)",
        ];
        assert_eq!(
            problems_of(&kept, in_one_language),
            problems_of(&kept, owners)
        );
        assert_eq!(problems_of(&kept, estimates), Vec::<String>::new());
        assert_eq!(problems_of(&cited, owners), Vec::<String>::new());
    }

    #[test]
    fn a_pass_that_rests_on_a_placeholder_line_is_an_estimate() {
        let kept = json!({ "roundTo": 1, "placeholder": "Not published." });
        let mut format = format(&kept, ["", ""]);
        format["reported"][0]["read"] = json!([{ "outcome": "PASS", "label": "Passed" }]);
        let problems_of = |format: &Value| problems("format.json", &sheet(format));
        assert_eq!(problems_of(&format), Vec::<String>::new());
        for score in ["/parts/0/sections/0", "/total"] {
            let mut format = format.clone();
            let score = format.pointer_mut(score).expect("the score");
            score["threshold"] = cited(json!({ "minimum": 19 }));
            assert_eq!(
                problems_of(&format),
                [unnamed("/reported/0/read/0", "PASS")]
            );
        }
    }
}
