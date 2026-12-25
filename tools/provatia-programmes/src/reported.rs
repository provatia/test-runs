//! Whether the format sheet accounts for each score of the test: one that a
//! candidate reads, one that the owner reports and the simulation leaves
//! out, or one that the owner does not report. No run shows a score that is
//! computed and shown to nobody. The outcomes of its rank are the test's too.

use provatia_qti::AssessmentTest;

use crate::format_sheet::{CandidateScore, FormatSheet, Reported};
use crate::package::{COHORT, SCALED};

/// Each outcome of `test`, written from `sheet`, the format sheet at `path`,
/// that the sheet does not account for, and each that it names twice there or
/// that the test does not declare.
pub(crate) fn problems(path: &str, sheet: &FormatSheet, test: &AssessmentTest) -> Vec<String> {
    let declared = test.outcome_declarations.iter();
    let declared: Vec<&str> = declared
        .map(|outcome| outcome.identifier.as_str())
        .collect();
    let named = named(sheet);
    let is_named = |outcome: &str| named.iter().any(|(_, name)| *name == outcome);
    // The points of a score that is read on its owner's scale need no entry.
    let on_a_scale = |outcome: &str| {
        let endings = [SCALED, COHORT];
        endings
            .iter()
            .any(|ending| is_named(&format!("{outcome}{ending}")))
    };
    let unaccounted = declared
        .iter()
        .filter(|outcome| !is_named(outcome) && !on_a_scale(outcome))
        .map(|outcome| {
            format!(
                "{path}: /reported: no candidate reads {outcome}, and the sheet does not say why"
            )
        });
    let twice = named.iter().enumerate().filter_map(|(index, (at, name))| {
        let mut before = named[..index].iter();
        let is_twice = before.any(|(_, earlier)| earlier == name);
        is_twice.then(|| format!("{path}: {at}: {name} is named before"))
    });
    let ranked = sheet.rank.iter().flat_map(|rank| &rank.order).enumerate();
    let ranked = ranked.map(|(index, name)| (format!("/rank/order/{index}"), name.as_str()));
    let unknown = named
        .iter()
        .cloned()
        .chain(ranked)
        .filter(|(_, name)| !declared.contains(name))
        .map(|(at, name)| format!("{path}: {at}: {name} is no outcome of the test"));
    unaccounted.chain(twice).chain(unknown).collect()
}

/// Each score that a candidate reads by `sheet`, with its JSON Pointer.
pub(crate) fn read(sheet: &FormatSheet) -> impl Iterator<Item = (String, &CandidateScore)> {
    let reported = sheet.reported.iter().enumerate();
    reported.flat_map(|(entry, reported)| {
        let read = reported.read().iter().enumerate();
        read.map(move |(index, read)| (format!("/reported/{entry}/read/{index}"), read))
    })
}

/// Each outcome that `sheet` names as read, left out, or not reported, with
/// the JSON Pointer of its name.
fn named(sheet: &FormatSheet) -> Vec<(String, &str)> {
    let read = read(sheet).map(|(at, read)| (format!("{at}/outcome"), read.outcome.as_str()));
    let left_out = sheet.reported.iter().map(|reported| match &**reported {
        Reported::Read { .. } => &[][..],
        Reported::LeftOut { outcomes, .. } => outcomes,
    });
    let unreported = sheet.unreported.iter().map(|of| of.outcomes.as_slice());
    let left_out = left_out.enumerate().map(|of| ("reported", of));
    let unreported = unreported.enumerate().map(|of| ("unreported", of));
    let others = left_out
        .chain(unreported)
        .flat_map(|(member, (entry, outcomes))| {
            let outcomes = outcomes.iter().enumerate();
            outcomes.map(move |(index, outcome)| {
                (
                    format!("/{member}/{entry}/outcomes/{index}"),
                    outcome.as_str(),
                )
            })
        });
    read.chain(others).collect()
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::test_material::{cited, programme, sheet, written_file};

    /// The problems of `format`, a sheet of the test programme.
    fn problems_of(format: &Value) -> Vec<String> {
        let test = AssessmentTest::read(&written_file(format, "test.xml"));
        problems("format.json", &sheet(format), &test.expect("a test"))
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
        let left_out = cited(json!({
            "score": "Reading", "leftOut": "The owner keeps its table.",
            "outcomes": ["reading1"] }));
        format["reported"]
            .as_array_mut()
            .expect("the scores")
            .push(left_out);
        assert_eq!(problems_of(&format), Vec::<String>::new());
    }

    #[test]
    fn the_points_of_a_score_on_the_owners_scale_need_no_reason() {
        let mut format = programme().format;
        let section = &mut format["parts"][1]["sections"][0];
        section["scale"] = cited(json!({ "minimum": 31, "maximum": 67 }));
        section["conversion"] = cited(json!({ "table": [[25, 67], [0, 31]] }));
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
        format["rank"] = cited(json!({ "order": ["SCORE", "total"] }));
        assert_eq!(
            problems_of(&format),
            [
                "format.json: /unreported/0/outcomes/2: SCORE is named before",
                "format.json: /unreported/0/outcomes/3: TOTAL is no outcome of the test",
                "format.json: /rank/order/1: total is no outcome of the test",
            ]
        );
    }
}
