# provatia-lti-tool

The LTI 1.3 tool: the binary `provatia-lti-tool`, a client of the kernel's public API through `provatia-kernel-client` alone. Its library holds the parts for its tests and is not a public API.

## Use

```sh
cargo run --package provatia-lti-tool -- migrate
cargo run --package provatia-lti-tool -- serve
```

[Installing](../../docs/installing.md#configuration) gives the configuration, [Operating](../../docs/operating.md#commands) the commands, and [LTI tool](../../docs/lti-tool.md) how it works.

## How it works

```mermaid
flowchart LR
  platform["Learning platform"] -- "login, launch" --> launch["launch"]
  launch -- "deep linking request" --> picker["deep_linking, the picker"]
  launch -- "a learner: an attempt" --> kernel["Kernel"]
  picker -- "deliveries, tests" --> kernel
  launch & picker -- "pages" --> browser["Browser"]
  follower["score_publication"] -- "event log, results" --> kernel
  follower -- "scores" --> platform
  launch & picker & follower --> db[("The tool's database")]
```

`registrations`, `links`, `deep_links`, and `signing_keys` own the tables of their names, and `registrations` that of the deployments; `attempts` those of the attempts and their line items, and `starts` that of the launches under way, which `launch` and `score_publication` both use; `launch` those of the logins and the choices of a further attempt; `deep_linking` that of the sessions; and `score_publication::queue` those of the positions, the scores that wait, and the holds on them. `expiry` deletes the logins, choices, and sessions that expired.

## Tests

| Command | Runs |
|---|---|
| `cargo test --package provatia-lti-tool` | The tool beside the [test learning platform](../../tools/provatia-test-learning-platform/README.md) and stand-in kernels, each test with a database of its own ([Testing](../../docs/testing.md#configuration)) |
| `cargo test --package provatia-lti-tool --test against_kernel` | Learners launched into the planets test [on a kernel](../../docs/testing.md#suites-against-a-kernel), and each request of the tool checked against the API description |
