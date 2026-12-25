//! The verdicts of each testing programme: that they concern the demands of
//! its sheets, name scripts that exist, and say what an unmet one observed;
//! and that each agrees with the runs that show it.

use std::collections::BTreeMap;

use provatia_conformance::Verdict;
use serde_json::Value;

use crate::sheets::{PRACTICE, Programme, Schemas, VERDICTS, violations};

/// The testing programme on whose reference simulation the practice demands
/// are run.
pub(crate) const PRACTICE_PROGRAMME: &str = "skd-cpns";

/// The directory of the scripts and the verdicts, in that of a programme.
pub(crate) const RUNS: &str = "runs";

/// What begins the name of a run in a browser, which the suite `simulations`
/// of `tools/end-to-end` performs.
const BROWSER: &str = "browser: ";

/// Each problem of the verdicts of `programme`: against their schema; a
/// demand its sheets name, or a practice demand on [`PRACTICE_PROGRAMME`], with
/// no verdict; a verdict on a demand its sheets do not name, unless a practice
/// demand on [`PRACTICE_PROGRAMME`], or on one outside a simulation; a run
/// of a script that `scripts`, the scripts of its directory `runs`, does not
/// hold; and a script that no verdict names.
pub(crate) fn problems(
    schemas: &Schemas,
    programme: &Programme,
    demands: &Value,
    scripts: &[String],
) -> Vec<String> {
    let path = programme.path(VERDICTS);
    let mut problems = violations(&schemas.verdicts, &programme.verdicts, &path);
    let Some(verdicts) = programme.verdicts.as_object() else {
        return problems;
    };
    let named = programme.demands();
    let judged = demands
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(demand, entry)| {
            !entry["outside"].is_string()
                && (named.contains(demand.as_str())
                    || (entry["source"] == PRACTICE && programme.name == PRACTICE_PROGRAMME))
        });
    problems.extend(
        judged
            .filter(|(demand, _)| !verdicts.contains_key(*demand))
            .map(|(demand, _)| {
                format!("{path}: /{demand}: no verdict, and no run, judges the demand")
            }),
    );
    for (demand, verdict) in verdicts {
        let place = format!("{path}: /{demand}");
        let entry = &demands[demand];
        let practice = entry["source"] == PRACTICE && programme.name == PRACTICE_PROGRAMME;
        if entry["outside"].is_string() {
            problems.push(format!(
                "{place}: a verdict on a demand outside a simulation"
            ));
        } else if !named.contains(demand.as_str()) && !practice {
            problems.push(format!(
                "{place}: a verdict on a demand that no sheet of the programme names"
            ));
        }
        problems.extend(
            runs(verdict)
                .filter(|run| {
                    !run.starts_with(BROWSER) && !scripts.iter().any(|script| script == run)
                })
                .map(|run| format!("{place}: names the run {run}, which {RUNS}/ does not hold")),
        );
    }
    problems.extend(
        scripts
            .iter()
            .filter(|script| {
                !verdicts
                    .values()
                    .any(|verdict| runs(verdict).any(|run| run == *script))
            })
            .map(|script| {
                format!(
                    "{}/{script}: no verdict names the script",
                    programme.path(RUNS)
                )
            }),
    );
    problems
}

