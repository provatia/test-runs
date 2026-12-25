//! The conformance suite's checks and runner: it checks the fixtures in
//! `conformance/`, runs them against an implementation, keeps the coverage
//! matrix, and checks that `provatia-qti` models every element and attribute
//! of the QTI XSD and of the PNP profile's XSD. Run from the repository root;
//! `conformance/README.md` describes each command. Beside the command line,
//! the library runs scripts in the form of a runtime fixture, as
//! `provatia-programmes` does.

mod certification;
mod files;
mod fixtures;
mod information_model;
mod interpretations;
mod matrix;
mod model;
mod runner;
#[cfg(test)]
mod test_material;
mod xsd;

use std::error::Error;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use provatia_qti::xml;

use crate::fixtures::{FixtureId, features, provenance, schema};
use crate::information_model::InformationModel;
use crate::matrix::{coverage, derive};
use crate::runner::adapter;

pub use crate::runner::report::Verdict;
pub use crate::runner::run_scripts;

/// The tool reports every error as text and exits, so errors stay untyped.
type Result<T, E = Box<dyn Error>> = std::result::Result<T, E>;

/// The namespace of QTI 3.0.1 documents.
const QTI: &str = "http://www.imsglobal.org/xsd/imsqtiasi_v3p0";

/// The namespace of documents of the QTI 3 profile of AccessForAll PNP 3.0.
const PNP: &str = "http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0";

const QTI_XSD: &str =
    "conformance/sources/purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqti_asiv3p0p1_v1p0.xsd";
const PNP_XSD: &str =
    "conformance/sources/purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqtiv3p0_afa3p0pnp_v1p0.xsd";
const COVERAGE_MATRIX: &str = "conformance/coverage-matrix.tsv";
const FIXTURES: &str = "conformance/fixtures";
const SCHEMAS: &str = "conformance/schemas";
const README: &str = "conformance/README.md";
const INTERPRETATIONS: &str = "conformance/interpretations.md";
const INFORMATION_MODEL: &str = "conformance/sources/www.imsglobal.org/sites/default/files/spec/qti/v3/info/imsqti_asi_v3p0p1_infomodel_v1p0.html";

#[derive(Parser)]
#[command(about = "Checks and runs the Provatia conformance suite")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Check every fixture: against the JSON Schema of its format; that it
    /// cites a public document and a section, and the QTI 3.0.1 information
    /// model, as fetched by `conformance/fetch-sources.sh`, with a section
    /// that says what it quotes; that each feature it lists is an identifier
    /// of Appendix A of the Conformance Certification Guide, one a document
    /// can use being used by its documents; and that it lists the feature of
    /// each construct that holds an element the coverage matrix names it for.
    /// Check that every fixture the coverage matrix names exists, and that the
    /// interpretation record agrees with the fixtures, tests, and documents
    /// that rely on its entries or cite them. Exits with status 1 when one of
    /// these fails.
    Check,
    /// Run every runtime fixture against an implementation through its
    /// adapter, a program given after `--` that speaks the adapter protocol.
    /// Exits with status 1 when a fixture fails.
    Run {
        /// The adapter program and its arguments.
        #[arg(last = true, required = true)]
        adapter: Vec<String>,
    },
    /// Write the conformance report of a player from the verdicts its driver
    /// gave the rendering fixtures: a file with a line for each, in the form
    /// the report gives a fixture's verdict. Exits with status 1 when a
    /// fixture failed.
    Report {
        /// The file of the verdicts.
        verdicts: PathBuf,
    },
    /// Report the entries of the coverage matrix, those of the QTI 3.0.1 XSD
    /// that it lacks included, that name no fixture and no
    /// reason, leaving out `qti-custom-interaction`, `qti-custom-operator`,
    /// and their attributes, whose behaviour QTI leaves to a vendor. Exits
    /// with status 1 when there is one.
    Coverage,
    /// Report the elements and attributes of the QTI 3.0.1 XSD and of the
    /// XSD of the QTI 3 profile of AccessForAll PNP 3.0, as fetched by
    /// `conformance/fetch-sources.sh`, that the model of `provatia-qti` does
    /// not read. Exits with status 1 when there is one.
    Model,
    /// Generate the coverage matrix from the QTI 3.0.1 XSD, as fetched by
    /// `conformance/fetch-sources.sh`, keeping the fixtures and reasons
    /// already recorded in it.
    Matrix,
    /// Record in the coverage matrix that a fixture exercises the given
    /// entries, each written as `element` or `element/@attribute`.
    Register {
        /// The fixture's identifier, such as `runtime/choice/single-selection`.
        fixture: String,
        /// The entries the fixture exercises.
        #[arg(required = true)]
        entries: Vec<String>,
    },
}

