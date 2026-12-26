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
fn run_fails_where_a_run_in_a_browser_does_not_bear_out_its_verdict() {
    let results = tempfile::tempdir().expect("a directory is made");
    let write = |file: &str, failed: &str| {
        fs::write(results.path().join(file), failed).expect("a file is written");
    };
    write(
        "eps-topik.json",
        r#"{ "browser: result after release": { "failed": "no result" } }"#,
    );
    // programmes/coverage#Run of SKD CPNS on admission
    write(
        "skd-cpns.json",
        r#"{ "browser: refused at the check": { "failed": "let in" } }"#,
    );
    // An adapter that supports no session leaves every script pending.
    let adapter = r#"while read -r _; do echo '{ "pending": "no session" }'; done"#;
    let browser = results.path().to_str().expect("the path is text");
    let arguments = [
        "run",
        "--browser",
        browser,
        "eps-topik",
        "--",
        "sh",
        "-c",
        adapter,
    ];
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (succeeds, printed) = run(&repository, &arguments);
    for problem in [
        "its run browser: result after release failed: no result",
        "/identity-check-before-start: recorded met, and its run skd-cpns/browser: refused at the check failed: let in",
    ] {
        let is_named = printed
            .lines()
            .any(|line| line.starts_with("programmes/eps-topik/") && line.ends_with(problem));
        assert!(!succeeds && is_named, "{printed}");
    }
}
