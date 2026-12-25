# provatia-service

What the binaries `provatia-kernel`, `provatia-lti-tool`, and `provatia-platform` share as processes, whatever their API: what a service needs to start, to serve, to be watched, and to stop. What the two HTTP APIs share is in [`provatia-api`](../provatia-api/README.md), which the LTI tool does not take. It is not a public API, and depends on no other Provatia crate.

## Use

```rust,no_run
use std::net::SocketAddr;
use std::process::ExitCode;

use axum::Router;
use provatia_service::{
    ConfigurationError, Configured, Listener, SHUTDOWN, Variables, log, run_command,
};
use serde_json::json;

struct Configuration {
    listen_address: SocketAddr,
}

impl Configured for Configuration {
    const PREFIX: &'static str = "EXAMPLE_";

    fn from_variables(variables: &Variables) -> Result<Self, ConfigurationError> {
        let default = SocketAddr::from(([127, 0, 0, 1], 8080));
        Ok(Self {
            listen_address: variables.listen_address("EXAMPLE_LISTEN_ADDRESS", default)?,
        })
    }
}

fn main() -> ExitCode {
    run_command("example", |configuration: Configuration| async move {
        let listener = Listener::bind(configuration.listen_address)?;
        let bound = listener.address().to_string();
        log::info("listening", [("address", json!(bound))]);
        listener.serve(Router::new(), SHUTDOWN).await;
        Ok(())
    })
}
```

## Exports

| Export | Holds |
|---|---|
| `run_command`, `RefusalError`, `read_secret_line` | The command-line `main`, with its exit statuses, and a secret read from standard input |
| `Configured`, `Variables`, `ConfigurationError` | The configuration of a command, the environment variables of a binary's prefix it is read from, and the ones every binary reads alike |
| `DatabaseUrl` | The URL of a database, which `Debug` leaves out |
| `Listener`, `SHUTDOWN`, `TERMINATION_PERIOD`, `EXIT_MARGIN` | An address served until a signal, and the times of the stop |
| `headers::with_security_headers` | The router whose every response carries `Strict-Transport-Security`, `X-Content-Type-Options: nosniff`, and a `Referrer-Policy`, which each binary serves |
| `headers::with_answer_headers` | The router of an API whose answers a browser neither runs, frames, nor stores |
| `telemetry`, `log` | Spans, the request histogram, and their export over OTLP; the records on standard output, and an error with its causes |
| `connect_options`, `pool_options`, `within`, `is_database_unavailable` | The bounds on connecting to the database, on a statement, and on a lock |
| `report_pool_use`, `pool_attributes` | The gauge of the share of each pool of connections in use, and the attributes that name a pool |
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
  participant process as Process signals
  participant listener as Listener
  participant binary as Binary
  binary->>listener: bind, which awaits the signals from now on
  binary->>listener: serve the router
  process->>listener: SIGINT or SIGTERM
  listener->>binary: signaled: answer readiness with 503
  listener->>listener: accept connections for 5 s more, each closed with its answer
  listener->>binary: closed: end the waiting requests
  listener->>listener: let the requests in progress, and those of 1 s more, finish within 20 s
  listener->>binary: serve returns: export the remaining telemetry
```

A configuration error names the variable and what its value must be, never the value, which can hold a password.

## Tests

`cargo test --package provatia-service` needs `PROVATIA_TEST_DATABASE_URL` ([Testing](../../docs/testing.md#configuration)).
