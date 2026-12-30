//! The scripts of a testing programme, run as runtime fixtures on its
//! reference simulation.

use std::collections::BTreeMap;
use std::path::Path;

use provatia_conformance::Verdict;

use crate::scripts;
use crate::sheets::Programme;
use crate::{Result, package};

/// The verdict on each script of `programme`, below `root`, by its name, run
/// in turn on its reference simulation.
pub(crate) fn script_results(
    root: &Path,
    programme: &Programme,
) -> Result<BTreeMap<String, Verdict>> {
    let scripts = scripts::read(root, programme)?;
    let simulation = tempfile::tempdir()?;
    package::write_simulation(programme, simulation.path())?;
    let package = simulation.path().join(package::PACKAGE);
    let (names, scripts): (Vec<_>, Vec<_>) = scripts.into_iter().unzip();
    let verdicts = provatia_conformance::run_scripts(scripts, &package, package::TEST);
    Ok(names.into_iter().zip(verdicts).collect())
}
