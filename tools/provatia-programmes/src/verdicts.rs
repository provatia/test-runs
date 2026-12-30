//! The verdicts of each testing programme: that they concern the demands of
//! its sheets and name scripts that exist, and that each agrees with the runs
//! that show it.

use std::collections::BTreeMap;

use provatia_conformance::Verdict;
use serde::Deserialize;

use crate::cited::listed;
use crate::scripts::RUNS;
use crate::sheets::{Demand, Demands, Programme, VERDICTS};

/// The testing programme on whose reference simulation the practice demands
/// are run, and the demands on admission for every other.
pub(crate) const SHARED_PROGRAMME: &str = "skd-cpns";

/// What begins the name of a run in a browser, which the suite `simulations`
/// of `tools/end-to-end` performs.
const BROWSER: &str = "browser: ";

/// What begins the name of such a run of [`SHARED_PROGRAMME`] in the verdicts
/// of another testing programme.
const SHARED_BROWSER: &str = "skd-cpns/browser: ";

/// The verdict recorded on each demand of a testing programme, by the
/// demand's identifier.
pub(crate) type Verdicts = BTreeMap<String, Recorded>;

/// A verdict: the runs that show the demand met, or those that show it unmet
/// with what they observed. A run is a script of the directory `runs`, by its
/// file; a run in a browser, as `browser: ` and its name; or, on a demand on
/// admission, such a run of [`SHARED_PROGRAMME`], as `skd-cpns/browser: ` and
/// its name.
#[derive(Debug, Deserialize)]
#[serde(
    untagged,
    deny_unknown_fields,
    expecting = "takes a list of the runs that show the demand met, or `runs` and `observed` where it is unmet"
)]
pub(crate) enum Recorded {
    Met(#[serde(deserialize_with = "listed")] Vec<String>),
    Unmet {
        #[serde(deserialize_with = "listed")]
        runs: Vec<String>,
        /// What the run observed in place of what the demand asks.
        #[expect(dead_code, reason = "people read it")]
        observed: String,
    },
}

impl Recorded {
    fn runs(&self) -> &[String] {
        match self {
            Self::Met(runs) | Self::Unmet { runs, .. } => runs,
        }
    }
}

/// Each problem of the verdicts of `programme`: a demand its sheets name, or
/// a practice demand on [`SHARED_PROGRAMME`], with no verdict; a verdict on
/// a demand its sheets do not name, unless a practice demand on
/// [`SHARED_PROGRAMME`], or on one outside a simulation; a run of a script
/// that `scripts`, the scripts of its directory `runs`, does not hold; a run
/// of [`SHARED_PROGRAMME`] on a demand that is not on admission, or one of
/// its own on a demand that is; and a script that no verdict names.
pub(crate) fn problems(
    programme: &Programme,
    demands: &Demands,
    scripts: &[String],
) -> Vec<String> {
    let path = programme.path(VERDICTS);
    let verdicts = &programme.verdicts;
    let named = programme.demands();
    let is_judged = |id: &str| {
        let demand = demands.get(id);
        demand.is_none_or(|demand| demand.outside.is_none())
            && (named.contains(id)
                || (programme.name == SHARED_PROGRAMME && demand.is_some_and(Demand::is_practice)))
    };
    let mut problems = Vec::new();
    for id in demands.keys() {
        if is_judged(id) && !verdicts.contains_key(id) {
            problems.push(format!(
                "{path}: /{id}: no verdict, and no run, judges the demand"
            ));
        }
    }
    for (id, verdict) in verdicts {
        let place = format!("{path}: /{id}");
        if !is_judged(id) {
            problems.push(format!(
                "{place}: a verdict on a demand that no sheet of the programme names, or that is outside a simulation"
            ));
        }
        let is_shared = programme.name != SHARED_PROGRAMME
            && demands.get(id).is_some_and(|demand| demand.admission);
        for run in verdict.runs() {
            if is_shared && !run.starts_with(SHARED_BROWSER) {
                problems.push(format!(
                    "{place}: names the run {run}, and a demand on admission takes those of {SHARED_PROGRAMME} alone"
                ));
            } else if !is_shared && !run.starts_with(BROWSER) && !scripts.contains(run) {
                problems.push(format!(
                    "{place}: names the run {run}, which {RUNS}/ does not hold"
                ));
            }
        }
    }
    let is_named = |script: &String| verdicts.values().any(|of| of.runs().contains(script));
    let spare = scripts.iter().filter(|script| !is_named(script));
    problems.extend(spare.map(|script| {
        format!(
            "{}/{script}: no verdict names the script",
            programme.path(RUNS)
        )
    }));
    problems
}

/// Each verdict of `programme` that a script it names does not bear out, by
/// `results`, the verdict on each script: one recorded `met` whose script did
/// not pass, one recorded `unmet` whose script passed, and one whose script
/// has no result. The suite `simulations` judges the runs in a browser alike.
pub(crate) fn disagreements(
    programme: &Programme,
    results: &BTreeMap<String, Verdict>,
) -> Vec<String> {
    let path = programme.path(VERDICTS);
    let mut disagreements = Vec::new();
    for (demand, verdict) in &programme.verdicts {
        let scripts = verdict.runs().iter();
        for run in scripts.filter(|run| !run.contains(BROWSER)) {
            let problem = match (results.get(run), verdict) {
                (None, _) => format!("its run {run} was not run"),
                (Some(Verdict::Pending(reason)), _) => {
                    format!("its run {run} is pending: {reason}")
                }
                (Some(Verdict::Failed(seen)), Recorded::Met(_)) => {
                    format!("recorded met, and its run {run} failed: {seen}")
                }
                (Some(Verdict::Passed), Recorded::Unmet { .. }) => {
                    format!("recorded unmet, and its run {run} passes: the demand is met")
                }
                (Some(Verdict::Passed), Recorded::Met(_))
                | (Some(Verdict::Failed(_)), Recorded::Unmet { .. }) => continue,
            };
            disagreements.push(format!("{path}: /{demand}: {problem}"));
        }
    }
    disagreements
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::test_material::{demand, demands, programme};

    const PATH: &str = "programmes/toefl-itp/verdicts.json";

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
            problems(&programme().read(), &demands(), &scripts()),
            Vec::<String>::new()
        );
        assert_eq!(
            disagreements(&programme().read(), &results()),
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
            disagreements(&programme().read(), &results),
            [format!(
                "{PATH}: /time-limit-of-a-part: recorded met, and its run time-limit.json failed: step 4: /test/state: expected \"closed\", reported \"interacting\""
            )]
        );
    }

    #[test]
    fn a_demand_recorded_unmet_whose_run_passes_is_named_as_met() {
        // programmes/coverage#Demand recorded unmet that the run now shows
        let mut results = results();
        results.insert("recording.json".to_owned(), Verdict::Passed);
        assert_eq!(
            disagreements(&programme().read(), &results),
            [format!(
                "{PATH}: /recording-plays-once-by-itself: recorded unmet, and its run recording.json passes: the demand is met"
            )]
        );
    }

    #[test]
    fn a_run_that_is_pending_or_was_not_run_bears_out_no_verdict() {
        let pending = scripts().into_iter();
        let pending = pending.map(|run| (run, Verdict::Pending("no tests".to_owned())));
        let said = |what: &str| {
            [
                format!("{PATH}: /recording-plays-once-by-itself: its run recording.json {what}"),
                format!("{PATH}: /time-limit-of-a-part: its run time-limit.json {what}"),
            ]
        };
        let programme = programme().read();
        assert_eq!(
            disagreements(&programme, &pending.collect()),
            said("is pending: no tests")
        );
        assert_eq!(
            disagreements(&programme, &BTreeMap::new()),
            said("was not run")
        );
    }

    #[test]
    fn a_run_in_a_browser_is_left_to_the_browser() {
        let mut programme = programme();
        programme.verdicts["time-limit-of-a-part"] = json!(["time-limit.json", "browser: time"]);
        assert_eq!(
            disagreements(&programme.read(), &results()),
            Vec::<String>::new()
        );
        assert_eq!(
            problems(&programme.read(), &demands(), &scripts()),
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
                &programme.read(),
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
        demands.insert(
            "start-without-invigilator".to_owned(),
            demand(json!({ "statement": "A candidate starts alone.", "source": "practice" })),
        );
        assert_eq!(
            problems(&programme().read(), &demands, &scripts()),
            Vec::<String>::new()
        );
        let mut programme = programme();
        programme.name = SHARED_PROGRAMME.to_owned();
        assert_eq!(
            problems(&programme.read(), &demands, &scripts()),
            [
                "programmes/skd-cpns/verdicts.json: /start-without-invigilator: no verdict, and no run, judges the demand"
            ]
        );
    }

    #[test]
    fn a_demand_on_admission_is_shown_by_a_run_of_skd_cpns_and_no_other_is() {
        // programmes/coverage#Run of SKD CPNS on another demand
        let judged = "time-limit-of-a-part";
        let shared = "skd-cpns/browser: refused at the check";
        let mut programme = programme();
        programme.verdicts[judged] = json!(["time-limit.json", shared]);
        let mut demands = demands();
        assert_eq!(
            problems(&programme.read(), &demands, &scripts()),
            [format!(
                "{PATH}: /{judged}: names the run {shared}, which runs/ does not hold"
            )]
        );
        demands.get_mut(judged).expect("the demand").admission = true;
        assert_eq!(
            problems(&programme.read(), &demands, &scripts()),
            [format!(
                "{PATH}: /{judged}: names the run time-limit.json, and a demand on admission takes those of skd-cpns alone"
            )]
        );
        assert_eq!(
            disagreements(&programme.read(), &results()),
            Vec::<String>::new()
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
            programme
                .programme()
                .expect_err("it is refused")
                .to_string(),
            format!(
                "{PATH}: /recording-plays-once-by-itself: takes a list of the runs that show the demand met, or `runs` and `observed` where it is unmet"
            )
        );
    }

    #[test]
    fn verdicts_on_demands_the_sheets_do_not_make_and_runs_that_are_missing_are_named() {
        let mut programme = programme();
        programme.verdicts["volume-control"] = json!(["volume.json"]);
        let mut demands = demands();
        demands.insert(
            "volume-control".to_owned(),
            demand(json!({ "statement": "The candidate sets the volume." })),
        );
        let judged = "recording-plays-once-by-itself";
        demands.get_mut(judged).expect("the demand").outside = Some("Left out.".to_owned());
        let spare = "a verdict on a demand that no sheet of the programme names, or that is outside a simulation";
        assert_eq!(
            problems(
                &programme.read(),
                &demands,
                &[scripts(), vec!["spare.json".to_owned()]].concat()
            ),
            [
                format!("{PATH}: /{judged}: {spare}"),
                format!("{PATH}: /volume-control: {spare}"),
                format!(
                    "{PATH}: /volume-control: names the run volume.json, which runs/ does not hold"
                ),
                "programmes/toefl-itp/runs/spare.json: no verdict names the script".to_owned(),
            ]
        );
    }
}
