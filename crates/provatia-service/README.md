# provatia-service

What the binaries `provatia-kernel`, `provatia-lti-tool`, and `provatia-platform` share as processes, whatever their API: what a service needs to start, to serve, to be watched, and to stop, as `specs/services/` states it. What their HTTP endpoints share is in [`provatia-api`](../provatia-api/README.md). It is not a public API, and depends on no other Provatia crate.

## Use

A service says what it serves, which database it reads, and how its own work stops; the rest is the same for all.

```rust,no_run
use std::net::SocketAddr;
use std::process::ExitCode;

use axum::Router;
use provatia_service::{
    ConfigurationError, Configured, DatabaseUrl, Process, Service, Variables, open_pool, run_command,
};
use sqlx::PgPool;

struct Configuration {
    database_url: DatabaseUrl,
    listen_address: SocketAddr,
    otlp_endpoint: Option<String>,
}

impl Configured for Configuration {
    const PREFIX: &'static str = "EXAMPLE_";

    fn from_variables(variables: &Variables) -> Result<Self, ConfigurationError> {
        let default = SocketAddr::from(([127, 0, 0, 1], 8080));
        Ok(Self {
            database_url: variables.postgres_url("EXAMPLE_DATABASE_URL")?,
            listen_address: variables.listen_address("EXAMPLE_LISTEN_ADDRESS", default)?,
            otlp_endpoint: variables.otlp_endpoint("EXAMPLE_OTLP_ENDPOINT")?,
        })
    }
}

#[derive(Clone)]
struct Example {
    pool: PgPool,
}

impl Service for Example {
    fn router(&self) -> Router {
        Router::new()
    }

    fn pool(&self) -> PgPool {
        self.pool.clone()
    }
}

fn main() -> ExitCode {
    run_command("example", |configuration: Configuration| async move {
        let process = Process::start("example", configuration.otlp_endpoint.as_deref())?;
        let starting = async {
            let pool = open_pool(&configuration.database_url, 10).await?;
            Ok((Example { pool }, []))
        };
        process.serve(starting, configuration.listen_address).await
    })
}
```

## Exports

| Export | Holds |
|---|---|
| `run_command`, `RefusalError`, `refused_if`, `read_secret_line` | The command-line `main`, with its exit statuses, and a secret read from standard input |
| `Configured`, `Variables`, `ConfigurationError` | The configuration of a command, the environment variables of a binary's prefix it is read from, and the ones every binary reads alike |
| `DatabaseUrl`, `is_web_url_without_user_information` | The URL of a database, which `Debug` leaves out, and whether a URL can stand in a log |
| `Service`, `Process`, `app` | What a service says of itself; its process, with telemetry, health, and the stop; and what the process serves, for a test that serves it otherwise: each answer given at once, and what it has left of the body read out beside it |
| `SHUTDOWN`, `TERMINATION_PERIOD` | The times of the stop |
| `VERSION` | The version of the release |
| `health::reachable` | Whether what a service depends on answers in time, logged when it does not |
| `ServiceDatabase` | The database of a service whose secrets are sealed: migrated, opened once its schema and its key are right, and its key replaced |
| `headers::with_answer_headers` | The router of an API whose answers a browser neither runs, frames, nor stores |
| `telemetry`, `log` | Spans, the request histogram, and their export over OTLP; the records on standard output, and an error with its causes |
| `open_pool`, `connect_options`, `pool_options`, `within`, `is_database_unavailable` | A pool of connections to the database, the bounds on connecting to it, on a statement, and on a lock, and whether an error says that it does not answer |
| `transactions` | Connections and transactions, waited for in turn and given back within a limit, the layer that answers a request whose server is gone, after 50 seconds, and the same bound on work beside the requests, and on work that goes on without the request that began it |
| `Background` | A task that goes on beside the requests until it is dropped |
| `LONGEST_RETRY_WAIT` | The longest wait before queued work that keeps failing is tried again |
| `notifications` | Waking the requests of every instance that wait for a change committed on a database |
| `schema` | The migrations of a release, applied to a database, and the check that it holds each as the release embeds it |
| `outages` | The notes that a service serves a database, and the outage that the first after a gap finds |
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
  process->>process: await the signals from now on
  service->>process: the service, once it has its database (a signal before ends the process at once)
  process->>process: bind the address
  process->>service: router, pool: what to serve, and whom readiness asks
  process->>process: every 10 s, have the runtime run a task, and exit with status 1 after three misses in a row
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
