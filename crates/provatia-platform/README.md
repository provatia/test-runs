# provatia-platform

The assessment platform: the binary `provatia-platform`, with which institutions hold examinations, a client of the kernel's public API through `provatia-kernel-client` alone. Its library holds the parts for its tests and is not a public API.

## Use

```sh
cargo run --package provatia-platform -- migrate
cargo run --package provatia-platform -- serve
```

[Installing](../../docs/installing.md#configuration) gives the configuration, [Operating](../../docs/operating.md#commands) the commands, [Assessment platform](../../docs/platform.md) how it works, and the [API guide](../../docs/platform-api/README.md) the HTTP API.

## Exports

A subject is a module whose storage, rules, and endpoints stand together, with the endpoints in a module `endpoints` where one file would be long. Each module's documentation says what it holds and which tables it owns.

| Modules | Hold |
|---|---|
| `organizations`, `staff`, `platform_credentials`, `candidates`, `content`, `examinations`, `admission`, `safe_exam_browser`, `invigilation`, `marking`, `results`, `cohort_scoring`, `score_board`, `score_reports`, `records` | A subject each |
| `api` | The router and its description, and what every endpoint shares: who asks, the change and its records, idempotency keys, and problem documents |
| `access` | The scopes, and the roles that give them |
| `kernel` | The client of an organisation's tenant, and what is kept of the kernel's answers |
| `following`, `queue`, `worker`, `expiry` | What no request triggers: the kernel's events, the queue of due work, the worker that does it, and the deletion of expired records |
| `database`, `notifications` | The migrations, the transactions of the two roles, and the notifications of changes |
| `configuration`, `instance`, `pages`, `metrics` | Serving |
| `id`, `text`, `csv` | Identifiers, text that a spreadsheet takes for no formula, and comma-separated values |

`fonts/` holds `fetch-fonts.sh`, which fetches the fonts that the documents of score reports are drawn in to `fetched/` beside it, which git ignores, each against its checksum in `fonts.sha256`; `--record` adds a checksum that file lacks, for review in the commit that adds it.

## How it works

```mermaid
flowchart TB
  request["A request that changes data"] --> authenticated["Authenticated: staff session or platform credential"]
  authenticated --> read["Members or MergePatch: read and bounded once"]
  read --> form{"What is changed?"}
  form -- "data" --> change["change"]
  form -- "a resource is created" --> once["change_once"]
  form -- "a resource is acted on" --> act["act_once"]
  change --> one["One transaction of the organisation:<br/>the scope is checked, the work done,<br/>its audit record and events written"]
  once -- "with its idempotency key claimed" --> one
  act -- "with its idempotency key claimed" --> one
```

`src/api/change.rs` holds the three forms, through one of which every change goes, so that its records exist exactly when it took effect. Work that changed nothing returns `Changed::unchanged`. A transaction is never held across a request to the kernel; [Requests to the kernel](../../docs/platform.md#requests-to-the-kernel) gives the form of a change that asks it for something, and `examinations/deletion.rs` is the shortest example.

### Adding an endpoint

| In | Add |
|---|---|
| The subject's module | The handler, with its OpenAPI description. Of the problems it states those of its own: `provatia_api::router_and_description` adds those that follow from its parameters and its body, and `describe_problems` of `api/problem/responses.rs` those that follow from its security and, where it lists `KernelProblems`, from asking the kernel |
| `endpoints` of `src/endpoints.rs` | The handler, in the router |
| `docs/platform-api/openapi.json`, from which the client's build writes its types | `cargo run --package provatia-platform -- openapi > docs/platform-api/openapi.json` |
| `Code` of `src/api/problem/mod.rs` | A new code, with the condition that it stands for, which the description gives, and its status |
| `tests/platform/operations.rs` | The scope it needs, in a table of its own that the description is held to |
| `body` of `tests/instance/staff_operations.rs`, when it takes a body | One it accepts, with which the tests of scopes and of isolation send it |
| For a new action or event type: `records/event_type.rs`, [What is recorded](../../docs/platform-api/audit.md#what-is-recorded), and the names of `auditTrail.actions` in both locales of the staff interface | Its name |

An array of objects in a body is read with `Members::required_each` or `optional_each`, so that a fault is named as `/sections/1/items`.

## Tests

| Command | Runs |
|---|---|
| `cargo test --package provatia-platform` | Unit tests, and `tests/platform/`, each test on a database of its own and without a kernel ([Testing](../../docs/testing.md#configuration)), and with the fonts `fonts/fetch-fonts.sh` fetches |
| `cargo test --package provatia-platform --test against_kernel` | `tests/against_kernel/`, each test on a tenant of its own of a running kernel ([Testing](../../docs/testing.md#suites-against-a-kernel)) |

Each test binary includes `tests/instance/`: the platform's database, created for the test and migrated, whose commits a test can make fail and whose statements it can read; an instance served on a local port as a client of a kernel, with the pages of `tests/instance/bundles/` as its interfaces; the executable served as a process of its own; staff members invited, enrolled, and signed in, with the operations the tests of scopes and of isolation walk; and each answer checked against the API's description.
