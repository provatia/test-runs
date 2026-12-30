//! The exit status of the command, by which CI knows that a check failed.

use std::fs;
use std::path::Path;
use std::process::Command;

/// Whether the command succeeds with `arguments` in `repository`, and what it
/// prints.
fn run(repository: &Path, arguments: &[&str]) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_provatia-programmes"))
        .args(arguments)
        .current_dir(repository)
        .output()
        .expect("the command runs");
    let printed = String::from_utf8(output.stdout).expect("the command prints text");
    (output.status.success(), printed)
}

#[test]
fn check_fails_where_it_cannot_read_a_file_and_where_it_finds_a_problem() {
    let repository = tempfile::tempdir().expect("a directory is made");
    let programmes = repository.path().join("programmes");
    fs::create_dir(&programmes).expect("a directory is made");
    assert!(!run(repository.path(), &["check"]).0);
    let write = |file: &str, text: &str| {
        fs::write(programmes.join(file), text).expect("a file is written");
    };
    write("demands.json", "{}");
    write(
        "templates.json",
        r#"{ "marks": [], "templates": [], "withoutTemplate": [] }"#,
    );
    assert!(run(repository.path(), &["write"]).0);
    assert!(run(repository.path(), &["check"]).0);
    // programmes/coverage#Matrix not generated again
    write("coverage-matrix.md", "# Another matrix\n");
    let (succeeds, printed) = run(repository.path(), &["check"]);
    assert!(!succeeds && printed.contains("coverage-matrix.md"));
}

#[test]
fn run_fails_where_a_script_does_not_bear_out_its_verdict() {
    let sheets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../programmes/eps-topik");
    let repository = tempfile::tempdir().expect("a directory is made");
    let programme = repository.path().join("programmes/eps-topik");
    fs::create_dir_all(programme.join("runs")).expect("a directory is made");
    for file in [
        "format.json",
        "journey.json",
        "verdicts.json",
        "runs/fail.json",
        "runs/pass.json",
        "runs/time-limit.json",
    ] {
        fs::copy(sheets.join(file), programme.join(file)).expect("a file is copied");
    }
    let (succeeds, printed) = run(repository.path(), &["run"]);
    assert!(succeeds, "{printed}");
    let verdicts = r#"{ "a-demand": {
        "verdict": "unmet", "runs": ["pass.json"], "observed": "No pass."
    } }"#;
    fs::write(programme.join("verdicts.json"), verdicts).expect("a file is written");
    let (succeeds, printed) = run(repository.path(), &["run"]);
    let named = "programmes/eps-topik/verdicts.json: /a-demand: recorded unmet, and its run pass.json passes";
    assert!(!succeeds && printed.contains(named), "{printed}");
}
