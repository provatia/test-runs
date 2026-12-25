//! The checks of `programmes/`, and the commands that write what follows from
//! the sheets and run the scripts. Run from the repository root;
//! `programmes/README.md` describes each command.

mod authoring;
mod estimates;
mod filled;
mod format_sheet;
mod layout;
mod matrix;
mod package;
mod reported;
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
use serde_json::Value;

use crate::authoring::Authoring;
use crate::format_sheet::FormatSheet;
use crate::sheets::Programme;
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
    /// Check the list of demands and the two sheets of every testing
    /// programme: against their JSON Schemas; that each value and statement
    /// cites a document of the format sheet on a host of the programme's
    /// owners, and that each document is cited; that each demand a sheet
    /// names is in the list and is no practice demand; and that the list
    /// holds no demand of a programme that no sheet names. Check that a
    /// reference simulation can be written from each format sheet; that the
    /// sheet accounts for each score of its test, and a script expects each
    /// above the least; that each verdict concerns a demand of the programme,
    /// names scripts of `runs/`, and says what an unmet one observed; that
    /// the test templates hold no mark and serve every programme; and that
    /// the files `write` writes are those the repository holds. Exits with
    /// status 1 when one fails.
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
    /// Run every script of every testing programme on its reference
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
        Command::Run { browser, adapter } => run(browser.as_deref(), &adapter),
    };
    result.unwrap_or_else(|error| {
        eprintln!("error: {error}");
        ExitCode::FAILURE
    })
}

/// Runs the checks of the `check` command, prints each problem found, and
/// exits with status 1 when there is one.
fn check() -> Result<ExitCode> {
    let root = Path::new(PROGRAMMES);
    let schemas = sheets::Schemas::load(&root.join("schemas"))?;
    let programmes = Programme::discover(root)?;
    let demands = sheets::parse(&root.join(sheets::DEMANDS))?;
    let mut problems = schemas.problems(&programmes, &demands);
    for programme in &programmes {
        problems.extend(estimates::problems(
            &programme.format,
            &programme.path(sheets::FORMAT),
        ));
        let scripts = scripts(root, programme)?;
        problems.extend(simulation_problems(root, programme, &scripts)?);
        problems.extend(verdicts::problems(&schemas, programme, &demands, &scripts));
    }
    match templates::templates(root, &programmes) {
        Ok(templates) => {
            let written = Path::new(templates::WRITTEN);
            problems.extend(templates::problems(written, &programmes, &templates)?);
            let matrix_path = root.join(matrix::MATRIX);
            let committed = if matrix_path.exists() {
                read(&matrix_path)?
            } else {
                String::new()
            };
            match matrix_text(&programmes, &demands, &templates) {
                Ok(matrix) => problems.extend(matrix::differences(
                    &format!("{PROGRAMMES}/{}", matrix::MATRIX),
                    &committed,
                    &matrix,
                )),
                Err(error) => problems.push(error.to_string()),
            }
        }
        Err(error) => problems.push(error.to_string()),
    }
    for problem in &problems {
        println!("{problem}");
    }
    println!(
        "programmes checked: {}; problems found: {}",
        programmes.len(),
        problems.len()
    );
    Ok(if problems.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// The problems of the reference simulation of `programme`, below `root`: why
/// it cannot be written, and the scores of its test that the format sheet does
/// not account for or that `scripts`, the names of its scripts, do not show to
/// move.
fn simulation_problems(
    root: &Path,
    programme: &Programme,
    scripts: &[String],
) -> Result<Vec<String>> {
    let path = programme.path(sheets::FORMAT);
    let Ok(sheet) = FormatSheet::new(&programme.format) else {
        // The check of the sheets names what the format sheet lacks.
        return Ok(Vec::new());
    };
    let written = package::files(&programme.name, &sheet)
        .and_then(|files| package::cohort_scores(&sheet).map(|_| files));
    let files = match written {
        Ok(files) => files,
        Err(error) => return Ok(vec![format!("{path}: {error}")]),
    };
    let test = str::from_utf8(&files[package::TEST])?;
    let runs = root.join(&programme.name).join(verdicts::RUNS);
    let scripts = scripts
        .iter()
        .map(|name| sheets::parse(&runs.join(name)))
        .collect::<Result<Vec<_>>>()?;
    let mut problems = reported::problems(&path, &programme.format, test);
    problems.extend(shown_scores::problems(
        &programme.path(verdicts::RUNS),
        test,
        &scripts,
    ));
    Ok(problems)
}

/// The scripts of `programme`, below `root`: the JSON files of its
/// directory `runs` but its verdicts, by name.
fn scripts(root: &Path, programme: &Programme) -> Result<Vec<String>> {
    let directory = root.join(&programme.name).join(verdicts::RUNS);
    if !directory.exists() {
        return Ok(Vec::new());
    }
    let mut scripts = Vec::new();
    for entry in fs::read_dir(&directory)? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        if Path::new(&name)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("json"))
            && Path::new(sheets::VERDICTS).file_name() != Some(name.as_ref())
        {
            scripts.push(name);
        }
    }
    scripts.sort();
    Ok(scripts)
}

