//! The conformance suite's checks and runner: it checks what `conformance/`
//! holds, and that `provatia-qti` models what the QTI XSD and the PNP
//! profile's XSD declare, and it runs the fixtures on `provatia-qti-runtime`.
//! Run from the repository root; `conformance/README.md` describes each
//! command. Beside the command line, the library runs scripts in the form of
//! a runtime fixture, whole or input by input, as `provatia-programmes` does,
//! scores the items that the tests of `provatia-authoring` write, and finds
//! the features that a document uses, as the tests of `provatia-platform` do.

mod certification;
mod constructs;
mod coverage;
mod files;
mod fixtures;
mod information_model;
mod interpretations;
mod model;
mod runner;
mod runtime;
#[cfg(test)]
mod test_material;
mod xsd;

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use provatia_qti::{DocumentError, xml};
use serde_json::Value;

use crate::fixtures::provenance::PublicDocuments;
use crate::fixtures::{Fixture, features, schema};
use crate::information_model::InformationModel;
use crate::runtime::Runtime;
use crate::xsd::Schema;

pub use crate::runner::report::Verdict;
pub use crate::runner::run_scripts;
pub use crate::runtime::{
    OpenSession, Refusal, apply, assert_scores_are_read_as_run, open, parse_timestamp, score_by,
};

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
const COVERAGE_EXCLUSIONS: &str = "conformance/coverage-exclusions.tsv";
const FIXTURES: &str = "conformance/fixtures";
const RENDERING_SCHEMA: &str = "conformance/schemas/rendering-fixture.schema.json";
const README: &str = "conformance/README.md";
const INTERPRETATIONS: &str = "conformance/interpretations.md";
const SOURCES: &str = "conformance/sources";
const INFORMATION_MODEL: &str = "conformance/sources/www.imsglobal.org/sites/default/files/spec/qti/v3/info/imsqti_asi_v3p0p1_infomodel_v1p0.html";

#[derive(Parser)]
#[command(about = "Checks and runs the Provatia conformance suite")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Check the suite, with the sources `conformance/fetch-sources.sh`
    /// fetches: the format, the citations, and the features of every fixture;
    /// the interpretation record; that a fixture or a recorded reason stands
    /// for every element and attribute of the QTI 3.0.1 XSD; and that the
    /// model of `provatia-qti` reads every element and attribute of that XSD
    /// and of the PNP profile's. Exits with status 1 when one of these fails.
    Check,
    /// Run every runtime fixture on `provatia-qti-runtime`, and write the
    /// conformance report. Exits with status 1 unless every fixture passed.
    Run,
    /// Write the conformance report of a player from the verdicts its driver
    /// gave the rendering fixtures: a file with a line for each, in the form
    /// the report gives a fixture's verdict. Exits with status 1 unless every
    /// fixture passed.
    Report {
        /// The file of the verdicts.
        verdicts: PathBuf,
    },
}

/// The identifiers of the features of the Conformance Certification Guide
/// that the QTI or PNP document `text` uses.
///
/// # Errors
///
/// Fails when the document does not read.
pub fn used_features(text: &str) -> Result<Vec<String>, DocumentError> {
    let used = features::features(text)?;
    Ok(used.iter().map(ToString::to_string).collect())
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
    let fixtures = fixtures::discover(Path::new(FIXTURES))?;
    let report = match command {
        Command::Check => return check(&fixtures),
        Command::Run => runner::run(&fixtures, &mut Runtime::default()),
        Command::Report { verdicts } => {
            runner::report::Report::of_rendering(&fixtures, &read(&verdicts)?)?
        }
    };
    print!("{report}");
    Ok(exit_code(report.passes()))
}

/// Runs the checks of the `check` command, prints each problem found, and
/// exits with status 1 when there is one.
fn check(fixtures: &[Fixture]) -> Result<ExitCode> {
    let documents = PublicDocuments::new(&read(Path::new(README))?, Path::new(SOURCES))?;
    let information_model = InformationModel::new(&read(Path::new(INFORMATION_MODEL))?);
    let record = read(Path::new(INTERPRETATIONS))?;
    let mut problems = schema::problems(fixtures, Path::new(RENDERING_SCHEMA))?;
    for fixture in fixtures {
        problems.extend(documents.problems(fixture));
        problems.extend(information_model.fixture_problems(fixture));
        problems.extend(fixture.unnamed_documents()?);
        problems.extend(fixture.unworded()?);
        problems.extend(fixture.unwritten()?);
        problems.extend(features::problems(fixture)?);
        problems.extend(interpretations::shared_choices(fixture)?);
    }
    problems.extend(fixtures::shared_identifiers(fixtures)?);
    problems.extend(features::unshown(fixtures));
    let named_in = files::repository_files(Path::new("."), &["*.json", "*.rs", "*.ts", "*.tsv"])?;
    problems.extend(interpretations::problems(
        &record,
        fixtures,
        Path::new("."),
        &named_in,
    )?);
    problems.extend(
        information_model
            .record_problems(&record)
            .into_iter()
            .map(|problem| format!("{INTERPRETATIONS}, {problem}")),
    );
    let qti_root = xml::parse(&read(Path::new(QTI_XSD))?)?;
    let qti = Schema::new(&qti_root)?;
    problems.extend(coverage::problems(
        &qti,
        fixtures,
        &read(Path::new(COVERAGE_EXCLUSIONS))?,
    )?);
    let pnp_root = xml::parse(&read(Path::new(PNP_XSD))?)?;
    let pnp = Schema::new(&pnp_root)?;
    // The model reads the PNP document of one candidate, whose root this is,
    // and not the records of several.
    let candidate = pnp.global("access-for-all-pnp")?;
    let unread = [
        ("QTI 3.0.1 XSD", model::unread(&qti, &qti.globals()?)?),
        ("PNP profile's XSD", model::unread(&pnp, &[candidate])?),
    ];
    for (xsd, entries) in unread {
        problems.extend(
            entries
                .iter()
                .map(|entry| format!("provatia-qti does not read {entry} of the {xsd}")),
        );
    }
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

/// The JSON document of the file at `path`, or an error naming the file, also
/// where an object holds a member twice, of which the reader keeps the last.
///
/// # Errors
///
/// When the file cannot be read, or is no such document.
pub fn read_json(path: &Path) -> std::result::Result<Value, Box<dyn Error>> {
    let text = read(path)?;
    let document =
        serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
    if members_written(&text) != members(&document) {
        return Err(format!("{}: an object holds a member twice", path.display()).into());
    }
    Ok(document)
}

/// The number of members that the objects of `json` write: each has a colon
/// outside its strings.
fn members_written(json: &str) -> usize {
    let mut in_string = false;
    let mut characters = json.chars();
    let mut members = 0;
    while let Some(character) = characters.next() {
        match character {
            '"' => in_string = !in_string,
            '\\' => _ = characters.next(),
            ':' if !in_string => members += 1,
            _ => {}
        }
    }
    members
}

/// The number of members that the objects of `value` hold.
fn members(value: &Value) -> usize {
    match value {
        Value::Object(object) => object.len() + object.values().map(members).sum::<usize>(),
        Value::Array(values) => values.iter().map(members).sum(),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => 0,
    }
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
