//! The runs of a testing programme on its reference simulation: its scripts,
//! run by the conformance suite, and the runs in a browser that the suite
//! `simulations` of `tools/end-to-end` records.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use provatia_conformance::Verdict;
use serde::Deserialize;

use crate::scripts::{self, RUNS};
use crate::sheets::Programme;
use crate::{Result, package};

/// The verdict on each script of `programme`, below `root`, by its name, run
/// in turn on its reference simulation through one `adapter`.
pub(crate) fn script_results(
    root: &Path,
    programme: &Programme,
    adapter: &[String],
) -> Result<BTreeMap<String, Verdict>> {
    let scripts = scripts::read(root, programme)?;
    let simulation = tempfile::tempdir()?;
    package::write_simulation(programme, simulation.path())?;
    let mut paths = Vec::new();
    for (name, script) in &scripts {
        let path = simulation.path().join(name);
        fs::write(&path, script.to_string())?;
        paths.push(path);
    }
    let test = simulation.path().join(package::PACKAGE).join(package::TEST);
    let verdicts = provatia_conformance::run_scripts(&paths, &test, adapter)
        .map_err(|error| format!("{}: {error}", programme.path(RUNS)))?;
    Ok(scripts.into_keys().zip(verdicts).collect())
}

/// The results of the runs in a browser of the testing programme `programme`
/// that its file in the directory `browser` records, none where it has none.
pub(crate) fn browser_results(
    browser: &Path,
    programme: &str,
) -> Result<BTreeMap<String, Verdict>> {
    let path = browser.join(format!("{programme}.json"));
    if !path.exists() {
        return Ok(BTreeMap::new());
    }
    let recorded: BTreeMap<String, BrowserResult> = serde_json::from_str(&crate::read(&path)?)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let results = recorded.into_iter().map(|(run, result)| {
        let result = match result {
            BrowserResult::Passed => Verdict::Passed,
            BrowserResult::Failed(seen) => Verdict::Failed(seen),
        };
        (run, result)
    });
    Ok(results.collect())
}

/// The result of a run in a browser.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum BrowserResult {
    Passed,
    /// With what was seen.
    Failed(String),
}
