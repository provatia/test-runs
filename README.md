# Provatia

Provatia holds examinations on computers: staff write questions and assemble tests, candidates take them in a browser, and Provatia times and scores each attempt and releases the results. It runs on servers of your own and speaks QTI 3.0.1, the standard for questions and tests.

| For | It gives |
|---|---|
| An institution with an examination of its own | A staff interface to write or import questions, assemble tests, admit candidates and watch over a room, mark essays and recorded answers, and release results and signed score reports; and the pages on which candidates take the examination. Both are in English and Indonesian |
| A test preparation provider | The same, for practice tests in the format of a real one, with explanations after the attempt, ranks, cuts, and a public score board. [Testing programmes](programmes/coverage-matrix.md) from SKD CPNS and UTBK SNBT to TOEFL iBT, IELTS, and JLPT are simulated; the matrix states what each demands and whether a run met it. None contains material from the owner of the test |
| A learning platform | An LTI 1.3 tool that launches a test and returns its score |
| A developer | The [player](docs/player.md), the QTI libraries, and two HTTP APIs, of [delivery](docs/kernel-api/README.md) and of [examinations](docs/platform-api/README.md) |

What stays elsewhere: registration and payment; sign-in through an institution's identity provider; examinations without a connection; and proctoring by camera ([design decision](openspec/changes/archive/2026-12-25-provatia/design.md) "What Provatia leaves out, and why").

