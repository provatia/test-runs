# Conformance checks and runner

`provatia-conformance` checks the [conformance suite](../../conformance/README.md), runs the runtime fixtures against an implementation through its adapter, and reports a player's verdicts on the rendering fixtures.

## Commands

| Command | Does |
|---|---|
| `cargo run --package provatia-conformance -- <command>` | Runs a command of the [conformance suite](../../conformance/README.md#commands), from the repository root |
| `cargo test --package provatia-conformance` | Tests the tool, and the committed [empty-state adapter](../../conformance/README.md#running-the-suite-against-another-implementation) |

## Layout

| Path | Holds |
|---|---|
| `src/lib.rs` | The commands, and what the library gives other tools: `run_scripts`, which runs scripts in the form of a runtime fixture as `run` runs the fixtures, for `provatia-programmes`, and `used_features`, which finds the features that a document uses, for the tests of `provatia-platform` |
| `src/main.rs` | The command line |
| `src/files.rs` | Finding the files a check reads: below a directory, or those of the repository that git does not ignore |
| `src/certification.rs` | The feature identifiers of the QTI 3 Conformance Certification Guide and what the guide requires of each, which the feature check and the conformance report read, and a test compares with the fetched guide |
| `src/constructs.rs` | The features that a document uses, by its [constructs](../../conformance/README.md#feature-constructs) |
| `src/fixtures/` | Finding fixtures (`mod.rs`), and checking each against its JSON Schema (`schema.rs`), its citations (`provenance.rs`), and the features its documents use (`features.rs`) |
| `src/information_model.rs` | The check of what fixtures and the interpretation record cite of the QTI 3.0.1 information model |
| `src/interpretations.rs` | The check that the interpretation record holds what fixtures, sources, and documents name, and nothing that none relies on |
| `src/runner/` | Running a fixture (`mod.rs`) through an adapter (`adapter.rs`), reading the cardinality of the variables its documents declare (`declarations.rs`), comparing what the implementation reports with what the fixture expects (`matching/`, with the JSON binding of values in `value.rs`), and the [conformance report](../../conformance/README.md#conformance-report) of a run or of a player's verdicts (`report.rs`) |
| `src/xsd.rs` | The elements and attributes a schema document declares |
| `src/coverage.rs` | The check that a fixture or a [coverage exclusion](../../conformance/README.md#coverage-exclusions) stands for each of them, and for each feature the guide leaves elective |
| `src/model.rs` | The check that `provatia-qti` reads each of them, by probing it with a document of each |
| `src/test_material.rs` | Test material: the suite's README, for the provenance tests, a sample runtime fixture, and the temporary directories the tests write files in |
