# provatia-kernel

The kernel: the binary `provatia-kernel`, which keeps every tenant's content, deliveries, attempts, results, and event log behind the public HTTP API. Its library holds the parts of `provatia-kernel` for its tests and is not a public API.

## Use

```sh
cargo run --package provatia-kernel -- migrate
cargo run --package provatia-kernel -- serve
```

[Installing](../../docs/installing.md#configuration) gives the configuration, [Operating](../../docs/operating.md#commands) the commands, [Kernel](../../docs/kernel.md) how it works, and the [API guide](../../docs/kernel-api/README.md) the endpoints.

## How it works

```mermaid
flowchart LR
  request["Request"] --> auth["authentication<br/>credential or token"]
  auth -- "tenant identifier in the secret" --> directory["tenant directory, on main"]
  directory --> db[("the tenant's database")]
  auth --> handler["handler"]
  handler -- "one transaction" --> db
  handler --> runtime["provatia-qti-runtime"]
  handler --> store[("object store")]
  db -- "notification after commit" --> waiting["waiting requests"]
```

[`src/attempts/mod.rs`](src/attempts/mod.rs) gives the rows an attempt is kept in, and why. A change commits its rows, its trail entry, and its events in one transaction, and only then wakes the requests waiting for it. A review and a role's view read the rows of a completed attempt as of one moment, so that a rescoring that commits meanwhile changes none of what they show.

## Tests

| Command | Runs |
|---|---|
| `cargo test --package provatia-kernel` | Unit tests; `tests/kernel/`: one module per API resource and per kernel module tested, such as `tenancy`, `database`, `telemetry`, and `openapi` for the committed OpenAPI description, with their helpers in `support`; and `tests/memory.rs`, the memory an instance takes, counted by the allocator of its own process. Each test has a database of its own ([Testing](../../docs/testing.md#configuration)) |
