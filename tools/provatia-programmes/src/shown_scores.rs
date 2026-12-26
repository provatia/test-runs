//! Whether the scripts of a testing programme show each score of its test to
//! move: a score that every script finds at its least would stand there with
//! a wrong key, sum, or table as well.

use provatia_qti::{AssessmentTest, BaseType, OutcomeDeclaration};
use serde_json::Value;

/// Each score of `test`, that of the scripts of the directory `path`, that
/// none of `scripts` expects above its least, which is its normal minimum, or
/// 0 where it declares none. A score that is given from outside the test, as
/// a cohort score is, no script of one attempt can show.
pub(crate) fn problems(path: &str, test: &AssessmentTest, scripts: &[Value]) -> Vec<String> {
    test.outcome_declarations
        .iter()
        .filter(|outcome| {
            matches!(outcome.base_type, Some(BaseType::Float | BaseType::Integer))
                && outcome.external_scored.is_none()
        })
        .filter_map(|outcome| {
            let least = outcome
                .normal_minimum
                .as_ref()
                .map_or(0.0, |minimum| *minimum.value());
            (!expected(outcome, scripts).any(|score| score > least)).then(|| {
                format!(
                    "{path}: {}: no script expects the score above {least}, its least",
                    outcome.identifier
                )
            })
        })
        .collect()
}

/// Each value that a step of `scripts` expects of `outcome`.
fn expected(outcome: &OutcomeDeclaration, scripts: &[Value]) -> impl Iterator<Item = f64> {
    let identifier = outcome.identifier.as_str();
    scripts
        .iter()
        .filter_map(|script| script["steps"].as_array())
        .flatten()
        .filter_map(move |step| {
            let value = &step["expect"]["test"]["variables"][identifier]["base"];
            value["float"].as_f64().or(value["integer"].as_f64())
        })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::test_material::{programme, written_file};

    const PATH: &str = "programmes/toefl-itp/runs";

    /// The problems of `scripts` of the test document `document`.
    fn problems_of(document: &str, scripts: &[Value]) -> Vec<String> {
        let test = AssessmentTest::read(document).expect("a test");
        problems(PATH, &test, scripts)
    }

    /// A script whose last step expects the points of Listening and Reading
    /// and their sum.
    fn script(listening: f64, reading: f64) -> Value {
        json!({ "steps": [
            { "input": { "type": "begin" } },
            { "input": { "type": "endTest" }, "expect": { "test": { "variables": {
                "listening1": { "base": { "float": listening } },
                "reading1": { "base": { "float": reading } },
                "SCORE": { "base": { "float": listening + reading } },
            } } } },
        ] })
    }

    #[test]
    fn a_score_that_no_script_expects_above_its_least_is_named() {
        // programmes/coverage#Score that is 0 in every script
        let document = written_file(&programme().format, "test.xml");
        assert_eq!(
            problems_of(&document, &[script(3.0, 0.0), script(0.0, 0.0)]),
            [format!(
                "{PATH}: reading1: no script expects the score above 0, its least"
            )]
        );
        assert_eq!(
            problems_of(&document, &[script(3.0, 0.0), script(0.0, 2.0)]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn the_least_of_a_scale_is_its_normal_minimum() {
        let document = written_file(&programme().format, "test.xml").replacen(
            "identifier=\"reading1\"",
            "identifier=\"reading1\" normal-minimum=\"31\"",
            1,
        );
        assert_eq!(
            problems_of(&document, &[script(3.0, 31.0)]),
            [format!(
                "{PATH}: reading1: no script expects the score above 31, its least"
            )]
        );
        assert_eq!(
            problems_of(&document, &[script(3.0, 32.0)]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_score_given_from_outside_the_test_is_left_out() {
        let document = written_file(&programme().format, "test.xml").replacen(
            "identifier=\"reading1\"",
            "identifier=\"reading1\" external-scored=\"externalMachine\"",
            1,
        );
        assert_eq!(
            problems_of(&document, &[script(3.0, 0.0)]),
            Vec::<String>::new()
        );
    }
}
