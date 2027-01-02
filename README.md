# Provatia

Provatia holds examinations on computers: staff write questions and assemble tests, candidates take them in a browser, and Provatia times and scores each attempt and releases the results. It runs on servers of your own and speaks QTI 3.0.1, the standard for questions and tests.

| For | It gives |
|---|---|
| An institution with an examination of its own | A staff interface to write or import questions, assemble tests, admit candidates and watch over a room, mark essays and recorded answers, and release results and signed score reports; and the pages on which candidates take the examination. Both are in English and Indonesian |
| A test preparation provider | The same, for practice tests in the format of a real one, with explanations after the attempt, ranks, cuts, and a public score board. [Testing programmes](programmes/coverage-matrix.md) from SKD CPNS and UTBK SNBT to TOEFL iBT, IELTS, and JLPT are simulated; the matrix states how each simulation differs from the real test, what each test demands, and whether a run met it. None contains material from the owner of the test |
| A learning platform | An LTI 1.3 tool that launches a test and returns its score |
| A developer | The [player](docs/player.md), the QTI libraries, and two HTTP APIs, of [delivery](docs/kernel-api/README.md) and of [examinations](docs/platform-api/README.md) |

| A candidate answers | A marker marks |
|---|---|
| ![A question with two options, one of them chosen. Above it stand the tools, the time left, and that the answer is saved; below it the way back and on, and how many questions are answered.](packages/player-components/test/gallery/screenshots/shell-player--equipped--light.png) | ![An essay with its guide for markers, beside the marks from 5 to 0 and the button that records one.](packages/staff-interface/test/pictures/screenshots/response-to-mark--1280.png) |

What stays elsewhere: registration, a catalogue, and payment, for which a [shop](docs/platform-api/selling.md) uses the API; sign-in through an institution's identity provider; proctoring by camera and biometrics; marking by a model and the engine of an adaptive test, though an engine of your own connects to either; and examinations without a connection. The [proposal](openspec/changes/archive/2026-12-25-provatia/proposal.md) lists every limit under "Not in this change".

Nothing is released yet ([Releasing](docs/releasing.md#release-state)), and no release date, price, or paid support is announced.

## Run the whole system locally

One command builds the kernel, the assessment platform, and both interfaces, and starts them with sample content:

```sh
pnpm install
pnpm serve-local
```

It needs [rustup](https://rustup.rs/), [pnpm](https://pnpm.io/installation), [Docker](https://docs.docker.com/get-started/get-docker/) with Compose 2 or later, a C compiler, curl 7.82 or later, jq, zip, and 12 GB of free disk, 8 of which the first run fills in `target/` as it compiles for some minutes. The first two bring the Rust toolchain and the Node.js version that the repository pins.

| Address | Serves until interrupted |
|---|---|
| `http://127.0.0.1:8080` | The kernel, whose log is `target/provatia-kernel-8080.log` |
| `http://127.0.0.1:8081/` | The player in a school's page ([The example page](docs/player.md#the-example-page)) |
| `http://127.0.0.1:8082/` | The assessment platform, whose log is `target/provatia-platform-8082.log` |

It prints what to open: the address at which that page runs the sample test, for 12 hours, and the invitation link with which an administrator sets a password and opens the staff interface. Open that link in Chrome, Edge, or Firefox: over plain HTTP, Safari does not keep the `Secure` cookie of a sign-in ([WebKit bug 232088](https://bugs.webkit.org/show_bug.cgi?id=232088)). It prints an API credential of the kernel with every scope too. Each run creates another tenant, organisation, and administrator. The variables at the head of `scripts/serve-local.sh` name other ports, databases, and stores; a start is refused where one of its ports is taken.

The guides for [staff](docs/staff-guide.md) and [candidates](docs/candidate-guide.md) go on from there, and [Installing](docs/installing.md) puts it on a server.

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
| `crates/` | The Rust crates: the QTI and LTI libraries, the kernel's client, the kernel, the LTI tool, the assessment platform with its writing of QTI documents, what the three services share, and what the APIs of the kernel and the assessment platform share |
| `packages/` | The npm packages of the player: the kernel's client, the attempt controller, the design tokens, the player's components, and the complete player; and those of the assessment platform: its client, the staff interface with its components, and the candidate interface |
| `tools/` | Crates and packages used only by tests and checks, never released |
| `conformance/` | Conformance fixtures, and the interpretation record |
| `content/` | QTI content packages written for this repository |
| `programmes/` | The testing programmes that Provatia simulates: what their owners publish, and the demands it makes |
| `performance/` | The command that measures the budgets, the environments it measures them on, and the last results |
| `installation/` | The script that installs and keeps the three services on one machine, its Compose files, and its test |
| `local-services/` | The Compose file of the local services |
| `scripts/` | Checks of the whole repository, the local start, and the release build |
| `patches/` | What pnpm changes in an npm package it installs, until a release of the package has it |
| `Dockerfile` | The release container images of the kernel, of the LTI tool, and of the assessment platform, with the allow-list of their build context, `Dockerfile.dockerignore` |
| `docs/` | Guides and records |
| `openspec/` | The specs of the behaviour, and the OpenSpec changes that plan them |
| `.github/` | The CI workflows, and the actions that their jobs share |

Each crate, package, and directory with a README describes itself there.

## Documents

| To | Read |
|---|---|
| Write questions, hold an examination, and release its results | The staff guide, in [English](docs/staff-guide.md) and in [Indonesian](docs/staff-guide.id.md) |
| Take an examination, or check a score report | The candidate guide, in [English](docs/candidate-guide.md) and in [Indonesian](docs/candidate-guide.id.md) |
| Install Provatia, and keep it running | [Installing](docs/installing.md), and then [Operating](docs/operating.md) |
| Build on it | The HTTP APIs of the [kernel](docs/kernel-api/README.md) and of the [assessment platform](docs/platform-api/README.md), and the [player](docs/player.md) |
| Judge how it protects an examination and its people | The [threat model](docs/threat-model.md), [Data protection](docs/data-protection.md), and [how to report a vulnerability](SECURITY.md) |
| Know what a release holds and may change | [Releasing](docs/releasing.md), and [Dependencies](docs/dependencies.md) |
| Change it | [Contributing](CONTRIBUTING.md), the [glossary](docs/glossary.md), [Testing](docs/testing.md), and how the [kernel](docs/kernel.md), the [assessment platform](docs/platform.md), and the [LTI tool](docs/lti-tool.md) work, and the [interfaces](docs/interface-design.md) look; an AI agent reads [AGENTS.md](AGENTS.md) besides |
| Audit all of it | [Auditing](docs/auditing.md) |

## Licence

| Part | Licence | You may | You owe |
|---|---|---|---|
| The kernel, the LTI tool, the assessment platform, and its interfaces | [AGPL-3.0-only](LICENSE) | Run them, change them, and pass them on, for money too | The source, to whoever you pass a copy to, and of a changed version to everyone who uses it over a network (sections 4 to 6 and 13) |
| What others build into their own product: the QTI libraries, the player with its components and tokens, and the clients of both APIs | [Apache-2.0](packages/player/LICENSE) | The same, also within a product under another licence | The licence and its notices, and a mark on what you changed (section 4) |

The licence texts decide. Who takes part follows the [code of conduct](CODE_OF_CONDUCT.md).
