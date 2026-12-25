# provatia-service

What the binaries `provatia-kernel`, `provatia-lti-tool`, and `provatia-platform` share as processes, whatever their API: what a service needs to start, to serve, to be watched, and to stop, as `specs/services/` states it. What their HTTP endpoints share is in [`provatia-api`](../provatia-api/README.md). It is not a public API, and depends on no other Provatia crate.

## Use

A service says what it serves, which databases it reads, and how its own work stops; the rest is the same for all.

```rust,no_run
use std::net::SocketAddr;
use std::process::ExitCode;

use axum::Router;
use provatia_service::{
    ConfigurationError, Configured, Process, Service, Variables, run_command,
};
use sqlx::PgPool;

struct Configuration {
    listen_address: SocketAddr,
    otlp_endpoint: Option<String>,
}

impl Configured for Configuration {
    const PREFIX: &'static str = "EXAMPLE_";

    fn from_variables(variables: &Variables) -> Result<Self, ConfigurationError> {
        let default = SocketAddr::from(([127, 0, 0, 1], 8080));
        Ok(Self {
            listen_address: variables.listen_address("EXAMPLE_LISTEN_ADDRESS", default)?,
            otlp_endpoint: variables.otlp_endpoint("EXAMPLE_OTLP_ENDPOINT")?,
        })
    }
}

#[derive(Clone)]
struct Example;

impl Service for Example {
    fn router(&self) -> Router {
        Router::new()
    }

    fn pools(&self) -> Vec<(String, PgPool)> {
        Vec::new()
    }
}

fn main() -> ExitCode {
    run_command("example", |configuration: Configuration| async move {
        let process = Process::start("example", configuration.otlp_endpoint.as_deref())?;
        Ok(process
            .serve(Example, configuration.listen_address, [])
            .await?)
    })
}
```

## Exports

| Export | Holds |
|---|---|
| `run_command`, `RefusalError`, `read_secret_line` | The command-line `main`, with its exit statuses, and a secret read from standard input |
| `Configured`, `Variables`, `ConfigurationError` | The configuration of a command, the environment variables of a binary's prefix it is read from, and the ones every binary reads alike |
| `DatabaseUrl` | The URL of a database, which `Debug` leaves out |
| `Service`, `Process`, `app` | What a service says of itself; its process, with telemetry, health, and the stop; and what the process serves, for a test that serves it otherwise |
| `SHUTDOWN`, `TERMINATION_PERIOD` | The times of the stop |
| `health::reachable` | Whether what a service depends on answers in time, logged when it does not |
| `ServiceDatabase` | The database of a service whose secrets are sealed: migrated, opened once its schema and its key are right, and its key replaced |
| `headers::with_answer_headers` | The router of an API whose answers a browser neither runs, frames, nor stores |
| `telemetry`, `log` | Spans, the request histogram, and their export over OTLP; the records on standard output, and an error with its causes |
| `connect_options`, `pool_options`, `within`, `is_database_unavailable` | The bounds on connecting to the database, on a statement, and on a lock |
| `pool_attributes` | The attributes that name a pool of connections in a metric |
| `transactions` | Connections and transactions given back within a limit, and the layer that answers a request whose server is gone, after 50 seconds |
| `notifications` | Waking the requests of every instance that wait for a change committed on a database |
| `schema` | The check that a database holds every migration of a release, as the release embeds it |
| `sealing` | Secrets a service stores and reads back |
| `secret_key` | The two variables of the key that seals them, and the record of the key in the service's database |
| `key_replacement` | What the `replace-key` commands share: passes over the stored secrets until none is left under the old key |
| `bundle`, `frame_scripts` | The files `pnpm build` writes for browsers, and the hashes of the scripts a player's frame runs inline |

## How it works

```mermaid
sequenceDiagram
  participant signals as Signals
  participant process as Process
  participant service as Service
  process->>process: bind the address, and await the signals from now on
  process->>service: router, pools: what to serve, and whom readiness asks
  signals->>process: SIGINT or SIGTERM
  process->>process: answer readiness with 503
  process->>service: stop_claiming
  process->>process: accept connections for 5 s more, each closed with its answer
  process->>service: stop_waiting
  process->>process: let the requests in progress, and those of 1 s more, finish within 20 s
  process->>service: stop_working
  process->>process: export the telemetry left
```

A configuration error names the variable and what its value must be, never the value, which can hold a password.

## Tests

`cargo test --package provatia-service` needs `PROVATIA_TEST_DATABASE_URL` ([Testing](../../docs/testing.md#configuration)).
