//! The checks of `programmes/`, and the commands that write what follows from
//! the sheets and run the scripts. Run from the repository root;
//! `programmes/README.md` describes each command.

mod authoring;
mod cited;
mod estimates;
mod filled;
mod format_sheet;
mod layout;
mod matrix;
mod maxima;
mod package;
mod reported;
mod scripts;
mod sheets;
mod shown_scores;
mod templates;
#[cfg(test)]
mod test_material;
mod verdicts;

use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;

use clap::{Parser, Subcommand};
use provatia_conformance::Verdict;
use provatia_qti::AssessmentTest;
use serde::Deserialize;

use crate::authoring::Authoring;
use crate::sheets::{Demands, Programme};
use crate::templates::Templates;

/// The tool reports every error as text and exits, so errors stay untyped.
type Result<T, E = Box<dyn Error>> = std::result::Result<T, E>;

/// The directory of the testing programmes, from the repository root.
const PROGRAMMES: &str = "programmes";

#[derive(Parser)]
#[command(about = "Checks the testing programmes that Provatia simulates")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Check the sheets and the verdicts of every testing programme, the list
    /// of demands, and the list of templates, and that the files `write`
    /// writes are those the repository holds. Exits with status 1 when a
    /// check fails, and at the first file that cannot be read.
    Check,
    /// Write what the repository holds of the sheets, the verdicts, and the
    /// list of templates: the coverage matrix, and the test templates, which
    /// the assessment platform offers.
    Write,
    /// Write reference simulations from their format sheets, that of each
    /// testing programme to the directory of its name in the one given: its
    /// `package`, in place of what that held, and `cohort-scores.json` where
    /// its examinations state cohort scores.
    WriteSimulations {
        /// The directory to hold them.
        directory: PathBuf,
        /// The testing programmes, by their directories, such as `skd-cpns`;
        /// every one when none is named.
        programmes: Vec<String>,
    },
    /// Run every script of each testing programme on its reference
    /// simulation through the adapter of the conformance suite given after
    /// `--`, and report each verdict that its runs do not bear out. Exits
    /// with status 1 when there is one.
    Run {
        /// The directory of the results of the runs in a browser: a file
        /// `<programme>.json` for each programme, which maps each run's name
        /// to `"passed"` or to `{"failed": "<what was seen>"}`. Without it,
        /// those runs are not judged.
        #[arg(long)]
        browser: Option<PathBuf>,
        /// The testing programmes, by their directories, such as `skd-cpns`;
        /// every one when none is named.
        programmes: Vec<String>,
        /// The adapter program and its arguments.
        #[arg(last = true, required = true)]
        adapter: Vec<String>,
    },
}

fn main() -> ExitCode {
    let result = match Cli::parse().command {
        Command::Check => check(),
        Command::Write => write(),
        Command::WriteSimulations {
            directory,
            programmes,
        } => write_simulations(&directory, &programmes),
        Command::Run {
            browser,
            programmes,
            adapter,
        } => run(browser.as_deref(), &programmes, &adapter),
    };
    result.unwrap_or_else(|error| {
        eprintln!("error: {error}");
        ExitCode::FAILURE
    })
}

/// Runs the checks of the `check` command, and reports each problem found.
fn check() -> Result<ExitCode> {
    let root = Path::new(PROGRAMMES);
    let programmes = Programme::discover(root)?;
    let demands = sheets::demands(root)?;
    let mut problems = sheets::problems(&programmes, &demands);
    for programme in &programmes {
        problems.extend(simulation_problems(root, programme)?);
        let scripts = scripts::names(root, programme)?;
        problems.extend(verdicts::problems(programme, &demands, &scripts));
    }
    let templates = templates::templates(root, &programmes)?;
    let written = Path::new(templates::WRITTEN);
    problems.extend(templates::problems(written, &programmes, &templates)?);
    for programme in &programmes {
        problems.extend(filled::problems(programme, &templates)?);
    }
    if read(Path::new(matrix::MATRIX))? != matrix_text(&programmes, &demands, &templates)? {
        problems.push(format!("{}: `write` writes it otherwise", matrix::MATRIX));
    }
    let checked = programmes.len();
    let last = format!("programmes checked: {checked}; problems found");
    Ok(reported(&problems, &last))
}

