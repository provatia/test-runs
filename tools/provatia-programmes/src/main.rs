//! The checks of `programmes/`, and the commands that write a reference
//! simulation, the test templates, and the coverage matrix and run the
//! scripts: the sheets of each testing programme, the list of demands, each
//! reference simulation and template against its format sheet, the verdicts,
//! and the matrix. Run from the repository root; `programmes/README.md`
//! describes each command.

mod authoring;
mod compare;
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
    /// holds no demand of a programme that no sheet names. Check that each
    /// reference simulation
    /// holds the files `write` writes, and the parts, time limits, sections,
    /// and numbers of questions of its format sheet, and that the test
    /// templates are those `write` writes, hold no mark, and serve every
    /// programme; that a script expects each of its scores above the least; that each verdict
    /// concerns a demand of the programme, names scripts of `runs/`, and
    /// says what an unmet one observed; and that the coverage matrix is the
    /// one `matrix` writes. Exits with status 1 when one fails.
    Check,
    /// Write the coverage matrix from the sheets, the list of demands, the
    /// verdicts, the packages, and the list of templates.
    Matrix,
    /// Run every script of every testing programme through the adapter of
    /// the conformance suite given after `--`, and report each verdict that
    /// its runs do not bear out. Exits with status 1 when there is one.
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
    /// Write the reference simulation of a testing programme from its format
    /// sheet, replacing what its directory `package` held, and the cohort
    /// scores of its examinations beside it where the sheet states them; and
    /// the test templates, which the assessment platform offers.
    Write {
        /// The directory of the testing programme, such as `skd-cpns`.
        programme: String,
    },
}

