//! Whether the format sheet accounts for each score of the test: one that a
//! candidate reads, one that the owner reports and the simulation leaves
//! out, or one that the owner does not report. No run shows a score that is
//! computed and shown to nobody.

use provatia_qti::AssessmentTest;
use serde_json::Value;

/// The endings of an outcome that gives, on the scale the owner reports,
/// the points of the outcome it is named after.
const ON_A_SCALE: [&str; 2] = ["_SCALED", "_COHORT"];

/// Each outcome of the test document `document` that its format sheet
/// `format`, at `path`, does not account for, and each that the sheet names
/// twice or that the test does not declare.
pub(crate) fn problems(path: &str, format: &Value, document: &str) -> Vec<String> {
    // What a document that cannot be read lacks, the comparison with the
    // format sheet says.
    let Ok(test) = AssessmentTest::read(document) else {
        return Vec::new();
    };
    let declared: Vec<&str> = test
        .outcome_declarations
        .iter()
        .map(|outcome| outcome.identifier.as_str())
        .collect();
    let named = named(format);
    let is_named = |outcome: &str| named.iter().any(|(_, name)| *name == outcome);
    let unaccounted = declared
        .iter()
        .filter(|outcome| {
            !is_named(outcome)
                && !ON_A_SCALE
                    .iter()
                    .any(|ending| is_named(&format!("{outcome}{ending}")))
        })
        .map(|outcome| {
            format!(
                "{path}: /reported: no candidate reads {outcome}, and the sheet does not say why"
            )
        });
    let misnamed = named.iter().enumerate().filter_map(|(index, (at, name))| {
        if !declared.contains(name) {
            Some(format!("{path}: {at}: {name} is no outcome of the test"))
        } else if named[..index].iter().any(|(_, earlier)| earlier == name) {
            Some(format!("{path}: {at}: {name} is named before"))
        } else {
            None
        }
    });
    unaccounted.chain(misnamed).collect()
}

/// Each score that a candidate reads by the format sheet `format`, its
/// outcome and label, with its JSON Pointer.
pub(crate) fn read(format: &Value) -> impl Iterator<Item = (String, &Value)> {
    elements(&format["reported"]).flat_map(|(entry, score)| {
        elements(&score["read"])
            .map(move |(index, read)| (format!("/reported/{entry}/read/{index}"), read))
    })
}

/// Each outcome that the format sheet `format` names as read, left out, or
/// not reported, with the JSON Pointer of its name.
fn named(format: &Value) -> Vec<(String, &str)> {
    let read = read(format).map(|(at, read)| (format!("{at}/outcome"), &read["outcome"]));
    let others = ["reported", "unreported"].into_iter().flat_map(|member| {
        elements(&format[member]).flat_map(move |(entry, score)| {
            elements(&score["outcomes"]).map(move |(index, outcome)| {
                (format!("/{member}/{entry}/outcomes/{index}"), outcome)
            })
        })
    });
    read.chain(others)
        .filter_map(|(at, outcome)| Some((at, outcome.as_str()?)))
        .collect()
}

/// The elements of the array `value`, each with its index, or none where it
/// is no array.
fn elements(value: &Value) -> impl Iterator<Item = (usize, &Value)> {
    value.as_array().into_iter().flatten().enumerate()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::test_material::{programme, written_file};

    /// The problems of `format`, a sheet of the test programme.
    fn problems_of(format: &Value) -> Vec<String> {
        problems("format.json", format, &written_file(format, "test.xml"))
    }

    #[test]
    fn a_score_that_no_candidate_reads_and_the_sheet_does_not_explain_is_named() {
        // programmes/coverage#Score computed and shown to nobody
        let mut format = programme().format;
        assert_eq!(problems_of(&format), Vec::<String>::new());
        format["unreported"][0]["outcomes"] = json!(["listening1"]);
        assert_eq!(
            problems_of(&format),
            ["format.json: /reported: no candidate reads reading1, and the sheet does not say why"]
        );
        format["reported"][0]["outcomes"] = json!(["reading1"]);
        assert_eq!(problems_of(&format), Vec::<String>::new());
    }

    #[test]
    fn the_points_of_a_score_on_the_owners_scale_need_no_reason() {
        let mut format = programme().format;
        let section = &mut format["parts"][1]["sections"][0];
        section["scale"] = json!({ "minimum": 31, "maximum": 67 });
        section["conversion"] = json!({ "table": [[25, 67], [0, 31]] });
        assert_eq!(
            problems_of(&format),
            [
                "format.json: /reported: no candidate reads reading1_SCALED, and the sheet does not say why"
            ]
        );
        format["unreported"][0]["outcomes"][1] = json!("reading1_SCALED");
        assert_eq!(problems_of(&format), Vec::<String>::new());
    }

    #[test]
    fn an_outcome_named_twice_or_that_the_test_lacks_is_named() {
        let mut format = programme().format;
        format["unreported"][0]["outcomes"] = json!(["listening1", "reading1", "SCORE", "TOTAL"]);
        assert_eq!(
            problems_of(&format),
            [
                "format.json: /unreported/0/outcomes/2: SCORE is named before",
                "format.json: /unreported/0/outcomes/3: TOTAL is no outcome of the test",
            ]
        );
    }
}