/// Prints each of `problems`, and `last` with their number, and gives the
/// exit status, which is 1 when there is one.
fn reported(problems: &[String], last: &str) -> ExitCode {
    for problem in problems {
        println!("{problem}");
    }
    println!("{last}: {}", problems.len());
    if problems.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// The problems of the reference simulation of `programme`, below `root`:
/// each maximum that its questions do not give, each score that the format
/// sheet does not account for or that no script shows to move, and each that
/// it does not call an estimate.
///
/// # Errors
///
/// Fails where the simulation cannot be written or a script not be read.
fn simulation_problems(root: &Path, programme: &Programme) -> Result<Vec<String>> {
    let path = programme.path(sheets::FORMAT);
    let sheet = &programme.sheet;
    let test = package::files(&programme.name, sheet)
        .and_then(|files| {
            package::cohort_scores(sheet)?;
            Ok(AssessmentTest::read(str::from_utf8(
                &files[package::TEST],
            )?)?)
        })
        .map_err(|error| format!("{path}: {error}"))?;
    let scripts = scripts::read(root, programme)?.into_values();
    let mut problems = maxima::problems(&path, sheet)?;
    problems.extend(reported::problems(&path, sheet, &test));
    problems.extend(estimates::problems(&path, sheet));
    problems.extend(shown_scores::problems(
        &programme.path(verdicts::RUNS),
        &test,
        &scripts.collect::<Vec<_>>(),
    ));
    Ok(problems)
}

/// The coverage matrix of `programmes`, `demands`, and `templates`.
fn matrix_text(
    programmes: &[Programme],
    demands: &Demands,
    templates: &Templates,
) -> Result<String> {
    let authoring = programmes.iter().map(|programme| {
        Authoring::of_simulation(programme)
            .map_err(|error| format!("{}: {error}", programme.path(sheets::FORMAT)))
    });
    let authoring: Vec<Authoring> = authoring.collect::<Result<_, _>>()?;
    let left_out = templates::section_of_matrix(programmes, templates);
    Ok(matrix::matrix(programmes, demands, &authoring, left_out))
}

/// Writes the test templates and the coverage matrix.
fn write() -> Result<ExitCode> {
    let root = Path::new(PROGRAMMES);
    let programmes = Programme::discover(root)?;
    let demands = sheets::demands(root)?;
    let templates = templates::templates(root, &programmes)?;
    package::write(
        Path::new(templates::WRITTEN),
        &templates::files(&templates.written)?,
    )?;
    println!(
        "wrote {} templates to {}",
        templates.written.len(),
        templates::WRITTEN
    );
    let matrix = matrix_text(&programmes, &demands, &templates)?;
    fs::write(matrix::MATRIX, matrix)?;
    println!("wrote {}", matrix::MATRIX);
    Ok(ExitCode::SUCCESS)
}

/// Writes the reference simulations of the programmes `named`, or of every
/// one when none is named, to `directory`.
fn write_simulations(directory: &Path, named: &[String]) -> Result<ExitCode> {
    for programme in Programme::named(Path::new(PROGRAMMES), named)? {
        let directory = directory.join(&programme.name);
        package::write_simulation(&programme, &directory)?;
        println!("wrote {}", directory.display());
    }
    Ok(ExitCode::SUCCESS)
}

/// Runs every script of the programmes `named`, or of every one when none is
/// named, those of each through an `adapter` of its own beside the others,
/// prints the verdict on each, and reports each verdict of a testing programme
/// that its runs, and those in a browser whose results the directory `browser`
/// holds, do not bear out.
fn run(browser: Option<&Path>, named: &[String], adapter: &[String]) -> Result<ExitCode> {
    let root = Path::new(PROGRAMMES);
    let programmes = Programme::named(root, named)?;
    let judged: Vec<Result<BTreeMap<String, Verdict>, String>> = thread::scope(|scope| {
        let running: Vec<_> = programmes
            .iter()
            .map(|programme| {
                scope.spawn(move || {
                    script_results(root, programme, adapter).map_err(|error| error.to_string())
                })
            })
            .collect();
        running
            .into_iter()
            .map(|run| {
                run.join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .collect()
    });
    let mut disagreements = Vec::new();
    for (programme, results) in programmes.iter().zip(judged) {
        let mut results = results?;
        if let Some(browser) = browser {
            results.extend(browser_results(
                &browser.join(format!("{}.json", programme.name)),
            )?);
        }
        for (name, result) in &results {
            println!("{}/{name}: {result:?}", programme.path(verdicts::RUNS));
        }
        disagreements.extend(verdicts::disagreements(
            programme,
            &results,
            browser.is_some(),
        ));
    }
    Ok(reported(&disagreements, "verdicts not borne out"))
}

/// The verdict on each script of `programme`, below `root`, by its name, run
/// in turn on its reference simulation through one `adapter`.
fn script_results(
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
        .map_err(|error| format!("{}: {error}", programme.path(verdicts::RUNS)))?;
    Ok(scripts.into_keys().zip(verdicts).collect())
}

/// The result of a run in a browser.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum BrowserResult {
    Passed,
    /// With what was seen.
    Failed(String),
}

/// The results of the runs in a browser that the file `path` records, none
/// where it does not exist.
fn browser_results(path: &Path) -> Result<BTreeMap<String, Verdict>> {
    if !path.exists() {
        return Ok(BTreeMap::new());
    }
    let recorded: BTreeMap<String, BrowserResult> = serde_json::from_str(&read(path)?)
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

/// The text of the file at `path`, or an error naming the file.
fn read(path: &Path) -> Result<String> {
    fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()).into())
}
