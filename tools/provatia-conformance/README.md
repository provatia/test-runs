# Conformance checks and runner

`provatia-conformance` checks the fixtures of the [conformance suite](../../conformance/README.md), runs the runtime fixtures against an implementation through its adapter, reports a player's verdicts on the rendering fixtures, keeps the coverage matrix, and checks that `provatia-qti` models every element and attribute of the QTI XSD.

## Commands

| Command | Does |
|---|---|
| `cargo run --package provatia-conformance -- <command>` | Runs a command of the [conformance suite](../../conformance/README.md#commands), from the repository root |
| `cargo test --package provatia-conformance` | Tests the tool, and what is committed: the interpretation record, the coverage matrix, and the [empty-state adapter](../../conformance/README.md#running-the-suite-against-another-implementation) |

## Layout

| Path | Holds |
|---|---|
| `src/lib.rs` | The commands, and what the library gives other tools: `run_scripts`, which runs scripts in the form of a runtime fixture as `run` runs the fixtures, for `provatia-programmes` |
| `src/main.rs` | The command line |
| `src/files.rs` | Finding the files a check reads: below a directory, or those of the repository that git does not ignore |
| `src/certification.rs` | The feature identifiers of the QTI 3 Conformance Certification Guide and what the guide requires of each, which the feature check and the conformance report read, and a test compares with the fetched guide |
| `src/fixtures/` | Finding fixtures (`mod.rs`), and checking each against its JSON Schema (`schema.rs`), its citations (`provenance.rs`), and the features its documents use (`features.rs`) |
| `src/information_model.rs` | The check of what fixtures and the interpretation record cite of the QTI 3.0.1 information model |
| `src/interpretations.rs` | The check that the interpretation record holds what fixtures, sources, and documents name, and nothing that none relies on |
| `src/runner/` | Running a fixture (`mod.rs`) through an adapter (`adapter.rs`), reading the cardinality of the variables its documents declare (`declarations.rs`), comparing what the implementation reports with what the fixture expects (`matching/`, with the JSON binding of values in `value.rs`), and the [conformance report](../../conformance/README.md#conformance-report) of a run or of a player's verdicts (`report.rs`) |
| `src/xsd.rs` | The named components of a schema document, which the coverage matrix and the model check read |
| `src/matrix/` | The coverage matrix: stored (`mod.rs`), derived from the QTI XSD (`derive.rs`), and checked (`coverage.rs`) |
| `src/model.rs` | The [model check](../../conformance/README.md#model-check): probing `provatia-qti` with the elements and attributes of the QTI XSD |
| `src/test_material.rs` | Test material: the suite's README, for the provenance tests, a sample runtime fixture, and the temporary directories the tests write files in |
