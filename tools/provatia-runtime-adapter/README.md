# Runtime adapter

`provatia-runtime-adapter` runs the runtime fixtures of the [conformance suite](../../conformance/README.md) against `provatia-qti-runtime`, as [Commands](../../conformance/README.md#commands) of the suite shows. Its library opens the session of a fixture and applies the inputs of its steps, for the program and for the tests of other crates that run the same scripts.

```mermaid
flowchart LR
  runner["provatia-conformance run"] -- "open, input" --> main["main.rs<br/>a request on each line"]
  main -- "report.rs: what the session holds" --> runner
  main --> library["The library: opens the session<br/>and applies the input"]
  programmes["The filled templates and the scores of<br/>provatia-programmes"] --> library
  library --> runtime["provatia-qti-runtime"]
```

## Layout

| File | Holds |
|---|---|
| `src/main.rs`, `src/report.rs` | The program: the [adapter protocol](../../conformance/README.md#adapter-protocol), and the report that answers each request |
| `src/session.rs` | Opening a session as an open request asks |
| `src/content.rs` | The content of an item or a test, from its documents |
| `src/input.rs` | Applying an input to the open session |
| `src/value.rs` | Values in the JSON binding |

The library restores the session from its saved form before every input, as a delivery system that keeps no session in memory does. The adapter answers with a rejection where the runtime rejects an input, and where an input is for the candidate's item and they are at none, as once a test has ended. An input that is none for the session it answers with an error, which fails the fixture.