/// Each verdict of `programme` that its runs, whose verdicts `results` gives
/// by name, do not bear out: one with a run that has no result, one recorded
/// `met` whose run did not pass, and one recorded `unmet` whose every run
/// passed, runs in a browser included. The runs in a browser are judged
/// only where `browser` says so.
pub(crate) fn disagreements(
    programme: &Programme,
    results: &BTreeMap<String, Verdict>,
    browser: bool,
) -> Vec<String> {
    let path = programme.path(VERDICTS);
    let Some(verdicts) = programme.verdicts.as_object() else {
        return Vec::new();
    };
    let mut disagreements = Vec::new();
    for (demand, verdict) in verdicts {
        let place = format!("{path}: /{demand}");
        let mut outcomes = Vec::new();
        for run in runs(verdict).filter(|run| browser || !run.starts_with(BROWSER)) {
            match results.get(run) {
                Some(outcome) => outcomes.push((run, outcome)),
                None => disagreements.push(format!("{place}: its run {run} was not run")),
            }
        }
        if verdict["verdict"] == "met" {
            disagreements.extend(outcomes.iter().filter_map(|(run, outcome)| match outcome {
                Verdict::Passed => None,
                Verdict::Failed(problem) => Some(format!(
                    "{place}: recorded met, and its run {run} failed: {problem}"
                )),
                Verdict::Pending(reason) => Some(format!(
                    "{place}: recorded met, and its run {run} is pending: {reason}"
                )),
            }));
        } else if !outcomes.is_empty()
            // A run left unjudged may be the one that shows the demand
            // unmet.
            && outcomes.len() == runs(verdict).count()
            && outcomes
                .iter()
                .all(|(_, outcome)| matches!(outcome, Verdict::Passed))
        {
            disagreements.push(format!(
                "{place}: recorded unmet, and its runs pass: the demand is met"
            ));
        }
    }
    disagreements
}