/// The coverage matrix of `programmes`, `demands`, and `templates`.
fn matrix_text(programmes: &[Programme], demands: &Value, templates: &Templates) -> Result<String> {
    let authoring: Vec<Result<Authoring, String>> = thread::scope(|scope| {
        let reading: Vec<_> = programmes
            .iter()
            .map(|programme| {
                scope.spawn(move || {
                    Authoring::of_simulation(programme, templates)
                        .map_err(|error| format!("{}: {error}", programme.path(sheets::FORMAT)))
                })
            })
            .collect();
        reading
            .into_iter()
            .map(|read| {
                read.join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .collect()
    });
    let authoring = authoring.into_iter().collect::<Result<Vec<_>, String>>()?;
    let left_out = templates::section_of_matrix(programmes, templates)?;
    Ok(matrix::matrix(programmes, demands, &authoring, left_out))
}

/// Writes the test templates and the coverage matrix.
fn write() -> Result<ExitCode> {
    let root = Path::new(PROGRAMMES);
    let programmes = Programme::discover(root)?;
    let demands = sheets::parse(&root.join(sheets::DEMANDS))?;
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
    fs::write(root.join(matrix::MATRIX), matrix)?;
    println!("wrote {PROGRAMMES}/{}", matrix::MATRIX);
    Ok(ExitCode::SUCCESS)
}

/// Writes the reference simulations of the programmes `named`, or of every
/// one when none is named, to `directory`.
fn write_simulations(directory: &Path, named: &[String]) -> Result<ExitCode> {
    let programmes = Programme::discover(Path::new(PROGRAMMES))?;
    if let Some(unknown) = named
        .iter()
        .find(|name| programmes.iter().all(|programme| programme.name != **name))
    {
        return Err(format!("{PROGRAMMES}/{unknown}: no such testing programme").into());
    }
    for programme in &programmes {
        if named.is_empty() || named.contains(&programme.name) {
            let directory = directory.join(&programme.name);
            package::write_simulation(programme, &directory)?;
            println!("wrote {}", directory.display());
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// Runs every script, those of each testing programme through an `adapter` of
/// its own beside the others, prints the verdict on each, and each verdict of
/// a testing programme that its runs, and those in a browser whose results the
/// directory `browser` holds, do not bear out.
fn run(browser: Option<&Path>, adapter: &[String]) -> Result<ExitCode> {
    let root = Path::new(PROGRAMMES);
    let programmes = Programme::discover(root)?;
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
    for disagreement in &disagreements {
        println!("{disagreement}");
    }
    println!("verdicts not borne out: {}", disagreements.len());
    Ok(if disagreements.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// The verdict on each script of `programme`, below `root`, by its name, run
/// in turn on its reference simulation through one `adapter`.
fn script_results(
    root: &Path,
    programme: &Programme,
    adapter: &[String],
) -> Result<BTreeMap<String, Verdict>> {
    let names = scripts(root, programme)?;
    let runs = root.join(&programme.name).join(verdicts::RUNS);
    let paths: Vec<PathBuf> = names.iter().map(|name| runs.join(name)).collect();
    let simulation = tempfile::tempdir()?;
    package::write_simulation(programme, simulation.path())?;
    let test = simulation.path().join(package::PACKAGE).join(package::TEST);
    let verdicts = provatia_conformance::run_scripts(&paths, &test, adapter)?;
    Ok(names.into_iter().zip(verdicts).collect())
}

/// The results of the runs in a browser that the file `path` records, none
/// where it does not exist.
fn browser_results(path: &Path) -> Result<BTreeMap<String, Verdict>> {
    if !path.exists() {
        return Ok(BTreeMap::new());
    }
    let recorded = sheets::parse(path)?;
    let recorded = recorded
        .as_object()
        .ok_or_else(|| format!("{}: not an object", path.display()))?;
    recorded
        .iter()
        .map(|(run, result)| {
            let verdict = match (result.as_str(), result["failed"].as_str()) {
                (Some("passed"), _) => Verdict::Passed,
                (_, Some(seen)) => Verdict::Failed(seen.to_owned()),
                _ => {
                    return Err(
                        format!("{}: /{run}: neither passed nor failed", path.display()).into(),
                    );
                }
            };
            Ok((run.clone(), verdict))
        })
        .collect()
}

/// The text of the file at `path`, or an error naming the file.
fn read(path: &Path) -> Result<String> {
    fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()).into())
}
