# Runtime adapter

`provatia-runtime-adapter` runs the runtime fixtures of the [conformance suite](../../conformance/README.md) against `provatia-qti-runtime`, as [Commands](../../conformance/README.md#commands) of the suite shows.

```mermaid
flowchart LR
  runner["provatia-conformance run"] -- "open, input" --> main["main.rs<br/>a request on each line"]
  main --> library["The library: opens the session<br/>and applies the input"]
  corpus["The corpus test of<br/>provatia-qti-runtime"] --> library
  library --> runtime["provatia-qti-runtime"]
  main -- "report.rs: what the session holds" --> runner
```

## Commands

| Command | Does |
|---|---|
| `cargo test --package provatia-runtime-adapter` | Runs the tests of opening sessions, applying inputs, and reporting |

## Layout

| File | Holds |
|---|---|
| `src/main.rs`, `src/report.rs` | The program: the [adapter protocol](../../conformance/README.md#adapter-protocol), and the report that answers each request |
| `src/session.rs` | Opening a session from the documents its subject names, and reading another version of an item |
| `src/input.rs` | Applying an input of a fixture to the open session |
| `src/timestamp.rs` | Reading the fixtures' timestamps |