Nothing is released yet ([Releasing](docs/releasing.md#release-state)), and no release date, price, or paid support is announced.

## Run the whole system locally

With the [prerequisites](#prerequisites), one command builds everything and starts it with sample content:

```sh
pnpm install
pnpm serve-local
```

It prints the address of a page that runs the sample test in the player, and the invitation link with which an administrator sets a password and opens the staff interface ([Local start](docs/kernel.md#local-start)). The guides for [staff](docs/staff-guide.md) and [candidates](docs/candidate-guide.md) go on from there, and [Installation](docs/kernel.md#installation) puts it on a server.

## Components

Every part reaches the kernel, and every client the assessment platform, through its public HTTP API alone:

```mermaid
flowchart LR
  platform["Learning platform"]
  tool["LTI tool<br/>provatia-lti-tool, on provatia-lti"]
  tooldb[("The LTI tool's database<br/>PostgreSQL")]
  player["Player in the candidate's browser<br/>@provatia/player"]
  staff["Staff interface in a staff member's browser<br/>@provatia/staff-interface"]
  candidate["Candidate interface with the player<br/>in the candidate's browser<br/>@provatia/candidate-interface"]
  platformclients["Clients of the assessment platform<br/>proctoring, rostering, scoring tools"]
  papi{{"Assessment platform's HTTP API, /v1"}}
  assessment["Assessment platform<br/>provatia-platform"]
  platformdb[("The assessment platform's database<br/>PostgreSQL")]
  clients["Other clients<br/>launch, authoring, proctoring tools"]
  api{{"Public HTTP API, /v1"}}
  kernel["Kernel<br/>provatia-kernel"]
  qti["QTI libraries<br/>provatia-qti, provatia-qti-runtime,<br/>provatia-qti-package"]
  pg[("PostgreSQL")]
  store[("Object store")]

  platform -- "LTI 1.3 launch" --> tool
  tool -- "scores, Assignment and Grade Services" --> platform
  tool --> tooldb
  tool -- "serves the player page" --> player
  tool -- "API credential" --> api
  clients -- "API credential" --> api
  player -- "candidate session token" --> api
  staff -- "staff session" --> papi
  candidate -- "access code, entry token" --> papi
  platformclients -- "platform credential" --> papi
  papi --- assessment
  assessment --> platformdb
  assessment -- "API credential" --> api
  candidate -- "candidate session token" --> api
  api --- kernel
  kernel --> qti
  kernel --> pg
  kernel -- "assets" --> store
```

## Layout

| Path | Holds |
|---|---|
| `crates/` | The Rust crates: the QTI and LTI libraries, the kernel's client, the kernel, the LTI tool, the assessment platform, what the three services share, and what the APIs of the kernel and the assessment platform share |
| `packages/` | The npm packages of the player: the kernel's client, the attempt controller, the design tokens, the player's components, and the complete player; and those of the assessment platform: its client, the staff interface with its components, and the candidate interface |
| `tools/` | Crates and packages used only by tests and checks, never released |
| `conformance/` | Conformance fixtures, the coverage matrix, and the interpretation record |
| `content/` | QTI content packages written for this repository |
| `programmes/` | The testing programmes that Provatia simulates: what their owners publish, and the demands it makes |
| `performance/` | The command that measures the budgets, the environments it measures them on, and the last results |
| `local-services/` | The Compose file and configuration of the local services |
| `scripts/` | Checks of the whole repository, the local start, and the release build |
| `patches/` | What pnpm changes in an npm package it installs, until a release of the package has it |
| `Dockerfile` | The release container images of the kernel, of the LTI tool, and of the assessment platform, with the allow-list of their build context, `Dockerfile.dockerignore` |
| `docs/` | Guides and records |
| `openspec/` | The specs of the behaviour, and the OpenSpec changes that plan them |
| `.github/` | The CI workflows, and the actions that their jobs share |

Each crate, package, and directory with a README describes itself there.

## Prerequisites

| Tool | Used for | Version |
|---|---|---|
| [rustup](https://rustup.rs/) | Installs on first use the Rust toolchain `rust-toolchain.toml` pins | Any |
| [pnpm](https://pnpm.io/installation) | JavaScript packages; it switches to the version `package.json` pins and downloads the Node.js version pinned there | Any |
| [Docker](https://docs.docker.com/get-started/get-docker/) with Compose | Local services | Compose 2 or later |
| [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) | `pnpm check`: the licences and the layers of the crates; and their advisories | Any |
| [gitleaks](https://github.com/gitleaks/gitleaks) | Secret scan | Any |
| [act](https://github.com/nektos/act) | Running the CI workflow locally | Any |
| [ShellCheck](https://www.shellcheck.net/) | Checking the shell scripts | Any |
| curl, tar, and `sha256sum` or `shasum` | Fetching conformance sources, and the fonts of score reports | Any |
| `xmllint` (libxml2) | Validating QTI documents, and the QTI library's output, against the XSDs; extracting the PNP examples of the QTI 3 Best Practices and Implementation Guide from its page | Any |
| jq and zip | The commands of the kernel's and the assessment platform's API guides, and the npm packages' tests against a kernel | Any |
| OpenSSL | The secrets of the commands that run the kernel, and the certificate of the installation test | Any |
| `od` | The secrets of the scripts that test an installation and the local start | Any |
| macOS with VoiceOver | The [screen reader run](docs/testing.md#screen-reader-run), on a macOS host | One whose Darwin version the manifest of `@guidepup/guidepup` names |

## Build and test

```sh
pnpm install
pnpm exec playwright install chromium firefox webkit
conformance/fetch-sources.sh
crates/provatia-platform/fonts/fetch-fonts.sh
docker compose --file local-services/compose.yaml up --detach --wait
export PROVATIA_TEST_DATABASE_URL=postgres://provatia:provatia@127.0.0.1:5433/postgres
export PROVATIA_TEST_S3_ENDPOINT=http://127.0.0.1:8334
pnpm check                 # formats, lints, types, documentation, conventions
cargo test --workspace     # the crates
pnpm -r test               # the npm packages
pnpm test-with-kernel      # everything against a running kernel
```

[Testing](docs/testing.md) says what each covers, how to run a part, and which files are generated.

## Run the kernel locally

With the local services running ([Build and test](#build-and-test)), apply the migrations to both development databases and serve the API on port 8080:

```sh
export PROVATIA_DATABASE_URL=postgres://provatia:provatia@127.0.0.1:5433/provatia_kernel_1
export PROVATIA_DATABASE_URL_SECOND=postgres://provatia:provatia@127.0.0.1:5433/provatia_kernel_2
mkdir -p target/objects
export PROVATIA_OBJECT_STORE_URL=file://$PWD/target/objects
export PROVATIA_CAT_CREDENTIAL_KEY=000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f
export PROVATIA_ALLOW_INSECURE_CAT_ENGINES=true
export PROVATIA_OPERATOR_CREDENTIAL=provatia-development-operator-credential-for-local-tests
export PROVATIA_TEST_CAT_ENGINE_URL=http://127.0.0.1:7310/
cargo run --package provatia-test-cat-engine &
cargo run --package provatia-kernel -- migrate
cargo run --package provatia-kernel -- serve
```

| Of the commands | For |
|---|---|
| The [test CAT engine](tools/provatia-test-cat-engine/README.md), its address, and the two variables of CAT | Adaptive content, which the engine selects the items of |
| `PROVATIA_OPERATOR_CREDENTIAL`, for development only | The assessment platform's tests, each of which creates a tenant |

## Run the LTI tool locally

With the kernel running and the npm packages built, apply the tool's migrations and serve it on port 8081:

```sh
export PROVATIA_LTI_DATABASE_URL=postgres://provatia:provatia@127.0.0.1:5433/provatia_lti
export PROVATIA_LTI_SECRET_KEY=AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8=
export PROVATIA_LTI_PUBLIC_URL=http://127.0.0.1:8081/
export PROVATIA_LTI_KERNEL_URL=http://127.0.0.1:8080
export PROVATIA_LTI_PLAYER_DIRECTORY=$PWD/packages/player/dist/bundle
cargo run --package provatia-lti-tool -- migrate
cargo run --package provatia-lti-tool -- serve
```

## Documents

| Document | Holds |
|---|---|
| [`CONTRIBUTING.md`](CONTRIBUTING.md) | How to change Provatia, and the standard every change meets |
| [`docs/glossary.md`](docs/glossary.md) | What each term means |
| [`AGENTS.md`](AGENTS.md) | What an AI agent needs besides, and how the repository is audited |
| [`SECURITY.md`](SECURITY.md) | How to report a vulnerability |
| [`docs/threat-model.md`](docs/threat-model.md) | The threats to an examination and how each is ruled out |
| [`docs/data-protection.md`](docs/data-protection.md) | What is sensitive, how each kind is protected and how long it is kept, and how keys are held and replaced |
| [`docs/kernel-api/`](docs/kernel-api/README.md) | The API guide: the kernel's HTTP API, for clients |
| [`docs/kernel.md`](docs/kernel.md) | Operating the kernel: configuration, commands, installation, and the behaviour and limits an operator relies on |
| [`docs/design.md`](docs/design.md) | How the interfaces look and behave, and why |
| [`docs/player.md`](docs/player.md) | Embedding the player, changing its look and its language at the depth a host needs, and how it runs portable custom interactions |
| [`docs/lti-tool.md`](docs/lti-tool.md) | The LTI tool's configuration, commands, endpoints, behaviour, and sources |
| [`docs/platform-api/`](docs/platform-api/README.md) | The assessment platform's API guide: its HTTP API, for the staff interface, the candidate pages, and other clients |
| [`docs/platform.md`](docs/platform.md) | Operating the assessment platform: configuration, commands, installation, and the behaviour an operator relies on |
| [`docs/staff-guide.md`](docs/staff-guide.md), [`docs/staff-guide.id.md`](docs/staff-guide.id.md) | How the staff of each role do their work in the staff interface, in English and in Indonesian |
| [`docs/candidate-guide.md`](docs/candidate-guide.md), [`docs/candidate-guide.id.md`](docs/candidate-guide.id.md) | How a candidate takes an examination and reads their result, and how anyone checks a score report, in English and in Indonesian |
| [`docs/testing.md`](docs/testing.md) | The checks and the tests, what they need, and the generated files |
| [`docs/releasing.md`](docs/releasing.md) | The release state, the one version, what a release may change, and how a release is built, checked, and tagged |
| [`docs/dependencies.md`](docs/dependencies.md) | What Provatia takes from others, and why |

## Licence

| Part | Licence | You may | You owe |
|---|---|---|---|
| The kernel, the LTI tool, the assessment platform, and its interfaces | [AGPL-3.0-only](LICENSE) | Run them, change them, and pass them on, for money too | The source, to whoever you pass a copy to, and of a changed version to everyone who uses it over a network (sections 4 to 6 and 13) |
| The QTI libraries, the player, and the clients of both APIs | [Apache-2.0](packages/player/LICENSE) | The same, also within a product under another licence | The licence and its notices, and a mark on what you changed (section 4) |

The licence texts decide. Who takes part follows the [code of conduct](CODE_OF_CONDUCT.md).
