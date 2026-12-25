//! The scores a candidate reads that the simulation estimates: each one
//! computed from a placeholder of the format sheet, whose label says so in
//! Indonesian and in English, as `programmes/README.md` states.

use serde_json::Value;

use crate::reported;

/// The words each such label holds, in lower case: Indonesian, then
/// English.
const ESTIMATE: [&str; 3] = ["perkiraan", "simulasi", "simulation estimate"];

/// The values of a section that give its points.
const POINTS: [&str; 4] = ["questions", "scoring", "maximum", "questionWeights"];

/// Each label of a score a candidate reads that the format sheet `format`,
/// at `path`, computes from a placeholder and that does not name it the
/// simulation's estimate.
pub(crate) fn problems(format: &Value, path: &str) -> Vec<String> {
    reported::read(format)
        .filter_map(|(at, read)| {
            let outcome = read["outcome"].as_str()?;
            let label = read["label"].as_str()?.to_lowercase();
            (estimated(format, outcome) && !ESTIMATE.iter().all(|word| label.contains(word)))
                .then(|| {
                    format!(
                        "{path}: {at}/label: {outcome} is computed from a placeholder, and its label does not name it the simulation's estimate in Indonesian and in English"
                    )
                })
        })
        .collect()
}

/// Whether `value` is a placeholder.
fn placeholder(value: &Value) -> bool {
    value.get("placeholder").is_some()
}

/// Whether the format sheet `format` computes the test outcome `outcome`
/// from a placeholder.
pub(crate) fn estimated(format: &Value, outcome: &str) -> bool {
    if let Some(of) = outcome.strip_suffix("_SCALED") {
        return estimated(format, of)
            || unit(format, of).is_some_and(|unit| {
                placeholder(&unit["conversion"]) || placeholder(&unit["scale"])
            });
    }
    if let Some(of) = outcome.strip_suffix("_COHORT") {
        let cohort = &format["cohortScore"];
        return estimated(format, of)
            || [cohort, &cohort["method"], &cohort["scale"]]
                .into_iter()
                .any(placeholder);
    }
    if let Some(of) = outcome.strip_suffix("_LEVEL") {
        return estimated(format, of)
            || format["levels"].as_array().is_some_and(|levels| {
                levels.iter().any(|levels| {
                    placeholder(levels)
                        && levels["of"]
                            .as_array()
                            .is_some_and(|scores| scores.contains(&of.into()))
                })
            });
    }
    if outcome == "PASS" {
        let units = format["scores"].as_array().into_iter().flatten();
        return units
            .chain(sections(format))
            .filter(|unit| !unit["threshold"].is_null())
            .any(|unit| {
                let of = unit["identifier"].as_str().unwrap_or_default();
                placeholder(&unit["threshold"]) || estimated(format, &format!("{of}_SCALED"))
            })
            || (!format["total"]["threshold"].is_null()
                && (placeholder(&format["total"]["threshold"]) || estimated(format, "SCORE")));
    }
    let total = &format["total"];
    if outcome == "SCORE" {
        return placeholder(total)
            || match &total["of"] {
                Value::Null => sections(format)
                    .filter(|section| section["scoring"]["counted"] != false)
                    .any(|section| {
                        estimated(format, section["identifier"].as_str().unwrap_or_default())
                    }),
                of => scores(of)
                    .into_iter()
                    .any(|score| estimated(format, &format!("{score}_SCALED"))),
            };
    }
    let stages = &format["stages"];
    if stages["identifier"] == outcome {
        return placeholder(stages) || placeholder(&stages["scale"]) || estimated(format, "SCORE");
    }
    match unit(format, outcome) {
        Some(score) if score.get("sections").is_some() => {
            placeholder(score)
                || score["sections"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .any(|section| estimated(format, section))
        }
        Some(section) => {
            placeholder(section) || POINTS.iter().any(|value| placeholder(&section[value]))
        }
        None => false,
    }
}

/// The scores that a total is `of`, in every form of the test.
fn scores(of: &Value) -> Vec<&str> {
    match of {
        Value::Array(of) => of.iter().flat_map(scores).collect(),
        score => score.as_str().into_iter().collect(),
    }
}

/// Every section of the format sheet `format`.
fn sections(format: &Value) -> impl Iterator<Item = &Value> {
    format["parts"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|part| part["sections"].as_array().into_iter().flatten())
}

/// The score of several sections, or else the section, of `format` whose
/// identifier is `identifier`.
fn unit<'f>(format: &'f Value, identifier: &str) -> Option<&'f Value> {
    format["scores"]
        .as_array()
        .into_iter()
        .flatten()
        .chain(sections(format))
        .find(|unit| unit["identifier"] == identifier)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::test_material::programme;

    /// The format sheet of the test programme, its first section's points
    /// converted by `conversion`, with a candidate reading its scaled score
    /// and the total by `labels`.
    fn sheet(conversion: &Value, labels: [&str; 2]) -> Value {
        let mut format = programme().format;
        format["parts"][0]["sections"][0]["conversion"] = conversion.clone();
        format["total"]["of"] = json!([["reading1"], ["listening1"]]);
        format["reported"] = json!([{ "read": [
            { "outcome": "listening1_SCALED", "label": labels[0] },
            { "outcome": "SCORE", "label": labels[1] },
        ] }]);
        format
    }

    #[test]
    fn a_score_read_from_a_placeholder_table_under_the_owners_label_is_named() {
        // programmes/coverage#Score read from a placeholder
        let placeholder =
            json!({ "table": [[0, 0]], "placeholder": "Not published.", "demands": [] });
        assert_eq!(
            problems(&sheet(&placeholder, ["Listening", "Total"]), "format.json"),
            [
                "format.json: /reported/0/read/0/label: listening1_SCALED is computed from a placeholder, and its label does not name it the simulation's estimate in Indonesian and in English",
                "format.json: /reported/0/read/1/label: SCORE is computed from a placeholder, and its label does not name it the simulation's estimate in Indonesian and in English",
            ]
        );
        assert_eq!(
            problems(
                &sheet(
                    &placeholder,
                    [
                        "Listening, perkiraan simulasi (simulation estimate)",
                        "Total, perkiraan simulasi (simulation estimate)",
                    ]
                ),
                "format.json"
            ),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_pass_that_rests_on_a_placeholder_table_is_an_estimate() {
        let placeholder =
            json!({ "table": [[0, 0]], "placeholder": "Not published.", "demands": [] });
        let mut format = sheet(&placeholder, ["", ""]);
        format["reported"] = json!([{ "read": [{ "outcome": "PASS", "label": "Passed" }] }]);
        assert_eq!(problems(&format, "format.json"), Vec::<String>::new());
        format["parts"][0]["sections"][0]["threshold"] =
            json!({ "minimum": 19, "cites": [], "demands": [] });
        assert_eq!(
            problems(&format, "format.json"),
            [
                "format.json: /reported/0/read/0/label: PASS is computed from a placeholder, and its label does not name it the simulation's estimate in Indonesian and in English"
            ]
        );
    }

    #[test]
    fn a_score_read_from_a_cited_table_keeps_the_owners_label() {
        let cited = json!({ "table": [[0, 0]], "cites": [], "demands": [] });
        assert_eq!(
            problems(&sheet(&cited, ["Listening", "Total"]), "format.json"),
            Vec::<String>::new()
        );
    }
}