fn main() -> ExitCode {
    let result = match Cli::parse().command {
        Command::Check => check(),
        Command::Matrix => write_matrix(),
        Command::Run { browser, adapter } => run(browser.as_deref(), &adapter),
        Command::Write { programme } => write(&programme),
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
        problems.extend(package_problems(root, programme)?);
        let scripts = scripts(root, programme)?;
        problems.extend(score_problems(root, programme, &scripts)?);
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
            match matrix_text(root, &programmes, &demands, &templates) {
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

/// The problems of the reference simulation of `programme`, below `root`:
/// a file that differs from what `write` writes, and a difference from the
/// format sheet.
fn package_problems(root: &Path, programme: &Programme) -> Result<Vec<String>> {
    let path = format!("{PROGRAMMES}/{}/{}", programme.name, package::PACKAGE);
    let Ok(sheet) = FormatSheet::new(&programme.format) else {
        // The check of the sheets names what the format sheet lacks.
        return Ok(Vec::new());
    };
    let files = match package::files(&programme.name, &sheet) {
        Ok(files) => files,
        Err(error) => return Ok(vec![format!("{path}: {error}")]),
    };
    let directory = root.join(&programme.name).join(package::PACKAGE);
    let mut problems = package::differences(&directory, &path, &files)?;
    let cohort_path = format!("{PROGRAMMES}/{}/{}", programme.name, package::COHORT_SCORES);
    let held = fs::read_to_string(root.join(&programme.name).join(package::COHORT_SCORES)).ok();
    match (package::cohort_scores(&sheet), held) {
        (Err(error), _) => problems.push(format!("{cohort_path}: {error}")),
        (Ok(None), Some(_)) => {
            problems.push(format!(
                "{cohort_path}: the command does not write the file"
            ));
        }
        (Ok(Some(_)), None) => problems.push(format!(
            "{cohort_path}: the command writes the file, and the simulation lacks it"
        )),
        (Ok(Some(written)), Some(held)) if written != held => {
            problems.push(format!(
                "{cohort_path}: differs from what the command writes"
            ));
        }
        (Ok(_), _) => {}
    }
    let test = directory.join(package::TEST);
    if test.exists() {
        problems.extend(compare::problems(
            &format!("{path}/{}", package::TEST),
            &sheet,
            &read(&test)?,
        ));
    }
    Ok(problems)
}

/// The problems of the scores of the test of `programme`, below `root`:
/// those its format sheet does not account for, and those that `scripts`,
/// the names of its scripts, do not show to move.
fn score_problems(root: &Path, programme: &Programme, scripts: &[String]) -> Result<Vec<String>> {
    let test = Path::new(package::PACKAGE).join(package::TEST);
    let directory = root.join(&programme.name);
    if !directory.join(&test).exists() {
        return Ok(Vec::new());
    }
    let read_scripts = scripts
        .iter()
        .map(|name| sheets::parse(&directory.join(verdicts::RUNS).join(name)))
        .collect::<Result<Vec<_>>>()?;
    let document = read(&directory.join(&test))?;
    let mut problems = reported::problems(
        &programme.path(sheets::FORMAT),
        &programme.format,
        &document,
    );
    problems.extend(shown_scores::problems(
        &programme.path(&test.to_string_lossy()),
        &document,
        &read_scripts,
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

/// The coverage matrix of `programmes`, below `root`, `demands`, and
/// `templates`.
fn matrix_text(
    root: &Path,
    programmes: &[Programme],
    demands: &Value,
    templates: &Templates,
) -> Result<String> {
    let authoring: Vec<Result<Authoring, String>> = thread::scope(|scope| {
        let reading: Vec<_> = programmes
            .iter()
            .map(|programme| {
                scope.spawn(move || {
                    let package = root.join(&programme.name).join(package::PACKAGE);
                    Authoring::of_package(programme, templates, &package)
                        .map_err(|error| format!("{}: {error}", programme.path(package::PACKAGE)))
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

/// Writes the coverage matrix.
fn write_matrix() -> Result<ExitCode> {
    let root = Path::new(PROGRAMMES);
    let programmes = Programme::discover(root)?;
    let demands = sheets::parse(&root.join(sheets::DEMANDS))?;
    let templates = templates::templates(root, &programmes)?;
    fs::write(
        root.join(matrix::MATRIX),
        matrix_text(root, &programmes, &demands, &templates)?,
    )?;
    println!("wrote {PROGRAMMES}/{}", matrix::MATRIX);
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
/// in turn through one `adapter`.
fn script_results(
    root: &Path,
    programme: &Programme,
    adapter: &[String],
) -> Result<BTreeMap<String, Verdict>> {
    let names = scripts(root, programme)?;
    let directory = root.join(&programme.name).join(verdicts::RUNS);
    let paths: Vec<PathBuf> = names.iter().map(|name| directory.join(name)).collect();
    let verdicts = provatia_conformance::run_scripts(&paths, adapter)?;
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

/// Writes the reference simulation of the programme `name`, and the test
/// templates.
fn write(name: &str) -> Result<ExitCode> {
    let directory = Path::new(PROGRAMMES).join(name);
    let sheet = FormatSheet::new(&sheets::parse(&directory.join(sheets::FORMAT))?)?;
    let files = package::files(name, &sheet)?;
    package::write(&directory.join(package::PACKAGE), &files)?;
    let cohort = directory.join(package::COHORT_SCORES);
    match package::cohort_scores(&sheet)? {
        Some(scores) => fs::write(&cohort, scores)?,
        None if cohort.exists() => fs::remove_file(&cohort)?,
        None => {}
    }
    println!(
        "wrote {} files to {}",
        files.len(),
        directory.join(package::PACKAGE).display()
    );
    let root = Path::new(PROGRAMMES);
    let templates = templates::templates(root, &Programme::discover(root)?)?.written;
    package::write(
        Path::new(templates::WRITTEN),
        &templates::files(&templates)?,
    )?;
    println!(
        "wrote {} templates to {}",
        templates.len(),
        templates::WRITTEN
    );
    Ok(ExitCode::SUCCESS)
}

/// The text of the file at `path`, or an error naming the file.
fn read(path: &Path) -> Result<String> {
    fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()).into())
}