/// The runs of the verdict `verdict`.
fn runs(verdict: &Value) -> impl Iterator<Item = &str> {
    verdict["runs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::test_material::{demands, programme, schemas};

    const PATH: &str = "programmes/toefl-itp/runs/verdicts.json";

    fn scripts() -> Vec<String> {
        vec!["time-limit.json".to_owned(), "recording.json".to_owned()]
    }

    /// The results of the scripts of the test material that bear out its
    /// verdicts.
    fn results() -> BTreeMap<String, Verdict> {
        BTreeMap::from([
            ("time-limit.json".to_owned(), Verdict::Passed),
            (
                "recording.json".to_owned(),
                Verdict::Failed("step 3: played twice".to_owned()),
            ),
        ])
    }

    #[test]
    fn verdicts_that_runs_bear_out_pass() {
        assert_eq!(
            problems(&schemas(), &programme(), &demands(), &scripts()),
            Vec::<String>::new()
        );
        assert_eq!(
            disagreements(&programme(), &results(), true),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_demand_recorded_met_whose_run_fails_is_named_with_its_step() {
        // programmes/coverage#Demand recorded met that the run does not show
        let mut results = results();
        results.insert(
            "time-limit.json".to_owned(),
            Verdict::Failed(
                "step 4: /test/state: expected \"closed\", reported \"interacting\"".to_owned(),
            ),
        );
        assert_eq!(
            disagreements(&programme(), &results, true),
            [format!(
                "{PATH}: /time-limit-of-a-part: recorded met, and its run time-limit.json failed: step 4: /test/state: expected \"closed\", reported \"interacting\""
            )]
        );
    }

    #[test]
    fn a_demand_recorded_unmet_whose_runs_pass_is_named_as_met() {
        // programmes/coverage#Demand recorded unmet that the run now shows
        let mut results = results();
        results.insert("recording.json".to_owned(), Verdict::Passed);
        assert_eq!(
            disagreements(&programme(), &results, true),
            [format!(
                "{PATH}: /recording-plays-once-by-itself: recorded unmet, and its runs pass: the demand is met"
            )]
        );
    }

    #[test]
    fn a_run_that_is_pending_or_not_run_shows_no_demand_met() {
        let mut results = results();
        results.insert(
            "time-limit.json".to_owned(),
            Verdict::Pending("no tests".to_owned()),
        );
        results.remove("recording.json");
        assert_eq!(
            disagreements(&programme(), &results, true),
            [
                format!(
                    "{PATH}: /recording-plays-once-by-itself: its run recording.json was not run"
                ),
                format!(
                    "{PATH}: /time-limit-of-a-part: recorded met, and its run time-limit.json is pending: no tests"
                ),
            ]
        );
    }

    #[test]
    fn an_unmet_verdict_whose_runs_in_a_browser_were_not_judged_is_not_named_as_met() {
        let mut programme = programme();
        programme.verdicts["recording-plays-once-by-itself"]["runs"] =
            json!(["recording.json", "browser: next question by itself"]);
        let mut results = results();
        results.insert("recording.json".to_owned(), Verdict::Passed);
        assert_eq!(
            disagreements(&programme, &results, false),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_run_in_a_browser_is_judged_only_with_the_results_of_the_browser() {
        let mut programme = programme();
        programme.verdicts["recording-plays-once-by-itself"]["runs"] =
            json!(["recording.json", "browser: listening"]);
        programme.verdicts["time-limit-of-a-part"]["runs"] =
            json!(["time-limit.json", "browser: time"]);
        assert_eq!(
            disagreements(&programme, &results(), false),
            Vec::<String>::new()
        );
        assert_eq!(
            disagreements(&programme, &results(), true),
            [
                format!(
                    "{PATH}: /recording-plays-once-by-itself: its run browser: listening was not run"
                ),
                format!("{PATH}: /time-limit-of-a-part: its run browser: time was not run"),
            ]
        );
        let mut results = results();
        results.insert("browser: listening".to_owned(), Verdict::Passed);
        results.insert("recording.json".to_owned(), Verdict::Passed);
        results.insert(
            "browser: time".to_owned(),
            Verdict::Failed("no timer".to_owned()),
        );
        assert_eq!(
            disagreements(&programme, &results, true),
            [
                format!(
                    "{PATH}: /recording-plays-once-by-itself: recorded unmet, and its runs pass: the demand is met"
                ),
                format!(
                    "{PATH}: /time-limit-of-a-part: recorded met, and its run browser: time failed: no timer"
                ),
            ]
        );
        assert_eq!(
            problems(&schemas(), &programme, &demands(), &scripts()),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_demand_the_sheets_name_without_a_verdict_is_named() {
        // programmes/coverage#Demand without a run
        let mut programme = programme();
        programme
            .verdicts
            .as_object_mut()
            .expect("the verdicts are an object")
            .remove("time-limit-of-a-part");
        assert_eq!(
            problems(
                &schemas(),
                &programme,
                &demands(),
                &["recording.json".to_owned()]
            ),
            [format!(
                "{PATH}: /time-limit-of-a-part: no verdict, and no run, judges the demand"
            )]
        );
    }

    #[test]
    fn a_practice_demand_is_judged_on_skd_cpns_alone() {
        let mut demands = demands();
        demands["start-without-invigilator"] = json!({
            "statement": "A candidate starts without an invigilator.",
            "source": PRACTICE,
        });
        assert_eq!(
            problems(&schemas(), &programme(), &demands, &scripts()),
            Vec::<String>::new()
        );
        let mut programme = programme();
        programme.name = PRACTICE_PROGRAMME.to_owned();
        assert_eq!(
            problems(&schemas(), &programme, &demands, &scripts()),
            [
                "programmes/skd-cpns/runs/verdicts.json: /start-without-invigilator: no verdict, and no run, judges the demand"
            ]
        );
    }

    #[test]
    fn an_unmet_verdict_without_an_observation_is_named() {
        // programmes/coverage#Unmet without an observation
        let mut programme = programme();
        programme.verdicts["recording-plays-once-by-itself"]
            .as_object_mut()
            .expect("the verdict is an object")
            .remove("observed");
        assert_eq!(
            problems(&schemas(), &programme, &demands(), &scripts()),
            [format!(
                "{PATH}: /recording-plays-once-by-itself: \"observed\" is a required property"
            )]
        );
    }

    #[test]
    fn verdicts_on_demands_the_sheets_do_not_make_and_runs_that_are_missing_are_named() {
        let mut programme = programme();
        programme.verdicts["volume-control"] = json!({ "verdict": "met", "runs": ["volume.json"] });
        let mut demands = demands();
        demands["volume-control"] = json!({ "statement": "The candidate sets the volume." });
        assert_eq!(
            problems(
                &schemas(),
                &programme,
                &demands,
                &[scripts(), vec!["spare.json".to_owned()]].concat()
            ),
            [
                format!(
                    "{PATH}: /volume-control: a verdict on a demand that no sheet of the programme names"
                ),
                format!(
                    "{PATH}: /volume-control: names the run volume.json, which runs/ does not hold"
                ),
                "programmes/toefl-itp/runs/spare.json: no verdict names the script".to_owned(),
            ]
        );
    }
}