/// Runs the command its command line names, as `src/main.rs` does.
pub fn run_command_line() -> ExitCode {
    match run(Cli::parse().command) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(command: Command) -> Result<ExitCode> {
    let matrix_path = Path::new(COVERAGE_MATRIX);
    match command {
        Command::Check => check(),
        Command::Run { adapter } => {
            let fixtures = fixtures::discover(Path::new(FIXTURES))?;
            let mut adapter = adapter::Process::spawn(&adapter, adapter::DEADLINE)?;
            let report = runner::run(&fixtures, &mut adapter)?;
            print!("{report}");
            Ok(exit_code(report.passes()))
        }
        Command::Report { verdicts } => {
            let fixtures = fixtures::discover(Path::new(FIXTURES))?;
            let report = runner::report::Report::of_rendering(&fixtures, &read(&verdicts)?)?;
            print!("{report}");
            Ok(exit_code(report.passes()))
        }
        Command::Coverage => {
            // An entry the XSD declares and the matrix lacks joins it here
            // without a fixture or a reason.
            let root = xml::parse(&read(Path::new(QTI_XSD))?)?;
            let declared = derive::derive(&xsd::Schema::new(&root)?)?;
            let (matrix, _) = matrix::merge(declared, &matrix::from_tsv(&read(matrix_path)?)?);
            let report = coverage::Report::new(&matrix);
            print!("{report}");
            Ok(exit_code(report.passes()))
        }
        Command::Model => {
            let reports = model::reports(Path::new(QTI_XSD), Path::new(PNP_XSD))?;
            for report in &reports {
                print!("{report}");
            }
            Ok(exit_code(reports.iter().all(model::Report::passes)))
        }
        Command::Matrix => {
            let root = xml::parse(&read(Path::new(QTI_XSD))?)?;
            let generated = derive::derive(&xsd::Schema::new(&root)?)?;
            let existing = match fs::read_to_string(matrix_path) {
                Ok(text) => matrix::from_tsv(&text)?,
                Err(error) if error.kind() == ErrorKind::NotFound => matrix::Matrix::new(),
                Err(error) => return Err(format!("{COVERAGE_MATRIX}: {error}").into()),
            };
            let (merged, dropped) = matrix::merge(generated, &existing);
            fs::write(matrix_path, matrix::to_tsv(&merged))?;
            println!("wrote {} entries to {COVERAGE_MATRIX}", merged.len());
            for key in dropped {
                println!(
                    "dropped {key}, which the XSD no longer declares, with its fixtures or reason"
                );
            }
            Ok(ExitCode::SUCCESS)
        }
        Command::Register { fixture, entries } => {
            let fixture = FixtureId::new(fixture);
            if !fixtures::discover(Path::new(FIXTURES))?
                .iter()
                .any(|known| known.id == fixture)
            {
                return Err(format!("{fixture} is not a fixture under {FIXTURES}").into());
            }
            let keys = entries
                .iter()
                .map(|entry| entry.parse())
                .collect::<Result<Vec<matrix::Key>, String>>()?;
            let mut matrix = matrix::from_tsv(&read(matrix_path)?)?;
            matrix::register(&mut matrix, &fixture, &keys)?;
            fs::write(matrix_path, matrix::to_tsv(&matrix))?;
            println!("registered {fixture} for {} entries", keys.len());
            Ok(ExitCode::SUCCESS)
        }
    }
}

/// Runs the checks of the `check` command, prints each problem found, and
/// exits with status 1 when there is one.
fn check() -> Result<ExitCode> {
    let fixtures = fixtures::discover(Path::new(FIXTURES))?;
    let documents = provenance::public_documents(&read(Path::new(README))?)?;
    let matrix = matrix::from_tsv(&read(Path::new(COVERAGE_MATRIX))?)?;
    let information_model = InformationModel::new(&read(Path::new(INFORMATION_MODEL))?);
    let record = read(Path::new(INTERPRETATIONS))?;
    let mut problems = schema::check(&fixtures, Path::new(SCHEMAS))?;
    for fixture in &fixtures {
        problems.extend(provenance::problems(fixture, &documents));
        problems.extend(information_model.fixture_problems(fixture));
        problems.extend(features::problems(fixture, &matrix)?);
    }
    problems.extend(features::unshown(&fixtures));
    let known = fixtures.iter().map(|fixture| fixture.id.clone()).collect();
    problems.extend(matrix::unknown_fixtures(&matrix, &known));
    let named_in = files::repository_files(Path::new("."), &["*.md", "*.rs", "*.ts"])?;
    problems.extend(interpretations::problems(
        &record,
        &fixtures,
        Path::new("."),
        &named_in,
    )?);
    problems.extend(
        information_model
            .record_problems(&record)
            .into_iter()
            .map(|problem| format!("{INTERPRETATIONS}, {problem}")),
    );
    for problem in &problems {
        println!("{problem}");
    }
    println!(
        "fixtures checked: {}; problems found: {}",
        fixtures.len(),
        problems.len()
    );
    Ok(exit_code(problems.is_empty()))
}

/// The text of the file at `path`, or an error naming the file.
pub(crate) fn read(path: &Path) -> Result<String> {
    fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()).into())
}

/// The status a command exits with: success when its check `passes`, and
/// otherwise 1.
fn exit_code(passes: bool) -> ExitCode {
    if passes {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
